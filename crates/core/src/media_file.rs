//! Подготовка видео- и аудиофайлов для вставки на слайд:
//! потоковая проверка форматов, совместимых с macOS (MP4, MOV, M4V; MP3, M4A, AAC, WAV, AIFF, CAF, FLAC),
//! потоковое хеширование без двойных копий, чтение длительности, извлечение кадра-заставки
//! системным `AVAssetImageGenerator` и автоматическое перекодирование несовместимых/HDR/HEVC/ProRes
//! файлов в H.264/M4A через `AVAssetExportSession` (macOS, без ffmpeg).
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mk_model::{
    is_h264_codec, is_hevc_codec, is_prores_codec, is_web_playable_video_codec, probe_audio,
    probe_audio_reader, probe_video_format, probe_video_format_reader, MediaEntry, MediaId,
    VideoFormatProbe,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use ts_rs::TS;

use crate::file_size_media::{
    transcode_audio_path_to_m4a_with_control, transcode_video_path_to_h264_with_control,
    TranscodeOutcome,
};
use crate::picture::{prepare_picture, PreparedPicture};
use crate::CoreError;

/// Максимальный размер одного видео- или аудиофайла при вставке: 512 МБ.
pub const MAX_MEDIA_FILE_BYTES: u64 = 512 * 1024 * 1024;

/// Тайм-аут извлечения кадра-заставки или длительности через системный AVFoundation.
#[cfg(target_os = "macos")]
const AV_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

const VIDEO_UNSUPPORTED_ERR: &str = "формат видео не поддерживается: нужны MP4, MOV или M4V";
const AUDIO_UNSUPPORTED_ERR: &str =
    "формат звука не поддерживается: нужны MP3, M4A, AAC, WAV, AIFF, CAF или FLAC";

/// Итог команды «Формат › Фильм › Оптимизировать для iPhone и iPad».
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeMoviesResult {
    /// Сколько фильмов перекодировано в H.264 ≤ 1080p.
    pub optimized: u32,
    /// Сколько фильмов уже соответствовало требованиям (не трогались).
    pub already_optimal: u32,
    /// Сколько фильмов не удалось перекодировать.
    pub failed: u32,
    /// Пояснения о преобразовании (прозрачность → чёрный, HDR → SDR и т. п.).
    pub notes: Vec<String>,
}

/// Настройки форматов фильмов и картинок при вставке («Настройки › Основные › Добавление медиафайла»).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct MediaInsertOptions {
    /// «Оптимизировать медиаконтент для старых устройств»:
    /// преобразует фильмы HEVC/ProRes/HDR в H.264 (SDR), а WebP — в JPEG/PNG.
    pub optimize_for_older_devices: bool,
    /// «Оптимизировать медиаконтент для iPhone и iPad»:
    /// преобразует ProRes/HDR и фильмы выше 1080p в H.264 ≤ 1080p, а WebP — в JPEG/PNG.
    pub optimize_for_ios: bool,
}

/// Причина автоматического перекодирования видео при вставке.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VideoConversionReason {
    /// Видеокодек не воспроизводится напрямую в WebView macOS (нужен H.264).
    IncompatibleCodec,
    /// Включена настройка «Оптимизировать медиаконтент для старых устройств» (HEVC/ProRes/HDR → H.264).
    OlderDevices,
    /// Включена настройка «Оптимизировать медиаконтент для iPhone и iPad» (ProRes/HDR/>1080p → H.264 ≤ 1080p).
    IosDevices,
}

fn exceeds_1080p(pixel_size: Option<(u32, u32)>) -> bool {
    pixel_size.is_some_and(|(w, h)| w.max(h) > 1920 || w.min(h) > 1080)
}

/// Определить, нужно ли перекодировать видео в H.264 при вставке с учётом настроек совместимости.
pub fn video_needs_compatibility_conversion(
    probe: &VideoFormatProbe,
    opts: MediaInsertOptions,
) -> Option<VideoConversionReason> {
    if probe.video_codec.is_some_and(|c| !is_web_playable_video_codec(c)) {
        return Some(VideoConversionReason::IncompatibleCodec);
    }
    if opts.optimize_for_older_devices
        && (probe.is_hdr
            || probe.video_codec.is_some_and(|c| is_hevc_codec(c) || is_prores_codec(c)))
    {
        return Some(VideoConversionReason::OlderDevices);
    }
    if opts.optimize_for_ios
        && (probe.is_hdr
            || probe.video_codec.is_some_and(is_prores_codec)
            || exceeds_1080p(probe.pixel_size))
    {
        return Some(VideoConversionReason::IosDevices);
    }
    None
}

