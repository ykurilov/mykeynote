//! Импорт переходов слайдов (`KN.TransitionArchive`) и сборок объектов
//! (`KN.BuildArchive` + `KN.BuildChunkArchive`) из Keynote (`.key`).
//!
//! Переход и в Keynote (`SlideArchive[i].transition`), и в MyKeynote (`Slide::transition`)
//! хранится на слайде, с которого уходим: играет при смене слайда `i` следующим.

use std::collections::{HashMap, HashSet};

use mk_model::{
    Acceleration, Build, BuildDelivery, BuildEffect, BuildId, BuildPhase, BuildTrigger, Color,
    Direction, Emphasis, LineDrawDirection, ObjectContent, ObjectId, ParagraphRange, PathPoint,
    RevolveCorner, SlideObject, SwooshFrom, TextAnimation, TextOrder, TextUnit, Transition,
    TransitionEffect, TransitionTrigger, ZoomMotion, GALLERY_TRANSITION_DEFAULT_MS,
};

use super::gallery::gallery_transition;
use super::import::Importer;
use super::style::parse_color;
use super::wire::ProtoMsg;

/// Максимум сборок на одном слайде.
const MAX_SLIDE_BUILDS: usize = 500;
/// Максимум записей порядка сборок (`BuildChunkArchive`), разбираемых на одном слайде.
const MAX_SLIDE_BUILD_CHUNKS: usize = 2_000;
/// Максимум точек пути действия перемещения.
const MAX_MOTION_PATH_POINTS: usize = 512;
/// Предел длительности и задержки анимации (10 минут в мс).
const MAX_ANIM_MS: f64 = 600_000.0;

/// Разобрать исходящий переход слайда из `KN.SlideArchive.transition` (поле 4).
pub(crate) fn parse_slide_transition(
    imp: &mut Importer<'_>,
    slide_msg: &ProtoMsg,
) -> Option<Transition> {
    let trans = slide_msg.msg(4)?;
    let attrs = trans.msg(2)?;
    let anim = attrs.msg(8);

    let raw_effect = anim
        .as_ref()
        .and_then(|a| a.str(2))
        .or_else(|| attrs.str(2))
        .unwrap_or("")
        .trim();
    if raw_effect.is_empty() || raw_effect.eq_ignore_ascii_case("none") {
        return None;
    }

    let dir_code = anim
        .as_ref()
        .and_then(|a| a.u32(4))
        .or_else(|| attrs.u32(4))
        .unwrap_or(0);
    let color = anim
        .as_ref()
        .and_then(|a| a.msg(7))
        .or_else(|| attrs.msg(7))
        .and_then(|c| parse_color(&c));

    let fade_unmatched = attrs.bool(13).unwrap_or(true);
    let matching = match attrs.u32(16).unwrap_or(1) {
        2 => TextUnit::Word,
        3 => TextUnit::Character,
        _ => TextUnit::Object,
    };

    // «Отскок» у «Куба», «Зеркально» и «Масштаба» — поле 12 атрибутов (замер K97 Keynote 14).
    let bounce = attrs.bool(12);
    let mut effect = map_transition_effect(imp, raw_effect, dir_code, color, fade_unmatched, matching, bounce);
    // «Наклон» у «Кручения» — поле 9 атрибутов, float 1–10 (замер K107 Keynote 14); без поля — 3,3.
    if let (TransitionEffect::Twist { tilt, .. }, Some(v)) = (&mut effect, attrs.f32(9)) {
        let (lo, hi) = mk_model::TWIST_TILT_RANGE;
        if v.is_finite() {
            *tilt = ((f64::from(v) * 10.0).round() / 10.0).clamp(lo, hi);
        }
    }

    let duration_s = anim
        .as_ref()
        .and_then(|a| a.f64(3))
        .or_else(|| attrs.f64(3))
        .unwrap_or(1.0);
    let duration_ms = secs_to_ms(duration_s).filter(|&d| d > 0).unwrap_or(1000);

    let is_automatic = anim
        .as_ref()
        .and_then(|a| a.bool(6))
        .or_else(|| attrs.bool(6))
        .unwrap_or(false);
    let delay_s = anim
        .as_ref()
        .and_then(|a| a.f64(5))
        .or_else(|| attrs.f32(5).map(|v| v as f64))
        .unwrap_or(0.0);
    let trigger = if is_automatic {
        TransitionTrigger::Automatic { delay_ms: secs_to_ms(delay_s).unwrap_or(0) }
    } else {
        TransitionTrigger::OnClick
    };

    Some(Transition { effect, duration_ms, trigger })
}

