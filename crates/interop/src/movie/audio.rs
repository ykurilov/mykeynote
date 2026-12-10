//! Декодирование и потоковое микширование аудиодорожки фильма (голос записи + саундтрек
//! презентации + встроенные видео- и аудиообъекты со слайдов) в стерео 48 кГц с ограничением памяти.
use std::collections::HashMap;
use std::sync::Arc;

use mk_model::{Document, MediaId, MediaRepeat, SoundtrackMode};

use super::media_plan::{MovieMediaPlan, ScheduledAudioClip};
use super::{MovieOptions, MoviePlayback};
use crate::InteropError;

pub const MOVIE_AUDIO_RATE: u32 = 48_000;
pub const MOVIE_AUDIO_CHANNELS: usize = 2;

/// Предельный объём декодированного аудиоисточника в памяти (128 МБ в `i16` ≈ 11,5 мин стерео 48 кГц).
/// Защищает от OOM при огромных саундтреках или голосовых записях.
pub const MAX_DECODED_AUDIO_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_DECODED_AUDIO_FRAMES: usize = MAX_DECODED_AUDIO_BYTES / (MOVIE_AUDIO_CHANNELS * std::mem::size_of::<i16>());

/// Предел полного буфера для вспомогательной функции `mix_movie_audio` (64 МБ в `f32`).
const MAX_MIX_VEC_FRAMES: usize = (64 * 1024 * 1024) / (MOVIE_AUDIO_CHANNELS * std::mem::size_of::<f32>());

/// Декодированный звуковой клип со слайда (от встроенного видео или аудиообъекта).
#[derive(Clone, Debug)]
struct DecodedSlideAudioClip {
    /// Декодированный стерео PCM 48 кГц (`interleaved L, R`), разделяемый по `MediaId`.
    pcm: Arc<Vec<i16>>,
    timeline_start_frame: usize,
    timeline_end_frame: usize,
    initial_offset_frames: usize,
    trim_start_frame: usize,
    trim_end_frame: usize,
    volume: f32,
    repeat: MediaRepeat,
}

impl DecodedSlideAudioClip {
    #[inline]
    fn sample_at(&self, frame_idx: usize) -> Option<(f32, f32)> {
        if frame_idx < self.timeline_start_frame || frame_idx >= self.timeline_end_frame {
            return None;
        }
        let span = self.trim_end_frame.saturating_sub(self.trim_start_frame);
        if span == 0 {
            return None;
        }
        let elapsed = (frame_idx - self.timeline_start_frame).saturating_add(self.initial_offset_frames);
        let src_frame = match self.repeat {
            MediaRepeat::None => {
                if elapsed >= span {
                    return None;
                }
                self.trim_start_frame + elapsed
            }
            MediaRepeat::Loop => self.trim_start_frame + (elapsed % span),
            MediaRepeat::LoopBackAndForth => {
                let cycle = span.saturating_mul(2);
                if cycle == 0 {
                    return None;
                }
                let pos = elapsed % cycle;
                if pos < span {
                    self.trim_start_frame + pos
                } else {
                    let back = pos - span;
                    self.trim_end_frame.saturating_sub(1 + back).max(self.trim_start_frame)
                }
            }
        };
        let base = src_frame.checked_mul(MOVIE_AUDIO_CHANNELS)?;
        if base + 1 >= self.pcm.len() {
            return None;
        }
        let l = (self.pcm[base] as f32 / 32768.0) * self.volume;
        let r = (self.pcm[base + 1] as f32 / 32768.0) * self.volume;
        Some((l, r))
    }
}

fn ms_to_frames(ms: u64) -> usize {
    ((ms as f64 / 1000.0) * MOVIE_AUDIO_RATE as f64).round() as usize
}