/// Нуждается ли уже вставленный фильм в «Формат › Фильм › Оптимизировать для iPhone и iPad».
pub fn movie_needs_ios_optimization(bytes: &[u8]) -> bool {
    let Some(probe) = probe_video_format(bytes) else {
        return true;
    };
    probe.is_hdr
        || probe.video_codec.is_none_or(|c| !is_h264_codec(c))
        || exceeds_1080p(probe.pixel_size)
}

/// Пояснение о преобразовании медиафайла при вставке.
/// `alert == true` только при сбое оптимизации или потере (альфа → чёрный, HDR → SDR,
/// анимированный WebP оставлен как есть): тогда окно показывает предупреждение, как в Keynote.
/// Обычные конверсии (`alert == false`) в окне проходят молча, а агенту передаются всегда.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversionNote {
    pub text: String,
    pub alert: bool,
}

impl ConversionNote {
    pub fn info(text: impl Into<String>) -> Self {
        Self { text: text.into(), alert: false }
    }

    pub fn alert(text: impl Into<String>) -> Self {
        Self { text: text.into(), alert: true }
    }
}

fn conversion_note_for_video(probe: &VideoFormatProbe, reason: VideoConversionReason) -> ConversionNote {
    if probe.has_alpha {
        return ConversionNote::alert(
            "Фильм преобразован в формат H.264; прозрачные области преобразованы в черные.",
        );
    }
    if probe.is_hdr {
        return ConversionNote::alert("Фильм HDR преобразован в формат H.264.");
    }
    match reason {
        VideoConversionReason::IncompatibleCodec => {
            ConversionNote::info("Несовместимый видеофайл преобразован в формат H.264.")
        }
        VideoConversionReason::OlderDevices => {
            ConversionNote::info("Фильм преобразован в формат H.264 для старых устройств.")
        }
        VideoConversionReason::IosDevices => {
            ConversionNote::info("Фильм оптимизирован в формат H.264 для iPhone и iPad.")
        }
    }
}

/// Видеофайл, готовый лечь в медиатеку документа.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedVideo {
    pub id: MediaId,
    pub bytes: Arc<[u8]>,
    pub mime: &'static str,
    pub pixel_size: Option<(u32, u32)>,
    pub duration_ms: Option<u64>,
    /// Постер-кадр (если удалось извлечь системным AVAssetImageGenerator).
    pub poster: Option<PreparedPicture>,
    /// Пояснение, если файл был автоматически перекодирован или оптимизация не удалась.
    pub conversion_note: Option<ConversionNote>,
}

/// Звуковой файл, готовый лечь в медиатеку документа.
#[derive(Clone, Debug, PartialEq)]
pub struct PreparedAudio {
    pub id: MediaId,
    pub bytes: Arc<[u8]>,
    pub mime: &'static str,
    pub duration_ms: Option<u64>,
    /// Пояснение, если файл был автоматически перекодирован или оптимизация не удалась.
    pub conversion_note: Option<ConversionNote>,
}

/// Потоково прочитать файл в один буфер, одновременно считая SHA-256 (без повторного прохода и копии).
fn stream_read_and_hash(path: &Path, empty_msg: &str) -> Result<(MediaId, Arc<[u8]>), CoreError> {
    let meta = std::fs::metadata(path).map_err(|e| CoreError::Invalid(format!("не удалось открыть {}: {e}", path.display())))?;
    let len = meta.len();
    if len == 0 {
        return Err(CoreError::Invalid(empty_msg.into()));
    }
    if len > MAX_MEDIA_FILE_BYTES {
        return Err(CoreError::Invalid(format!(
            "файл слишком большой ({} МБ): поддерживается до {} МБ",
            len / (1024 * 1024),
            MAX_MEDIA_FILE_BYTES / (1024 * 1024)
        )));
    }
    let mut file = File::open(path).map_err(|e| CoreError::Invalid(format!("не удалось прочитать {}: {e}", path.display())))?;
    let mut buf = Vec::with_capacity(len as usize);
    let mut hasher = Sha256::new();
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut chunk).map_err(|e| CoreError::Invalid(format!("ошибка чтения {}: {e}", path.display())))?;
        if n == 0 {
            break;
        }
        if (buf.len() as u64).saturating_add(n as u64) > MAX_MEDIA_FILE_BYTES {
            return Err(CoreError::Invalid(format!("файл слишком большой: поддерживается до {} МБ", MAX_MEDIA_FILE_BYTES / (1024 * 1024))));
        }
        hasher.update(&chunk[..n]);
        buf.extend_from_slice(&chunk[..n]);
    }
    if buf.is_empty() {
        return Err(CoreError::Invalid(empty_msg.into()));
    }
    let id = MediaId(hex_lower(&hasher.finalize()));
    Ok((id, Arc::from(buf)))
}

fn hash_bytes(bytes: &[u8]) -> MediaId {
    MediaId::for_bytes(bytes)
}

