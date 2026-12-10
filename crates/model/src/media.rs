use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::io::{Read, Seek, SeekFrom};
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::MediaId;

/// Максимальный размер `moov`-бокса при потоковом разборе заголовка видео/аудио (16 МБ).
const MAX_MOOV_BYTES: u64 = 16 * 1024 * 1024;
/// Максимум боксов верхнего уровня, которые перебираем при потоковом разборе.
const MAX_TOP_BOXES: usize = 4096;

/// Сведения о медиафайле (без содержимого).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub id: MediaId,
    /// MIME-тип: `image/png`, `image/jpeg`, `video/mp4`, `audio/mpeg`...
    pub mime: String,
    /// Размер картинки или кадра видео в пикселях, если известен.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pixel_size: Option<(u32, u32)>,
    /// Длительность видео или звука в миллисекундах, если известна.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub duration_ms: Option<u64>,
    pub byte_len: u64,
    /// Размер картинки в пунктах, если разрешение файла 144 или 216 dpi (снимок экрана Retina —
    /// вдвое или втрое меньше пикселей): так Keynote ставит её при вставке. Нет — пункты равны пикселям.
    /// Считается по байтам в `MediaEntry::new`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub point_size: Option<(f64, f64)>,
}

impl MediaInfo {
    /// Сведения для записи в файл: без производного размера в пунктах — его заново считает `MediaEntry::new`.
    pub fn for_storage(&self) -> MediaInfo {
        MediaInfo { point_size: None, ..self.clone() }
    }
}

#[derive(Clone, Debug)]
pub struct MediaEntry {
    pub info: MediaInfo,
    pub bytes: Arc<[u8]>,
    /// Байты после создания не меняются: кэшированный хэш валиден всю жизнь записи и его клонов.
    content_hash: Arc<OnceLock<u64>>,
}

impl PartialEq for MediaEntry {
    fn eq(&self, other: &Self) -> bool {
        self.info == other.info && self.bytes == other.bytes
    }
}

impl MediaEntry {
    /// Создать запись; хэш содержимого считается лениво один раз при первом запросе.
    pub fn new(mut info: MediaInfo, bytes: Arc<[u8]>) -> Self {
        info.point_size = crate::picture_point_size(&bytes, &info.mime);
        Self { info, bytes, content_hash: Arc::new(OnceLock::new()) }
    }

    /// Хэш байт содержимого: считается один раз на запись и делится между `Clone`.
    pub fn content_hash(&self) -> u64 {
        *self.content_hash.get_or_init(|| {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            self.bytes.hash(&mut h);
            h.finish()
        })
    }
}

/// Медиафайлы документа. Не входит в историю отмены: файлы только
/// добавляются, а при сохранении записываются лишь те, на которые есть ссылки.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaLibrary {
    entries: BTreeMap<MediaId, MediaEntry>,
}

impl MediaLibrary {
    /// Добавить файл; повторное добавление тех же байтов возвращает тот же id.
    pub fn insert(&mut self, bytes: Vec<u8>, mime: &str, pixel_size: Option<(u32, u32)>) -> MediaId {
        self.insert_with_duration(bytes, mime, pixel_size, None)
    }

    /// Добавить файл с известной длительностью (видео/аудио).
    pub fn insert_with_duration(&mut self, bytes: Vec<u8>, mime: &str, pixel_size: Option<(u32, u32)>, duration_ms: Option<u64>) -> MediaId {
        let id = MediaId::for_bytes(&bytes);
        let byte_len = bytes.len() as u64;
        self.entries.entry(id.clone()).or_insert_with(|| {
            MediaEntry::new(MediaInfo { id: id.clone(), mime: mime.to_string(), pixel_size, duration_ms, byte_len, point_size: None, }, bytes.into())
        });
        id
    }

    /// Добавить уже подготовленную запись без копирования буфера и повторного хеширования.
    pub fn insert_entry(&mut self, entry: MediaEntry) -> MediaId {
        let id = entry.info.id.clone();
        self.entries.entry(id.clone()).or_insert(entry);
        id
    }

