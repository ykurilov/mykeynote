//! Уменьшение размера видео- и аудиофайлов для «Файл › Уменьшить размер файла…»
//! (Keynote 14.5): удаление обрезанных частей фильмов и аудио, перекодирование и
//! снижение разрешения фильмов (H.264 / HEVC / Сохранить исходный формат; 720p / 1080p / 4K)
//! через системный macOS `AVAssetExportSession` (без ffmpeg), плюс кроссплатформенная
//! обрезка WAV PCM.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use mk_model::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Порог обрезки, мс: меньше 50 мс от края не считаем существенной обрезкой.
const MIN_TRIM_MS: u64 = 50;
/// Порог несжатого аудио (WAV/AIFF), байт, выше которого имеет смысл жать в M4A AAC.
const MIN_COMPRESS_WAV_BYTES: u64 = 64 * 1024;

/// «Формат фильма» в окне «Уменьшение размера файла» (Keynote 14.5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum MovieReduceFormat {
    /// «Наиболее совместимый (H.264)»
    #[default]
    H264,
    /// «Видео высокой эффективности (HEVC)»
    Hevc,
    /// «Сохранить исходный формат»
    Original,
}

/// «Качество фильма» (максимальное разрешение) в окне «Уменьшение размера файла» (Keynote 14.5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum MovieReduceQuality {
    #[serde(rename = "720p")]
    P720,
    #[default]
    #[serde(rename = "1080p")]
    P1080,
    #[serde(rename = "2160p")]
    P2160,
}

impl MovieReduceQuality {
    pub fn max_dimensions(self) -> (u32, u32) {
        match self {
            Self::P720 => (1280, 720),
            Self::P1080 => (1920, 1080),
            Self::P2160 => (3840, 2160),
        }
    }

    /// Примерный целевой битрейт H.264 (байт/с) для быстрой оценки экономии.
    fn h264_bytes_per_sec(self) -> f64 {
        match self {
            Self::P720 => 450_000.0,   // ~3.6 Mbps
            Self::P1080 => 1_000_000.0, // ~8 Mbps
            Self::P2160 => 2_750_000.0, // ~22 Mbps
        }
    }
}

/// Настройки листа «Уменьшение размера файла» (Keynote 14.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ReduceFileSizeOptions {
    /// «Уменьшать крупные изображения»
    pub shrink_images: bool,
    /// «Удалять обрезанное из фильмов и аудиофайлов»
    pub trim_media: bool,
    /// «Формат фильма»
    pub movie_format: MovieReduceFormat,
    /// «Качество фильма» (применяется, если `movie_format != Original`)
    pub movie_quality: MovieReduceQuality,
}

impl Default for ReduceFileSizeOptions {
    fn default() -> Self {
        Self {
            shrink_images: true,
            trim_media: true,
            movie_format: MovieReduceFormat::H264,
            movie_quality: MovieReduceQuality::P1080,
        }
    }
}

/// Исходное состояние объекта до обрезки/сжатия (для проверки параллельных правок).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectMediaKey {
    pub media: MediaId,
    pub trim_start_ms: u64,
    pub trim_end_ms: Option<u64>,
}

/// Замена медиа для конкретного видео- или аудиообъекта на слайде/макете.
#[derive(Clone, Debug)]
pub struct ObjectMediaPatch {
    pub object_id: ObjectId,
    pub expected: ObjectMediaKey,
    pub new_entry: MediaEntry,
    pub trimmed: bool,
    pub new_duration_ms: Option<u64>,
}

/// Замена общего аудиофайла (саундтрек показа или голос записи).
#[derive(Clone, Debug)]
pub struct SharedAudioPatch {
    pub old_id: MediaId,
    pub new_entry: MediaEntry,
}

/// Готовый план уменьшения фильмов и аудио.
#[derive(Clone, Debug, Default)]
pub struct MediaReducePlan {
    pub object_patches: Vec<ObjectMediaPatch>,
    pub shared_audio_patches: Vec<SharedAudioPatch>,
    pub movies: u32,
    pub audio: u32,
    pub failed_movies: u32,
    pub failed_audio: u32,
}

impl MediaReducePlan {
    pub fn is_empty(&self) -> bool {
        self.object_patches.is_empty() && self.shared_audio_patches.is_empty()
    }
}

/// Быстрая оценка экономии по фильмам и аудио без долгого перекодирования.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MediaEstimate {
    pub movies: u32,
    pub audio: u32,
    pub saved_bytes: u64,
}

#[derive(Clone, Debug)]
struct MediaUse {
    object_id: ObjectId,
    is_video: bool,
    media: MediaId,
    trim_start_ms: u64,
    trim_end_ms: Option<u64>,
    duration_ms: Option<u64>,
}

fn collect_object_uses(objects: &[SlideObject], out: &mut Vec<MediaUse>) {
    for o in objects {
        match &o.content {
            ObjectContent::Video(v) => out.push(MediaUse {
                object_id: o.id.clone(),
                is_video: true,
                media: v.media.clone(),
                trim_start_ms: v.trim_start_ms,
                trim_end_ms: v.trim_end_ms,
                duration_ms: v.duration_ms,
            }),
            ObjectContent::Audio(a) => out.push(MediaUse {
                object_id: o.id.clone(),
                is_video: false,
                media: a.media.clone(),
                trim_start_ms: a.trim_start_ms,
                trim_end_ms: a.trim_end_ms,
                duration_ms: a.duration_ms,
            }),
            ObjectContent::Group(g) => collect_object_uses(&g.objects, out),
            _ => {}
        }
    }
}

fn all_media_uses(p: &Presentation) -> Vec<MediaUse> {
    let mut uses = Vec::new();
    for layout in &p.theme.layouts {
        collect_object_uses(&layout.objects, &mut uses);
    }
    for slide in &p.slides {
        collect_object_uses(&slide.objects, &mut uses);
    }
    uses
}

fn effective_trim(u: &MediaUse, entry: &MediaEntry) -> Option<(u64, u64, u64)> {
    let total = u.duration_ms.or(entry.info.duration_ms)?;
    if total == 0 {
        return None;
    }
    let start = u.trim_start_ms.min(total);
    let end = u.trim_end_ms.unwrap_or(total).min(total);
    if end <= start {
        return None;
    }
    let trimmed_head = start >= MIN_TRIM_MS;
    let trimmed_tail = total.saturating_sub(end) >= MIN_TRIM_MS;
    if trimmed_head || trimmed_tail {
        Some((start, end, total))
    } else {
        None
    }
}

fn video_exceeds_quality(entry: &MediaEntry, quality: MovieReduceQuality) -> bool {
    let Some((w, h)) = entry.info.pixel_size else {
        return false;
    };
    let (max_w, max_h) = quality.max_dimensions();
    let long = w.max(h);
    let short = w.min(h);
    long > max_w || short > max_h
}