fn hex_lower(digest: &[u8]) -> String {
    let mut s = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

/// Подготовить видеофайл по пути с настройками по умолчанию (без принудительной конвертации HEVC/ProRes).
pub fn prepare_video_path(path: &Path) -> Result<PreparedVideo, CoreError> {
    prepare_video_path_with(path, MediaInsertOptions::default())
}

/// Подготовить видеофайл по пути с учётом настроек форматов при вставке:
/// потоковый разбор заголовка и кодека, перекодирование несовместимых/HDR/HEVC/ProRes при необходимости,
/// затем однопроходное чтение + SHA-256 и снятие кадра-заставки.
pub fn prepare_video_path_with(path: &Path, opts: MediaInsertOptions) -> Result<PreparedVideo, CoreError> {
    prepare_video_path_with_control(path, opts, None, None)
}

/// Подготовить видеофайл по пути с поддержкой отмены и живого прогресса перекодирования `[0.0 .. 1.0]`.
pub fn prepare_video_path_with_control(
    path: &Path,
    opts: MediaInsertOptions,
    cancel: Option<&AtomicBool>,
    on_progress: Option<&(dyn Fn(f32) + Sync)>,
) -> Result<PreparedVideo, CoreError> {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err(CoreError::Cancelled);
    }
    let file = File::open(path).map_err(|e| CoreError::Invalid(format!("не удалось открыть {}: {e}", path.display())))?;
    let len = file.metadata().map_err(|e| CoreError::Invalid(format!("не удалось прочитать {}: {e}", path.display())))?.len();
    if len == 0 {
        return Err(CoreError::Invalid("видеофайл пустой".into()));
    }
    if len > MAX_MEDIA_FILE_BYTES {
        return Err(CoreError::Invalid(format!(
            "видеофайл слишком большой ({} МБ): поддерживается до {} МБ",
            len / (1024 * 1024),
            MAX_MEDIA_FILE_BYTES / (1024 * 1024)
        )));
    }
    let mut reader = BufReader::new(file);
    let probe = probe_video_format_reader(&mut reader);
    drop(reader);

    match probe {
        Some(probe) => {
            let mut fallback_note = None;
            if let Some(reason) = video_needs_compatibility_conversion(&probe, opts) {
                let max_1080p = opts.optimize_for_ios;
                match transcode_video_path_to_h264_with_control(
                    path,
                    max_1080p,
                    probe.pixel_size,
                    probe.duration_ms,
                    cancel,
                    on_progress,
                ) {
                    TranscodeOutcome::Cancelled => return Err(CoreError::Cancelled),
                    TranscodeOutcome::Completed(converted) => {
                        if let Some(out_probe) = probe_video_format(&converted) {
                            let id = hash_bytes(&converted);
                            let (av_poster, av_duration) =
                                macos_extract_poster_and_duration_from_bytes(&converted, out_probe.mime, 0);
                            let duration_ms = out_probe.duration_ms.or(av_duration).or(probe.duration_ms);
                            let poster = av_poster.and_then(|jpg| prepare_picture(jpg).ok());
                            return Ok(PreparedVideo {
                                id,
                                bytes: Arc::from(converted),
                                mime: out_probe.mime,
                                pixel_size: out_probe.pixel_size.or(probe.pixel_size),
                                duration_ms,
                                poster,
                                conversion_note: Some(conversion_note_for_video(&probe, reason)),
                            });
                        }
                    }
                    TranscodeOutcome::Failed => {}
                }
                if reason == VideoConversionReason::IncompatibleCodec {
                    return Err(CoreError::Invalid("не удалось преобразовать несовместимый видеофайл в формат H.264".into()));
                }
                fallback_note = Some(ConversionNote::alert(
                    "Оптимизация фильма не удалась — файл вставлен в исходном формате.",
                ));
            }
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                return Err(CoreError::Cancelled);
            }
            let (id, bytes) = stream_read_and_hash(path, "видеофайл пустой")?;
            let (av_poster, av_duration) = macos_extract_poster_and_duration_from_path(path, 0);
            let duration_ms = probe.duration_ms.or(av_duration);
            let poster = av_poster.and_then(|jpg| prepare_picture(jpg).ok());
            Ok(PreparedVideo {
                id,
                bytes,
                mime: probe.mime,
                pixel_size: probe.pixel_size,
                duration_ms,
                poster,
                conversion_note: fallback_note,
            })
        }
        None => {
            // Контейнер не распознан как MP4/MOV/M4V — пробуем нативно перекодировать через AVFoundation (например .3gp/.mpg).
            match transcode_video_path_to_h264_with_control(
                path,
                opts.optimize_for_ios,
                None,
                None,
                cancel,
                on_progress,
            ) {
                TranscodeOutcome::Cancelled => return Err(CoreError::Cancelled),
                TranscodeOutcome::Completed(converted) => {
                    if let Some(out_probe) = probe_video_format(&converted) {
                        let id = hash_bytes(&converted);
                        let (av_poster, av_duration) =
                            macos_extract_poster_and_duration_from_bytes(&converted, out_probe.mime, 0);
                        let duration_ms = out_probe.duration_ms.or(av_duration);
                        let poster = av_poster.and_then(|jpg| prepare_picture(jpg).ok());
                        return Ok(PreparedVideo {
                            id,
                            bytes: Arc::from(converted),
                            mime: out_probe.mime,
                            pixel_size: out_probe.pixel_size,
                            duration_ms,
                            poster,
                            conversion_note: Some(ConversionNote::info(
                                "Несовместимый медиафайл преобразован в формат H.264.",
                            )),
                        });
                    }
                }
                TranscodeOutcome::Failed => {}
            }
            Err(CoreError::Invalid(VIDEO_UNSUPPORTED_ERR.into()))
        }
    }
}