/// Разобрать сборки объектов (`KN.BuildArchive` + `KN.BuildChunkArchive`) одного слайда
/// в порядке воспроизведения Keynote (включая автостарт медиа первой строкой «После перехода»).
pub(crate) fn import_slide_builds(
    imp: &mut Importer<'_>,
    slide_msg: &ProtoMsg,
    id_map: &HashMap<u64, ObjectId>,
    objects: &mut [SlideObject],
) -> Vec<Build> {
    let build_refs = slide_msg.repeated_ref_ids(2);
    let chunk_refs = slide_msg.repeated_ref_ids(43);
    let inline_chunks = slide_msg.repeated_msg(3);

    // Собираем упорядоченный список шагов `(build_id, chunk_msg)`.
    // Сначала современные `buildChunks` (поле 43), затем устаревшие встроенные
    // `buildChunkArchives` (поле 3), и в крайнем случае — напрямую `builds` (поле 2).
    enum ChunkEntry<'a> {
        Ref(u64),
        Inline(ProtoMsg),
        BuildOnly(u64),
        _Marker(std::marker::PhantomData<&'a ()>),
    }

    let mut entries: Vec<ChunkEntry<'_>> = Vec::new();
    let mut chunk_limit_hit = false;

    if !chunk_refs.is_empty() {
        let mut seen_chunks = HashSet::new();
        for cid in chunk_refs {
            if entries.len() >= MAX_SLIDE_BUILD_CHUNKS {
                chunk_limit_hit = true;
                break;
            }
            if seen_chunks.insert(cid) {
                entries.push(ChunkEntry::Ref(cid));
            }
        }
    } else if !inline_chunks.is_empty() {
        for ch in inline_chunks {
            if entries.len() >= MAX_SLIDE_BUILD_CHUNKS {
                chunk_limit_hit = true;
                break;
            }
            entries.push(ChunkEntry::Inline(ch));
        }
    } else {
        for bid in &build_refs {
            if entries.len() >= MAX_SLIDE_BUILD_CHUNKS {
                chunk_limit_hit = true;
                break;
            }
            entries.push(ChunkEntry::BuildOnly(*bid));
        }
    }

    if chunk_limit_hit {
        imp.skip("превышен предел числа шагов анимации на слайде — часть не перенесена");
    }

    let mut out = Vec::new();
    let mut seen_slide_builds: HashSet<u64> = HashSet::new();
    let mut refused_builds: HashSet<u64> = HashSet::new();
    let mut last_build_id: Option<u64> = None;
    let mut interleaved_reported = false;

    for entry in entries {
        if !imp.claim_build_chunk() {
            break;
        }
        if out.len() >= MAX_SLIDE_BUILDS {
            imp.skip("превышен предел числа анимаций на слайде — часть не перенесена");
            break;
        }

        let (build_id, chunk_override): (u64, Option<ChunkTiming>) = match entry {
            ChunkEntry::Ref(cid) => {
                let Some(chunk_obj) = imp.archive.get(cid) else { continue };
                let Some(bid) = chunk_obj.msg.ref_id(1) else { continue };
                (bid, Some(parse_chunk_timing(&chunk_obj.msg)))
            }
            ChunkEntry::Inline(ch) => {
                let Some(bid) = ch.ref_id(1) else { continue };
                (bid, Some(parse_chunk_timing(&ch)))
            }
            ChunkEntry::BuildOnly(bid) => (bid, None),
            ChunkEntry::_Marker(_) => continue,
        };

        // Несколько подряд идущих чанков одной сборки (например, по пунктам/строкам/сериям)
        // в модели MyKeynote представлены одной записью `Build` с соответствующим `delivery`.
        // Исключение — галерея: каждая смена кадра в «Порядке сборок» своя строка.
        let gallery_step = imp.archive.get(build_id).is_some_and(|b| is_gallery_frame_build(&b.msg));
        let repeat = !seen_slide_builds.insert(build_id);
        if repeat && !gallery_step {
            if last_build_id != Some(build_id) && !interleaved_reported {
                interleaved_reported = true;
                imp.skip("чередующийся порядок шагов составной анимации упрощён");
            }
            continue;
        }
        last_build_id = Some(build_id);

        if refused_builds.contains(&build_id) {
            continue;
        }
        if !repeat && !imp.claim_build(build_id) {
            refused_builds.insert(build_id);
            continue;
        }

        let Some(build_obj) = imp.archive.get(build_id) else {
            continue;
        };
        if let Some(mut build) = parse_build(imp, &build_obj.msg, chunk_override, id_map, objects) {
            // Первая автоматическая сборка слайда в Keynote всегда «После перехода» (`AfterPrevious`).
            if out.is_empty() && matches!(build.trigger, BuildTrigger::WithPrevious) {
                build.trigger = BuildTrigger::AfterPrevious {
                    delay_ms: chunk_override.map_or(0, |c| c.delay_ms),
                };
            }
            out.push(build);
        }
    }

    add_legacy_movie_autoplay(imp, id_map, objects, &mut out);
    // Число смен кадров у галереи — по числу кадров, как в Keynote 14.5.
    for obj in objects.iter() {
        if let ObjectContent::Gallery(g) = &obj.content {
            mk_model::sync_gallery_builds(&mut out, &obj.id, g);
        }
    }
    out
}

/// Сборка смены кадра «Галереи изображений» (`Content` + `apple:gallery-*`).
fn is_gallery_frame_build(build_msg: &ProtoMsg) -> bool {
    build_msg
        .msg(4)
        .and_then(|attrs| attrs.msg(18))
        .and_then(|anim| anim.str(2).map(|e| e.trim().to_ascii_lowercase().starts_with("apple:gallery-")))
        .unwrap_or(false)
}

/// Смена кадра галереи → сборка «Действие» с эффектом галереи. Эффект смены кадра у Keynote
/// общий для всей галереи: его задаёт первая встреченная сборка. `None` — цель не галерея.
fn gallery_frame_build(
    chunk: Option<ChunkTiming>,
    anim: &ProtoMsg,
    attrs: &ProtoMsg,
    object_id: &ObjectId,
    objects: &mut [SlideObject],
) -> Option<Build> {
    let duration_ms = anim.f64(3).and_then(secs_to_ms).unwrap_or(GALLERY_TRANSITION_DEFAULT_MS);
    let transition = gallery_transition(anim.str(2)?, duration_ms, anim.u32(4).unwrap_or(0), attrs.f64(35))?;
    let ObjectContent::Gallery(g) = &mut find_object_mut(objects, object_id)?.content else {
        return None;
    };
    if g.transition.is_none() {
        g.transition = transition;
    }
    Some(Build {
        id: BuildId::random(),
        object: object_id.clone(),
        phase: BuildPhase::Action,
        effect: mk_model::gallery_build_effect(&g.transition),
        trigger: resolve_trigger(chunk, Some(anim), attrs),
        duration_ms: g.transition.duration_ms(),
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    })
}

#[derive(Clone, Copy)]
struct ChunkTiming {
    delay_ms: u32,
    duration_ms: Option<u32>,
    automatic: bool,
    /// `true` (`kKNBuildChunkReferentPreviousEnd = 1`) — после предыдущей;
    /// `false` (`kKNBuildChunkReferentPreviousStart = 0`) — вместе с предыдущей.
    after_previous: bool,
}

fn parse_chunk_timing(ch: &ProtoMsg) -> ChunkTiming {
    let delay_ms = ch.f64(3).and_then(secs_to_ms).unwrap_or(0);
    let duration_ms = ch.f64(4).and_then(secs_to_ms).filter(|&d| d > 0);
    let automatic = ch.bool(5).unwrap_or(false);
    let after_previous = ch.bool(6).unwrap_or(true);
    ChunkTiming { delay_ms, duration_ms, automatic, after_previous }
}

