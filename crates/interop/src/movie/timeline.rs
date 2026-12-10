//! Планировщик таймлайна фильма и блендер кадров переходов (кроссплатформенно).
use std::collections::HashMap;

use mk_model::{
    Acceleration, BuildEffect, BuildPhase, BuildTrigger, Color, Direction, Document, Fill,
    GalleryTransition, LineDrawDirection, ObjectContent, ObjectId, Presentation, RevolveCorner,
    Slide, SlideObject, SwooshFrom, TextUnit, TransitionEffect, TransitionTrigger, ZoomMotion,
};
use mk_render::BuildStage;

use super::show_frames::{self_playing_starts, slide_needs_show, ShowFrameSource, StepStart};
use super::{MovieFrameRate, MovieOptions, MoviePlayback, SlideRange};
use crate::InteropError;

/// Максимальная длительность одного перехода в фильме, мс.
const MAX_TRANSITION_MS: u64 = 3_000;
/// Задержка слайда по умолчанию / минимум при 0, чтобы слайд не исчез за 0 кадров.
const MIN_HOLD_MS: u64 = 100;

/// Ключ уникальной статичной сцены фильма: индекс слайда и номер стадии сборки.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SceneKey {
    pub slide_index: usize,
    pub stage_index: Option<usize>,
}

/// Тип покадрового рендеринга перехода между слайдами фильма.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransitionBlend {
    Dissolve,
    Push(Direction),
    MoveIn(Direction),
    Reveal(Direction),
    Wipe(Direction),
    FadeThroughColor([u8; 3]),
    Zoom { motion: ZoomMotion, bounce: bool },
    Cube { direction: Direction, bounce: bool },
    Flip { direction: Direction, bounce: bool },
    Iris { inward: bool },
    Swing,
    Revolve { direction: RevolveCorner },
    Fall,
    Drop,
    Twirl,
    Switch,
    Swap,
    Clothesline { direction: Direction },
    Droplet,
    Confetti { gravity: bool },
    /// «Сетка»: `bg` — сплошной фон старого слайда для пустых клеток стены 3×3 (1:1 `cost.background` в показе).
    Grid { direction: Direction, bg: [u8; 3] },
    Blinds { direction: Direction },
    Twist { direction: Direction, tilt: f32 },
    Doors,
    PageFlip { direction: Direction },
    FadeAndMove { direction: Direction },
    MagicMove { fade_unmatched: bool, matching: TextUnit },
    RevolvingDoor { direction: Direction, bounce: bool },
    Flop { direction: Direction },
    Reflection { direction: Direction },
    Swoosh { direction: SwooshFrom },
    Mosaic { direction: Direction },
    ColorPlanes { direction: Direction },
}

impl TransitionBlend {
    pub fn from_effect(effect: &TransitionEffect) -> Self {
        Self::from_effect_with_bg(effect, [255, 255, 255])
    }

    pub fn from_effect_with_bg(effect: &TransitionEffect, grid_bg: [u8; 3]) -> Self {
        match effect {
            TransitionEffect::Dissolve => Self::Dissolve,
            TransitionEffect::Push { direction } => Self::Push(*direction),
            TransitionEffect::MoveIn { direction } => Self::MoveIn(*direction),
            TransitionEffect::Reveal { direction } => Self::Reveal(*direction),
            TransitionEffect::Wipe { direction } => Self::Wipe(*direction),
            TransitionEffect::FadeThroughColor { color } => Self::FadeThroughColor(color_rgb8(*color)),
            TransitionEffect::Zoom { motion, bounce } => Self::Zoom { motion: *motion, bounce: *bounce },
            TransitionEffect::Cube { direction, bounce } => Self::Cube { direction: *direction, bounce: *bounce },
            TransitionEffect::Flip { direction, bounce } => Self::Flip { direction: *direction, bounce: *bounce },
            TransitionEffect::Iris { inward } => Self::Iris { inward: *inward },
            TransitionEffect::Swing => Self::Swing,
            TransitionEffect::Revolve { direction } => Self::Revolve { direction: *direction },
            TransitionEffect::Fall => Self::Fall,
            TransitionEffect::Drop => Self::Drop,
            TransitionEffect::Twirl => Self::Twirl,
            TransitionEffect::Switch => Self::Switch,
            TransitionEffect::Swap => Self::Swap,
            TransitionEffect::Clothesline { direction } => Self::Clothesline { direction: *direction },
            TransitionEffect::Droplet => Self::Droplet,
            TransitionEffect::Confetti { gravity } => Self::Confetti { gravity: *gravity },
            TransitionEffect::Grid { direction } => Self::Grid { direction: *direction, bg: grid_bg },
            TransitionEffect::Blinds { direction } => Self::Blinds { direction: *direction },
            TransitionEffect::Twist { direction, tilt } => Self::Twist { direction: *direction, tilt: *tilt as f32 },
            TransitionEffect::Doors => Self::Doors,
            TransitionEffect::PageFlip { direction } => Self::PageFlip { direction: *direction },
            TransitionEffect::FadeAndMove { direction } => Self::FadeAndMove { direction: *direction },
            TransitionEffect::MagicMove { fade_unmatched, matching } => {
                Self::MagicMove { fade_unmatched: *fade_unmatched, matching: *matching }
            }
            TransitionEffect::RevolvingDoor { direction, bounce } => {
                Self::RevolvingDoor { direction: *direction, bounce: *bounce }
            }
            TransitionEffect::Flop { direction } => Self::Flop { direction: *direction },
            TransitionEffect::Reflection { direction } => Self::Reflection { direction: *direction },
            TransitionEffect::Swoosh { direction } => Self::Swoosh { direction: *direction },
            TransitionEffect::Mosaic { direction } => Self::Mosaic { direction: *direction },
            TransitionEffect::ColorPlanes { direction } => Self::ColorPlanes { direction: *direction },
        }
    }
}