/// Подготовить звуковой файл по пути с настройками по умолчанию.
pub fn prepare_audio_path(path: &Path) -> Result<PreparedAudio, CoreError> {
    prepare_audio_path_with(path, MediaInsertOptions::default())
}

/// Подготовить звуковой файл по пути с учётом настроек форматов при вставке.
/// CAF и FLAC (а при включённой оптимизации — и AIFF) автоматически переводятся в M4A AAC на macOS.
pub fn prepare_audio_path_with(path: &Path, opts: MediaInsertOptions) -> Result<PreparedAudio, CoreError> {
    prepare_audio_path_with_control(path, opts, None, None)
}

/// Подготовить звуковой файл по пути с поддержкой отмены и живого прогресса перекодирования `[0.0 .. 1.0]`.
pub fn prepare_audio_path_with_control(
    path: &Path,
    opts: MediaInsertOptions,
    cancel: Option<&AtomicBool>,
    on_progress: Option<&(dyn Fn(f32) + Sync)>,
) -> Result<PreparedAudio, CoreError> {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err(CoreError::Cancelled);
    }
    let file = File::open(path).map_err(|e| CoreError::Invalid(format!("не удалось открыть {}: {e}", path.display())))?;
    let len = file.metadata().map_err(|e| CoreError::Invalid(format!("не удалось прочитать {}: {e}", path.display())))?.len();
    if len == 0 {
        return Err(CoreError::Invalid("звуковой файл пустой".into()));
    }
    if len > MAX_MEDIA_FILE_BYTES {
        return Err(CoreError::Invalid(format!(
            "звуковой файл слишком большой ({} МБ): поддерживается до {} МБ",
            len / (1024 * 1024),
            MAX_MEDIA_FILE_BYTES / (1024 * 1024)
        )));
    }
    let mut reader = BufReader::new(file);
    let probe = probe_audio_reader(&mut reader);
    drop(reader);

    match probe {
        Some(probe) => {
            let must_convert = matches!(probe.mime, "audio/x-caf" | "audio/flac");
            let opt_convert = probe.mime == "audio/aiff" && (opts.optimize_for_older_devices || opts.optimize_for_ios);
            let mut fallback_note = None;
            if must_convert || opt_convert {
                match transcode_audio_path_to_m4a_with_control(path, probe.duration_ms, cancel, on_progress) {
                    TranscodeOutcome::Cancelled => return Err(CoreError::Cancelled),
                    TranscodeOutcome::Completed(m4a) => {
                        let out_probe = probe_audio(&m4a);
                        let id = hash_bytes(&m4a);
                        let duration_ms = out_probe
                            .as_ref()
                            .and_then(|p| p.duration_ms)
                            .or(probe.duration_ms)
                            .or_else(|| macos_probe_duration_from_bytes(&m4a, "audio/mp4"));
                        return Ok(PreparedAudio {
                            id,
                            bytes: Arc::from(m4a),
                            mime: "audio/mp4",
                            duration_ms,
                            conversion_note: Some(ConversionNote::info(
                                "Звуковой файл преобразован в формат M4A (AAC) для совместимости.",
                            )),
                        });
                    }
                    TranscodeOutcome::Failed => {}
                }
                if must_convert {
                    return Err(CoreError::Invalid("не удалось преобразовать звуковой файл (CAF/FLAC) в M4A".into()));
                }
                fallback_note = Some(ConversionNote::alert(
                    "Оптимизация звука не удалась — файл вставлен в исходном формате.",
                ));
            }
            if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                return Err(CoreError::Cancelled);
            }
            let (id, bytes) = stream_read_and_hash(path, "звуковой файл пустой")?;
            let duration_ms = probe.duration_ms.or_else(|| macos_probe_duration_from_path(path));
            Ok(PreparedAudio { id, bytes, mime: probe.mime, duration_ms, conversion_note: fallback_note })
        }
        None => {
            match transcode_audio_path_to_m4a_with_control(path, None, cancel, on_progress) {
                TranscodeOutcome::Cancelled => return Err(CoreError::Cancelled),
                TranscodeOutcome::Completed(m4a) => {
                    let out_probe = probe_audio(&m4a);
                    let id = hash_bytes(&m4a);
                    let duration_ms = out_probe
                        .as_ref()
                        .and_then(|p| p.duration_ms)
                        .or_else(|| macos_probe_duration_from_bytes(&m4a, "audio/mp4"));
                    return Ok(PreparedAudio {
                        id,
                        bytes: Arc::from(m4a),
                        mime: "audio/mp4",
                        duration_ms,
                        conversion_note: Some(ConversionNote::info(
                            "Несовместимый звуковой файл преобразован в формат M4A (AAC).",
                        )),
                    });
                }
                TranscodeOutcome::Failed => {}
            }
            Err(CoreError::Invalid(AUDIO_UNSUPPORTED_ERR.into()))
        }
    }
}

