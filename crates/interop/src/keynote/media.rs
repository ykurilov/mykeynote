//! Импорт видео и аудио (`TSD.MovieArchive`), а также саундтрека презентации
//! (`KN.Soundtrack`) из Keynote (`.key`).

use mk_model::{
    clamp_live_video_corner_radius, clamp_live_video_scale, clamp_web_video_meta,
    parse_web_video_url, AudioObject, Color, Fill, LiveVideoMask, LiveVideoObject, MediaRepeat,
    ObjectContent, PlaceholderKind, SlideObject, Soundtrack, SoundtrackMode, SoundtrackTrack,
    VideoObject, WebVideoObject,
};

use super::import::Importer;
use super::package::KeynoteArchive;
use super::shapes::{parse_drawable_base, DrawableBase};
use super::style::{parse_fill, resolve_media_style, ResolvedMediaStyle};
use super::types::{KN_LIVE_VIDEO_SOURCE, KN_LIVE_VIDEO_SOURCE_COLLECTION, KN_THEME};
use super::wire::ProtoMsg;

/// Максимальная длительность/отметка времени медиа (24 часа в мс).
const MAX_MEDIA_MS: f64 = 86_400_000.0;
/// Максимум дорожек в саундтреке презентации.
const MAX_SOUNDTRACK_TRACKS: usize = 50;

/// Импортировать `TSD.MovieArchive` (видео или аудио на слайде).
pub(crate) fn import_movie(
    imp: &mut Importer<'_>,
    movie_arc: &ProtoMsg,
    offset: (f64, f64),
) -> Option<SlideObject> {
    // При разборе темы/макетов не копируем PlaceholderMovie и его постеры, но запоминаем их id.
    if imp.forbid_media_import {
        for field in [14, 22, 15, 16] {
            if let Some(did) = movie_arc.data_ref_id(field) {
                imp.mark_theme_media(Some(did));
            }
        }
        return None;
    }

    // Приоритет: movieData (14), затем importedAuxiliaryMovieData (22).
    let data_id = movie_arc
        .data_ref_id(14)
        .or_else(|| movie_arc.data_ref_id(22));
    // Живое видео в Keynote 14.5 помечено `f30 = true` и не несёт файла `movieData`.
    // Обычное встроенное видео с `f14`/`f22` и посторонним/устаревшим `f100` живым видео не становится.
    let is_live_video = movie_arc.bool(30) == Some(true)
        || (movie_arc.bool(30) != Some(false) && data_id.is_none() && movie_arc.has(100));
    if is_live_video {
        return import_live_video(imp, movie_arc, offset);
    }
    let Some(data_id) = data_id else {
        if let Some(url) = movie_arc.str(17).map(str::trim).filter(|u| !u.is_empty()) {
            let Some(base) = movie_arc.msg(1).map(|d| parse_drawable_base(&d, offset)) else {
                imp.skip("веб-видео без геометрии не перенесено");
                return None;
            };
            let style = movie_arc
                .ref_id(19)
                .map(|sid| resolve_media_style(imp.archive, sid))
                .unwrap_or_default();
            let poster_id = movie_arc.data_ref_id(15);
            return import_web_video(imp, base, style, url, poster_id, None, None);
        }
        imp.skip("видео/аудио без встроенного файла не перенесено");
        return None;
    };

    let Some(base) = movie_arc.msg(1).map(|d| parse_drawable_base(&d, offset)) else {
        imp.skip("видео/аудио без геометрии не перенесено");
        return None;
    };
    let audio_only_hint =
        movie_arc.bool(9).unwrap_or(false) || movie_arc.bool(27).unwrap_or(false);

    let av = imp.av_media_from_data_id(data_id, audio_only_hint)?;
    let orig_name = movie_arc
        .str(25)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| (!av.file_name.is_empty()).then_some(av.file_name.clone()));

    let volume = movie_arc
        .f32(7)
        .filter(|v| v.is_finite())
        .map(|v| (v as f64).clamp(0.0, 1.0))
        .unwrap_or(1.0);
    let repeat = match movie_arc.u32(24).or_else(|| movie_arc.u32(6)).unwrap_or(0) {
        1 => MediaRepeat::Loop,
        2 => MediaRepeat::LoopBackAndForth,
        _ => MediaRepeat::None,
    };
    let play_across_slides = movie_arc.bool(28).unwrap_or(false);

    let raw_start_ms = movie_arc.f32(3).and_then(secs_f32_to_ms).unwrap_or(0);
    let trim_start_ms = match av.duration_ms {
        Some(dur) if dur > 0 => raw_start_ms.min(dur),
        _ => raw_start_ms,
    };
    let raw_end_ms = movie_arc.f32(4).and_then(secs_f32_to_ms).map(|end| match av.duration_ms {
        Some(dur) if dur > 0 => end.min(dur),
        _ => end,
    });
    let trim_end_ms = raw_end_ms.filter(|&end| {
        if end <= trim_start_ms {
            return false;
        }
        match av.duration_ms {
            // Необязательный допуск 60 мс на фреймы AAC/M4A, когда Keynote пишет полную длину в endTime.
            Some(dur) if dur > 0 && trim_start_ms == 0 && end.abs_diff(dur) <= 60 => false,
            _ => true,
        }
    });
    let raw_poster_ms = movie_arc.f32(5).and_then(secs_f32_to_ms).unwrap_or(0);
    let poster_time_ms = match av.duration_ms {
        Some(dur) if dur > 0 => raw_poster_ms.min(dur),
        _ => raw_poster_ms,
    };

    let style = movie_arc
        .ref_id(19)
        .map(|sid| resolve_media_style(imp.archive, sid))
        .unwrap_or_default();

    if av.is_video {
        let poster = movie_arc
            .data_ref_id(15)
            .and_then(|pid| imp.media_from_data_id(pid));

        let mut video = VideoObject::new(av.media);
        video.poster = poster;
        video.poster_time_ms = poster_time_ms;
        video.duration_ms = av.duration_ms;
        video.volume = volume;
        video.play_across_slides = play_across_slides;
        video.repeat = repeat;
        video.trim_start_ms = trim_start_ms;
        video.trim_end_ms = trim_end_ms;
        video.stroke = style.stroke;
        video.file_name = orig_name;
        video.description = base.description;

        let mut obj = SlideObject::new(base.geom.frame, ObjectContent::Video(video));
        obj.opacity = style.opacity;
        obj.locked = base.locked;
        obj.lock_aspect = true;
        obj.shadow = style.shadow;
        obj.reflection = style.reflection;
        obj.flip_horizontal = base.geom.flip_h;
        obj.flip_vertical = base.geom.flip_v;
        Some(obj)
    } else {
        let mut audio = AudioObject::new(av.media);
        audio.duration_ms = av.duration_ms;
        audio.volume = volume;
        audio.play_across_slides = play_across_slides;
        audio.repeat = repeat;
        audio.trim_start_ms = trim_start_ms;
        audio.trim_end_ms = trim_end_ms;
        audio.file_name = orig_name;
        audio.description = base.description;

        let mut obj = SlideObject::new(base.geom.frame, ObjectContent::Audio(audio));
        obj.opacity = style.opacity;
        obj.locked = base.locked;
        obj.lock_aspect = base.lock_aspect;
        obj.flip_horizontal = base.geom.flip_h;
        obj.flip_vertical = base.geom.flip_v;
        Some(obj)
    }
}