/// Потоковый микшер аудиодорожки фильма: хранит декодированные дорожки (голос, саундтрек и
/// встроенные медиаобъекты со слайдов) компактно в `i16` с жёстким лимитом памяти и отдаёт
/// микс порциями без выделения полного буфера на всю длительность фильма.
#[derive(Clone, Debug)]
pub struct MovieAudioMixer {
    voice: Option<Vec<i16>>,
    soundtrack: Option<Vec<i16>>,
    soundtrack_mode: SoundtrackMode,
    soundtrack_vol: f32,
    slide_clips: Vec<DecodedSlideAudioClip>,
    total_frames: usize,
}

impl MovieAudioMixer {
    /// Подготовить микшер для фильма длиной `duration_ms` (голос + саундтрек, без клипов слайдов).
    pub fn build(doc: &Document, options: &MovieOptions, duration_ms: u64) -> Result<Option<Self>, InteropError> {
        Self::build_with_plan(doc, options, duration_ms, &MovieMediaPlan::default())
    }

    /// Подготовить микшер с учётом запланированных аудио- и видеоклипов со слайдов.
    /// Возвращает `Ok(None)`, если в фильме нет ни одного звукового источника.
    pub fn build_with_plan(
        doc: &Document,
        options: &MovieOptions,
        duration_ms: u64,
        media_plan: &MovieMediaPlan,
    ) -> Result<Option<Self>, InteropError> {
        let (mixer, _warnings) = Self::build_with_plan_and_warnings(doc, options, duration_ms, media_plan)?;
        Ok(mixer)
    }

    /// То же, что [`Self::build_with_plan`], но дополнительно возвращает предупреждения
    /// (например, если превышен лимит памяти декодера аудио или клип не удалось декодировать).
    pub fn build_with_plan_and_warnings(
        doc: &Document,
        options: &MovieOptions,
        duration_ms: u64,
        media_plan: &MovieMediaPlan,
    ) -> Result<(Option<Self>, Vec<String>), InteropError> {
        let mut warnings = Vec::new();
        if duration_ms == 0 {
            return Ok((None, warnings));
        }
        let total_frames = ms_to_frames(duration_ms);
        if total_frames == 0 {
            return Ok((None, warnings));
        }
        let mut budget_frames = MAX_DECODED_AUDIO_FRAMES;
        let track_limit = total_frames.min(budget_frames);

        // 1. Голос записи показа (только в режиме «Запись слайд-шоу»).
        let mut voice: Option<Vec<i16>> = None;
        if matches!(options.playback, MoviePlayback::Recording) {
            if let Some(voice_id) = doc.presentation.recording.as_ref().and_then(|r| r.audio.as_ref()) {
                if let Some(entry) = doc.media.get(voice_id) {
                    if let Some(pcm) = decode_audio_to_stereo_48k_i16(&entry.bytes, &entry.info.mime, track_limit)? {
                        if !pcm.is_empty() {
                            budget_frames = budget_frames.saturating_sub(pcm.len() / MOVIE_AUDIO_CHANNELS);
                            voice = Some(pcm);
                        }
                    }
                }
            }
        }

        // 2. Саундтрек презентации («Документ › Аудио › Саундтрек»).
        let st = &doc.presentation.show.soundtrack;
        let vol = st.volume.clamp(0.0, 1.0) as f32;
        let mut soundtrack: Option<Vec<i16>> = None;
        if st.mode != SoundtrackMode::Off && !st.tracks.is_empty() && vol > 0.0 && budget_frames > 0 {
            let mut concat: Vec<i16> = Vec::new();
            let mut remaining = total_frames.min(budget_frames);
            for track in &st.tracks {
                if remaining == 0 {
                    warnings.push("Саундтрек обрезан: достигнут лимит памяти декодера аудио (128 МБ)".into());
                    break;
                }
                if let Some(entry) = doc.media.get(&track.media) {
                    if let Some(pcm) = decode_audio_to_stereo_48k_i16(&entry.bytes, &entry.info.mime, remaining)? {
                        let take_samples = pcm.len().min(remaining * MOVIE_AUDIO_CHANNELS);
                        concat.extend_from_slice(&pcm[..take_samples]);
                        let used = take_samples / MOVIE_AUDIO_CHANNELS;
                        remaining = remaining.saturating_sub(used);
                        budget_frames = budget_frames.saturating_sub(used);
                    }
                }
            }
            if !concat.is_empty() {
                soundtrack = Some(concat);
            }
        }

        // 3. Звук встроенных видео- и аудиообъектов со слайдов:
        //    для каждого уникального MediaId вычисляем общий диапазон [min_trim_start .. max_trim_end]
        //    и декодируем только нужное окно обрезки (с дедупликацией по MediaId).
        let mut media_windows: HashMap<MediaId, (u64, Option<u64>)> = HashMap::new();
        for clip in &media_plan.audio_clips {
            if clip.volume <= 0.0 || clip.timeline_end_ms <= clip.timeline_start_ms {
                continue;
            }
            media_windows
                .entry(clip.media.clone())
                .and_modify(|(min_s, max_e)| {
                    *min_s = (*min_s).min(clip.trim_start_ms);
                    *max_e = match (*max_e, clip.trim_end_ms) {
                        (Some(a), Some(b)) => Some(a.max(b)),
                        _ => None,
                    };
                })
                .or_insert((clip.trim_start_ms, clip.trim_end_ms));
        }

        let mut decoded_cache: HashMap<MediaId, Option<(u64, Arc<Vec<i16>>)>> = HashMap::new();
        let mut slide_clips: Vec<DecodedSlideAudioClip> = Vec::new();
        let mut budget_warned = false;
        for clip in &media_plan.audio_clips {
            if let Some(decoded) = build_decoded_clip(
                doc,
                clip,
                total_frames,
                &media_windows,
                &mut budget_frames,
                &mut decoded_cache,
                &mut warnings,
                &mut budget_warned,
            )? {
                slide_clips.push(decoded);
            }
        }

        if voice.is_none() && soundtrack.is_none() && slide_clips.is_empty() {
            return Ok((None, warnings));
        }

        Ok((
            Some(Self {
                voice,
                soundtrack,
                soundtrack_mode: st.mode,
                soundtrack_vol: vol,
                slide_clips,
                total_frames,
            }),
            warnings,
        ))
    }