fn parse_build(
    imp: &mut Importer<'_>,
    build_msg: &ProtoMsg,
    chunk: Option<ChunkTiming>,
    id_map: &HashMap<u64, ObjectId>,
    objects: &mut [SlideObject],
) -> Option<Build> {
    let Some(drawable_kn_id) = build_msg.ref_id(1) else {
        imp.skip("анимация без целевого объекта пропущена");
        return None;
    };
    let Some(object_id) = id_map.get(&drawable_kn_id).cloned() else {
        imp.skip("анимация неперенесённого объекта пропущена");
        return None;
    };

    let attrs = build_msg.msg(4)?;
    let anim = attrs.msg(18);

    let raw_type = anim
        .as_ref()
        .and_then(|a| a.str(1))
        .or_else(|| attrs.str(1))
        .unwrap_or("")
        .trim();
    let raw_effect = anim
        .as_ref()
        .and_then(|a| a.str(2))
        .or_else(|| attrs.str(2))
        .unwrap_or("")
        .trim();
    if raw_effect.is_empty() || raw_effect.eq_ignore_ascii_case("none") {
        return None;
    }

    let low_type = raw_type.to_ascii_lowercase();
    let low_effect = raw_effect.to_ascii_lowercase();

    // В Keynote 14+ веб-видео автоматически получает сборку `apple:web-video-start`
    // (или `apple:web-video-stop`). В MyKeynote поведение воспроизведения веб-видео
    // хранится флагом `WebVideoObject::load_on_click`, а не отдельной сборкой `Build`.
    let is_web_video_build = matches!(
        low_effect.as_str(),
        "apple:web-video-start"
            | "apple:web-video-stop"
            | "apple:start-web-video"
            | "apple:stop-web-video"
            | "web-video-start"
            | "web-video-stop"
    );
    if is_web_video_build {
        if let Some(target) = find_object_mut(objects, &object_id) {
            if let ObjectContent::WebVideo(wv) = &mut target.content {
                let is_stop = low_effect.contains("stop") || low_type == "out";
                if !is_stop {
                    let trigger = resolve_trigger(chunk, anim.as_ref(), &attrs);
                    wv.load_on_click = matches!(trigger, BuildTrigger::OnClick);
                }
                return None;
            }
        }
    }

    if low_type == "content" && low_effect.starts_with("apple:gallery-") {
        if let Some(build) = anim.as_ref().and_then(|a| gallery_frame_build(chunk, a, &attrs, &object_id, objects)) {
            return Some(build);
        }
    }

    let target_obj = find_object(objects, &object_id);

    // Медиа-сборки («Начать/Остановить фильм», «Запустить/Остановить аудио»).
    if let Some((phase, effect)) = map_media_build(&low_type, &low_effect, target_obj) {
        let trigger = resolve_trigger(chunk, anim.as_ref(), &attrs);
        return Some(Build {
            id: BuildId::random(),
            object: object_id,
            phase,
            effect,
            trigger,
            duration_ms: 0,
            delivery: BuildDelivery::AllAtOnce,
            range: None,
            text_animation: None,
        });
    }

    let phase = match low_type.as_str() {
        "in" => BuildPhase::In,
        "out" => BuildPhase::Out,
        "action" => BuildPhase::Action,
        "content" => {
            imp.skip("анимация воспроизведения медиа не перенесена");
            return None;
        }
        _ => {
            if low_effect.starts_with("apple:action-") {
                BuildPhase::Action
            } else {
                BuildPhase::In
            }
        }
    };

    let dir_code = anim
        .as_ref()
        .and_then(|a| a.u32(4))
        .or_else(|| attrs.u32(3))
        .unwrap_or(0);

    let effect = match phase {
        BuildPhase::In | BuildPhase::Out => map_in_out_effect(imp, raw_effect, dir_code, &attrs),
        BuildPhase::Action => map_action_effect(imp, raw_effect, &attrs)?,
    };

    let anim_dur_ms = anim
        .as_ref()
        .and_then(|a| a.f64(3))
        .or_else(|| attrs.f64(8))
        .or_else(|| build_msg.f64(3))
        .and_then(secs_to_ms)
        .filter(|&d| d > 0);
    let duration_ms = chunk
        .and_then(|c| c.duration_ms)
        .or(anim_dur_ms)
        .unwrap_or_else(|| effect.keynote_default_ms().unwrap_or(1000));

    let trigger = resolve_trigger(chunk, anim.as_ref(), &attrs);
    let raw_delivery = build_msg.str(2).unwrap_or("");
    let mut delivery = if phase == BuildPhase::Action {
        BuildDelivery::AllAtOnce
    } else {
        map_delivery(raw_delivery)
    };

    // Подача должна соответствовать типу объекта (как в модели MyKeynote).
    if let Some(obj) = target_obj {
        let valid = match &obj.content {
            ObjectContent::Table(_) => delivery == BuildDelivery::AllAtOnce || delivery.is_by_table(),
            ObjectContent::Chart(_) => delivery == BuildDelivery::AllAtOnce || delivery.is_by_chart(),
            ObjectContent::Text(_) | ObjectContent::Shape(_) => {
                delivery == BuildDelivery::AllAtOnce || delivery.is_by_paragraph()
            }
            _ => delivery == BuildDelivery::AllAtOnce,
        };
        if !valid {
            delivery = BuildDelivery::AllAtOnce;
        }
    }

    // Диапазон шагов (`startOffset` = 27, `endOffset` = 28 — в Keynote нумерация с 0).
    let range = if phase == BuildPhase::Action || delivery == BuildDelivery::AllAtOnce {
        None
    } else {
        parse_delivery_range(&attrs, delivery, phase, &effect, target_obj)
    };

    // Подача текста по словам / буквам (`custom_textDelivery` = 20).
    let text_animation = if phase == BuildPhase::Action || !effect.has_text_animation_choice() {
        None
    } else {
        match attrs.u32(20).unwrap_or(1) {
            2 => Some(TextAnimation { unit: TextUnit::Word, delay_ms: None }),
            3 => Some(TextAnimation { unit: TextUnit::Character, delay_ms: None }),
            _ => None,
        }
    };

    let mut build = Build {
        id: BuildId::random(),
        object: object_id,
        phase,
        effect,
        trigger,
        duration_ms,
        delivery,
        range,
        text_animation,
    };

    if let Some(ObjectContent::Chart(chart)) = target_obj.map(|o| &o.content) {
        build.fit_chart(chart);
    }

    Some(build)
}