/// Импортировать «Видео из интернета» (YouTube / Vimeo) из `TSD.ImageArchive` (Keynote 14+,
/// расширение 300) или из `TSD.MovieArchive` (поле 17 `movieRemoteURLString`).
pub(crate) fn import_web_video(
    imp: &mut Importer<'_>,
    base: DrawableBase,
    style: ResolvedMediaStyle,
    raw_url: &str,
    poster_data_id: Option<u64>,
    raw_title: Option<&str>,
    raw_author: Option<&str>,
) -> Option<SlideObject> {
    if imp.forbid_media_import {
        imp.mark_theme_media(poster_data_id);
        return None;
    }

    let Ok(parsed) = parse_web_video_url(raw_url) else {
        imp.skip("веб-видео по ссылке не с YouTube/Vimeo не поддерживается и не перенесено");
        return None;
    };

    let poster = poster_data_id.and_then(|pid| imp.media_from_data_id(pid));
    let mut wv = WebVideoObject::from_parsed(parsed);
    wv.poster = poster;
    wv.title = raw_title.and_then(clamp_web_video_meta);
    wv.author = raw_author.and_then(clamp_web_video_meta);
    wv.stroke = style.stroke;
    wv.description = base.description;

    let mut obj = SlideObject::web_video(base.geom.frame, wv);
    obj.opacity = style.opacity;
    obj.locked = base.locked;
    obj.lock_aspect = true;
    obj.shadow = style.shadow;
    obj.reflection = style.reflection;
    obj.flip_horizontal = base.geom.flip_h;
    obj.flip_vertical = base.geom.flip_v;
    Some(obj)
}