    /// Добавить буфер с заранее посчитанным потоково `MediaId` без повторного хеширования.
    pub fn insert_prehashed(&mut self, id: MediaId, bytes: Arc<[u8]>, mime: &str, pixel_size: Option<(u32, u32)>, duration_ms: Option<u64>) -> MediaId {
        let byte_len = bytes.len() as u64;
        self.entries.entry(id.clone()).or_insert_with(|| {
            MediaEntry::new(MediaInfo { id: id.clone(), mime: mime.to_string(), pixel_size, duration_ms, byte_len, point_size: None, }, bytes)
        });
        id
    }

    pub fn get(&self, id: &MediaId) -> Option<&MediaEntry> {
        self.entries.get(id)
    }

    pub fn contains(&self, id: &MediaId) -> bool {
        self.entries.contains_key(id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &MediaEntry> {
        self.entries.values()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Метаданные видео- или аудиофайла, распознанные по байтам.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MediaProbe {
    pub mime: &'static str,
    pub pixel_size: Option<(u32, u32)>,
    pub duration_ms: Option<u64>,
}

/// Расширенные сведения о формате видеофайла: контейнер, кодек, HDR и альфа-канал.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoFormatProbe {
    pub mime: &'static str,
    pub pixel_size: Option<(u32, u32)>,
    pub duration_ms: Option<u64>,
    pub video_codec: Option<[u8; 4]>,
    pub is_hdr: bool,
    pub has_alpha: bool,
}

/// Является ли FourCC видеодорожки H.264 (`avc1` / `avc3`).
pub fn is_h264_codec(codec: [u8; 4]) -> bool {
    matches!(&codec, b"avc1" | b"avc3")
}

/// Является ли FourCC видеодорожки HEVC / Dolby Vision (`hvc1` / `hev1` / `dvh1` / `dvhe`).
pub fn is_hevc_codec(codec: [u8; 4]) -> bool {
    matches!(&codec, b"hvc1" | b"hev1" | b"dvh1" | b"dvhe")
}

/// Является ли FourCC видеодорожки Apple ProRes (`ap4h`, `ap4x`, `apch`, `apcn`, `apcs`, `apco`).
pub fn is_prores_codec(codec: [u8; 4]) -> bool {
    matches!(&codec, b"ap4h" | b"ap4x" | b"apch" | b"apcn" | b"apcs" | b"apco")
}

/// Поддерживается ли видеокодек напрямую в WebKit на macOS без перекодирования.
pub fn is_web_playable_video_codec(codec: [u8; 4]) -> bool {
    is_h264_codec(codec) || is_hevc_codec(codec) || is_prores_codec(codec)
}

/// Человекочитаемое имя видеокодека по FourCC.
pub fn video_codec_label(codec: [u8; 4]) -> &'static str {
    match &codec {
        b"avc1" | b"avc3" => "H.264",
        b"hvc1" | b"hev1" => "HEVC",
        b"dvh1" | b"dvhe" => "Dolby Vision (HEVC)",
        b"ap4h" => "Apple ProRes 4444",
        b"ap4x" => "Apple ProRes 4444 XQ",
        b"apch" => "Apple ProRes 422 HQ",
        b"apcn" => "Apple ProRes 422",
        b"apcs" => "Apple ProRes 422 LT",
        b"apco" => "Apple ProRes 422 Proxy",
        _ => "другой кодек",
    }
}

/// Угадать MIME картинки по первым байтам.
pub fn sniff_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF8") {
        Some("image/gif")
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]);
        if head.contains("<svg") {
            Some("image/svg+xml")
        } else {
            None
        }
    }
}

/// Распознать видеофайл (MP4, MOV, M4V) и извлечь размер кадра и длительность из заголовка.
pub fn probe_video(bytes: &[u8]) -> Option<MediaProbe> {
    let f = probe_video_format(bytes)?;
    Some(MediaProbe { mime: f.mime, pixel_size: f.pixel_size, duration_ms: f.duration_ms })
}