fn parse_delivery_range(
    attrs: &ProtoMsg,
    delivery: BuildDelivery,
    phase: BuildPhase,
    effect: &BuildEffect,
    target_obj: Option<&SlideObject>,
) -> Option<ParagraphRange> {
    let start_opt = attrs.u32(27);
    let end_opt = attrs.u32(28);
    if start_opt.is_none() && end_opt.is_none() {
        return None;
    }

    let total_steps = target_obj.map(|obj| {
        let probe = Build {
            id: BuildId::from("probe"),
            object: obj.id.clone(),
            phase,
            effect: effect.clone(),
            trigger: BuildTrigger::OnClick,
            duration_ms: 1000,
            delivery,
            range: None,
            text_animation: None,
        };
        match &obj.content {
            ObjectContent::Table(t) => probe.table_steps(t).len() as u32,
            ObjectContent::Chart(c) => probe.chart_steps(c).len() as u32,
            _ => obj.text_content().map(|t| probe.paragraph_steps(t).len() as u32).unwrap_or(0),
        }
    });

    let start0 = start_opt.unwrap_or(0);
    let first = start0.saturating_add(1);
    let last = match end_opt {
        Some(end0) => end0.saturating_add(1),
        None => {
            if start0 == 0 {
                // Только `startOffset = 0` без `endOffset` означает «весь диапазон».
                return None;
            }
            total_steps.filter(|&n| n >= first)?
        }
    };
    if last < first {
        return None;
    }
    if let Some(total) = total_steps {
        if total > 0 && first == 1 && last >= total {
            return None;
        }
    }
    Some(ParagraphRange { first, last })
}

fn map_direction(code: u32, default: Direction) -> Direction {
    match code {
        11 => Direction::Right, // Left to Right
        12 => Direction::Left,  // Right to Left
        13 => Direction::Down,  // Top to Bottom
        14 => Direction::Up,    // Bottom to Top
        _ => default,
    }
}

/// Угол «Вращения»: коды углов в файлах Keynote ещё не сняты, коды сторон — как у старых
/// файлов (ближайший угол); без кода — «Сверху слева», как у Keynote 14 (K102).
fn map_revolve_corner(code: u32) -> RevolveCorner {
    match map_direction(code, Direction::Left) {
        Direction::Left => RevolveCorner::TopLeft,
        Direction::Right => RevolveCorner::TopRight,
        Direction::Up => RevolveCorner::BottomLeft,
        Direction::Down => RevolveCorner::BottomRight,
    }
}

/// Коды направления «Со свистом» (K109C): «По центру» — 114, «Справа» — 12; без кода — «Слева», как у Keynote 14 (K109).
const SWOOSH_CENTER: u32 = 114;
const SWOOSH_RIGHT: u32 = 12;

/// Откуда летит слайд «Со свистом»; `None` — код незнаком.
fn map_swoosh_from(code: u32) -> Option<SwooshFrom> {
    match code {
        0 => Some(SwooshFrom::Left),
        SWOOSH_CENTER => Some(SwooshFrom::Center),
        SWOOSH_RIGHT => Some(SwooshFrom::Right),
        _ => None,
    }
}

/// Коды направления «Внутрь» и «Наружу» у «Диафрагмы» и «Масштаба», «Вниз» у «Масштаба» (K97).
/// Без кода «Диафрагма» — наружу, «Масштаб» — вверх.
const IRIS_IN: u32 = 41;
const ZOOM_IN: u32 = 41;
const ZOOM_OUT: u32 = 42;
const ZOOM_DOWN: u32 = 44;

fn map_zoom_motion(code: u32) -> ZoomMotion {
    match code {
        ZOOM_DOWN => ZoomMotion::Down,
        ZOOM_IN => ZoomMotion::In,
        ZOOM_OUT => ZoomMotion::Out,
        _ => ZoomMotion::Up,
    }
}

fn map_acceleration(code: u32) -> Acceleration {
    match code {
        0 => Acceleration::None,
        1 => Acceleration::EaseIn,
        2 => Acceleration::EaseOut,
        _ => Acceleration::EaseInOut,
    }
}