/// Нужно ли перекодировать фильм при выбранных формате и качестве.
/// Проверяет реальный размер кадра, кодек из заголовка контейнера (`stsd`) и битрейт,
/// не перекодируя компактный H.264/HEVC в `.mov` только из-за контейнера QuickTime.
pub fn video_needs_reencode(entry: &MediaEntry, options: ReduceFileSizeOptions) -> bool {
    if options.movie_format == MovieReduceFormat::Original {
        return false;
    }
    if video_exceeds_quality(entry, options.movie_quality) {
        return true;
    }
    let codec = probe_video_codec(&entry.bytes);
    match (options.movie_format, codec) {
        // Кодек в контейнере отличается от целевого (например ProRes / HEVC при выборе H.264, или H.264/ProRes при выборе HEVC).
        (MovieReduceFormat::H264, Some(c)) if !matches!(&c, b"avc1" | b"avc3") => return true,
        (MovieReduceFormat::Hevc, Some(c)) if !matches!(&c, b"hvc1" | b"hev1") => return true,
        // Заголовок кодека не распознан (нестандартный или битый файл): отдаём в AVFoundation, чтобы перекодировать или честно сообщить о сбое.
        (_, None) => return true,
        _ => {}
    }
    // Кодек уже целевой и кадр в пределах выбранного качества — перекодируем, только если поток ощутимо тяжелее целевого битрейта.
    if let Some(dur_ms) = entry.info.duration_ms.filter(|&d| d >= 250) {
        let dur_s = dur_ms as f64 / 1000.0;
        let factor = match options.movie_format {
            MovieReduceFormat::Hevc => 0.6,
            MovieReduceFormat::H264 => 1.0,
            MovieReduceFormat::Original => return false,
        };
        let target = options.movie_quality.h264_bytes_per_sec() * factor * dur_s;
        if (entry.info.byte_len as f64) > target * 1.25 {
            return true;
        }
    }
    false
}

fn is_uncompressed_audio(entry: &MediaEntry) -> bool {
    matches!(entry.info.mime.as_str(), "audio/wav" | "audio/x-wav" | "audio/aiff" | "audio/x-aiff")
        && entry.info.byte_len >= MIN_COMPRESS_WAV_BYTES
}

/// Быстро оценить, сколько фильмов и аудио уменьшатся и сколько байт освободится.
pub fn estimate_media_reduction(doc: &Document, options: ReduceFileSizeOptions) -> MediaEstimate {
    let uses = all_media_uses(&doc.presentation);
    let mut by_media: HashMap<&MediaId, Vec<&MediaUse>> = HashMap::new();
    for u in &uses {
        by_media.entry(&u.media).or_default().push(u);
    }

    let mut movies = 0u32;
    let mut audio = 0u32;
    let mut saved_bytes = 0u64;

    // Учитываем, используется ли этот же файл ещё и в саундтреке / записи (тогда исходник не исчезнет).
    let mut external_refs: HashSet<&MediaId> = HashSet::new();
    for track in &doc.presentation.show.soundtrack.tracks {
        external_refs.insert(&track.media);
    }
    if let Some(rec) = &doc.presentation.recording {
        if let Some(audio) = &rec.audio {
            external_refs.insert(audio);
        }
    }

    for (media_id, group) in &by_media {
        let Some(entry) = doc.media.get(media_id) else { continue };
        let is_video = group[0].is_video;

        // Для уникальных (trim_start, trim_end) оцениваем новый размер каждого клипа.
        let mut unique_clips: HashMap<(u64, Option<u64>), u64> = HashMap::new();
        let mut any_work = false;

        for u in group {
            let can_trim = if is_video {
                cfg!(target_os = "macos")
            } else {
                cfg!(target_os = "macos") || matches!(entry.info.mime.as_str(), "audio/wav" | "audio/x-wav")
            };
            let trim = if options.trim_media && can_trim { effective_trim(u, entry) } else { None };
            let reencode = if is_video {
                cfg!(target_os = "macos") && video_needs_reencode(entry, options)
            } else {
                cfg!(target_os = "macos") && options.trim_media && is_uncompressed_audio(entry)
            };
            if trim.is_none() && !reencode {
                unique_clips.insert((0, None), entry.info.byte_len);
                continue;
            }
            any_work = true;
            let key = match trim {
                Some((s, e, _)) => (s, Some(e)),
                None => (0, None),
            };
            let mut est = entry.info.byte_len as f64;
            if let Some((s, e, total)) = trim {
                est *= ((e - s) as f64 / total as f64).clamp(0.05, 0.99);
            }
            if is_video && reencode {
                let mut scale = 1.0;
                if let Some((w, h)) = entry.info.pixel_size {
                    let (mw, mh) = options.movie_quality.max_dimensions();
                    let ratio = ((mw as f64 / w.max(1) as f64).min(mh as f64 / h.max(1) as f64)).min(1.0);
                    scale *= ratio.powf(1.5);
                }
                if options.movie_format == MovieReduceFormat::Hevc {
                    scale *= 0.65;
                } else if scale >= 0.99 {
                    scale *= 0.78;
                }
                est *= scale.clamp(0.15, 0.95);
            } else if !is_video && is_uncompressed_audio(entry) {
                // WAV → M4A AAC (~128 кбит/с против ~1411 кбит/с PCM).
                est *= 0.12;
            }
            unique_clips.insert(key, (est.round() as u64).max(1024).min(entry.info.byte_len));
        }

        if !any_work {
            continue;
        }
        let new_total: u64 = unique_clips.values().sum();
        let kept_old = if external_refs.contains(media_id) { entry.info.byte_len } else { 0 };
        if new_total + kept_old < entry.info.byte_len {
            saved_bytes = saved_bytes.saturating_add(entry.info.byte_len - (new_total + kept_old));
            if is_video {
                movies += 1;
            } else {
                audio += 1;
            }
        }
    }

    // Несжатые WAV/AIFF в саундтреке и записи голоса (только на macOS через AVAssetExportPresetAppleM4A).
    #[cfg(target_os = "macos")]
    if options.trim_media {
        for id in external_refs {
            if by_media.contains_key(id) {
                continue;
            }
            if let Some(entry) = doc.media.get(id) {
                if is_uncompressed_audio(entry) {
                    let est = ((entry.info.byte_len as f64) * 0.12).round() as u64;
                    if est < entry.info.byte_len {
                        saved_bytes = saved_bytes.saturating_add(entry.info.byte_len - est);
                        audio += 1;
                    }
                }
            }
        }
    }

    MediaEstimate { movies, audio, saved_bytes }
}