/// Распознать видеофайл с расширенными сведениями: контейнер, кодек, HDR и альфа-канал.
pub fn probe_video_format(bytes: &[u8]) -> Option<VideoFormatProbe> {
    let iso = parse_isobmff(bytes)?;
    classify_video_iso_format(&iso)
}

/// Кодек первой видеодорожки ISO BMFF / QuickTime (FourCC из `stsd`, например `avc1`, `hvc1`, `ap4h`).
pub fn probe_video_codec(bytes: &[u8]) -> Option<[u8; 4]> {
    let iso = parse_isobmff(bytes)?;
    if is_heif_brand(&iso.major_brand) {
        return None;
    }
    iso.video_codec
}

/// Потоково распознать видеофайл из `Read + Seek` (не читая `mdat` в память).
pub fn probe_video_reader<R: Read + Seek>(r: &mut R) -> Option<MediaProbe> {
    let f = probe_video_format_reader(r)?;
    Some(MediaProbe { mime: f.mime, pixel_size: f.pixel_size, duration_ms: f.duration_ms })
}

/// Потоково распознать видеофайл с расширенными сведениями (кодек, HDR, альфа) без чтения `mdat`.
pub fn probe_video_format_reader<R: Read + Seek>(r: &mut R) -> Option<VideoFormatProbe> {
    let iso = parse_isobmff_reader(r)?;
    classify_video_iso_format(&iso)
}

fn classify_video_iso_format(iso: &IsoInfo) -> Option<VideoFormatProbe> {
    // HEIC/HEIF/AVIF тоже используют ftyp — отсекаем их.
    if is_heif_brand(&iso.major_brand) {
        return None;
    }
    let mime = match &iso.major_brand {
        b"qt  " => {
            if iso.has_ftyp || iso.has_video {
                Some("video/quicktime")
            } else {
                None
            }
        }
        b"M4V " => Some("video/x-m4v"),
        b"M4A " | b"M4B " => None,
        b"mp41" | b"mp42" | b"isom" | b"iso2" | b"iso5" | b"iso6" | b"avc1" | b"mp71" | b"f4v " | b"dash" | b"MSNV" => {
            if iso.has_video || !iso.has_audio {
                Some("video/mp4")
            } else {
                None
            }
        }
        _ if iso.has_video => Some("video/mp4"),
        _ => None,
    }?;
    Some(VideoFormatProbe {
        mime,
        pixel_size: iso.pixel_size,
        duration_ms: iso.duration_ms,
        video_codec: iso.video_codec,
        is_hdr: iso.is_hdr,
        has_alpha: iso.has_alpha,
    })
}

/// Угадать MIME видеофайла (MP4, MOV, M4V) по содержимому.
pub fn sniff_video_mime(bytes: &[u8]) -> Option<&'static str> {
    probe_video(bytes).map(|p| p.mime)
}

/// Распознать звуковой файл (MP3, M4A, AAC, WAV, AIFF) и извлечь длительность, если доступна в заголовке.
pub fn probe_audio(bytes: &[u8]) -> Option<MediaProbe> {
    if let Some(iso) = parse_isobmff(bytes) {
        return classify_audio_iso(&iso);
    }
    probe_non_iso_audio(bytes)
}

/// Потоково распознать звуковой файл из `Read + Seek` (не читая тело больших файлов).
pub fn probe_audio_reader<R: Read + Seek>(r: &mut R) -> Option<MediaProbe> {
    if r.seek(SeekFrom::Start(0)).is_err() {
        return None;
    }
    let mut head = [0u8; 64];
    let n = read_prefix(r, &mut head);
    let prefix = &head[..n];
    if n >= 12 && &prefix[4..8] == b"ftyp" {
        let iso = parse_isobmff_reader(r)?;
        return classify_audio_iso(&iso);
    }
    if n >= 12 && &prefix[0..4] == b"RIFF" && &prefix[8..12] == b"WAVE" {
        return Some(MediaProbe { mime: "audio/wav", pixel_size: None, duration_ms: wav_duration_ms_reader(r) });
    }
    probe_non_iso_audio(prefix)
}