fn map_transition_effect(
    imp: &mut Importer<'_>,
    raw: &str,
    dir_code: u32,
    color: Option<Color>,
    fade_unmatched: bool,
    matching: TextUnit,
    bounce: Option<bool>,
) -> TransitionEffect {
    let key = raw.trim().to_ascii_lowercase();
    match key.as_str() {
        "apple:dissolve"
        | "apple:dissolve-transition"
        | "com.apple.iwork.keynote.bltdissolve" => TransitionEffect::Dissolve,
        "apple:push" | "com.apple.iwork.keynote.bltpush" => {
            TransitionEffect::Push { direction: map_direction(dir_code, Direction::Left) }
        }
        "apple:slide"
        | "apple:move-in"
        | "apple:move in"
        | "com.apple.iwork.keynote.bltmovein" => {
            TransitionEffect::MoveIn { direction: map_direction(dir_code, Direction::Left) }
        }
        "apple:reveal" | "com.apple.iwork.keynote.bltreveal" => {
            TransitionEffect::Reveal { direction: map_direction(dir_code, Direction::Left) }
        }
        "apple:wipe" | "com.apple.iwork.keynote.bltwipe" => {
            TransitionEffect::Wipe { direction: map_direction(dir_code, Direction::Right) }
        }
        "com.apple.iwork.keynote.bltfadethrucolor"
        | "apple:fade-through-color"
        | "apple:fade-thru-color" => {
            TransitionEffect::FadeThroughColor { color: color.unwrap_or(Color::BLACK) }
        }
        "apple:zoom" | "apple:scale" | "apple:object-zoom" => {
            TransitionEffect::Zoom { motion: map_zoom_motion(dir_code), bounce: bounce.unwrap_or(false) }
        }
        "apple:3d-cube" | "apple:cube" | "com.apple.iwork.keynote.bltcube" => {
            TransitionEffect::Cube { direction: map_direction(dir_code, Direction::Left), bounce: bounce.unwrap_or(true) }
        }
        "apple:flip" | "apple:3d-flip" | "apple:revolve" | "com.apple.iwork.keynote.bltflip" => {
            TransitionEffect::Flip { direction: map_direction(dir_code, Direction::Left), bounce: bounce.unwrap_or(true) }
        }
        "apple:wipe-iris" | "apple:iris" | "com.apple.iwork.keynote.bltiris" => {
            TransitionEffect::Iris { inward: dir_code == IRIS_IN }
        }
        "apple:swing" | "apple:swing-transition" => TransitionEffect::Swing,
        "com.apple.iwork.keynote.bltrevolve" => {
            TransitionEffect::Revolve { direction: map_revolve_corner(dir_code) }
        }
        "apple:fall" => TransitionEffect::Fall,
        // Коды Keynote 14 сверены на файле K109; без поля 4 — направление Keynote по умолчанию.
        "com.apple.iwork.keynote.bltrevolvingdoor" | "apple:revolving-door" => TransitionEffect::RevolvingDoor {
            direction: if dir_code == 11 { Direction::Right } else { Direction::Left },
            bounce: bounce.unwrap_or(true),
        },
        "com.apple.iwork.keynote.bukflop" | "apple:flop" => TransitionEffect::Flop { direction: map_direction(dir_code, Direction::Down) },
        "com.apple.iwork.keynote.bltreflection" | "apple:reflection" => TransitionEffect::Reflection {
            direction: if dir_code == 12 { Direction::Right } else { Direction::Left },
        },
        "com.apple.iwork.keynote.bltswoosh" | "apple:swoosh" => {
            let direction = map_swoosh_from(dir_code).unwrap_or_else(|| {
                imp.skip("переход «Со свистом»: направление из файла не распознано, взято «Слева»");
                SwooshFrom::Left
            });
            TransitionEffect::Swoosh { direction }
        }
        // Коды Keynote 14.5 сверены на живых .key-файлах (`kn_mosaic_saved.key`, `kn_cplanes_saved.key`):
        // без поля 4 — направление по умолчанию в Keynote 14.5 («Справа налево» у Мозаики, «Слева направо» у Цветовых плоскостей).
        "com.apple.iwork.keynote.bltmosaicflip" | "apple:mosaic" => {
            TransitionEffect::Mosaic { direction: map_direction(dir_code, Direction::Left) }
        }
        "com.apple.iwork.keynote.klncolorplanes" | "apple:color-planes" | "apple:color planes" => {
            TransitionEffect::ColorPlanes { direction: map_direction(dir_code, Direction::Right) }
        }
        "apple:drop" => TransitionEffect::Drop,
        "apple:twirl" | "com.apple.iwork.keynote.blttwirl" => TransitionEffect::Twirl,
        "apple:switch" | "com.apple.iwork.keynote.bltswitch" => TransitionEffect::Switch,
        "apple:swap" | "com.apple.iwork.keynote.bltswap" => TransitionEffect::Swap,
        // Коды Keynote для четырёх переходов K101 сняты по названиям, файлов Keynote с ними ещё не было.
        "apple:clothesline" | "apple:clothes-line" => {
            TransitionEffect::Clothesline { direction: if map_direction(dir_code, Direction::Left) == Direction::Right { Direction::Right } else { Direction::Left } }
        }
        "apple:droplet" | "apple:drop-let" => TransitionEffect::Droplet,
        "apple:confetti" => TransitionEffect::Confetti { gravity: false },
        "apple:grid" => TransitionEffect::Grid { direction: map_direction(dir_code, Direction::Right) },
        // Коды Keynote 14 сверены на файле K107: BLTBlinds, BUKTwist, apple:doorway, apple:pageflip.
        "apple:blinds" | "com.apple.iwork.keynote.bltblinds" => TransitionEffect::Blinds { direction: map_direction(dir_code, Direction::Left) },
        "com.apple.iwork.keynote.buktwist" | "apple:twist" => TransitionEffect::Twist {
            direction: if map_direction(dir_code, Direction::Right) == Direction::Left { Direction::Left } else { Direction::Right },
            tilt: mk_model::TWIST_TILT_DEFAULT,
        },
        "apple:doorway" | "apple:doors" => TransitionEffect::Doors,
        "apple:page-flip" | "apple:pageflip" | "apple:page flip" => TransitionEffect::PageFlip { direction: map_direction(dir_code, Direction::Left) },
        "apple:fade-and-move" | "apple:fade and move" => {
            TransitionEffect::FadeAndMove { direction: map_direction(dir_code, Direction::Left) }
        }
        "apple:magic-move"
        | "apple:magic-move-implied-motion-path"
        | "com.apple.iwork.keynote.bltmagicmove" => {
            TransitionEffect::MagicMove { fade_unmatched, matching }
        }
        _ => {
            imp.skip(&format!("переход слайда «{raw}» заменён растворением"));
            TransitionEffect::Dissolve
        }
    }
}