/// Реально обрезать/пережать видео и аудио документа (выполняется в фоне без блокировки).
pub fn reduce_media(doc: &Document, options: ReduceFileSizeOptions) -> MediaReducePlan {
    let uses = all_media_uses(&doc.presentation);
    let mut by_media: HashMap<&MediaId, Vec<&MediaUse>> = HashMap::new();
    for u in &uses {
        by_media.entry(&u.media).or_default().push(u);
    }

    let mut external_refs: HashSet<&MediaId> = HashSet::new();
    for track in &doc.presentation.show.soundtrack.tracks {
        external_refs.insert(&track.media);
    }
    if let Some(rec) = &doc.presentation.recording {
        if let Some(audio) = &rec.audio {
            external_refs.insert(audio);
        }
    }

    let mut plan = MediaReducePlan::default();

    for (media_id, group) in &by_media {
        let Some(entry) = doc.media.get(media_id) else { continue };
        let is_video = group[0].is_video;

        // Кеш по `(trim_start, trim_end)`, чтобы одинаковые клипы перекодировать один раз.
        let mut cache: HashMap<(u64, Option<u64>), Option<(MediaEntry, bool, Option<u64>)>> = HashMap::new();
        let mut group_patches: Vec<ObjectMediaPatch> = Vec::new();
        let mut new_unique_bytes: HashMap<MediaId, u64> = HashMap::new();
        let mut untouched_uses = false;
        let mut had_failure = false;

        for u in group {
            let can_trim = if is_video {
                cfg!(target_os = "macos")
            } else {
                cfg!(target_os = "macos") || matches!(entry.info.mime.as_str(), "audio/wav" | "audio/x-wav")
            };
            let trim = if options.trim_media && can_trim { effective_trim(u, entry) } else { None };
            let reencode = if is_video {
                cfg!(target_os = "macos") && video_needs_reencode(entry, options)
            } else {
                cfg!(target_os = "macos") && options.trim_media && is_uncompressed_audio(entry)
            };
            if trim.is_none() && !reencode {
                untouched_uses = true;
                continue;
            }
            let trim_range = trim.map(|(s, e, _)| (s, e));
            let cache_key = match trim_range {
                Some((s, e)) => (s, Some(e)),
                None => (0, None),
            };
            let built = cache.entry(cache_key).or_insert_with(|| {
                if is_video {
                    reduce_video_entry(entry, trim_range, options).map(|(e, dur)| (e, trim_range.is_some(), dur))
                } else {
                    reduce_audio_entry(entry, trim_range).map(|(e, dur)| (e, trim_range.is_some(), dur))
                }
            });
            if let Some((new_entry, trimmed, new_dur)) = built.clone() {
                new_unique_bytes.insert(new_entry.info.id.clone(), new_entry.info.byte_len);
                group_patches.push(ObjectMediaPatch {
                    object_id: u.object_id.clone(),
                    expected: ObjectMediaKey {
                        media: u.media.clone(),
                        trim_start_ms: u.trim_start_ms,
                        trim_end_ms: u.trim_end_ms,
                    },
                    new_entry,
                    trimmed,
                    new_duration_ms: new_dur,
                });
            } else {
                untouched_uses = true;
                had_failure = true;
            }
        }

        if had_failure {
            if is_video {
                plan.failed_movies += 1;
            } else {
                plan.failed_audio += 1;
            }
        }

        if group_patches.is_empty() {
            continue;
        }
        // Гарантия: замена применяется только если файл действительно станет меньше.
        let sum_new: u64 = new_unique_bytes.values().sum();
        let kept_old = if untouched_uses || external_refs.contains(media_id) { entry.info.byte_len } else { 0 };
        if sum_new + kept_old >= entry.info.byte_len {
            continue;
        }
        plan.object_patches.extend(group_patches);
        if is_video {
            plan.movies += 1;
        } else {
            plan.audio += 1;
        }
    }

    // Несжатые WAV/AIFF в саундтреке / записи голоса на macOS → M4A AAC.
    #[cfg(target_os = "macos")]
    if options.trim_media {
        for id in external_refs {
            if by_media.contains_key(id) {
                continue;
            }
            let Some(entry) = doc.media.get(id) else { continue };
            if !is_uncompressed_audio(entry) {
                continue;
            }
            if let Some((new_entry, _)) = reduce_audio_entry(entry, None) {
                if new_entry.info.byte_len < entry.info.byte_len {
                    plan.shared_audio_patches.push(SharedAudioPatch {
                        old_id: (*id).clone(),
                        new_entry,
                    });
                    plan.audio += 1;
                }
            } else {
                plan.failed_audio += 1;
            }
        }
    }

    plan
}

/// Отфильтровать план медиазамен от объектов, которые успели измениться во время перекодирования,
/// и заново проверить, что оставшиеся замены действительно делают файл меньше.
pub fn still_valid_media_plan(now: &Document, plan: &MediaReducePlan) -> MediaReducePlan {
    let uses = all_media_uses(&now.presentation);
    let mut current_uses: HashMap<ObjectId, ObjectMediaKey> = HashMap::with_capacity(uses.len());
    let mut is_video_by_obj: HashMap<ObjectId, bool> = HashMap::with_capacity(uses.len());
    let mut total_uses_by_media: HashMap<&MediaId, usize> = HashMap::new();
    for u in &uses {
        current_uses.insert(
            u.object_id.clone(),
            ObjectMediaKey {
                media: u.media.clone(),
                trim_start_ms: u.trim_start_ms,
                trim_end_ms: u.trim_end_ms,
            },
        );
        is_video_by_obj.insert(u.object_id.clone(), u.is_video);
        *total_uses_by_media.entry(&u.media).or_default() += 1;
    }

    let valid_objects: Vec<ObjectMediaPatch> = plan
        .object_patches
        .iter()
        .filter(|p| current_uses.get(&p.object_id) == Some(&p.expected))
        .cloned()
        .collect();

    let mut present_external: HashSet<&MediaId> =
        now.presentation.show.soundtrack.tracks.iter().map(|t| &t.media).collect();
    if let Some(rec) = &now.presentation.recording {
        if let Some(audio) = &rec.audio {
            present_external.insert(audio);
        }
    }
    let valid_shared: Vec<SharedAudioPatch> = plan
        .shared_audio_patches
        .iter()
        .filter(|p| {
            if !present_external.contains(&p.old_id) || total_uses_by_media.contains_key(&p.old_id) {
                return false;
            }
            let Some(old_entry) = now.media.get(&p.old_id) else { return false };
            p.new_entry.info.byte_len < old_entry.info.byte_len
        })
        .cloned()
        .collect();
    let patched_shared_ids: HashSet<&MediaId> = valid_shared.iter().map(|p| &p.old_id).collect();

    // Повторная проверка «стало меньше» по каждому исходному медиафайлу: если часть ссылок на него
    // успела измениться, исходник останется в библиотеке, и частичная замена могла бы раздуть файл.
    let mut by_old_media: HashMap<&MediaId, Vec<ObjectMediaPatch>> = HashMap::new();
    for p in valid_objects {
        let old_id_ref = now.media.get(&p.expected.media).map(|e| &e.info.id);
        let Some(old_id) = old_id_ref else { continue };
        by_old_media.entry(old_id).or_default().push(p);
    }

    let mut object_patches: Vec<ObjectMediaPatch> = Vec::new();
    for (old_id, patches) in by_old_media {
        let Some(old_entry) = now.media.get(old_id) else { continue };
        let total_slide_uses = total_uses_by_media.get(old_id).copied().unwrap_or(0);
        let untouched_slide = patches.len() < total_slide_uses;
        let still_external = present_external.contains(old_id) && !patched_shared_ids.contains(old_id);
        let kept_old = if untouched_slide || still_external { old_entry.info.byte_len } else { 0 };
        let mut unique_new: HashMap<&MediaId, u64> = HashMap::new();
        for p in &patches {
            unique_new.insert(&p.new_entry.info.id, p.new_entry.info.byte_len);
        }
        let sum_new: u64 = unique_new.values().sum();
        if sum_new + kept_old < old_entry.info.byte_len {
            object_patches.extend(patches);
        }
    }

    let mut movie_ids: HashSet<&MediaId> = HashSet::new();
    let mut audio_ids: HashSet<&MediaId> = HashSet::new();
    for p in &object_patches {
        if is_video_by_obj.get(&p.object_id).copied().unwrap_or(false) {
            movie_ids.insert(&p.expected.media);
        } else {
            audio_ids.insert(&p.expected.media);
        }
    }
    for p in &valid_shared {
        audio_ids.insert(&p.old_id);
    }

    MediaReducePlan {
        movies: movie_ids.len() as u32,
        audio: audio_ids.len() as u32,
        failed_movies: plan.failed_movies,
        failed_audio: plan.failed_audio,
        object_patches,
        shared_audio_patches: valid_shared,
    }
}