pub fn prepare_video(bytes: Vec<u8>) -> Result<PreparedVideo, CoreError> {
    prepare_video_with(bytes, MediaInsertOptions::default())
}

pub fn prepare_video_with(bytes: Vec<u8>, opts: MediaInsertOptions) -> Result<PreparedVideo, CoreError> {
    if bytes.is_empty() {
        return Err(CoreError::Invalid("видеофайл пустой".into()));
    }
    if (bytes.len() as u64) > MAX_MEDIA_FILE_BYTES {
        return Err(CoreError::Invalid(format!("видеофайл слишком большой: поддерживается до {} МБ", MAX_MEDIA_FILE_BYTES / (1024 * 1024))));
    }
    let probe = probe_video_format(&bytes).ok_or_else(|| CoreError::Invalid(VIDEO_UNSUPPORTED_ERR.into()))?;
    let mut fallback_note = None;
    if let Some(reason) = video_needs_compatibility_conversion(&probe, opts) {
        if let TranscodeOutcome::Completed(converted) = transcode_video_bytes_to_h264(
            &bytes,
            probe.mime,
            opts.optimize_for_ios,
            probe.pixel_size,
            probe.duration_ms,
            None,
            None,
        ) {
            if let Some(out_probe) = probe_video_format(&converted) {
                let id = hash_bytes(&converted);
                let (av_poster, av_duration) = macos_extract_poster_and_duration_from_bytes(&converted, out_probe.mime, 0);
                let duration_ms = out_probe.duration_ms.or(av_duration).or(probe.duration_ms);
                let poster = av_poster.and_then(|jpg| prepare_picture(jpg).ok());
                return Ok(PreparedVideo {
                    id,
                    bytes: Arc::from(converted),
                    mime: out_probe.mime,
                    pixel_size: out_probe.pixel_size.or(probe.pixel_size),
                    duration_ms,
                    poster,
                    conversion_note: Some(conversion_note_for_video(&probe, reason)),
                });
            }
        }
        if reason == VideoConversionReason::IncompatibleCodec {
            return Err(CoreError::Invalid("не удалось преобразовать несовместимый видеофайл в формат H.264".into()));
        }
        fallback_note = Some(ConversionNote::alert(
            "Оптимизация фильма не удалась — файл вставлен в исходном формате.",
        ));
    }
    let id = hash_bytes(&bytes);
    let (av_poster, av_duration) = macos_extract_poster_and_duration_from_bytes(&bytes, probe.mime, 0);
    let duration_ms = probe.duration_ms.or(av_duration);
    let poster = av_poster.and_then(|jpg| prepare_picture(jpg).ok());
    Ok(PreparedVideo {
        id,
        bytes: Arc::from(bytes),
        mime: probe.mime,
        pixel_size: probe.pixel_size,
        duration_ms,
        poster,
        conversion_note: fallback_note,
    })
}

pub fn prepare_audio(bytes: Vec<u8>) -> Result<PreparedAudio, CoreError> {
    prepare_audio_with(bytes, MediaInsertOptions::default())
}