fn map_in_out_effect(
    imp: &mut Importer<'_>,
    raw: &str,
    dir_code: u32,
    attrs: &ProtoMsg,
) -> BuildEffect {
    let key = raw.trim().to_ascii_lowercase();
    match key.as_str() {
        "apple:bc-appear"
        | "apple:appear"
        | "apple:disappear"
        | "apple:bc-disappear"
        | "com.apple.iwork.keynote.bltappear" => BuildEffect::Appear,
        "apple:dissolve"
        | "apple:dissolve character"
        | "apple:dissolve-build"
        | "com.apple.iwork.keynote.bltdissolve" => BuildEffect::Dissolve,
        "apple:move in character"
        | "apple:move out character"
        | "apple:move-in"
        | "apple:move in"
        | "apple:move-out"
        | "apple:move out"
        | "apple:slide"
        | "com.apple.iwork.keynote.bltmovein" => {
            // «Отскок» — поле 19 атрибутов сборки (K97); без поля включён, как в Keynote.
            BuildEffect::MoveIn { direction: map_direction(dir_code, Direction::Right), bounce: attrs.bool(19).unwrap_or(true) }
        }
        "apple:wipe" | "com.apple.iwork.keynote.bltwipe" => {
            BuildEffect::Wipe { direction: map_direction(dir_code, Direction::Right) }
        }
        "apple:scale" | "apple:scale-build" | "com.apple.iwork.keynote.bltscale" => {
            BuildEffect::Scale
        }
        "apple:expand" | "apple:pop" => BuildEffect::Expand,
        "apple:drop" | "apple:gravity" => BuildEffect::Drop,
        "apple:twirl" | "apple:twirl-and-scale" => BuildEffect::Twirl,
        "apple:fade-and-scale" | "apple:fade and scale" => BuildEffect::FadeAndScale,
        "apple:wipe-iris" | "apple:iris" => BuildEffect::Iris,
        "apple:pivot" => BuildEffect::Pivot,
        "apple:blur" | "apple:diffuse" => BuildEffect::Blur,
        "apple:bounce" | "apple:bounce-in" | "apple:bounce in" => BuildEffect::BounceIn,
        "apple:fade-and-move" | "apple:fade and move" => {
            BuildEffect::FadeAndMove { direction: map_direction(dir_code, Direction::Right) }
        }
        "apple:spin" | "apple:3d-spin" | "apple:flip" => BuildEffect::Spin,
        "apple:skid" => BuildEffect::Skid { direction: map_direction(dir_code, Direction::Right) },
        "apple:compress" => BuildEffect::Compress,
        "apple:squish" => BuildEffect::Squish,
        "apple:flash" | "apple:flash-bulbs" => BuildEffect::Flash,
        "apple:drift-and-scale" | "apple:drift and scale" => {
            BuildEffect::DriftAndScale { direction: map_direction(dir_code, Direction::Right) }
        }
        "apple:fly-in" | "apple:fly in" | "apple:fly-out" | "apple:fly out" => {
            BuildEffect::FlyIn { direction: map_direction(dir_code, Direction::Right) }
        }
        "apple:swoosh" => {
            BuildEffect::Swoosh { direction: map_direction(dir_code, Direction::Right) }
        }
        "apple:scale-big" | "apple:scale big" => BuildEffect::ScaleBig,
        "apple:orbital" | "apple:orbit" => BuildEffect::Orbital,
        "apple:drift" => {
            BuildEffect::Drift { direction: map_direction(dir_code, Direction::Right) }
        }
        "apple:keyboard" | "apple:typewriter" => {
            let order = if attrs.u32(21) == Some(2) {
                TextOrder::Backward
            } else {
                TextOrder::Forward
            };
            let cursor = attrs.bool(36).unwrap_or(true);
            BuildEffect::Keyboard { order, cursor }
        }
        "apple:shimmer" => BuildEffect::Shimmer,
        "apple:sparkle" => {
            BuildEffect::Sparkle { direction: map_direction(dir_code, Direction::Right) }
        }
        // «Прорисовка линии» (замер Keynote 14.5 03.12: `kn_linedraw.key`):
        // для линий — `com.apple.iWork.Keynote.LineDrawForLine` с полем 30 (`includeEndpoints`, по умолчанию true),
        // для фигур — `com.apple.iWork.Keynote.LineDraw`, для iPad-рисунков — `LineDrawForDrawing`.
        "com.apple.iwork.keynote.linedraw"
        | "com.apple.iwork.keynote.linedrawforline"
        | "com.apple.iwork.keynote.linedrawfordrawing"
        | "apple:line-draw" => {
            let is_line_variant = key.ends_with("forline");
            let direction = map_line_draw_direction(dir_code, is_line_variant);
            let include_endpoints = attrs.bool(30).unwrap_or(true);
            let acceleration = map_acceleration(attrs.u32(13).unwrap_or(3));
            BuildEffect::LineDraw { direction, include_endpoints, acceleration }
        }
        _ => {
            imp.skip(&format!("эффект анимации «{raw}» заменён растворением"));
            BuildEffect::Dissolve
        }
    }
}

/// Направление «Прорисовки линии» по коду `KNAnimationDirection` Keynote 14.5.
fn map_line_draw_direction(code: u32, for_line: bool) -> LineDrawDirection {
    match code {
        11 => LineDrawDirection::StartToEnd,
        12 => LineDrawDirection::EndToStart,
        31 => LineDrawDirection::Clockwise,
        32 => LineDrawDirection::CounterClockwise,
        41 | 42 => LineDrawDirection::FromCenter,
        _ => {
            if for_line {
                LineDrawDirection::StartToEnd
            } else {
                LineDrawDirection::Clockwise
            }
        }
    }
}