/// Применить план медиазамен только к дереву презентации (не трогая `MediaLibrary`),
/// возвращая `true`, если хотя бы один объект или общая дорожка изменились.
pub fn apply_media_plan_to_presentation(p: &mut Presentation, plan: &MediaReducePlan) -> bool {
    if plan.is_empty() {
        return false;
    }
    let mut changed = false;
    if !plan.object_patches.is_empty() {
        let obj_map: HashMap<&ObjectId, &ObjectMediaPatch> =
            plan.object_patches.iter().map(|patch| (&patch.object_id, patch)).collect();
        for layout in &mut Arc::make_mut(&mut p.theme).layouts {
            if apply_to_objects(&mut layout.objects, &obj_map) {
                changed = true;
            }
        }
        for slide in &mut p.slides {
            let s = Arc::make_mut(slide);
            if apply_to_objects(&mut s.objects, &obj_map) {
                changed = true;
            }
        }
    }

    if !plan.shared_audio_patches.is_empty() {
        let shared_map: HashMap<&MediaId, &MediaId> = plan
            .shared_audio_patches
            .iter()
            .map(|patch| (&patch.old_id, &patch.new_entry.info.id))
            .collect();
        for track in &mut p.show.soundtrack.tracks {
            if let Some(new_id) = shared_map.get(&track.media) {
                if &track.media != *new_id {
                    track.media = (*new_id).clone();
                    changed = true;
                }
            }
        }
        if let Some(rec) = &mut p.recording {
            if let Some(old_audio) = &rec.audio {
                if let Some(new_id) = shared_map.get(old_audio) {
                    if old_audio != *new_id {
                        rec.audio = Some((*new_id).clone());
                        changed = true;
                    }
                }
            }
        }
    }
    changed
}

/// Добавить новые записи медиаплана в библиотеку (вызывается только после того, как ссылки в презентации реально обновились).
pub fn insert_media_plan_entries(media: &mut MediaLibrary, plan: &MediaReducePlan) {
    for patch in &plan.object_patches {
        media.insert_entry(patch.new_entry.clone());
    }
    for patch in &plan.shared_audio_patches {
        media.insert_entry(patch.new_entry.clone());
    }
}

/// Применить план медиазамен к презентации и библиотеке медиа.
/// Если ни одна ссылка в презентации не изменилась, библиотека медиа не трогается.
pub fn apply_media_plan(p: &mut Presentation, media: &mut MediaLibrary, plan: &MediaReducePlan) {
    if apply_media_plan_to_presentation(p, plan) {
        insert_media_plan_entries(media, plan);
    }
}

fn apply_to_objects(objects: &mut [SlideObject], map: &HashMap<&ObjectId, &ObjectMediaPatch>) -> bool {
    let mut changed = false;
    for o in objects {
        if let Some(patch) = map.get(&o.id) {
            match &mut o.content {
                ObjectContent::Video(v) => {
                    let old_trim_start = v.trim_start_ms;
                    v.media = patch.new_entry.info.id.clone();
                    if let Some(dur) = patch.new_duration_ms.or(patch.new_entry.info.duration_ms) {
                        v.duration_ms = Some(dur);
                    }
                    if patch.trimmed {
                        v.trim_start_ms = 0;
                        v.trim_end_ms = None;
                        let shifted = v.poster_time_ms.saturating_sub(old_trim_start);
                        v.poster_time_ms = v.duration_ms.map_or(shifted, |d| shifted.min(d));
                    }
                    changed = true;
                }
                ObjectContent::Audio(a) => {
                    a.media = patch.new_entry.info.id.clone();
                    if let Some(dur) = patch.new_duration_ms.or(patch.new_entry.info.duration_ms) {
                        a.duration_ms = Some(dur);
                    }
                    if patch.trimmed {
                        a.trim_start_ms = 0;
                        a.trim_end_ms = None;
                    }
                    changed = true;
                }
                _ => {}
            }
        }
        if let ObjectContent::Group(g) = &mut o.content {
            if apply_to_objects(&mut g.objects, map) {
                changed = true;
            }
        }
    }
    changed
}

fn reduce_video_entry(
    entry: &MediaEntry,
    trim_ms: Option<(u64, u64)>,
    options: ReduceFileSizeOptions,
) -> Option<(MediaEntry, Option<u64>)> {
    #[cfg(target_os = "macos")]
    {
        macos::export_video(entry, trim_ms, options)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (entry, trim_ms, options);
        None
    }
}