fn classify_audio_iso(iso: &IsoInfo) -> Option<MediaProbe> {
    if is_heif_brand(&iso.major_brand) {
        return None;
    }
    let is_audio = match &iso.major_brand {
        b"M4A " | b"M4B " => true,
        b"qt  " | b"M4V " => false,
        // Урезанный/потоковый M4A (mp42/isom/iso2 без разобранного moov) принимается звуком,
        // а полноценный контейнер с видеодорожкой (`has_video`) — отклоняется.
        b"mp41" | b"mp42" | b"isom" | b"iso2" | b"iso5" | b"iso6" => !iso.has_video && (iso.has_audio || !iso.has_moov),
        _ => !iso.has_video && iso.has_audio,
    };
    is_audio.then_some(MediaProbe { mime: "audio/mp4", pixel_size: None, duration_ms: iso.duration_ms })
}

fn probe_non_iso_audio(bytes: &[u8]) -> Option<MediaProbe> {
    let at = |range: std::ops::Range<usize>, tag: &[u8]| bytes.get(range).is_some_and(|b| b == tag);
    if at(0..4, b"RIFF") && at(8..12, b"WAVE") {
        return Some(MediaProbe { mime: "audio/wav", pixel_size: None, duration_ms: wav_duration_ms(bytes) });
    }
    if at(0..4, b"FORM") && (at(8..12, b"AIFF") || at(8..12, b"AIFC")) {
        return Some(MediaProbe { mime: "audio/aiff", pixel_size: None, duration_ms: None });
    }
    if at(0..4, b"caff") {
        return Some(MediaProbe { mime: "audio/x-caf", pixel_size: None, duration_ms: None });
    }
    if at(0..4, b"fLaC") {
        return Some(MediaProbe { mime: "audio/flac", pixel_size: None, duration_ms: None });
    }
    // Raw ADTS AAC: 12-битная синхронизация 0xFFF и слой == 00 (`(bytes[1] & 0x06) == 0`).
    if bytes.len() >= 7 && bytes[0] == 0xFF && (bytes[1] & 0xF6) == 0xF0 {
        return Some(MediaProbe { mime: "audio/aac", pixel_size: None, duration_ms: None });
    }
    if bytes.starts_with(b"ID3") || (bytes.len() > 1 && bytes[0] == 0xFF && bytes[1] & 0xE0 == 0xE0 && bytes[1] & 0x06 != 0) {
        return Some(MediaProbe { mime: "audio/mpeg", pixel_size: None, duration_ms: None });
    }
    None
}

/// Угадать MIME звукового файла по первым байтам: MP3, M4A, AAC, WAV, AIFF.
pub fn sniff_audio_mime(bytes: &[u8]) -> Option<&'static str> {
    probe_audio(bytes).map(|p| p.mime)
}

/// Расширение файла для MIME (для имён внутри файла презентации).
pub fn extension_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        "video/mp4" => "mp4",
        "video/quicktime" => "mov",
        "video/x-m4v" => "m4v",
        "audio/mp4" => "m4a",
        "audio/aac" => "aac",
        "audio/webm" => "webm",
        "audio/mpeg" => "mp3",
        "audio/wav" => "wav",
        "audio/aiff" => "aiff",
        "audio/x-caf" => "caf",
        "audio/flac" => "flac",
        _ => "bin",
    }
}

// ============================================================ разбор заголовков ISO BMFF и WAV

fn is_heif_brand(brand: &[u8; 4]) -> bool {
    matches!(brand, b"heic" | b"heix" | b"hevc" | b"hevx" | b"heim" | b"heis" | b"mif1" | b"msf1" | b"avif" | b"avis")
}