pub fn prepare_audio_with(bytes: Vec<u8>, opts: MediaInsertOptions) -> Result<PreparedAudio, CoreError> {
    if bytes.is_empty() {
        return Err(CoreError::Invalid("звуковой файл пустой".into()));
    }
    if (bytes.len() as u64) > MAX_MEDIA_FILE_BYTES {
        return Err(CoreError::Invalid(format!("звуковой файл слишком большой: поддерживается до {} МБ", MAX_MEDIA_FILE_BYTES / (1024 * 1024))));
    }
    let probe = probe_audio(&bytes).ok_or_else(|| CoreError::Invalid(AUDIO_UNSUPPORTED_ERR.into()))?;
    let must_convert = matches!(probe.mime, "audio/x-caf" | "audio/flac");
    let opt_convert = probe.mime == "audio/aiff" && (opts.optimize_for_older_devices || opts.optimize_for_ios);
    let mut fallback_note = None;
    if must_convert || opt_convert {
        if let TranscodeOutcome::Completed(m4a) = transcode_audio_bytes_to_m4a(&bytes, probe.mime, probe.duration_ms, None, None) {
            let out_probe = probe_audio(&m4a);
            let id = hash_bytes(&m4a);
            let duration_ms = out_probe
                .as_ref()
                .and_then(|p| p.duration_ms)
                .or(probe.duration_ms)
                .or_else(|| macos_probe_duration_from_bytes(&m4a, "audio/mp4"));
            return Ok(PreparedAudio {
                id,
                bytes: Arc::from(m4a),
                mime: "audio/mp4",
                duration_ms,
                conversion_note: Some(ConversionNote::info(
                    "Звуковой файл преобразован в формат M4A (AAC) для совместимости.",
                )),
            });
        }
        if must_convert {
            return Err(CoreError::Invalid("не удалось преобразовать звуковой файл (CAF/FLAC) в M4A".into()));
        }
        fallback_note = Some(ConversionNote::alert(
            "Оптимизация звука не удалась — файл вставлен в исходном формате.",
        ));
    }
    let id = hash_bytes(&bytes);
    let duration_ms = probe.duration_ms.or_else(|| macos_probe_duration_from_bytes(&bytes, probe.mime));
    Ok(PreparedAudio { id, bytes: Arc::from(bytes), mime: probe.mime, duration_ms, conversion_note: fallback_note })
}

/// Оптимизировать уже вставленный фильм для iPhone и iPad («Формат › Фильм › Оптимизировать для iPhone и iPad»):
/// перекодирует HEVC/ProRes/HDR и видео выше 1080p в совместимый H.264 ≤ 1080p SDR.
/// Возвращает `Ok(None)`, если фильм уже оптимизирован.
pub fn optimize_movie_entry(entry: &MediaEntry, poster_time_ms: u64) -> Result<Option<PreparedVideo>, CoreError> {
    optimize_movie_entry_with_control(entry, poster_time_ms, None, None)
}

/// Оптимизировать фильм с поддержкой отмены и живого прогресса `[0.0 .. 1.0]`.
pub fn optimize_movie_entry_with_control(
    entry: &MediaEntry,
    poster_time_ms: u64,
    cancel: Option<&AtomicBool>,
    on_progress: Option<&(dyn Fn(f32) + Sync)>,
) -> Result<Option<PreparedVideo>, CoreError> {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return Err(CoreError::Cancelled);
    }
    if !movie_needs_ios_optimization(&entry.bytes) {
        return Ok(None);
    }
    let probe = probe_video_format(&entry.bytes);
    let pixel_size = probe.as_ref().and_then(|p| p.pixel_size).or(entry.info.pixel_size);
    let duration_ms = probe.as_ref().and_then(|p| p.duration_ms).or(entry.info.duration_ms);
    let converted = match transcode_video_bytes_to_h264(
        &entry.bytes,
        &entry.info.mime,
        true,
        pixel_size,
        duration_ms,
        cancel,
        on_progress,
    ) {
        TranscodeOutcome::Completed(b) => b,
        TranscodeOutcome::Cancelled => return Err(CoreError::Cancelled),
        TranscodeOutcome::Failed => {
            return Err(CoreError::Invalid("не удалось оптимизировать фильм для iPhone и iPad".into()));
        }
    };
    let out_probe = probe_video_format(&converted)
        .ok_or_else(|| CoreError::Invalid("результат оптимизации фильма повреждён".into()))?;
    let id = hash_bytes(&converted);
    let (av_poster, av_duration) = macos_extract_poster_and_duration_from_bytes(&converted, out_probe.mime, poster_time_ms);
    let final_duration = out_probe.duration_ms.or(av_duration).or(duration_ms);
    let poster = av_poster.and_then(|jpg| prepare_picture(jpg).ok());
    let note = if probe.as_ref().is_some_and(|p| p.has_alpha) {
        ConversionNote::alert(
            "Фильм оптимизирован в формат H.264; прозрачные области преобразованы в черные.",
        )
    } else if probe.as_ref().is_some_and(|p| p.is_hdr) {
        ConversionNote::alert("Фильм HDR оптимизирован в формат H.264 для iPhone и iPad.")
    } else {
        ConversionNote::info("Фильм оптимизирован в формат H.264 для iPhone и iPad.")
    };
    Ok(Some(PreparedVideo {
        id,
        bytes: Arc::from(converted),
        mime: out_probe.mime,
        pixel_size: out_probe.pixel_size.or(pixel_size),
        duration_ms: final_duration,
        poster,
        conversion_note: Some(note),
    }))
}