/// Импортировать саундтрек презентации (`KN.ShowArchive.soundtrack` → `KN.Soundtrack`).
pub(crate) fn import_soundtrack(imp: &mut Importer<'_>, show_msg: &ProtoMsg) -> Soundtrack {
    let Some(st_id) = show_msg.ref_id(17) else {
        return Soundtrack::default();
    };
    let Some(st_obj) = imp.archive.get(st_id) else {
        return Soundtrack::default();
    };
    let refs = st_obj.msg.repeated_msg(3);
    if refs.is_empty() {
        return Soundtrack::default();
    }
    if refs.len() > MAX_SOUNDTRACK_TRACKS {
        imp.skip("превышен предел числа дорожек саундтрека — часть не перенесена");
    }

    let mut tracks = Vec::new();
    for dref in refs.into_iter().take(MAX_SOUNDTRACK_TRACKS) {
        let Some(data_id) = dref.u64(1) else { continue };
        if let Some(av) = imp.av_media_from_data_id(data_id, true) {
            let name = if !av.file_name.is_empty() {
                av.file_name
            } else {
                format!("Дорожка {}", tracks.len() + 1)
            };
            tracks.push(SoundtrackTrack { media: av.media, name });
        }
    }
    if tracks.is_empty() {
        return Soundtrack::default();
    }

    let volume = st_obj
        .msg
        .f64(1)
        .or_else(|| st_obj.msg.f32(1).map(|v| v as f64))
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, 1.0))
        .unwrap_or(1.0);
    let mode = match st_obj.msg.u32(2).unwrap_or(0) {
        0 => SoundtrackMode::PlayOnce,
        1 => SoundtrackMode::Loop,
        2 => SoundtrackMode::Off,
        _ => SoundtrackMode::PlayOnce,
    };

    Soundtrack { mode, volume, tracks }
}

fn secs_f32_to_ms(sec: f32) -> Option<u64> {
    let s = sec as f64;
    if !s.is_finite() || s < 0.0 {
        return None;
    }
    Some((s * 1000.0).min(MAX_MEDIA_MS).round() as u64)
}

/// Серый фон по умолчанию в Keynote 14.5 (`0.5` серого = `#808080`, RGB 128/128/128)
/// при включённом флажке «Фон» (`background_kind = 1`) без явного `background_fill`.
const DEFAULT_KEYNOTE_LIVE_VIDEO_BG: Color = Color::rgb(128, 128, 128);

/// Импортировать «Видеотрансляцию» (`TSD.MovieArchive` с `f30 = true` и расширением `f100`
/// `KN.LiveVideoInfo`) в `ObjectContent::LiveVideo`.
fn import_live_video(
    imp: &mut Importer<'_>,
    movie_arc: &ProtoMsg,
    offset: (f64, f64),
) -> Option<SlideObject> {
    let Some(base) = movie_arc.msg(1).map(|d| parse_drawable_base(&d, offset)) else {
        imp.skip("живое видео без геометрии не перенесено");
        return None;
    };
    let style = movie_arc
        .ref_id(19)
        .map(|sid| resolve_media_style(imp.archive, sid))
        .unwrap_or_default();
    let info = movie_arc.msg(100);

    let scale = info
        .as_ref()
        .and_then(|m| m.f64(3).or_else(|| m.f32(3).map(|v| v as f64)))
        .map(clamp_live_video_scale)
        .unwrap_or(1.0);

    // В Keynote 14.5 `KN.LiveVideoInfo.mask_kind (f5)`: `1` — «Круг», `0` — прямоугольник/скругление,
    // а конкретная пропорция (`16:9`, `4:3`, `2:3`, `Квадрат`, `Настроить`) задаётся рамкой объекта.
    let mask_kind = info.as_ref().and_then(|m| m.i32(5)).unwrap_or(0);
    let mask = if mask_kind == 1 {
        LiveVideoMask::Circle
    } else {
        infer_live_video_mask(base.geom.frame.width, base.geom.frame.height)
    };

    let corner_radius = if mask == LiveVideoMask::Circle {
        0.0
    } else {
        info.as_ref()
            .and_then(|m| m.f64(6).or_else(|| m.f32(6).map(|v| v as f64)))
            .map(clamp_live_video_corner_radius)
            .unwrap_or(0.0)
    };

    // Флажок «Фон» (`f7 background_kind`): 0 — выкл., 1 — вкл. (если `f8` не записан, Keynote рисует серый `#808080`).
    let bg_enabled = match info.as_ref().and_then(|m| m.i32(7)) {
        Some(0) => false,
        Some(_) => true,
        None => info.as_ref().is_some_and(|m| m.has(8)),
    };
    let background = if bg_enabled {
        match info
            .as_ref()
            .and_then(|m| m.msg(8))
            .map(|f| parse_fill(&f, |did| imp.media_from_data_id(did)))
        {
            Some(Fill::None) => None,
            Some(fill) => Some(fill),
            None => Some(Fill::solid(DEFAULT_KEYNOTE_LIVE_VIDEO_BG)),
        }
    } else {
        None
    };

    let (source_name, device_id) = resolve_live_video_source(imp.archive, info.as_ref());

    let lv = LiveVideoObject {
        device_id,
        source_name,
        scale,
        mask,
        corner_radius,
        background,
        stroke: style.stroke,
        description: base.description,
    };

    let mut obj = SlideObject::new(base.geom.frame, ObjectContent::LiveVideo(lv));
    obj.opacity = style.opacity;
    obj.locked = base.locked;
    obj.lock_aspect = mask != LiveVideoMask::Custom;
    obj.shadow = style.shadow;
    obj.reflection = style.reflection;
    obj.flip_horizontal = base.geom.flip_h;
    obj.flip_vertical = base.geom.flip_v;
    if info.as_ref().and_then(|m| m.bool(2)) == Some(true) {
        obj.placeholder = Some(PlaceholderKind::LiveVideo);
    }
    Some(obj)
}