fn color_rgb8(c: Color) -> [u8; 3] {
    [c.r, c.g, c.b]
}

/// Сплошной фон слайда (`slide → layout → theme`) для пустых клеток стены «Сетки»,
/// 1:1 с `slideBackground` / `gridFrames` в показе (несплошной фон → белый `[255, 255, 255]`).
fn slide_grid_bg(p: &Presentation, slide: &Slide) -> [u8; 3] {
    let layout = p.layout_for(slide);
    let bg = slide
        .background
        .as_ref()
        .or_else(|| layout.and_then(|l| l.background.as_ref()))
        .unwrap_or(&p.theme.background);
    match bg {
        Fill::Solid { color } if color.a > 0 => color_rgb8(*color),
        _ => [255, 255, 255],
    }
}

/// Один объект, прорисовываемый в шаге «Прорисовки линии» фильма.
#[derive(Clone, Debug, PartialEq)]
pub struct LineDrawStepItem {
    pub object: ObjectId,
    pub phase: BuildPhase,
    pub direction: LineDrawDirection,
    pub include_endpoints: bool,
    pub acceleration: Acceleration,
    pub duration_ms: u32,
}

/// Одна смена кадра «Галереи изображений» в фильме между стадиями `st` и `st + 1`.
#[derive(Clone, Debug, PartialEq)]
pub struct GalleryStepItem {
    pub object: ObjectId,
    pub from_index: u32,
    pub to_index: u32,
    pub frame_x: f32,
    pub width: f32,
    pub transition: GalleryTransition,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SegmentKind {
    Hold(SceneKey),
    LineDrawBuild {
        base_key: SceneKey,
        items: Vec<LineDrawStepItem>,
    },
    GalleryBuild {
        base_key: SceneKey,
        items: Vec<GalleryStepItem>,
    },
    Transition {
        from: SceneKey,
        to: SceneKey,
        effect: TransitionBlend,
    },
    /// Слайд со сборками и действиями — кадрами самого показа: сыграно `steps_done` шагов,
    /// шаги `starts` начинаются в свои моменты от начала отрезка. `last_key` — сцена, с которой
    /// слайд уходит переходом (её картинку тоже даёт показ).
    ShowSlide {
        slide_index: usize,
        steps_done: usize,
        starts: Vec<StepStart>,
        last_key: SceneKey,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct TimelineSegment {
    pub start_ms: u64,
    pub end_ms: u64,
    pub kind: SegmentKind,
}

/// Готовый план фильма: отрезки показа/переходов, общая длина и стадии сборок.
#[derive(Clone, Debug)]
pub struct MovieTimeline {
    pub segments: Vec<TimelineSegment>,
    pub duration_ms: u64,
    pub slide_count: u32,
    pub frame_rate: MovieFrameRate,
    /// Кадры движения (переходы, «Прорисовка линии», галерея) — средним моментов «выдержки».
    pub motion_blur: bool,
    stages_by_slide: HashMap<usize, Vec<BuildStage>>,
}

impl MovieTimeline {
    pub fn stages_for(&self, slide_index: usize, stage_index: usize) -> Option<&BuildStage> {
        self.stages_by_slide.get(&slide_index)?.get(stage_index)
    }

    /// Общее число видеокадров с учётом частоты кадров.
    pub fn total_frames(&self) -> u64 {
        let (ts, ticks) = self.frame_rate.cm_fraction();
        let exact = (self.duration_ms as f64 / 1000.0) * (ts as f64 / ticks as f64);
        exact.round().max(1.0) as u64
    }

    /// Время кадра `frame_index` в миллисекундах от начала фильма.
    pub fn frame_time_ms(&self, frame_index: u64) -> f64 {
        let (ts, ticks) = self.frame_rate.cm_fraction();
        (frame_index as f64) * (ticks as f64) * 1000.0 / (ts as f64)
    }

    /// Найти сегмент, активный в момент `time_ms`.
    pub fn segment_at(&self, time_ms: f64) -> Option<&TimelineSegment> {
        let t = time_ms.max(0.0);
        // Двоичный поиск по `end_ms`.
        let idx = self.segments.partition_point(|s| (s.end_ms as f64) <= t);
        self.segments.get(idx).or_else(|| self.segments.last())
    }
}

/// Найти галерею, которая листает кадры в фильме (замер Keynote 14.5: все эффекты,
/// кроме «Нет», включая умолчательное «Появление»; при «Нет» галерея статична).
fn stepping_gallery_count(slide: &Slide, object_id: &ObjectId) -> Option<usize> {
    slide.objects.iter().find_map(|o| {
        if o.id != *object_id {
            return None;
        }
        match &o.content {
            ObjectContent::Gallery(g) if g.images.len() >= 2 && !g.transition.is_none() => Some(g.images.len()),
            _ => None,
        }
    })
}

/// Собрать стадии сборок слайда напрямую в Rust (если фронтенд не передал `build_stages`,
/// например при вызове агента `export` или экспорта картинок). Повторяет базовую логику
/// появления/исчезновения; сужение касается только медиа-сборок (`StartMovie`/`StopMovie`/
/// `StartAudio`/`StopAudio`): они не скрывают видеообъект, а ведущий автозапуск медиа
/// (`AfterPrevious`/`WithPrevious` до первого шага) не создаёт пустой шаг ожидания.
/// Обычные авто-сборки (например «Появление» после предыдущего) сохраняют прежнюю стадию 0.
pub fn build_stages_for_slide(slide: &Slide) -> Vec<BuildStage> {
    let galleries: Vec<(&ObjectId, usize)> = slide
        .objects
        .iter()
        .filter_map(|o| match &o.content {
            ObjectContent::Gallery(g) if g.images.len() >= 2 && !g.transition.is_none() => {
                Some((&o.id, g.images.len()))
            }
            _ => None,
        })
        .collect();
    if slide.builds.is_empty() && galleries.is_empty() {
        return Vec::new();
    }

    enum StepAction<'a> {
        Build(&'a mk_model::Build),
        GalleryFrame(&'a ObjectId, usize),
    }

    let mut steps: Vec<Vec<StepAction<'_>>> = Vec::new();
    let mut seen_gallery: HashMap<&ObjectId, usize> = HashMap::new();
    for b in &slide.builds {
        if b.phase == BuildPhase::Action {
            if let Some(count) = stepping_gallery_count(slide, &b.object) {
                let seen = seen_gallery.entry(&b.object).or_insert(0);
                if *seen + 1 < count {
                    *seen += 1;
                    let k = *seen;
                    let starts_step = steps.is_empty() || matches!(b.trigger, BuildTrigger::OnClick);
                    if starts_step {
                        steps.push(vec![StepAction::GalleryFrame(&b.object, k)]);
                    } else {
                        steps.last_mut().unwrap().push(StepAction::GalleryFrame(&b.object, k));
                    }
                }
                continue;
            }
        }
        if steps.is_empty() && b.effect.is_media_playback() && !matches!(b.trigger, BuildTrigger::OnClick) {
            continue;
        }
        let starts_step = steps.is_empty() || matches!(b.trigger, BuildTrigger::OnClick);
        if starts_step {
            steps.push(vec![StepAction::Build(b)]);
        } else {
            steps.last_mut().unwrap().push(StepAction::Build(b));
        }
    }
    for &(oid, count) in &galleries {
        if !seen_gallery.contains_key(oid) {
            for k in 1..count {
                steps.push(vec![StepAction::GalleryFrame(oid, k)]);
            }
        }
    }
    if steps.is_empty() {
        return Vec::new();
    }

    // Объекты, которые визуально появляются (`BuildPhase::In`, кроме `StartMovie`/`StartAudio`),
    // и все кадры галерей после первого изначально скрыты до своего шага.
    let mut initially_hidden: Vec<String> = Vec::new();
    for b in &slide.builds {
        if b.phase == BuildPhase::In
            && !b.effect.is_media_playback()
            && !initially_hidden.contains(&b.object.0)
        {
            initially_hidden.push(b.object.0.clone());
        }
    }
    for &(oid, count) in &galleries {
        for k in 1..count {
            initially_hidden.push(format!("{}$i{k}", oid.as_str()));
        }
    }

    let mut stages = Vec::with_capacity(steps.len() + 1);
    let mut hidden = initially_hidden;
    stages.push(BuildStage { hidden: hidden.clone(), dimmed: Vec::new(), poses: Vec::new() });

    for step in steps {
        for action in step {
            match action {
                StepAction::Build(b) => {
                    if b.effect.is_media_playback() {
                        continue;
                    }
                    match b.phase {
                        BuildPhase::In => {
                            hidden.retain(|id| id != &b.object.0);
                        }
                        BuildPhase::Out => {
                            if !hidden.contains(&b.object.0) {
                                hidden.push(b.object.0.clone());
                            }
                        }
                        BuildPhase::Action => {}
                    }
                }
                StepAction::GalleryFrame(oid, k) => {
                    let show = format!("{}$i{k}", oid.as_str());
                    let hide = format!("{}$i{}", oid.as_str(), k - 1);
                    hidden.retain(|id| id != &show);
                    if !hidden.contains(&hide) {
                        hidden.push(hide);
                    }
                }
            }
        }
        stages.push(BuildStage { hidden: hidden.clone(), dimmed: Vec::new(), poses: Vec::new() });
    }
    stages
}

/// Определить, какие галереи с плавным эффектом смены переходят между стадиями `cur` и `next`.
fn gallery_step_items(slide: &Slide, cur: &BuildStage, next: &BuildStage) -> Vec<GalleryStepItem> {
    let mut out = Vec::new();
    for o in &slide.objects {
        let ObjectContent::Gallery(g) = &o.content else { continue };
        if g.images.len() < 2 || g.transition.duration_ms() == 0 {
            continue;
        }
        let prefix = format!("{}$i", o.id.as_str());
        let mut from_idx = None;
        let mut to_idx = None;
        for k in 0..g.images.len() {
            let key = format!("{prefix}{k}");
            let was_hidden = cur.hidden.iter().any(|h| h == &key);
            let now_hidden = next.hidden.iter().any(|h| h == &key);
            if !was_hidden && now_hidden {
                from_idx = Some(k as u32);
            } else if was_hidden && !now_hidden {
                to_idx = Some(k as u32);
            }
        }
        if let (Some(from_index), Some(to_index)) = (from_idx, to_idx) {
            out.push(GalleryStepItem {
                object: o.id.clone(),
                from_index,
                to_index,
                frame_x: o.frame.x as f32,
                width: o.frame.width as f32,
                transition: g.transition.clone(),
            });
        }
    }
    out
}

/// Сгруппировать сборки слайда по тем же клик-шагам, что `build_stages_for_slide`, и собрать
/// для каждого шага список активных эффектов `BuildEffect::LineDraw` (для покадрового рендера фильма).
fn collect_line_draw_steps(slide: &Slide) -> Vec<Vec<LineDrawStepItem>> {
    if slide.builds.is_empty() {
        return Vec::new();
    }
    let mut steps: Vec<Vec<LineDrawStepItem>> = Vec::new();
    let mut seen_gallery: HashMap<&ObjectId, usize> = HashMap::new();
    for b in &slide.builds {
        if b.phase == BuildPhase::Action {
            if let Some(count) = stepping_gallery_count(slide, &b.object) {
                let seen = seen_gallery.entry(&b.object).or_insert(0);
                if *seen + 1 < count {
                    *seen += 1;
                    let starts_step = steps.is_empty() || matches!(b.trigger, BuildTrigger::OnClick);
                    if starts_step {
                        steps.push(Vec::new());
                    }
                }
                continue;
            }
        }
        if steps.is_empty() && b.effect.is_media_playback() && !matches!(b.trigger, BuildTrigger::OnClick) {
            continue;
        }
        let starts_step = steps.is_empty() || matches!(b.trigger, BuildTrigger::OnClick);
        if starts_step {
            steps.push(Vec::new());
        }
        if let BuildEffect::LineDraw { direction, include_endpoints, acceleration } = b.effect {
            if matches!(b.phase, BuildPhase::In | BuildPhase::Out) {
                steps.last_mut().unwrap().push(LineDrawStepItem {
                    object: b.object.clone(),
                    phase: b.phase,
                    direction,
                    include_endpoints,
                    acceleration,
                    duration_ms: b.duration_ms.max(100),
                });
            }
        }
    }
    steps
}

/// Построить таймлайн фильма по документу и параметрам экспорта.
pub fn plan_movie_timeline(doc: &Document, options: &MovieOptions) -> Result<MovieTimeline, InteropError> {
    plan_movie_timeline_with_show(doc, options, None)
}

/// План фильма; слайды, которым нужен показ (`slide_needs_show`), снимаются с `show`.
pub fn plan_movie_timeline_with_show(
    doc: &Document,
    options: &MovieOptions,
    show: Option<&mut (dyn ShowFrameSource + '_)>,
) -> Result<MovieTimeline, InteropError> {
    let p = &doc.presentation;
    let mut stages_by_slide = HashMap::new();
    for (idx, slide) in p.slides.iter().enumerate() {
        let stages = if let Some(provided) = options.build_stages.get(&slide.id) {
            provided.clone()
        } else {
            build_stages_for_slide(slide)
        };
        if !stages.is_empty() {
            stages_by_slide.insert(idx, stages);
        }
    }

    let mut timeline = match &options.playback {
        MoviePlayback::Recording => plan_recording_timeline(doc, options.frame_rate, stages_by_slide, show),
        MoviePlayback::SelfPlaying { slide_delay_s, build_delay_s } => plan_self_playing_timeline(
            doc,
            &options.slides,
            *slide_delay_s,
            *build_delay_s,
            options.frame_rate,
            stages_by_slide,
            show,
        ),
    }?;
    timeline.motion_blur = options.motion_blur;
    Ok(timeline)
}

fn plan_recording_timeline(
    doc: &Document,
    frame_rate: MovieFrameRate,
    stages_by_slide: HashMap<usize, Vec<BuildStage>>,
    mut show: Option<&mut (dyn ShowFrameSource + '_)>,
) -> Result<MovieTimeline, InteropError> {
    let p = &doc.presentation;
    let rec = p.recording.as_ref().ok_or_else(|| {
        InteropError::Write("в презентации нет записи слайд-шоу".into())
    })?;
    if rec.events.is_empty() || rec.duration_ms == 0 {
        return Err(InteropError::Write("запись слайд-шоу пуста".into()));
    }

    let mut slide_indices_seen = std::collections::HashSet::new();
    let mut segments = Vec::new();

    for (i, ev) in rec.events.iter().enumerate() {
        let Some(slide_index) = p.slides.iter().position(|s| s.id == ev.slide) else {
            continue;
        };
        slide_indices_seen.insert(slide_index);
        let start_ms = ev.at_ms.min(rec.duration_ms);
        let next_ms = rec.events.get(i + 1).map(|n| n.at_ms.min(rec.duration_ms)).unwrap_or(rec.duration_ms);
        let end_ms = next_ms.max(start_ms);
        if end_ms == start_ms && i + 1 < rec.events.len() {
            continue;
        }
        let stage_index = stages_by_slide.get(&slide_index).and_then(|st| {
            if st.is_empty() {
                None
            } else {
                Some((ev.step as usize).min(st.len() - 1))
            }
        });
        let key = SceneKey { slide_index, stage_index };
        let final_end = if end_ms <= start_ms { start_ms + MIN_HOLD_MS } else { end_ms };
        segments.push(TimelineSegment { start_ms, end_ms: final_end, kind: SegmentKind::Hold(key) });
    }

    if let Some(src) = show.as_deref_mut() {
        segments = recorded_show_slides(doc, segments, &rec.events, src)?;
    }
    let duration_ms = segments.last().map(|s| s.end_ms).unwrap_or(0).max(rec.duration_ms);
    if let Some(last) = segments.last_mut() {
        if last.end_ms < duration_ms {
            last.end_ms = duration_ms;
        }
    }

    Ok(MovieTimeline {
        segments,
        duration_ms,
        slide_count: slide_indices_seen.len() as u32,
        frame_rate,
        motion_blur: false,
        stages_by_slide,
    })
}

/// Запись: подряд идущие отрезки одного слайда, которому нужен показ, — один отрезок
/// кадров показа; шаг начинается в момент события записи, сделавшего его.
fn recorded_show_slides(
    doc: &Document,
    holds: Vec<TimelineSegment>,
    events: &[mk_model::RecordingEvent],
    src: &mut dyn ShowFrameSource,
) -> Result<Vec<TimelineSegment>, InteropError> {
    let p = &doc.presentation;
    let mut out: Vec<TimelineSegment> = Vec::with_capacity(holds.len());
    let mut i = 0;
    while i < holds.len() {
        let SegmentKind::Hold(key) = holds[i].kind else {
            out.push(holds[i].clone());
            i += 1;
            continue;
        };
        let slide = &p.slides[key.slide_index];
        let mut j = i + 1;
        while j < holds.len() && matches!(holds[j].kind, SegmentKind::Hold(k) if k.slide_index == key.slide_index) {
            j += 1;
        }
        let steps = if slide_needs_show(slide) && max_slide_video_clip_ms(doc, slide) == 0 {
            src.slide_steps(&slide.id)?
        } else {
            Vec::new()
        };
        if steps.is_empty() {
            out.extend_from_slice(&holds[i..j]);
            i = j;
            continue;
        }
        let run_start = holds[i].start_ms;
        let run_end = holds[j - 1].end_ms;
        // Сколько шагов сыграно в начале каждого отрезка — по событию записи с тем же началом.
        let done_at = |seg: &TimelineSegment| {
            events
                .iter()
                .find(|e| e.slide == slide.id && e.at_ms.min(seg.end_ms) == seg.start_ms)
                .map(|e| (e.step as usize).min(steps.len()))
        };
        let steps_done = done_at(&holds[i]).unwrap_or(0);
        let mut starts = Vec::new();
        let mut cur = steps_done;
        if cur == 0 && steps[0].auto {
            starts.push(StepStart { step: 0, at_ms: 0 });
            cur = 1;
        }
        for seg in &holds[i + 1..j] {
            let target = done_at(seg).unwrap_or(cur);
            let mut at = seg.start_ms - run_start;
            while cur < target {
                starts.push(StepStart { step: cur, at_ms: at });
                at += steps[cur].duration_ms;
                cur += 1;
            }
        }
        let last_key = SceneKey { slide_index: key.slide_index, stage_index: holds[j - 1].kind_key().and_then(|k| k.stage_index) };
        out.push(TimelineSegment {
            start_ms: run_start,
            end_ms: run_end,
            kind: SegmentKind::ShowSlide { slide_index: key.slide_index, steps_done, starts, last_key },
        });
        i = j;
    }
    Ok(out)
}

impl TimelineSegment {
    fn kind_key(&self) -> Option<SceneKey> {
        match self.kind {
            SegmentKind::Hold(k) => Some(k),
            _ => None,
        }
    }
}

fn plan_self_playing_timeline(
    doc: &Document,
    range: &SlideRange,
    slide_delay_s: f64,
    build_delay_s: f64,
    frame_rate: MovieFrameRate,
    stages_by_slide: HashMap<usize, Vec<BuildStage>>,
    mut show: Option<&mut (dyn ShowFrameSource + '_)>,
) -> Result<MovieTimeline, InteropError> {
    let p = &doc.presentation;
    if p.slides.is_empty() {
        return Err(InteropError::Write("в презентации нет слайдов".into()));
    }
    let slide_ms = ((slide_delay_s.clamp(0.0, 3600.0) * 1000.0).round() as u64).max(MIN_HOLD_MS);
    let build_ms = ((build_delay_s.clamp(0.0, 3600.0) * 1000.0).round() as u64).max(MIN_HOLD_MS);

    let (first_idx, last_idx) = match range {
        SlideRange::All => (0usize, p.slides.len() - 1),
        SlideRange::Range { from, to } => {
            let total = p.slides.len() as u32;
            if *from == 0 || *to == 0 || *from > *to || *from > total || *to > total {
                return Err(InteropError::Write(format!(
                    "неверный диапазон слайдов: с {from} по {to} (всего слайдов: {total})"
                )));
            }
            ((*from - 1) as usize, (*to - 1) as usize)
        }
    };

    let visible: Vec<usize> = (first_idx..=last_idx)
        .filter(|&i| !p.slides[i].skipped)
        .collect();
    if visible.is_empty() {
        return Err(InteropError::Write("в выбранном диапазоне нет показываемых слайдов".into()));
    }

    let mut segments = Vec::new();
    let mut cursor_ms: u64 = 0;

    for (pos, &slide_index) in visible.iter().enumerate() {
        let slide = &p.slides[slide_index];
        let stage_count = stages_by_slide.get(&slide_index).map(|v| v.len()).unwrap_or(0);
        let base_hold_ms = match slide.transition.as_ref().map(|t| &t.trigger) {
            Some(TransitionTrigger::Automatic { delay_ms }) if *delay_ms > 0 => (*delay_ms as u64).max(MIN_HOLD_MS),
            _ => slide_ms,
        };
        let shown_steps = match show.as_deref_mut() {
            Some(src) if slide_needs_show(slide) && max_slide_video_clip_ms(doc, slide) == 0 => src.slide_steps(&slide.id)?,
            _ => Vec::new(),
        };

        let last_key = if !shown_steps.is_empty() {
            // Сборки и действия — кадрами показа; итог слайда держится в том же отрезке.
            let (starts, steps_end_ms) = self_playing_starts(&shown_steps, build_ms);
            let last_key = SceneKey { slide_index, stage_index: stage_count.checked_sub(1) };
            let end_ms = cursor_ms + steps_end_ms + base_hold_ms;
            segments.push(TimelineSegment {
                start_ms: cursor_ms,
                end_ms,
                kind: SegmentKind::ShowSlide { slide_index, steps_done: 0, starts, last_key },
            });
            cursor_ms = end_ms;
            last_key
        } else if stage_count > 1 {
            let line_draw_steps = collect_line_draw_steps(slide);
            // Все стадии сборок до финальной — с задержкой build_ms; для шагов «Прорисовки линии»
            // вставляем покадровый отрезок анимации между соседними стадиями.
            for st in 0..(stage_count - 1) {
                let key = SceneKey { slide_index, stage_index: Some(st) };
                segments.push(TimelineSegment {
                    start_ms: cursor_ms,
                    end_ms: cursor_ms + build_ms,
                    kind: SegmentKind::Hold(key),
                });
                cursor_ms += build_ms;
                if let Some(items) = line_draw_steps.get(st).filter(|v| !v.is_empty()) {
                    let dur_ms = items
                        .iter()
                        .map(|i| u64::from(i.duration_ms))
                        .max()
                        .unwrap_or(0)
                        .min(MAX_TRANSITION_MS.max(10_000));
                    if dur_ms > 0 {
                        segments.push(TimelineSegment {
                            start_ms: cursor_ms,
                            end_ms: cursor_ms + dur_ms,
                            kind: SegmentKind::LineDrawBuild {
                                base_key: key,
                                items: items.clone(),
                            },
                        });
                        cursor_ms += dur_ms;
                    }
                } else if let Some(slide_stages) = stages_by_slide.get(&slide_index) {
                    let gal_items = gallery_step_items(slide, &slide_stages[st], &slide_stages[st + 1]);
                    if !gal_items.is_empty() {
                        let dur_ms = gal_items
                            .iter()
                            .map(|i| u64::from(i.transition.duration_ms()))
                            .max()
                            .unwrap_or(0)
                            .min(60_000);
                        if dur_ms > 0 {
                            segments.push(TimelineSegment {
                                start_ms: cursor_ms,
                                end_ms: cursor_ms + dur_ms,
                                kind: SegmentKind::GalleryBuild {
                                    base_key: key,
                                    items: gal_items,
                                },
                            });
                            cursor_ms += dur_ms;
                        }
                    }
                }
            }
            SceneKey { slide_index, stage_index: Some(stage_count - 1) }
        } else if stage_count == 1 {
            SceneKey { slide_index, stage_index: Some(0) }
        } else {
            SceneKey { slide_index, stage_index: None }
        };

        // Финальное состояние слайда держится `video_play_ms + slide_ms` (замер Keynote 14.5:
        // при наличии видео на слайде сначала проходит один полный обрезанный цикл видео,
        // затем выдерживается задержка перехода к следующему слайду `slide_delay_s`).
        if shown_steps.is_empty() {
            let video_play_ms = max_slide_video_clip_ms(doc, slide);
            let hold_ms = base_hold_ms.saturating_add(video_play_ms);
            segments.push(TimelineSegment {
                start_ms: cursor_ms,
                end_ms: cursor_ms + hold_ms,
                kind: SegmentKind::Hold(last_key),
            });
            cursor_ms += hold_ms;
        }

        // Если за этим слайдом идёт следующий и у текущего задан переход — добавляем отрезок перехода.
        if let Some(&next_slide_index) = visible.get(pos + 1) {
            if let Some(tr) = &slide.transition {
                let dur = (tr.duration_ms as u64).min(MAX_TRANSITION_MS);
                if dur > 0 {
                    let next_stage = stages_by_slide.get(&next_slide_index).filter(|v| !v.is_empty()).map(|_| 0);
                    let next_key = SceneKey { slide_index: next_slide_index, stage_index: next_stage };
                    segments.push(TimelineSegment {
                        start_ms: cursor_ms,
                        end_ms: cursor_ms + dur,
                        kind: SegmentKind::Transition {
                            from: last_key,
                            to: next_key,
                            effect: TransitionBlend::from_effect_with_bg(&tr.effect, slide_grid_bg(p, slide)),
                        },
                    });
                    cursor_ms += dur;
                }
            }
        }
    }

    Ok(MovieTimeline {
        segments,
        duration_ms: cursor_ms,
        slide_count: visible.len() as u32,
        frame_rate,
        motion_blur: false,
        stages_by_slide,
    })
}

/// Максимальная длительность одного обрезанного прохода среди всех видеообъектов на слайде (включая группы).
fn max_slide_video_clip_ms(doc: &Document, slide: &Slide) -> u64 {
    fn walk(doc: &Document, objects: &[SlideObject], max_ms: &mut u64) {
        for obj in objects {
            match &obj.content {
                ObjectContent::Video(v) => {
                    let media_dur = doc.media.get(&v.media).and_then(|e| e.info.duration_ms);
                    let end = v.trim_end_ms.or(v.duration_ms).or(media_dur).unwrap_or(0);
                    let span = end.saturating_sub(v.trim_start_ms);
                    if span > *max_ms {
                        *max_ms = span;
                    }
                }
                ObjectContent::Group(g) => walk(doc, &g.objects, max_ms),
                _ => {}
            }
        }
    }
    let mut max_ms = 0u64;
    walk(doc, &slide.objects, &mut max_ms);
    max_ms
}

/// Смешать два кадра premultiplied RGBA `from` и `to` (размером `width × height`) по эффекту перехода.
pub fn blend_frames(
    from: &[u8],
    to: &[u8],
    width: u32,
    height: u32,
    effect: TransitionBlend,
    raw_progress: f32,
    out: &mut [u8],
) {
    let p = super::transitions::ease_in_out(raw_progress);
    let w = width as usize;
    let h = height as usize;
    let n = w * h * 4;
    if from.len() < n || to.len() < n || out.len() < n {
        return;
    }

    match effect {
        TransitionBlend::Dissolve => {
            let a = (p * 256.0).round() as u32;
            let inv = 256 - a;
            for i in 0..n {
                out[i] = ((from[i] as u32 * inv + to[i] as u32 * a + 128) >> 8) as u8;
            }
        }
        TransitionBlend::FadeThroughColor([cr, cg, cb]) => {
            if p < 0.5 {
                let k = (p * 2.0 * 256.0).round() as u32;
                let inv = 256 - k;
                for px in 0..(w * h) {
                    let i = px * 4;
                    out[i] = ((from[i] as u32 * inv + cr as u32 * k + 128) >> 8) as u8;
                    out[i + 1] = ((from[i + 1] as u32 * inv + cg as u32 * k + 128) >> 8) as u8;
                    out[i + 2] = ((from[i + 2] as u32 * inv + cb as u32 * k + 128) >> 8) as u8;
                    out[i + 3] = ((from[i + 3] as u32 * inv + 255 * k + 128) >> 8) as u8;
                }
            } else {
                let k = ((p - 0.5) * 2.0 * 256.0).round() as u32;
                let inv = 256 - k;
                for px in 0..(w * h) {
                    let i = px * 4;
                    out[i] = ((cr as u32 * inv + to[i] as u32 * k + 128) >> 8) as u8;
                    out[i + 1] = ((cg as u32 * inv + to[i + 1] as u32 * k + 128) >> 8) as u8;
                    out[i + 2] = ((cb as u32 * inv + to[i + 2] as u32 * k + 128) >> 8) as u8;
                    out[i + 3] = ((255 * inv + to[i + 3] as u32 * k + 128) >> 8) as u8;
                }
            }
        }
        TransitionBlend::Wipe(dir) => {
            let cut_x = (p * w as f32).round() as usize;
            let cut_y = (p * h as f32).round() as usize;
            let row_bytes = w * 4;
            for y in 0..h {
                let row = y * row_bytes;
                match dir {
                    Direction::Right => {
                        let split = cut_x.min(w) * 4;
                        out[row..row + split].copy_from_slice(&to[row..row + split]);
                        out[row + split..row + row_bytes].copy_from_slice(&from[row + split..row + row_bytes]);
                    }
                    Direction::Left => {
                        let split = (w - cut_x.min(w)) * 4;
                        out[row..row + split].copy_from_slice(&from[row..row + split]);
                        out[row + split..row + row_bytes].copy_from_slice(&to[row + split..row + row_bytes]);
                    }
                    Direction::Down => {
                        let src = if y < cut_y { to } else { from };
                        out[row..row + row_bytes].copy_from_slice(&src[row..row + row_bytes]);
                    }
                    Direction::Up => {
                        let src = if y >= h.saturating_sub(cut_y) { to } else { from };
                        out[row..row + row_bytes].copy_from_slice(&src[row..row + row_bytes]);
                    }
                }
            }
        }
        TransitionBlend::Push(dir) => {
            let dx = (p * w as f32).round() as usize;
            let dy = (p * h as f32).round() as usize;
            let row_bytes = w * 4;
            for y in 0..h {
                let dst = y * row_bytes;
                match dir {
                    Direction::Left => {
                        let keep = (w - dx.min(w)) * 4;
                        let shift = dx.min(w) * 4;
                        out[dst..dst + keep].copy_from_slice(&from[dst + shift..dst + row_bytes]);
                        out[dst + keep..dst + row_bytes].copy_from_slice(&to[dst..dst + shift]);
                    }
                    Direction::Right => {
                        let shift = dx.min(w) * 4;
                        let keep = row_bytes - shift;
                        out[dst..dst + shift].copy_from_slice(&to[dst + keep..dst + row_bytes]);
                        out[dst + shift..dst + row_bytes].copy_from_slice(&from[dst..dst + keep]);
                    }
                    Direction::Up => {
                        if y + dy < h {
                            let s = (y + dy) * row_bytes;
                            out[dst..dst + row_bytes].copy_from_slice(&from[s..s + row_bytes]);
                        } else {
                            let s = (y + dy - h) * row_bytes;
                            out[dst..dst + row_bytes].copy_from_slice(&to[s..s + row_bytes]);
                        }
                    }
                    Direction::Down => {
                        if y < dy {
                            let s = (h - dy + y) * row_bytes;
                            out[dst..dst + row_bytes].copy_from_slice(&to[s..s + row_bytes]);
                        } else {
                            let s = (y - dy) * row_bytes;
                            out[dst..dst + row_bytes].copy_from_slice(&from[s..s + row_bytes]);
                        }
                    }
                }
            }
        }
        TransitionBlend::MoveIn(dir) => {
            let dx = (p * w as f32).round() as usize;
            let dy = (p * h as f32).round() as usize;
            let row_bytes = w * 4;
            for y in 0..h {
                let dst = y * row_bytes;
                match dir {
                    Direction::Left => {
                        let keep = (w - dx.min(w)) * 4;
                        let shift = row_bytes - keep;
                        out[dst..dst + keep].copy_from_slice(&from[dst..dst + keep]);
                        out[dst + keep..dst + row_bytes].copy_from_slice(&to[dst..dst + shift]);
                    }
                    Direction::Right => {
                        let shift = dx.min(w) * 4;
                        let keep = row_bytes - shift;
                        out[dst..dst + shift].copy_from_slice(&to[dst + keep..dst + row_bytes]);
                        out[dst + shift..dst + row_bytes].copy_from_slice(&from[dst + shift..dst + row_bytes]);
                    }
                    Direction::Up => {
                        if y < h.saturating_sub(dy) {
                            out[dst..dst + row_bytes].copy_from_slice(&from[dst..dst + row_bytes]);
                        } else {
                            let s = (y - (h - dy.min(h))) * row_bytes;
                            out[dst..dst + row_bytes].copy_from_slice(&to[s..s + row_bytes]);
                        }
                    }
                    Direction::Down => {
                        if y < dy.min(h) {
                            let s = (h - dy.min(h) + y) * row_bytes;
                            out[dst..dst + row_bytes].copy_from_slice(&to[s..s + row_bytes]);
                        } else {
                            out[dst..dst + row_bytes].copy_from_slice(&from[dst..dst + row_bytes]);
                        }
                    }
                }
            }
        }
        TransitionBlend::Reveal(dir) => {
            let dx = (p * w as f32).round() as usize;
            let dy = (p * h as f32).round() as usize;
            let row_bytes = w * 4;
            for y in 0..h {
                let dst = y * row_bytes;
                match dir {
                    Direction::Left => {
                        let keep = (w - dx.min(w)) * 4;
                        let shift = row_bytes - keep;
                        out[dst..dst + keep].copy_from_slice(&from[dst + shift..dst + row_bytes]);
                        out[dst + keep..dst + row_bytes].copy_from_slice(&to[dst + keep..dst + row_bytes]);
                    }
                    Direction::Right => {
                        let shift = dx.min(w) * 4;
                        let keep = row_bytes - shift;
                        out[dst..dst + shift].copy_from_slice(&to[dst..dst + shift]);
                        out[dst + shift..dst + row_bytes].copy_from_slice(&from[dst..dst + keep]);
                    }
                    Direction::Up => {
                        if y + dy < h {
                            let s = (y + dy) * row_bytes;
                            out[dst..dst + row_bytes].copy_from_slice(&from[s..s + row_bytes]);
                        } else {
                            out[dst..dst + row_bytes].copy_from_slice(&to[dst..dst + row_bytes]);
                        }
                    }
                    Direction::Down => {
                        if y < dy.min(h) {
                            out[dst..dst + row_bytes].copy_from_slice(&to[dst..dst + row_bytes]);
                        } else {
                            let s = (y - dy.min(h)) * row_bytes;
                            out[dst..dst + row_bytes].copy_from_slice(&from[s..s + row_bytes]);
                        }
                    }
                }
            }
        }
        // Реальный покадровый «Волшебный сдвиг» рендерится векторно через `SceneFrameCache::render_magic_move_frame`.
        // Если `blend_frames` вызван напрямую на двух готовых растрах, делаем мягкий наплыв.
        TransitionBlend::MagicMove { .. } => {
            blend_frames(from, to, width, height, TransitionBlend::Dissolve, raw_progress, out);
        }
        other => {
            super::transitions::blend_extended(from, to, w, h, other, raw_progress, out);
        }
    }
}