    pub fn total_frames(&self) -> usize {
        self.total_frames
    }

    /// Заполнить `dst` смикшированными interleaved стерео-сэмплами `i16` для диапазона
    /// `[offset_frames .. offset_frames + frame_count)`.
    pub fn fill_chunk_i16(&self, offset_frames: usize, frame_count: usize, dst: &mut Vec<i16>) {
        let count = frame_count.min(self.total_frames.saturating_sub(offset_frames));
        let sample_count = count * MOVIE_AUDIO_CHANNELS;
        dst.clear();
        dst.reserve(sample_count);

        let voice = self.voice.as_deref();
        let st = self.soundtrack.as_deref().filter(|s| !s.is_empty());

        for f in 0..count {
            let frame_idx = offset_frames + f;
            let pos_l = frame_idx * MOVIE_AUDIO_CHANNELS;
            let pos_r = pos_l + 1;
            let mut acc_l = 0.0f32;
            let mut acc_r = 0.0f32;

            if let Some(v) = voice {
                if pos_r < v.len() {
                    acc_l += v[pos_l] as f32 / 32768.0;
                    acc_r += v[pos_r] as f32 / 32768.0;
                }
            }
            if let Some(s) = st {
                match self.soundtrack_mode {
                    SoundtrackMode::PlayOnce => {
                        if pos_r < s.len() {
                            acc_l += (s[pos_l] as f32 / 32768.0) * self.soundtrack_vol;
                            acc_r += (s[pos_r] as f32 / 32768.0) * self.soundtrack_vol;
                        }
                    }
                    SoundtrackMode::Loop => {
                        let len = s.len();
                        acc_l += (s[pos_l % len] as f32 / 32768.0) * self.soundtrack_vol;
                        acc_r += (s[pos_r % len] as f32 / 32768.0) * self.soundtrack_vol;
                    }
                    SoundtrackMode::Off => {}
                }
            }
            for clip in &self.slide_clips {
                if let Some((cl, cr)) = clip.sample_at(frame_idx) {
                    acc_l += cl;
                    acc_r += cr;
                }
            }

            dst.push((acc_l.clamp(-1.0, 1.0) * 32767.0).round() as i16);
            dst.push((acc_r.clamp(-1.0, 1.0) * 32767.0).round() as i16);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_decoded_clip(
    doc: &Document,
    clip: &ScheduledAudioClip,
    total_movie_frames: usize,
    media_windows: &HashMap<MediaId, (u64, Option<u64>)>,
    budget_frames: &mut usize,
    cache: &mut HashMap<MediaId, Option<(u64, Arc<Vec<i16>>)>>,
    warnings: &mut Vec<String>,
    budget_warned: &mut bool,
) -> Result<Option<DecodedSlideAudioClip>, InteropError> {
    if clip.volume <= 0.0 || clip.timeline_end_ms <= clip.timeline_start_ms {
        return Ok(None);
    }
    let decoded_entry = if let Some(cached) = cache.get(&clip.media) {
        cached.clone()
    } else {
        let (win_start_ms, win_end_ms) = media_windows
            .get(&clip.media)
            .copied()
            .unwrap_or((clip.trim_start_ms, clip.trim_end_ms));
        let mut decoded = None;
        if *budget_frames == 0 {
            if !*budget_warned {
                warnings.push("Часть встроенного звука пропущена: достигнут лимит памяти декодера аудио (128 МБ)".into());
                *budget_warned = true;
            }
        } else if let Some(entry) = doc.media.get(&clip.media) {
            let need_frames = win_end_ms
                .map(|e| ms_to_frames(e.saturating_sub(win_start_ms)).saturating_add(480))
                .unwrap_or(*budget_frames)
                .min(*budget_frames);
            if need_frames > 0 {
                match decode_audio_to_stereo_48k_range_i16(
                    &entry.bytes,
                    &entry.info.mime,
                    win_start_ms,
                    need_frames,
                )? {
                    Some(pcm) if !pcm.is_empty() => {
                        let used = pcm.len() / MOVIE_AUDIO_CHANNELS;
                        *budget_frames = budget_frames.saturating_sub(used);
                        decoded = Some((win_start_ms, Arc::new(pcm)));
                    }
                    _ if !clip.source_is_video => {
                        warnings.push(format!(
                            "Не удалось декодировать аудиообъект на слайде {}",
                            clip.slide_index + 1
                        ));
                    }
                    _ => {}
                }
            }
        }
        cache.insert(clip.media.clone(), decoded.clone());
        decoded
    };
    let Some((origin_ms, pcm)) = decoded_entry else {
        return Ok(None);
    };
    let src_frames = pcm.len() / MOVIE_AUDIO_CHANNELS;
    if src_frames == 0 {
        return Ok(None);
    }
    let trim_start_frame = ms_to_frames(clip.trim_start_ms.saturating_sub(origin_ms)).min(src_frames);
    let trim_end_frame = clip
        .trim_end_ms
        .map(|e| ms_to_frames(e.saturating_sub(origin_ms)))
        .unwrap_or(src_frames)
        .min(src_frames)
        .max(trim_start_frame);
    if trim_end_frame <= trim_start_frame {
        return Ok(None);
    }
    let timeline_start_frame = ms_to_frames(clip.timeline_start_ms).min(total_movie_frames);
    let timeline_end_frame = ms_to_frames(clip.timeline_end_ms).min(total_movie_frames);
    if timeline_end_frame <= timeline_start_frame {
        return Ok(None);
    }
    Ok(Some(DecodedSlideAudioClip {
        pcm,
        timeline_start_frame,
        timeline_end_frame,
        initial_offset_frames: ms_to_frames(clip.initial_offset_ms),
        trim_start_frame,
        trim_end_frame,
        volume: clip.volume.clamp(0.0, 1.0),
        repeat: clip.repeat,
    }))
}

/// Декодировать байты аудио в стерео 48 кГц `i16` PCM (interleaved L, R) с ограничением числа фреймов.
pub fn decode_audio_to_stereo_48k_i16(
    bytes: &[u8],
    mime: &str,
    max_frames: usize,
) -> Result<Option<Vec<i16>>, InteropError> {
    decode_audio_to_stereo_48k_range_i16(bytes, mime, 0, max_frames)
}

/// Декодировать диапазон байтов аудио начиная с `start_ms` длиной не более `max_frames` фреймов
/// в стерео 48 кГц `i16` PCM (не тратит память на обрезанные части длинных файлов).
pub fn decode_audio_to_stereo_48k_range_i16(
    bytes: &[u8],
    mime: &str,
    start_ms: u64,
    max_frames: usize,
) -> Result<Option<Vec<i16>>, InteropError> {
    let limit = max_frames.min(MAX_DECODED_AUDIO_FRAMES);
    if limit == 0 {
        return Ok(Some(Vec::new()));
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
        if let Some(pcm) = decode_wav_to_stereo_48k_range_capped(bytes, start_ms, limit) {
            return Ok(Some(f32_to_i16(&pcm)));
        }
    }
    #[cfg(target_os = "macos")]
    {
        return super::avfoundation::decode_audio_to_stereo_48k_range_macos(bytes, mime, start_ms, limit);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (mime, start_ms);
        Ok(None)
    }
}

fn f32_to_i16(src: &[f32]) -> Vec<i16> {
    src.iter().map(|&s| (s.clamp(-1.0, 1.0) * 32767.0).round() as i16).collect()
}

/// Декодировать байты аудио в стерео 48 кГц `f32` PCM (удобная обёртка для тестов).
pub fn decode_audio_to_stereo_48k(bytes: &[u8], mime: &str) -> Option<Vec<f32>> {
    decode_audio_to_stereo_48k_i16(bytes, mime, MAX_DECODED_AUDIO_FRAMES)
        .ok()
        .flatten()
        .map(|v| v.into_iter().map(|s| s as f32 / 32767.0).collect())
}

/// Чистый кроссплатформенный декодер WAV (PCM 8/16/24/32-bit и IEEE float 32-bit,
/// моно/стерео/многоканальный) с ресемплингом в стерео 48 кГц.
pub fn decode_wav_to_stereo_48k(bytes: &[u8]) -> Option<Vec<f32>> {
    decode_wav_to_stereo_48k_range_capped(bytes, 0, MAX_DECODED_AUDIO_FRAMES)
}

fn decode_wav_to_stereo_48k_range_capped(
    bytes: &[u8],
    start_ms: u64,
    max_dst_frames: usize,
) -> Option<Vec<f32>> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    let mut audio_format: u16 = 0;
    let mut channels: u16 = 0;
    let mut sample_rate: u32 = 0;
    let mut bits_per_sample: u16 = 0;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().ok()?) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(size).min(bytes.len());
        if id == b"fmt " && body_end - body_start >= 16 {
            let b = &bytes[body_start..body_end];
            audio_format = u16::from_le_bytes([b[0], b[1]]);
            channels = u16::from_le_bytes([b[2], b[3]]);
            sample_rate = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
            bits_per_sample = u16::from_le_bytes([b[14], b[15]]);
        } else if id == b"data" {
            data_slice = Some(&bytes[body_start..body_end]);
        }
        pos = body_start.saturating_add(size + (size & 1));
    }