#[cfg(target_os = "macos")]
fn transcode_video_bytes_to_h264(
    bytes: &[u8],
    mime: &str,
    max_1080p: bool,
    pixel_size: Option<(u32, u32)>,
    duration_ms: Option<u64>,
    cancel: Option<&AtomicBool>,
    on_progress: Option<&(dyn Fn(f32) + Sync)>,
) -> TranscodeOutcome {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return TranscodeOutcome::Cancelled;
    }
    let ext = mk_model::extension_for_mime(mime);
    let Ok(mut tmp) = tempfile::Builder::new().prefix("mykeynote-compat-v-").suffix(&format!(".{ext}")).tempfile() else {
        return TranscodeOutcome::Failed;
    };
    use std::io::Write;
    if tmp.write_all(bytes).is_err() || tmp.flush().is_err() {
        return TranscodeOutcome::Failed;
    }
    let res = transcode_video_path_to_h264_with_control(
        tmp.path(),
        max_1080p,
        pixel_size,
        duration_ms,
        cancel,
        on_progress,
    );
    drop(tmp);
    res
}

#[cfg(not(target_os = "macos"))]
fn transcode_video_bytes_to_h264(
    _bytes: &[u8],
    _mime: &str,
    _max_1080p: bool,
    _pixel_size: Option<(u32, u32)>,
    _duration_ms: Option<u64>,
    cancel: Option<&AtomicBool>,
    _on_progress: Option<&(dyn Fn(f32) + Sync)>,
) -> TranscodeOutcome {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return TranscodeOutcome::Cancelled;
    }
    TranscodeOutcome::Failed
}

#[cfg(target_os = "macos")]
fn transcode_audio_bytes_to_m4a(
    bytes: &[u8],
    mime: &str,
    duration_ms: Option<u64>,
    cancel: Option<&AtomicBool>,
    on_progress: Option<&(dyn Fn(f32) + Sync)>,
) -> TranscodeOutcome {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return TranscodeOutcome::Cancelled;
    }
    let ext = mk_model::extension_for_mime(mime);
    let Ok(mut tmp) = tempfile::Builder::new().prefix("mykeynote-compat-a-").suffix(&format!(".{ext}")).tempfile() else {
        return TranscodeOutcome::Failed;
    };
    use std::io::Write;
    if tmp.write_all(bytes).is_err() || tmp.flush().is_err() {
        return TranscodeOutcome::Failed;
    }
    let res = transcode_audio_path_to_m4a_with_control(tmp.path(), duration_ms, cancel, on_progress);
    drop(tmp);
    res
}

#[cfg(not(target_os = "macos"))]
fn transcode_audio_bytes_to_m4a(
    _bytes: &[u8],
    _mime: &str,
    _duration_ms: Option<u64>,
    cancel: Option<&AtomicBool>,
    _on_progress: Option<&(dyn Fn(f32) + Sync)>,
) -> TranscodeOutcome {
    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
        return TranscodeOutcome::Cancelled;
    }
    TranscodeOutcome::Failed
}

/// Извлечь кадр видео в момент `time_ms` в JPEG системным `AVAssetImageGenerator` (только macOS).
pub fn extract_video_poster_bytes(bytes: &[u8], mime: &str, time_ms: u64) -> Option<Vec<u8>> {
    macos_extract_poster_and_duration_from_bytes(bytes, mime, time_ms).0
}

// ============================================================ macOS AVAssetImageGenerator

#[cfg(target_os = "macos")]
fn macos_extract_poster_and_duration_from_path(path: &Path, time_ms: u64) -> (Option<Vec<u8>>, Option<u64>) {
    let owned = path.to_path_buf();
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().name("av-poster".into()).spawn(move || {
        let res = av_extract_from_path(&owned, time_ms, true);
        let _ = tx.send(res);
    });
    rx.recv_timeout(AV_TIMEOUT).unwrap_or((None, None))
}

#[cfg(target_os = "macos")]
fn macos_probe_duration_from_path(path: &Path) -> Option<u64> {
    let owned = path.to_path_buf();
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().name("av-duration".into()).spawn(move || {
        let res = av_extract_from_path(&owned, 0, false).1;
        let _ = tx.send(res);
    });
    rx.recv_timeout(AV_TIMEOUT).ok().flatten()
}

#[cfg(target_os = "macos")]
fn macos_extract_poster_and_duration_from_bytes(bytes: &[u8], mime: &str, time_ms: u64) -> (Option<Vec<u8>>, Option<u64>) {
    let ext = mk_model::extension_for_mime(mime);
    let Ok(mut tmp) = tempfile::Builder::new().prefix("mykeynote-av-").suffix(&format!(".{ext}")).tempfile() else {
        return (None, None);
    };
    use std::io::Write;
    if tmp.write_all(bytes).is_err() || tmp.flush().is_err() {
        return (None, None);
    }
    let path = tmp.path().to_path_buf();
    let res = macos_extract_poster_and_duration_from_path(&path, time_ms);
    drop(tmp);
    res
}