fn reduce_audio_entry(
    entry: &MediaEntry,
    trim_ms: Option<(u64, u64)>,
) -> Option<(MediaEntry, Option<u64>)> {
    #[cfg(target_os = "macos")]
    {
        if let Some(res) = macos::export_audio(entry, trim_ms) {
            return Some(res);
        }
    }
    // Кроссплатформенная обрезка PCM WAV (используется на Linux/Windows и как запасной путь).
    if let Some((start, end)) = trim_ms {
        if matches!(entry.info.mime.as_str(), "audio/wav" | "audio/x-wav") {
            if let Some((bytes, dur_ms)) = trim_wav_bytes(&entry.bytes, start, end) {
                let id = MediaId::for_bytes(&bytes);
                let byte_len = bytes.len() as u64;
                let info = MediaInfo {
                    id,
                    mime: "audio/wav".into(),
                    pixel_size: None,
                    duration_ms: Some(dur_ms),
                    byte_len, point_size: None,
                };
                return Some((MediaEntry::new(info, bytes.into()), Some(dur_ms)));
            }
        }
    }
    None
}

/// Кроссплатформенная обрезка несжатого RIFF/WAVE PCM по интервалу `[start_ms, end_ms)`.
pub fn trim_wav_bytes(bytes: &[u8], start_ms: u64, end_ms: u64) -> Option<(Vec<u8>, u64)> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" || end_ms <= start_ms {
        return None;
    }
    let mut pos = 12usize;
    let mut fmt_chunk: Option<&[u8]> = None;
    let mut data_chunk: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let tag = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().ok()?) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(size).min(bytes.len());
        match tag {
            b"fmt " => fmt_chunk = Some(&bytes[body_start..body_end]),
            b"data" => data_chunk = Some(&bytes[body_start..body_end]),
            _ => {}
        }
        pos = body_end + (size & 1);
    }
    let fmt = fmt_chunk?;
    let data = data_chunk?;
    if fmt.len() < 16 {
        return None;
    }
    let audio_format = u16::from_le_bytes([fmt[0], fmt[1]]);
    if audio_format != 1 && audio_format != 3 {
        return None;
    }
    let sample_rate = u32::from_le_bytes(fmt[4..8].try_into().ok()?) as u64;
    let block_align = u16::from_le_bytes([fmt[12], fmt[13]]) as usize;
    if sample_rate == 0 || block_align == 0 {
        return None;
    }
    let total_frames = data.len() / block_align;
    let start_frame = ((start_ms as u128 * sample_rate as u128) / 1000) as usize;
    let end_frame = (((end_ms as u128 * sample_rate as u128) / 1000) as usize).min(total_frames);
    if start_frame >= end_frame {
        return None;
    }
    let slice = &data[start_frame * block_align..end_frame * block_align];
    let out_fmt = &fmt[..16];
    let riff_size = (4 + 8 + out_fmt.len() + 8 + slice.len()) as u32;
    let mut out = Vec::with_capacity(8 + riff_size as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&(out_fmt.len() as u32).to_le_bytes());
    out.extend_from_slice(out_fmt);
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(slice.len() as u32).to_le_bytes());
    out.extend_from_slice(slice);
    let new_dur_ms = (((end_frame - start_frame) as u128 * 1000) / sample_rate as u128) as u64;
    Some((out, new_dur_ms.max(1)))
}

/// Максимальный бюджет ожидания экспорта: не меньше 120 с и не меньше 2× длины клипа (до 1 часа).
pub fn export_timeout_for_duration_sec(duration_sec: f64) -> std::time::Duration {
    let secs = if duration_sec.is_finite() && duration_sec > 0.0 {
        (duration_sec * 2.0).ceil().clamp(120.0, 3600.0)
    } else {
        120.0
    };
    std::time::Duration::from_secs(secs as u64)
}

/// Итог перекодирования медиафайла через `AVAssetExportSession`.
pub(crate) enum TranscodeOutcome {
    Completed(Vec<u8>),
    Cancelled,
    Failed,
}

/// Перекодировать видеофайл по пути в совместимый H.264 MP4 (SDR) через системный macOS `AVAssetExportSession`
/// с поддержкой отмены и живого прогресса `[0.0 .. 1.0]`.
/// Если `max_1080p == true` и исходный кадр больше 1080p, ограничивает размер до 1920×1080.
#[cfg(target_os = "macos")]
pub(crate) fn transcode_video_path_to_h264_with_control(
    path: &std::path::Path,
    max_1080p: bool,
    pixel_size: Option<(u32, u32)>,
    duration_ms: Option<u64>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    on_progress: Option<&(dyn Fn(f32) + Sync)>,
) -> TranscodeOutcome {
    if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
        return TranscodeOutcome::Cancelled;
    }
    macos::transcode_video_path_to_h264(path, max_1080p, pixel_size, duration_ms, cancel, on_progress)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn transcode_video_path_to_h264_with_control(
    _path: &std::path::Path,
    _max_1080p: bool,
    _pixel_size: Option<(u32, u32)>,
    _duration_ms: Option<u64>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    _on_progress: Option<&(dyn Fn(f32) + Sync)>,
) -> TranscodeOutcome {
    if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
        return TranscodeOutcome::Cancelled;
    }
    TranscodeOutcome::Failed
}

/// Перекодировать звуковой файл по пути (CAF, FLAC, AIFF и др.) в совместимый M4A AAC через `AVAssetExportSession`
/// с поддержкой отмены и живого прогресса `[0.0 .. 1.0]`.
#[cfg(target_os = "macos")]
pub(crate) fn transcode_audio_path_to_m4a_with_control(
    path: &std::path::Path,
    duration_ms: Option<u64>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    on_progress: Option<&(dyn Fn(f32) + Sync)>,
) -> TranscodeOutcome {
    if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
        return TranscodeOutcome::Cancelled;
    }
    macos::transcode_audio_path_to_m4a(path, duration_ms, cancel, on_progress)
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn transcode_audio_path_to_m4a_with_control(
    _path: &std::path::Path,
    _duration_ms: Option<u64>,
    cancel: Option<&std::sync::atomic::AtomicBool>,
    _on_progress: Option<&(dyn Fn(f32) + Sync)>,
) -> TranscodeOutcome {
    if cancel.is_some_and(|c| c.load(std::sync::atomic::Ordering::Relaxed)) {
        return TranscodeOutcome::Cancelled;
    }
    TranscodeOutcome::Failed
}

#[cfg(target_os = "macos")]
mod macos {
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use block2::RcBlock;
    use mk_model::{probe_audio, probe_video, MediaEntry, MediaId, MediaInfo};
    use objc2::rc::{autoreleasepool, Retained};
    use objc2::runtime::ProtocolObject;
    use objc2_av_foundation::{
        AVAsset, AVAssetExportPreset1280x720, AVAssetExportPreset1920x1080,
        AVAssetExportPreset3840x2160, AVAssetExportPresetAppleM4A,
        AVAssetExportPresetHEVC1920x1080, AVAssetExportPresetHEVC3840x2160,
        AVAssetExportPresetHEVCHighestQuality, AVAssetExportPresetHighestQuality,
        AVAssetExportPresetPassthrough, AVAssetExportSession, AVAssetExportSessionStatus,
        AVFileType, AVFileTypeAppleM4A, AVFileTypeMPEG4, AVFileTypeQuickTimeMovie,
        AVMediaTypeVideo, AVMutableVideoComposition, AVMutableVideoCompositionInstruction,
        AVMutableVideoCompositionLayerInstruction, AVURLAsset, AVVideoComposition,
        AVVideoCompositionInstructionProtocol, AVVideoCompositionLayerInstruction,
    };
    use objc2_core_foundation::{CGAffineTransform, CGSize};
    use objc2_core_media::{CMTime, CMTimeRange};
    use objc2_foundation::{NSArray, NSString, NSURL};