    let data = data_slice?;
    if channels == 0 || sample_rate == 0 || bits_per_sample == 0 {
        return None;
    }
    let ch = channels as usize;
    let bytes_per_sample = (bits_per_sample as usize).div_ceil(8);
    let frame_bytes = ch.checked_mul(bytes_per_sample)?;
    if frame_bytes == 0 {
        return None;
    }
    let total_src_frames = data.len() / frame_bytes;
    let start_src_frame = (((start_ms as f64 / 1000.0) * (sample_rate as f64)).round() as usize).min(total_src_frames);
    let avail_src_frames = total_src_frames.saturating_sub(start_src_frame);
    if avail_src_frames == 0 {
        return Some(Vec::new());
    }

    let max_src_frames = (((max_dst_frames as f64) * (sample_rate as f64) / (MOVIE_AUDIO_RATE as f64)).ceil() as usize)
        .saturating_add(2);
    let frame_count = avail_src_frames.min(max_src_frames);

    let read_sample = |raw: &[u8]| -> f32 {
        match (audio_format, bits_per_sample) {
            (1, 8) => (raw[0] as f32 - 128.0) / 128.0,
            (1, 16) => i16::from_le_bytes([raw[0], raw[1]]) as f32 / 32768.0,
            (1, 24) => {
                let sign = if raw[2] & 0x80 != 0 { 0xFF } else { 0x00 };
                let v = i32::from_le_bytes([raw[0], raw[1], raw[2], sign]);
                v as f32 / 8_388_608.0
            }
            (1, 32) => i32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]) as f32 / 2_147_483_648.0,
            (3, 32) => f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]).clamp(-1.0, 1.0),
            _ => 0.0,
        }
    };

    if !matches!((audio_format, bits_per_sample), (1, 8 | 16 | 24 | 32) | (3, 32)) {
        return None;
    }

    let mut src_stereo = Vec::with_capacity(frame_count * 2);
    for f in 0..frame_count {
        let base = (start_src_frame + f) * frame_bytes;
        let l = read_sample(&data[base..base + bytes_per_sample]);
        let r = if ch >= 2 {
            read_sample(&data[base + bytes_per_sample..base + 2 * bytes_per_sample])
        } else {
            l
        };
        src_stereo.push(l);
        src_stereo.push(r);
    }

    if sample_rate == MOVIE_AUDIO_RATE {
        src_stereo.truncate(max_dst_frames * 2);
        return Some(src_stereo);
    }
    let mut resampled = resample_stereo_linear(&src_stereo, sample_rate, MOVIE_AUDIO_RATE);
    resampled.truncate(max_dst_frames * 2);
    Some(resampled)
}