#[cfg(target_os = "macos")]
fn macos_probe_duration_from_bytes(bytes: &[u8], mime: &str) -> Option<u64> {
    let ext = mk_model::extension_for_mime(mime);
    let Ok(mut tmp) = tempfile::Builder::new().prefix("mykeynote-av-").suffix(&format!(".{ext}")).tempfile() else {
        return None;
    };
    use std::io::Write;
    if tmp.write_all(bytes).is_err() || tmp.flush().is_err() {
        return None;
    }
    let path = tmp.path().to_path_buf();
    let res = macos_probe_duration_from_path(&path);
    drop(tmp);
    res
}

#[cfg(target_os = "macos")]
fn av_extract_from_path(path: &Path, time_ms: u64, want_poster: bool) -> (Option<Vec<u8>>, Option<u64>) {
    use objc2::rc::autoreleasepool;
    use objc2_av_foundation::{AVAssetImageGenerator, AVURLAsset};
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo};
    use objc2_core_media::CMTime;
    use objc2_foundation::{NSString, NSURL};

    autoreleasepool(|_| {
        let Some(path_str) = path.to_str() else {
            return (None, None);
        };
        let ns_path = NSString::from_str(path_str);
        let url = NSURL::fileURLWithPath(&ns_path);
        let asset = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) };

        let dur_sec = unsafe { asset.duration().seconds() };
        let duration_ms = (dur_sec.is_finite() && dur_sec > 0.0).then(|| (dur_sec * 1000.0).round() as u64);

        if !want_poster {
            return (None, duration_ms);
        }

        #[allow(deprecated)]
        let cg_img = unsafe {
            let gen = AVAssetImageGenerator::assetImageGeneratorWithAsset(&asset);
            gen.setAppliesPreferredTrackTransform(true);
            gen.setMaximumSize(CGSize::new(1920.0, 1920.0));
            if time_ms > 0 {
                gen.setRequestedTimeToleranceBefore(CMTime::new(100, 1000));
                gen.setRequestedTimeToleranceAfter(CMTime::new(100, 1000));
            }
            let target = CMTime::new(i64::try_from(time_ms).unwrap_or(i64::MAX), 1000);
            gen.copyCGImageAtTime_actualTime_error(target, std::ptr::null_mut()).ok()
        };

        let Some(cg_img) = cg_img else {
            return (None, duration_ms);
        };
        let w = CGImage::width(Some(&cg_img));
        let h = CGImage::height(Some(&cg_img));
        if w == 0 || h == 0 || w > 8192 || h > 8192 {
            return (None, duration_ms);
        }
        let Some(cs) = CGColorSpace::new_device_rgb() else {
            return (None, duration_ms);
        };
        let bytes_per_row = w * 4;
        let mut rgba = vec![0u8; bytes_per_row * h];
        let bitmap_info = CGImageAlphaInfo::NoneSkipLast.0 | CGImageByteOrderInfo::Order32Big.0;
        let Some(ctx) = (unsafe { CGBitmapContextCreate(rgba.as_mut_ptr().cast(), w, h, 8, bytes_per_row, Some(&cs), bitmap_info) }) else {
            return (None, duration_ms);
        };
        CGContext::draw_image(Some(&ctx), CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w as f64, h as f64)), Some(&cg_img));
        drop(ctx);

        // Кодируем в RGB JPEG (85%), без альфы.
        let mut rgb = Vec::with_capacity(w * h * 3);
        for px in rgba.chunks_exact(4) {
            rgb.extend_from_slice(&px[..3]);
        }
        let Some(img) = image::RgbImage::from_raw(w as u32, h as u32, rgb) else {
            return (None, duration_ms);
        };
        let mut out = Vec::new();
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85);
        if enc.encode_image(&img).is_err() || out.is_empty() {
            return (None, duration_ms);
        }
        (Some(out), duration_ms)
    })
}

#[cfg(not(target_os = "macos"))]
fn macos_extract_poster_and_duration_from_path(_path: &Path, _time_ms: u64) -> (Option<Vec<u8>>, Option<u64>) {
    (None, None)
}

#[cfg(not(target_os = "macos"))]
fn macos_probe_duration_from_path(_path: &Path) -> Option<u64> {
    None
}

#[cfg(not(target_os = "macos"))]
fn macos_extract_poster_and_duration_from_bytes(_bytes: &[u8], _mime: &str, _time_ms: u64) -> (Option<Vec<u8>>, Option<u64>) {
    (None, None)
}

#[cfg(not(target_os = "macos"))]
fn macos_probe_duration_from_bytes(_bytes: &[u8], _mime: &str) -> Option<u64> {
    None
}