fn map_action_effect(
    imp: &mut Importer<'_>,
    raw: &str,
    attrs: &ProtoMsg,
) -> Option<BuildEffect> {
    let key = raw.trim().to_ascii_lowercase();
    let acceleration = map_acceleration(attrs.u32(13).unwrap_or(3));
    match key.as_str() {
        "apple:action-motion-path" | "apple:move" => {
            let ps = attrs.msg(22)?;
            let (points, has_curves) = parse_motion_path(&ps);
            if points.is_empty() {
                imp.skip("действие перемещения без пути не перенесено");
                return None;
            }
            let curved = attrs.u32(14) == Some(1) || has_curves;
            let align_to_path = attrs.bool(37).unwrap_or(false);
            Some(BuildEffect::Move { points, curved, align_to_path, acceleration })
        }
        "apple:action-rotation" | "apple:rotate" => {
            let angle = attrs
                .f64(9)
                .filter(|v| v.is_finite())
                .unwrap_or(90.0)
                .clamp(-36_000.0, 36_000.0);
            let degrees = match attrs.u32(10) {
                Some(31) => angle.abs(),  // kClockwise
                Some(32) => -angle.abs(), // kCounterclockwise
                _ => angle,
            };
            Some(BuildEffect::Rotate { degrees, acceleration })
        }
        "apple:action-scale" | "apple:scale" => {
            let ratio = attrs
                .f64(11)
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(1.5);
            let percent = (ratio * 100.0).clamp(1.0, 10_000.0);
            Some(BuildEffect::Resize { percent, acceleration })
        }
        "apple:action-opacity" | "apple:opacity" => {
            let pct = attrs
                .f64(12)
                .filter(|v| v.is_finite())
                .unwrap_or(50.0);
            let opacity = (pct / 100.0).clamp(0.0, 1.0);
            Some(BuildEffect::Opacity { opacity, acceleration })
        }
        "apple:action-blink" | "apple:blink" => Some(BuildEffect::Emphasis { kind: Emphasis::Blink }),
        "apple:action-bounce" | "apple:bounce" => {
            Some(BuildEffect::Emphasis { kind: Emphasis::Bounce })
        }
        "apple:action-flip" | "apple:flip" => Some(BuildEffect::Emphasis { kind: Emphasis::Flip }),
        "apple:action-jiggle" | "apple:jiggle" => {
            Some(BuildEffect::Emphasis { kind: Emphasis::Jiggle })
        }
        "apple:action-pop" | "apple:pop" => Some(BuildEffect::Emphasis { kind: Emphasis::Pop }),
        "apple:action-pulse" | "apple:pulse" => {
            Some(BuildEffect::Emphasis { kind: Emphasis::Pulse })
        }
        _ => {
            imp.skip(&format!("действие «{raw}» не перенесено"));
            None
        }
    }
}

fn map_delivery(raw: &str) -> BuildDelivery {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "all at once" | "default" => BuildDelivery::AllAtOnce,
        "by paragraph" | "by bullet" => BuildDelivery::ByParagraph,
        "by paragraph group" | "by bullet group" => BuildDelivery::ByParagraphGroup,
        "by highlighted paragraph" | "by highlighted bullet" => {
            BuildDelivery::ByHighlightedParagraph
        }
        "by row" | "by row content" => BuildDelivery::ByRow,
        "by column" | "by column content" => BuildDelivery::ByColumn,
        "by cell" | "by cell content" => BuildDelivery::ByCell,
        "background first" | "by background" => BuildDelivery::BackgroundFirst,
        "by series" => BuildDelivery::BySeries,
        "by set" | "by category" => BuildDelivery::ByCategory,
        "by element in series" => BuildDelivery::BySeriesElement,
        "by element in set" | "by element in category" => BuildDelivery::ByCategoryElement,
        "by wedge" | "by segment" => BuildDelivery::BySegment,
        _ => BuildDelivery::AllAtOnce,
    }
}

/// Извлечь точки пути перемещения из `TSD.PathSourceArchive` в координатах,
/// относительных к начальной точке объекта `(0, 0)`.
fn parse_motion_path(ps: &ProtoMsg) -> (Vec<PathPoint>, bool) {
    // 1) EditableBezierPathSourceArchive (поле 8 — современный Keynote).
    if let Some(eb) = ps.msg(8) {
        let mut raw_pts: Vec<(f64, f64)> = Vec::new();
        let mut has_curves = false;
        for sub in eb.repeated_msg(1).into_iter().take(64) {
            for node in sub.repeated_msg(1) {
                if raw_pts.len() >= MAX_MOTION_PATH_POINTS + 1 {
                    break;
                }
                let pt = |field: u32| -> Option<(f64, f64)> {
                    let p = node.msg(field)?;
                    let x = p.f32(1).filter(|v| v.is_finite())? as f64;
                    let y = p.f32(2).filter(|v| v.is_finite())? as f64;
                    Some((x, y))
                };
                let Some(pos) = pt(2).or_else(|| pt(1)) else { continue };
                if let Some(h_in) = pt(1) {
                    if (h_in.0 - pos.0).hypot(h_in.1 - pos.1) > 0.5 {
                        has_curves = true;
                    }
                }
                if let Some(h_out) = pt(3) {
                    if (h_out.0 - pos.0).hypot(h_out.1 - pos.1) > 0.5 {
                        has_curves = true;
                    }
                }
                raw_pts.push(pos);
            }
            if !raw_pts.is_empty() {
                break;
            }
        }
        return normalize_relative_points(&raw_pts, has_curves);
    }

    // 2) BezierPathSourceArchive (поле 5 — старый формат / экспортированные пути).
    if let Some(bz) = ps.msg(5) {
        if let Some(path_msg) = bz.msg(3) {
            let mut raw_pts: Vec<(f64, f64)> = Vec::new();
            let mut has_curves = false;
            for el in path_msg.repeated_msg(1) {
                if raw_pts.len() >= MAX_MOTION_PATH_POINTS + 1 {
                    break;
                }
                let ty = el.u32(1).unwrap_or(0);
                let pts: Vec<(f64, f64)> = el
                    .repeated_msg(2)
                    .into_iter()
                    .take(4)
                    .filter_map(|p| {
                        let x = p.f32(1).filter(|v| v.is_finite())? as f64;
                        let y = p.f32(2).filter(|v| v.is_finite())? as f64;
                        Some((x, y))
                    })
                    .collect();
                match ty {
                    1 | 2 if !pts.is_empty() => raw_pts.push(pts[0]),
                    3 if pts.len() >= 2 => {
                        has_curves = true;
                        raw_pts.push(pts[1]);
                    }
                    4 if pts.len() >= 3 => {
                        has_curves = true;
                        raw_pts.push(pts[2]);
                    }
                    _ => {}
                }
            }
            return normalize_relative_points(&raw_pts, has_curves);
        }
    }

    (Vec::new(), false)
}