/// Линейный ресемплинг стерео-потока `interleaved L/R` в `dst_rate`.
pub fn resample_stereo_linear(src: &[f32], src_rate: u32, dst_rate: u32) -> Vec<f32> {
    let src_frames = src.len() / 2;
    if src_frames == 0 || src_rate == 0 || dst_rate == 0 {
        return Vec::new();
    }
    if src_rate == dst_rate {
        return src.to_vec();
    }
    let dst_frames = ((src_frames as f64) * (dst_rate as f64) / (src_rate as f64)).round() as usize;
    let mut out = Vec::with_capacity(dst_frames * 2);
    let ratio = src_rate as f64 / dst_rate as f64;
    for i in 0..dst_frames {
        let pos = i as f64 * ratio;
        let idx = (pos as usize).min(src_frames - 1);
        let next = (idx + 1).min(src_frames - 1);
        let frac = (pos - idx as f64) as f32;
        let l = src[idx * 2] * (1.0 - frac) + src[next * 2] * frac;
        let r = src[idx * 2 + 1] * (1.0 - frac) + src[next * 2 + 1] * frac;
        out.push(l);
        out.push(r);
    }
    out
}

/// Смикшировать голос записи и саундтрек презентации в единый `Vec<f32>` (с защитой по памяти;
/// для реального экспорта длинных фильмов используется потоковый [`MovieAudioMixer`]).
pub fn mix_movie_audio(doc: &Document, options: &MovieOptions, duration_ms: u64) -> Option<Vec<f32>> {
    let mixer = MovieAudioMixer::build(doc, options, duration_ms).ok()??;
    let frames = mixer.total_frames().min(MAX_MIX_VEC_FRAMES);
    let mut tmp = Vec::with_capacity(frames * MOVIE_AUDIO_CHANNELS);
    mixer.fill_chunk_i16(0, frames, &mut tmp);
    Some(tmp.into_iter().map(|s| s as f32 / 32767.0).collect())
}