/// Верхнеуровневый атом классического QuickTime `.mov` без бокса `ftyp`.
fn is_classic_mov_top_box(kind: &[u8; 4]) -> bool {
    matches!(kind, b"moov" | b"mdat" | b"wide" | b"free" | b"skip" | b"pnot")
}

struct IsoInfo {
    major_brand: [u8; 4],
    has_ftyp: bool,
    has_moov: bool,
    has_video: bool,
    has_audio: bool,
    pixel_size: Option<(u32, u32)>,
    duration_ms: Option<u64>,
    video_codec: Option<[u8; 4]>,
    is_hdr: bool,
    has_alpha: bool,
}

/// Проход по боксам контейнера ISO BMFF (`data` — содержимое родительского бокса).
/// Все смещения проверяются через `checked_add`, паники на битых файлах невозможны.
fn iter_boxes(data: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    let mut pos = 0usize;
    std::iter::from_fn(move || {
        let head_end = pos.checked_add(8)?;
        if head_end > data.len() {
            return None;
        }
        let size32 = u32::from_be_bytes(data.get(pos..pos + 4)?.try_into().ok()?);
        let kind: [u8; 4] = data.get(pos + 4..head_end)?.try_into().ok()?;
        let (header, size) = if size32 == 1 {
            let ext_end = pos.checked_add(16)?;
            if ext_end > data.len() {
                return None;
            }
            let s64 = u64::from_be_bytes(data.get(head_end..ext_end)?.try_into().ok()?);
            (16usize, usize::try_from(s64).ok()?)
        } else if size32 == 0 {
            (8usize, data.len().checked_sub(pos)?)
        } else {
            (8usize, size32 as usize)
        };
        if size < header {
            return None;
        }
        let body_start = pos.checked_add(header)?;
        let box_end = pos.checked_add(size)?;
        if box_end > data.len() || box_end <= pos {
            return None;
        }
        let body = data.get(body_start..box_end)?;
        pos = box_end;
        Some((kind, body))
    })
}

fn parse_isobmff(bytes: &[u8]) -> Option<IsoInfo> {
    if bytes.len() < 12 {
        return None;
    }
    let first_kind: [u8; 4] = bytes.get(4..8)?.try_into().ok()?;
    let (major_brand, has_ftyp) = if &first_kind == b"ftyp" {
        (bytes.get(8..12)?.try_into().ok()?, true)
    } else if is_classic_mov_top_box(&first_kind) {
        (*b"qt  ", false)
    } else {
        return None;
    };
    let mut info = IsoInfo {
        major_brand,
        has_ftyp,
        has_moov: false,
        has_video: false,
        has_audio: false,
        pixel_size: None,
        duration_ms: None,
        video_codec: None,
        is_hdr: false,
        has_alpha: false,
    };
    for (kind, body) in iter_boxes(bytes) {
        if &kind == b"moov" {
            info.has_moov = true;
            parse_moov(body, &mut info);
            break;
        }
    }
    if !has_ftyp && !info.has_moov {
        return None;
    }
    Some(info)
}