    use super::{
        export_timeout_for_duration_sec, MovieReduceFormat, MovieReduceQuality,
        ReduceFileSizeOptions, TranscodeOutcome,
    };

    /// Допустимая пауза без сдвига `session.progress()`, прежде чем считать экспорт зависшим.
    const STALL_TIMEOUT: Duration = Duration::from_secs(120);
    /// Частота опроса `session.progress()` и флага отмены (плавная полоса и быстрый отклик «Отменить»).
    const POLL_STEP: Duration = Duration::from_millis(80);

    fn ext_for_mime(mime: &str) -> &'static str {
        match mime {
            "video/quicktime" => "mov",
            "video/x-m4v" => "m4v",
            "video/mp4" => "mp4",
            "audio/mpeg" => "mp3",
            "audio/mp4" | "audio/x-m4a" | "audio/aac" => "m4a",
            "audio/wav" | "audio/x-wav" => "wav",
            "audio/aiff" | "audio/x-aiff" => "aiff",
            _ => "mov",
        }
    }

    fn url_for_path(path: &Path) -> Retained<NSURL> {
        let s = NSString::from_str(&path.to_string_lossy());
        NSURL::fileURLWithPath(&s)
    }

    fn cmtime_seconds(t: CMTime) -> Option<f64> {
        if t.timescale > 0 && t.value > 0 {
            Some(t.value as f64 / t.timescale as f64)
        } else {
            None
        }
    }

    /// Построить `AVMutableVideoComposition` для масштабирования видео в пределах `(max_w, max_h)`
    /// с сохранением пропорций и поворота `preferredTransform` (используется для настоящего HEVC 720p,
    /// у которого в AVFoundation нет встроенного пресета).
    fn make_scaled_video_composition(
        asset: &AVAsset,
        max_w: u32,
        max_h: u32,
    ) -> Option<Retained<AVMutableVideoComposition>> {
        let video_type = unsafe { AVMediaTypeVideo }?;
        #[allow(deprecated)]
        let tracks = unsafe { asset.tracksWithMediaType(video_type) };
        if tracks.count() == 0 {
            return None;
        }
        let track = tracks.objectAtIndex(0);
        let natural = unsafe { track.naturalSize() };
        if natural.width <= 0.0 || natural.height <= 0.0 {
            return None;
        }
        let pref = unsafe { track.preferredTransform() };
        let corners = [
            (0.0, 0.0),
            (natural.width, 0.0),
            (0.0, natural.height),
            (natural.width, natural.height),
        ];
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for (x, y) in corners {
            let tx = pref.a * x + pref.c * y + pref.tx;
            let ty = pref.b * x + pref.d * y + pref.ty;
            min_x = min_x.min(tx);
            min_y = min_y.min(ty);
            max_x = max_x.max(tx);
            max_y = max_y.max(ty);
        }
        let disp_w = max_x - min_x;
        let disp_h = max_y - min_y;
        if disp_w <= 0.0 || disp_h <= 0.0 {
            return None;
        }
        let (lim_w, lim_h) = if disp_w >= disp_h {
            (max_w as f64, max_h as f64)
        } else {
            (max_h as f64, max_w as f64)
        };
        let scale = (lim_w / disp_w).min(lim_h / disp_h).min(1.0);
        if scale >= 0.999 {
            return None;
        }
        let out_w = ((disp_w * scale).round() as u32 & !1).max(2);
        let out_h = ((disp_h * scale).round() as u32 & !1).max(2);
        let sx = out_w as f64 / disp_w;
        let sy = out_h as f64 / disp_h;
        let transform = CGAffineTransform {
            a: pref.a * sx,
            b: pref.b * sy,
            c: pref.c * sx,
            d: pref.d * sy,
            tx: (pref.tx - min_x) * sx,
            ty: (pref.ty - min_y) * sy,
        };

        #[allow(deprecated)]
        let dur = unsafe { asset.duration() };
        if dur.timescale <= 0 || dur.value <= 0 {
            return None;
        }
        let fps = unsafe { track.nominalFrameRate() } as f64;
        let frame_dur = if fps.is_finite() && fps > 1.0 && fps <= 120.0 {
            unsafe { CMTime::new(1000, (fps * 1000.0).round() as i32) }
        } else {
            unsafe { CMTime::new(1, 30) }
        };

        unsafe {
            let comp = AVMutableVideoComposition::videoComposition();
            comp.setRenderSize(CGSize::new(out_w as f64, out_h as f64));
            comp.setFrameDuration(frame_dur);

            let instr = AVMutableVideoCompositionInstruction::videoCompositionInstruction();
            instr.setTimeRange(CMTimeRange::new(CMTime::new(0, 1000), dur));

            let layer = AVMutableVideoCompositionLayerInstruction::videoCompositionLayerInstructionWithAssetTrack(&track);
            layer.setTransform_atTime(transform, CMTime::new(0, 1000));
            let layer_ref: &AVVideoCompositionLayerInstruction = &layer;
            instr.setLayerInstructions(&NSArray::from_slice(&[layer_ref]));

            let instr_proto: &ProtocolObject<dyn AVVideoCompositionInstructionProtocol> =
                ProtocolObject::from_ref(&*instr);
            comp.setInstructions(&NSArray::from_slice(&[instr_proto]));
            Some(comp)
        }
    }

    fn run_export_session(
        asset: &AVAsset,
        preset: &NSString,
        file_type: &AVFileType,
        out_path: &Path,
        trim_ms: Option<(u64, u64)>,
        video_composition: Option<&AVVideoComposition>,
        entry_duration_ms: Option<u64>,
        cancel: Option<&AtomicBool>,
        on_progress: Option<&(dyn Fn(f32) + Sync)>,
    ) -> TranscodeOutcome {
        let is_cancelled = || cancel.is_some_and(|c| c.load(Ordering::Relaxed));
        if is_cancelled() {
            return TranscodeOutcome::Cancelled;
        }
        let _ = std::fs::remove_file(out_path);
        let Some(session) = (unsafe { AVAssetExportSession::exportSessionWithAsset_presetName(asset, preset) }) else {
            return TranscodeOutcome::Failed;
        };
        let out_url = url_for_path(out_path);
        unsafe {
            session.setOutputURL(Some(&out_url));
            session.setOutputFileType(Some(file_type));
            session.setShouldOptimizeForNetworkUse(true);
            if let Some(comp) = video_composition {
                session.setVideoComposition(Some(comp));
            }
            if let Some((start_ms, end_ms)) = trim_ms {
                let start = CMTime::new(start_ms as i64, 1000);
                let dur = CMTime::new((end_ms.saturating_sub(start_ms)).max(1) as i64, 1000);
                session.setTimeRange(CMTimeRange::new(start, dur));
            }
        }
        #[allow(deprecated)]
        let asset_dur_sec = cmtime_seconds(unsafe { asset.duration() });
        let clip_dur_sec = trim_ms
            .map(|(s, e)| e.saturating_sub(s) as f64 / 1000.0)
            .or(asset_dur_sec)
            .or_else(|| entry_duration_ms.map(|ms| ms as f64 / 1000.0))
            .unwrap_or(0.0);
        let total_budget = export_timeout_for_duration_sec(clip_dur_sec);

        if let Some(cb) = on_progress {
            cb(0.0);
        }
        if is_cancelled() {
            return TranscodeOutcome::Cancelled;
        }

        let (tx, rx) = mpsc::channel::<()>();
        let block = RcBlock::new(move || {
            let _ = tx.send(());
        });
        unsafe { session.exportAsynchronouslyWithCompletionHandler(&block) };

        let wait_cancel_exit = |session: &AVAssetExportSession, rx: &mpsc::Receiver<()>| {
            unsafe { session.cancelExport() };
            // Дожидаемся выхода сессии из состояния Exporting/Waiting перед удалением tempdir.
            let cancel_deadline = Instant::now() + Duration::from_secs(5);
            while Instant::now() < cancel_deadline {
                let st = unsafe { session.status() };
                if st != AVAssetExportSessionStatus::Exporting
                    && st != AVAssetExportSessionStatus::Waiting
                {
                    break;
                }
                if rx.recv_timeout(Duration::from_millis(40)).is_ok() {
                    break;
                }
            }
            let _ = std::fs::remove_file(out_path);
        };

        let started = Instant::now();
        let mut last_progress = unsafe { session.progress() }.clamp(0.0, 1.0);
        let mut last_reported = 0.0_f32;
        let mut last_progress_at = started;
        loop {
            if is_cancelled() {
                wait_cancel_exit(&session, &rx);
                return TranscodeOutcome::Cancelled;
            }
            match rx.recv_timeout(POLL_STEP) {
                Ok(()) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if is_cancelled() {
                        wait_cancel_exit(&session, &rx);
                        return TranscodeOutcome::Cancelled;
                    }
                    let p = unsafe { session.progress() }.clamp(0.0, 1.0);
                    if p > last_progress + 0.001 {
                        last_progress = p;
                        last_progress_at = Instant::now();
                    }
                    if p > last_reported + 0.004 {
                        last_reported = p;
                        if let Some(cb) = on_progress {
                            cb(p);
                        }
                    }
                    if last_progress_at.elapsed() >= STALL_TIMEOUT || started.elapsed() >= total_budget {
                        wait_cancel_exit(&session, &rx);
                        return TranscodeOutcome::Failed;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return TranscodeOutcome::Failed,
            }
        }
        if is_cancelled() {
            let _ = std::fs::remove_file(out_path);
            return TranscodeOutcome::Cancelled;
        }
        let status = unsafe { session.status() };
        if status == AVAssetExportSessionStatus::Cancelled {
            let _ = std::fs::remove_file(out_path);
            return TranscodeOutcome::Cancelled;
        }
        if status != AVAssetExportSessionStatus::Completed {
            return TranscodeOutcome::Failed;
        }
        match std::fs::read(out_path).ok().filter(|b| !b.is_empty()) {
            Some(bytes) => {
                if let Some(cb) = on_progress {
                    cb(1.0);
                }
                TranscodeOutcome::Completed(bytes)
            }
            None => TranscodeOutcome::Failed,
        }
    }

    fn export_session_bytes(
        asset: &AVAsset,
        preset: &NSString,
        file_type: &AVFileType,
        out_path: &Path,
        trim_ms: Option<(u64, u64)>,
        video_composition: Option<&AVVideoComposition>,
        entry_duration_ms: Option<u64>,
    ) -> Option<Vec<u8>> {
        match run_export_session(
            asset,
            preset,
            file_type,
            out_path,
            trim_ms,
            video_composition,
            entry_duration_ms,
            None,
            None,
        ) {
            TranscodeOutcome::Completed(b) => Some(b),
            TranscodeOutcome::Cancelled | TranscodeOutcome::Failed => None,
        }
    }

    pub fn export_video(
        entry: &MediaEntry,
        trim_ms: Option<(u64, u64)>,
        options: ReduceFileSizeOptions,
    ) -> Option<(MediaEntry, Option<u64>)> {
        autoreleasepool(|_| {
            let dir = tempfile::tempdir().ok()?;
            let in_path = dir.path().join(format!("in.{}", ext_for_mime(&entry.info.mime)));
            std::fs::write(&in_path, &entry.bytes).ok()?;
            let in_url = url_for_path(&in_path);
            let url_asset = unsafe { AVURLAsset::URLAssetWithURL_options(&in_url, None) };
            let asset: &AVAsset = &url_asset;

            let (src_w, src_h) = entry.info.pixel_size.unwrap_or((1920, 1080));
            let src_long = src_w.max(src_h);
            let src_short = src_w.min(src_h);
            let (target_w, target_h) = options.movie_quality.max_dimensions();
            let exceeds_target = src_long > target_w || src_short > target_h;

            let mut composition: Option<Retained<AVMutableVideoComposition>> = None;
            let (preset, out_ext, out_mime, file_type): (&NSString, &str, &str, &AVFileType) = unsafe {
                let mp4 = AVFileTypeMPEG4?;
                let mov = AVFileTypeQuickTimeMovie?;
                match options.movie_format {
                    MovieReduceFormat::Original => {
                        if entry.info.mime == "video/quicktime" {
                            (AVAssetExportPresetPassthrough, "mov", "video/quicktime", mov)
                        } else {
                            (AVAssetExportPresetPassthrough, "mp4", "video/mp4", mp4)
                        }
                    }
                    MovieReduceFormat::H264 => {
                        let preset = if !exceeds_target && src_short < target_h {
                            AVAssetExportPresetHighestQuality
                        } else {
                            match options.movie_quality {
                                MovieReduceQuality::P720 => AVAssetExportPreset1280x720,
                                MovieReduceQuality::P1080 => AVAssetExportPreset1920x1080,
                                MovieReduceQuality::P2160 => AVAssetExportPreset3840x2160,
                            }
                        };
                        (preset, "mp4", "video/mp4", mp4)
                    }
                    MovieReduceFormat::Hevc => {
                        // Для HEVC 720p в AVFoundation нет отдельного пресета: используем настоящий
                        // HEVCHighestQuality + AVMutableVideoComposition с renderSize <= 1280×720,
                        // чтобы выход действительно был HEVC, а не H.264.
                        let preset = match options.movie_quality {
                            MovieReduceQuality::P720 => {
                                if exceeds_target {
                                    // Не экспортируем молча в полном разрешении: если композицию масштабирования
                                    // не удалось построить, возвращаем None (учитывается в failedMovies).
                                    let comp = make_scaled_video_composition(asset, target_w, target_h)?;
                                    composition = Some(comp);
                                }
                                AVAssetExportPresetHEVCHighestQuality
                            }
                            MovieReduceQuality::P1080 if exceeds_target || src_short >= 1080 => {
                                AVAssetExportPresetHEVC1920x1080
                            }
                            MovieReduceQuality::P2160 if exceeds_target || src_short >= 2160 => {
                                AVAssetExportPresetHEVC3840x2160
                            }
                            _ => AVAssetExportPresetHEVCHighestQuality,
                        };
                        (preset, "mov", "video/quicktime", mov)
                    }
                }
            };

            let out_path = dir.path().join(format!("out.{out_ext}"));
            let comp_ref: Option<&AVVideoComposition> = composition.as_deref().map(|c| &**c);
            let bytes = export_session_bytes(
                asset,
                preset,
                file_type,
                &out_path,
                trim_ms,
                comp_ref,
                entry.info.duration_ms,
            )
            .or_else(|| {
                // Запасной путь, если Passthrough не принял обрезку по не-ключевому кадру.
                if options.movie_format == MovieReduceFormat::Original {
                    let fallback_ft = unsafe { AVFileTypeMPEG4 }?;
                    let fallback_preset = unsafe { AVAssetExportPresetHighestQuality };
                    let fb_path = dir.path().join("out_fb.mp4");
                    export_session_bytes(
                        asset,
                        fallback_preset,
                        fallback_ft,
                        &fb_path,
                        trim_ms,
                        None,
                        entry.info.duration_ms,
                    )
                } else {
                    None
                }
            })?;

            let probed = probe_video(&bytes);
            let pixel_size = probed.as_ref().and_then(|p| p.pixel_size).or(entry.info.pixel_size);
            let duration_ms = probed
                .as_ref()
                .and_then(|p| p.duration_ms)
                .or_else(|| trim_ms.map(|(s, e)| e.saturating_sub(s)))
                .or(entry.info.duration_ms);
            let final_mime = probed.as_ref().map(|p| p.mime).unwrap_or(out_mime);
            let id = MediaId::for_bytes(&bytes);
            let byte_len = bytes.len() as u64;
            let info = MediaInfo {
                id,
                mime: final_mime.to_string(),
                pixel_size,
                duration_ms,
                byte_len, point_size: None,
            };
            Some((MediaEntry::new(info, bytes.into()), duration_ms))
        })
    }

    pub fn export_audio(
        entry: &MediaEntry,
        trim_ms: Option<(u64, u64)>,
    ) -> Option<(MediaEntry, Option<u64>)> {
        autoreleasepool(|_| {
            let dir = tempfile::tempdir().ok()?;
            let in_path = dir.path().join(format!("in.{}", ext_for_mime(&entry.info.mime)));
            std::fs::write(&in_path, &entry.bytes).ok()?;
            let in_url = url_for_path(&in_path);
            let url_asset = unsafe { AVURLAsset::URLAssetWithURL_options(&in_url, None) };
            let asset: &AVAsset = &url_asset;

            let preset = unsafe { AVAssetExportPresetAppleM4A };
            let file_type = unsafe { AVFileTypeAppleM4A }?;
            let out_path = dir.path().join("out.m4a");
            let bytes = export_session_bytes(
                asset,
                preset,
                file_type,
                &out_path,
                trim_ms,
                None,
                entry.info.duration_ms,
            )?;

            let probed = probe_audio(&bytes);
            let duration_ms = probed
                .as_ref()
                .and_then(|p| p.duration_ms)
                .or_else(|| trim_ms.map(|(s, e)| e.saturating_sub(s)))
                .or(entry.info.duration_ms);
            let id = MediaId::for_bytes(&bytes);
            let byte_len = bytes.len() as u64;
            let info = MediaInfo {
                id,
                mime: "audio/mp4".to_string(),
                pixel_size: None,
                duration_ms,
                byte_len, point_size: None,
            };
            Some((MediaEntry::new(info, bytes.into()), duration_ms))
        })
    }

    pub fn transcode_video_path_to_h264(
        path: &Path,
        max_1080p: bool,
        pixel_size: Option<(u32, u32)>,
        duration_ms: Option<u64>,
        cancel: Option<&AtomicBool>,
        on_progress: Option<&(dyn Fn(f32) + Sync)>,
    ) -> TranscodeOutcome {
        autoreleasepool(|_| {
            let Ok(dir) = tempfile::tempdir() else {
                return TranscodeOutcome::Failed;
            };
            let in_url = url_for_path(path);
            let url_asset = unsafe { AVURLAsset::URLAssetWithURL_options(&in_url, None) };
            let asset: &AVAsset = &url_asset;

            let exceeds_1080p = pixel_size.is_some_and(|(w, h)| w.max(h) > 1920 || w.min(h) > 1080);
            let preset = unsafe {
                if max_1080p && exceeds_1080p {
                    AVAssetExportPreset1920x1080
                } else {
                    AVAssetExportPresetHighestQuality
                }
            };
            let Some(file_type) = (unsafe { AVFileTypeMPEG4 }) else {
                return TranscodeOutcome::Failed;
            };
            let out_path = dir.path().join("compat.mp4");
            run_export_session(asset, preset, file_type, &out_path, None, None, duration_ms, cancel, on_progress)
        })
    }

    pub fn transcode_audio_path_to_m4a(
        path: &Path,
        duration_ms: Option<u64>,
        cancel: Option<&AtomicBool>,
        on_progress: Option<&(dyn Fn(f32) + Sync)>,
    ) -> TranscodeOutcome {
        autoreleasepool(|_| {
            let Ok(dir) = tempfile::tempdir() else {
                return TranscodeOutcome::Failed;
            };
            let in_url = url_for_path(path);
            let url_asset = unsafe { AVURLAsset::URLAssetWithURL_options(&in_url, None) };
            let asset: &AVAsset = &url_asset;

            let preset = unsafe { AVAssetExportPresetAppleM4A };
            let Some(file_type) = (unsafe { AVFileTypeAppleM4A }) else {
                return TranscodeOutcome::Failed;
            };
            let out_path = dir.path().join("compat.m4a");
            run_export_session(asset, preset, file_type, &out_path, None, None, duration_ms, cancel, on_progress)
        })
    }
}