fn normalize_relative_points(raw: &[(f64, f64)], has_curves: bool) -> (Vec<PathPoint>, bool) {
    if raw.len() < 2 {
        return (Vec::new(), has_curves);
    }
    let origin = raw[0];
    let mut out = Vec::with_capacity(raw.len() - 1);
    for &(x, y) in &raw[1..] {
        let dx = x - origin.0;
        let dy = y - origin.1;
        if !dx.is_finite() || !dy.is_finite() {
            continue;
        }
        out.push(PathPoint { x: dx, y: dy });
    }
    (out, has_curves)
}

fn resolve_trigger(
    chunk: Option<ChunkTiming>,
    anim: Option<&ProtoMsg>,
    attrs: &ProtoMsg,
) -> BuildTrigger {
    if let Some(ch) = chunk {
        if !ch.automatic {
            BuildTrigger::OnClick
        } else if ch.after_previous {
            BuildTrigger::AfterPrevious { delay_ms: ch.delay_ms }
        } else {
            BuildTrigger::WithPrevious
        }
    } else {
        // Запасной разбор без чанка (из `BuildAttributesArchive`).
        let delay_ms = anim
            .and_then(|a| a.f64(5))
            .or_else(|| attrs.f64(5))
            .and_then(secs_to_ms)
            .unwrap_or(0);
        let auto = anim.and_then(|a| a.bool(6)).unwrap_or(false);
        if auto {
            BuildTrigger::AfterPrevious { delay_ms }
        } else {
            BuildTrigger::OnClick
        }
    }
}

fn find_object<'a>(objects: &'a [SlideObject], id: &ObjectId) -> Option<&'a SlideObject> {
    for obj in objects {
        if &obj.id == id {
            return Some(obj);
        }
        if let ObjectContent::Group(g) = &obj.content {
            if let Some(found) = find_object(&g.objects, id) {
                return Some(found);
            }
        }
    }
    None
}

fn find_object_mut<'a>(
    objects: &'a mut [SlideObject],
    id: &ObjectId,
) -> Option<&'a mut SlideObject> {
    for obj in objects {
        if &obj.id == id {
            return Some(obj);
        }
        if let ObjectContent::Group(g) = &mut obj.content {
            if let Some(found) = find_object_mut(&mut g.objects, id) {
                return Some(found);
            }
        }
    }
    None
}

/// Сопоставить сборку воспроизведения видео/аудио Keynote с `BuildEffect`.
/// В Keynote 14 «Остановить фильм/аудио» кодируется тем же именем эффекта
/// `apple:movie-start` / `apple:audio-start`, но с типом `Out`.
fn map_media_build(
    low_type: &str,
    low_effect: &str,
    target_obj: Option<&SlideObject>,
) -> Option<(BuildPhase, BuildEffect)> {
    let target = target_obj?;
    let is_video = matches!(target.content, ObjectContent::Video(_));
    let is_audio = matches!(target.content, ObjectContent::Audio(_));
    if !is_video && !is_audio {
        return None;
    }

    let is_start_name = matches!(
        low_effect,
        "apple:movie-start"
            | "apple:start-movie"
            | "apple:audio-start"
            | "apple:start-audio"
            | "apple:action-movie-start"
            | "com.apple.iwork.keynote.klnmoviestart"
            | "movie-start"
            | "audio-start"
    );
    let is_stop_name = matches!(
        low_effect,
        "apple:movie-stop"
            | "apple:stop-movie"
            | "apple:audio-stop"
            | "apple:stop-audio"
            | "apple:action-movie-stop"
            | "com.apple.iwork.keynote.klnmoviestop"
            | "movie-stop"
            | "audio-stop"
    );

    if !is_start_name && !is_stop_name {
        return None;
    }

    let is_stop = is_stop_name || low_type == "out";
    if is_stop {
        Some((
            BuildPhase::Out,
            if is_video { BuildEffect::StopMovie } else { BuildEffect::StopAudio },
        ))
    } else {
        Some((
            BuildPhase::In,
            if is_video { BuildEffect::StartMovie } else { BuildEffect::StartAudio },
        ))
    }
}

/// Для старых файлов `.key`, где автостарт задавался флагом `TSD.MovieArchive.autoPlay` (поле 8)
/// без отдельной сборки `StartMovie`/`StartAudio`, добавляем сборку запуска «После перехода».
fn add_legacy_movie_autoplay(
    imp: &Importer<'_>,
    id_map: &HashMap<u64, ObjectId>,
    objects: &[SlideObject],
    builds: &mut Vec<Build>,
) {
    let mut kn_by_oid: HashMap<&ObjectId, u64> = HashMap::new();
    for (&kn_id, oid) in id_map {
        kn_by_oid.insert(oid, kn_id);
    }
    fn walk(
        imp: &Importer<'_>,
        kn_by_oid: &HashMap<&ObjectId, u64>,
        objects: &[SlideObject],
        builds: &mut Vec<Build>,
    ) {
        for obj in objects {
            match &obj.content {
                ObjectContent::Video(_) | ObjectContent::Audio(_) => {
                    let is_video = matches!(obj.content, ObjectContent::Video(_));
                    let has_start = builds.iter().any(|b| {
                        b.object == obj.id
                            && matches!(b.effect, BuildEffect::StartMovie | BuildEffect::StartAudio)
                    });
                    if has_start {
                        continue;
                    }
                    let legacy_auto = kn_by_oid
                        .get(&obj.id)
                        .and_then(|&kn_id| imp.archive.get(kn_id))
                        .is_some_and(|arc| {
                            arc.msg_type == super::types::TSD_MOVIE
                                && arc.msg.bool(8) == Some(true)
                        });
                    if legacy_auto {
                        mk_model::set_media_start_on_click_in_builds(
                            builds, &obj.id, is_video, false,
                        );
                    }
                }
                ObjectContent::Group(g) => walk(imp, kn_by_oid, &g.objects, builds),
                _ => {}
            }
        }
    }
    walk(imp, &kn_by_oid, objects, builds);
}

fn secs_to_ms(sec: f64) -> Option<u32> {
    if !sec.is_finite() || sec < 0.0 {
        return None;
    }
    let ms = (sec * 1000.0).clamp(0.0, MAX_ANIM_MS);
    Some(ms.round() as u32)
}