/// Восстановить маску прямоугольного живого видео Keynote по соотношению сторон рамки.
/// Сверено живым Keynote 14.5 (`src_live_video.key`): все 5 прямоугольных масок
/// (`16:9` 460×258.8, `4:3` 400×300, `2:3` 240×360, `Квадрат` 360×360, `Настроить` 520×240)
/// пишутся с `mask_kind = 0`, и только `Круг` (360×360) пишется с `mask_kind = 1`.
fn infer_live_video_mask(width: f64, height: f64) -> LiveVideoMask {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return LiveVideoMask::Ratio16x9;
    }
    let ratio = width / height;
    const TOL: f64 = 0.02;
    if (ratio - 16.0 / 9.0).abs() <= TOL {
        LiveVideoMask::Ratio16x9
    } else if (ratio - 4.0 / 3.0).abs() <= TOL {
        LiveVideoMask::Ratio4x3
    } else if (ratio - 2.0 / 3.0).abs() <= TOL {
        LiveVideoMask::Ratio2x3
    } else if (ratio - 1.0).abs() <= TOL {
        LiveVideoMask::Square
    } else {
        LiveVideoMask::Custom
    }
}

/// Найти `KN.LiveVideoSource` (тип 184) по `source_id` (`TSP.UUID` в `f100.f1`) через
/// `PackageMetadata.uuid_to_id`, либо (если `f1` не задан) взять `default_source` из `KN.ThemeArchive.f9`.
fn resolve_live_video_source(
    archive: &KeynoteArchive,
    info: Option<&ProtoMsg>,
) -> (Option<String>, Option<String>) {
    let source_obj = if info.is_some_and(|m| m.has(1)) {
        info.and_then(|m| m.msg(1))
            .and_then(|u| super::formula::parse_uuid(&u))
            .and_then(|uuid| archive.uuid_to_id.get(&uuid).copied())
            .and_then(|id| archive.get(id))
            .filter(|o| o.msg_type == KN_LIVE_VIDEO_SOURCE)
    } else {
        archive
            .first_of_type(KN_THEME)
            .and_then(|theme| theme.msg.ref_id(9))
            .and_then(|col_id| archive.get(col_id))
            .filter(|o| o.msg_type == KN_LIVE_VIDEO_SOURCE_COLLECTION)
            .and_then(|col| col.msg.ref_id(2))
            .and_then(|def_id| archive.get(def_id))
            .filter(|o| o.msg_type == KN_LIVE_VIDEO_SOURCE)
    };

    let Some(src) = source_obj else {
        return (None, None);
    };

    let is_default = src.msg.bool(8).unwrap_or(false);
    let source_name = if is_default {
        None
    } else {
        src.msg
            .str(1)
            .map(|s| s.replace('\u{00a0}', " "))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(|s| clamp_utf8(&s, 200))
    };

    let device_id = src.msg.msg(2).and_then(|dev| {
        let s = dev.str(1)?.trim();
        (!s.is_empty()).then(|| clamp_utf8(s, 256))
    });

    (source_name, device_id)
}

fn clamp_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}