fn read_prefix<R: Read>(r: &mut R, buf: &mut [u8]) -> usize {
    let mut total = 0;
    while total < buf.len() {
        match r.read(&mut buf[total..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => total += n,
        }
    }
    total
}

/// Потоковый проход по верхнеуровневым боксам ISO BMFF: `mdat` пропускается через `seek`.
fn parse_isobmff_reader<R: Read + Seek>(r: &mut R) -> Option<IsoInfo> {
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    if file_len < 12 {
        return None;
    }
    r.seek(SeekFrom::Start(0)).ok()?;
    let mut head12 = [0u8; 12];
    if read_prefix(r, &mut head12) < 12 {
        return None;
    }
    let first_kind: [u8; 4] = head12[4..8].try_into().ok()?;
    let (major_brand, has_ftyp) = if &first_kind == b"ftyp" {
        (head12[8..12].try_into().ok()?, true)
    } else if is_classic_mov_top_box(&first_kind) {
        (*b"qt  ", false)
    } else {
        return None;
    };
    let mut info = IsoInfo {
        major_brand,
        has_ftyp,
        has_moov: false,
        has_video: false,
        has_audio: false,
        pixel_size: None,
        duration_ms: None,
        video_codec: None,
        is_hdr: false,
        has_alpha: false,
    };

    let mut pos = 0u64;
    for _ in 0..MAX_TOP_BOXES {
        let Some(head_end) = pos.checked_add(8) else { break };
        if head_end > file_len {
            break;
        }
        if r.seek(SeekFrom::Start(pos)).is_err() {
            break;
        }
        let mut hdr = [0u8; 8];
        if read_prefix(r, &mut hdr) < 8 {
            break;
        }
        let size32 = u32::from_be_bytes(hdr[0..4].try_into().ok()?);
        let kind: [u8; 4] = hdr[4..8].try_into().ok()?;
        let (header, size) = if size32 == 1 {
            let Some(ext_end) = pos.checked_add(16) else { break };
            if ext_end > file_len {
                break;
            }
            let mut ext = [0u8; 8];
            if read_prefix(r, &mut ext) < 8 {
                break;
            }
            (16u64, u64::from_be_bytes(ext))
        } else if size32 == 0 {
            (8u64, file_len.saturating_sub(pos))
        } else {
            (8u64, size32 as u64)
        };
        if size < header {
            break;
        }
        let Some(box_end) = pos.checked_add(size) else { break };
        if box_end > file_len || box_end <= pos {
            break;
        }
        if &kind == b"moov" {
            let body_len = size - header;
            if body_len <= MAX_MOOV_BYTES {
                let mut moov = vec![0u8; body_len as usize];
                if r.read_exact(&mut moov).is_ok() {
                    info.has_moov = true;
                    parse_moov(&moov, &mut info);
                }
            }
            break;
        }
        pos = box_end;
    }
    if !has_ftyp && !info.has_moov {
        return None;
    }
    Some(info)
}

fn parse_moov(moov: &[u8], info: &mut IsoInfo) {
    for (kind, body) in iter_boxes(moov) {
        match &kind {
            b"mvhd" => {
                if let Some(ms) = parse_mvhd_duration_ms(body) {
                    info.duration_ms = Some(ms);
                }
            }
            b"trak" => parse_trak(body, info),
            _ => {}
        }
    }
}

fn parse_mvhd_duration_ms(body: &[u8]) -> Option<u64> {
    let ver = *body.first()?;
    let (timescale, duration) = if ver == 0 {
        let ts = u32::from_be_bytes(body.get(12..16)?.try_into().ok()?) as u64;
        let dur = u32::from_be_bytes(body.get(16..20)?.try_into().ok()?) as u64;
        (ts, dur)
    } else if ver == 1 {
        let ts = u32::from_be_bytes(body.get(20..24)?.try_into().ok()?) as u64;
        let dur = u64::from_be_bytes(body.get(24..32)?.try_into().ok()?);
        (ts, dur)
    } else {
        return None;
    };
    if timescale == 0 || duration == 0 {
        return None;
    }
    let ms = (duration as u128).checked_mul(1000)? / (timescale as u128);
    u64::try_from(ms).ok()
}

fn parse_trak(trak: &[u8], info: &mut IsoInfo) {
    let mut tkhd_size: Option<(u32, u32)> = None;
    let mut handler: Option<[u8; 4]> = None;
    let mut sample: Option<VideoSampleInfo> = None;
    for (kind, body) in iter_boxes(trak) {
        match &kind {
            b"tkhd" => tkhd_size = parse_tkhd_size(body),
            b"mdia" => {
                for (mk, mb) in iter_boxes(body) {
                    match &mk {
                        b"hdlr" => {
                            if let Some(h) = mb.get(8..12) {
                                handler = h.try_into().ok();
                            }
                        }
                        b"minf" => {
                            if sample.is_none() {
                                sample = parse_minf_video_sample_info(mb);
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    match handler.as_ref() {
        Some(b"vide") => {
            info.has_video = true;
            if info.pixel_size.is_none() {
                info.pixel_size = tkhd_size;
            }
            if info.video_codec.is_none() {
                if let Some(s) = sample {
                    info.video_codec = Some(s.codec);
                    info.is_hdr = s.is_hdr;
                    info.has_alpha = s.has_alpha;
                }
            }
        }
        Some(b"soun") => info.has_audio = true,
        _ => {}
    }
}

struct VideoSampleInfo {
    codec: [u8; 4],
    is_hdr: bool,
    has_alpha: bool,
}

/// Извлечь FourCC, признак HDR (`colr`/`nclx` PQ/HLG, `dvvC`/`dvcC`, `dvh1`/`dvhe`) и альфы
/// (`ap4h`/`ap4x`, `depth == 32` в `VisualSampleEntry`) из первой записи `minf → stbl → stsd`.
fn parse_minf_video_sample_info(minf: &[u8]) -> Option<VideoSampleInfo> {
    for (k, body) in iter_boxes(minf) {
        if &k != b"stbl" {
            continue;
        }
        for (sk, sb) in iter_boxes(body) {
            if &sk != b"stsd" {
                continue;
            }
            // FullBox: 4 байта version+flags, 4 байта entry_count, затем первый sample entry (size + FourCC + тело).
            let entry_count = u32::from_be_bytes(sb.get(4..8)?.try_into().ok()?);
            if entry_count == 0 {
                return None;
            }
            let entry_size = u32::from_be_bytes(sb.get(8..12)?.try_into().ok()?) as usize;
            let codec: [u8; 4] = sb.get(12..16)?.try_into().ok()?;
            let mut is_hdr = matches!(&codec, b"dvh1" | b"dvhe");
            let mut has_alpha = matches!(&codec, b"ap4h" | b"ap4x");

            let entry_end = 8usize.checked_add(entry_size)?.min(sb.len());
            if entry_end >= 8 + 86 {
                let entry = &sb[8..entry_end];
                // В VisualSampleEntry (ISO 14496-12 / QuickTime) поле depth (u16) лежит по смещению 82..84 (с учётом 8-байтового заголовка).
                let depth = u16::from_be_bytes([entry[82], entry[83]]);
                if depth == 32 {
                    has_alpha = true;
                }
                // Дочерние боксы VisualSampleEntry начинаются после 86 байт (8 header + 78 fixed fields).
                for (ck, cb) in iter_boxes(&entry[86..]) {
                    match &ck {
                        b"dvvC" | b"dvcC" | b"mdcv" | b"clli" => is_hdr = true,
                        b"colr" => {
                            if cb.len() >= 10 && matches!(&cb[0..4], b"nclx" | b"nclc") {
                                let transfer = u16::from_be_bytes([cb[6], cb[7]]);
                                // 16 = SMPTE ST 2084 (PQ), 18 = ARIB STD-B67 (HLG).
                                if transfer == 16 || transfer == 18 {
                                    is_hdr = true;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            return Some(VideoSampleInfo { codec, is_hdr, has_alpha });
        }
    }
    None
}

fn parse_tkhd_size(body: &[u8]) -> Option<(u32, u32)> {
    let ver = *body.first()?;
    // Смещение матрицы 3×3 (36 байт) и width/height (по 4 байта 16.16 fixed-point).
    let matrix_off = if ver == 0 { 40usize } else if ver == 1 { 52usize } else { return None };
    let wh_off = matrix_off.checked_add(36)?;
    let w = u32::from_be_bytes(body.get(wh_off..wh_off + 4)?.try_into().ok()?) >> 16;
    let h = u32::from_be_bytes(body.get(wh_off + 4..wh_off + 8)?.try_into().ok()?) >> 16;
    if w == 0 || h == 0 {
        return None;
    }
    // Поворот на ±90° (например вертикальное видео с iPhone): a==0 && b!=0 && c!=0 && d==0.
    let a = i32::from_be_bytes(body.get(matrix_off..matrix_off + 4)?.try_into().ok()?);
    let b = i32::from_be_bytes(body.get(matrix_off + 4..matrix_off + 8)?.try_into().ok()?);
    let c = i32::from_be_bytes(body.get(matrix_off + 12..matrix_off + 16)?.try_into().ok()?);
    let d = i32::from_be_bytes(body.get(matrix_off + 16..matrix_off + 20)?.try_into().ok()?);
    if a == 0 && d == 0 && b != 0 && c != 0 {
        Some((h, w))
    } else {
        Some((w, h))
    }
}

fn wav_duration_ms(bytes: &[u8]) -> Option<u64> {
    if bytes.len() < 12 || bytes.get(0..4) != Some(b"RIFF".as_slice()) || bytes.get(8..12) != Some(b"WAVE".as_slice()) {
        return None;
    }
    let mut pos = 12usize;
    let mut byte_rate = 0u32;
    let mut data_len = 0u64;
    while let Some(body_start) = pos.checked_add(8) {
        if body_start > bytes.len() {
            break;
        }
        let id = bytes.get(pos..pos + 4)?;
        let size = u32::from_le_bytes(bytes.get(pos + 4..body_start)?.try_into().ok()?) as usize;
        let avail = bytes.len().saturating_sub(body_start);
        let clamped = size.min(avail);
        let body = bytes.get(body_start..body_start + clamped)?;
        if id == b"fmt " && body.len() >= 12 {
            byte_rate = u32::from_le_bytes(body.get(8..12)?.try_into().ok()?);
        } else if id == b"data" {
            data_len = clamped as u64;
        }
        let step = size.checked_add(size & 1)?;
        let Some(next) = body_start.checked_add(step) else { break };
        if next <= pos || next > bytes.len() {
            break;
        }
        pos = next;
    }
    if byte_rate == 0 || data_len == 0 {
        return None;
    }
    let ms = (data_len as u128).checked_mul(1000)? / (byte_rate as u128);
    u64::try_from(ms).ok()
}

fn wav_duration_ms_reader<R: Read + Seek>(r: &mut R) -> Option<u64> {
    let file_len = r.seek(SeekFrom::End(0)).ok()?;
    if file_len < 12 {
        return None;
    }
    r.seek(SeekFrom::Start(12)).ok()?;
    let mut pos = 12u64;
    let mut byte_rate = 0u32;
    let mut data_len = 0u64;
    for _ in 0..MAX_TOP_BOXES {
        let Some(body_start) = pos.checked_add(8) else { break };
        if body_start > file_len {
            break;
        }
        if r.seek(SeekFrom::Start(pos)).is_err() {
            break;
        }
        let mut hdr = [0u8; 8];
        if read_prefix(r, &mut hdr) < 8 {
            break;
        }
        let size = u32::from_le_bytes(hdr[4..8].try_into().ok()?) as u64;
        let avail = file_len.saturating_sub(body_start);
        let clamped = size.min(avail);
        if &hdr[0..4] == b"fmt " && clamped >= 12 {
            let mut fmt = [0u8; 16];
            let want = (clamped as usize).min(16);
            if read_prefix(r, &mut fmt[..want]) >= 12 {
                byte_rate = u32::from_le_bytes(fmt[8..12].try_into().ok()?);
            }
        } else if &hdr[0..4] == b"data" {
            data_len = clamped;
        }
        let Some(padded) = size.checked_add(size & 1) else { break };
        let Some(next) = body_start.checked_add(padded) else { break };
        if next <= pos || next > file_len {
            break;
        }
        pos = next;
    }
    if byte_rate == 0 || data_len == 0 {
        return None;
    }
    let ms = (data_len as u128).checked_mul(1000)? / (byte_rate as u128);
    u64::try_from(ms).ok()
}
