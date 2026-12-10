//! Планировщик встроенных видео- и аудиообъектов на таймлайне экспортируемого фильма:
//! вычисляет временные окна воспроизведения с учётом сборок (`StartMovie`/`StopMovie`/
//! `StartAudio`/`StopAudio`), обрезки (`trim`), повтора (`None`/`Loop`/`LoopBackAndForth`),
//! громкости и флага «Играть на нескольких слайдах» (`play_across_slides`).
//! Чистый кроссплатформенный модуль (без привязки к macOS).
use std::collections::HashMap;

use mk_model::{
    BuildEffect, BuildPhase, BuildTrigger, Document, Frame, MediaId, MediaRepeat, ObjectContent,
    ObjectId, Slide, SlideObject,
};

use super::timeline::{MovieTimeline, SegmentKind};

/// Вычисленная точка выборки в исходном медиафайле (мс).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MediaSampleTime {
    pub source_ms: f64,
    pub reversed: bool,
}

/// Отобразить прошедшее время воспроизведения `elapsed_ms` на позицию внутри исходного файла
/// с учётом обрезки `[trim_start_ms .. trim_end_ms]` и режима повтора `repeat`.
///
/// - При `clamp_end = true` (для видеокадра) после окончания не-зацикленного клипа возвращается
///   последний кадр обрезанного отрезка;
/// - при `clamp_end = false` (для аудио) после окончания клипа возвращается `None` (тишина).
pub fn map_media_time(
    elapsed_ms: f64,
    trim_start_ms: u64,
    trim_end_ms: Option<u64>,
    file_duration_ms: u64,
    repeat: MediaRepeat,
    clamp_end: bool,
) -> Option<MediaSampleTime> {
    if !elapsed_ms.is_finite() || elapsed_ms < 0.0 || file_duration_ms == 0 {
        return None;
    }
    let start = trim_start_ms.min(file_duration_ms) as f64;
    let end = trim_end_ms
        .unwrap_or(file_duration_ms)
        .min(file_duration_ms)
        .max(trim_start_ms.min(file_duration_ms)) as f64;
    let span = end - start;
    if span <= 0.0 {
        return None;
    }

    match repeat {
        MediaRepeat::None => {
            if elapsed_ms >= span {
                if clamp_end {
                    Some(MediaSampleTime {
                        source_ms: (end - 1.0).max(start),
                        reversed: false,
                    })
                } else {
                    None
                }
            } else {
                Some(MediaSampleTime {
                    source_ms: start + elapsed_ms,
                    reversed: false,
                })
            }
        }
        MediaRepeat::Loop => {
            let pos = elapsed_ms.rem_euclid(span);
            Some(MediaSampleTime {
                source_ms: start + pos,
                reversed: false,
            })
        }
        MediaRepeat::LoopBackAndForth => {
            let cycle = span * 2.0;
            let pos = elapsed_ms.rem_euclid(cycle);
            if pos < span {
                Some(MediaSampleTime {
                    source_ms: start + pos,
                    reversed: false,
                })
            } else {
                let back = pos - span;
                Some(MediaSampleTime {
                    source_ms: (end - back).clamp(start, end),
                    reversed: true,
                })
            }
        }
    }
}

/// Запланированный видеоклип на конкретном слайде в координатах таймлайна фильма.
#[derive(Clone, Debug, PartialEq)]
pub struct ScheduledVideoClip {
    pub slide_index: usize,
    pub object_id: ObjectId,
    pub media: MediaId,
    /// Когда воспроизведение начинается на таймлайне фильма, мс.
    pub play_start_ms: u64,
    /// Когда воспроизведение останавливается (конец слайда / StopMovie / уход), мс.
    pub play_end_ms: u64,
    /// Когда видео вообще видно на этом слайде (начинается с показа слайда/появления).
    pub visible_start_ms: u64,
    pub visible_end_ms: u64,
    /// Начальное смещение воспроизведения (мс), если видео продолжает ролик с предыдущего слайда (`play_across_slides`).
    pub initial_offset_ms: u64,
    pub trim_start_ms: u64,
    pub trim_end_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    pub repeat: MediaRepeat,
    pub play_across_slides: bool,
    pub volume: f32,
    pub frame: Frame,
    pub opacity: f64,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
}

impl ScheduledVideoClip {
    /// Вычислить время в исходном видеофайле для момента `movie_time_ms` (если клип активен).
    /// До `play_start_ms` возвращает кадр начала обрезки (`trim_start_ms` + `initial_offset_ms`).
    pub fn sample_time_at(&self, movie_time_ms: f64, file_duration_ms: u64) -> Option<MediaSampleTime> {
        if movie_time_ms < self.visible_start_ms as f64 || movie_time_ms > self.visible_end_ms as f64 {
            return None;
        }
        let elapsed = if movie_time_ms <= self.play_start_ms as f64 {
            self.initial_offset_ms as f64
        } else {
            let clamped_t = movie_time_ms.min(self.play_end_ms as f64);
            self.initial_offset_ms as f64 + (clamped_t - self.play_start_ms as f64)
        };
        map_media_time(
            elapsed,
            self.trim_start_ms,
            self.trim_end_ms,
            file_duration_ms,
            self.repeat,
            true,
        )
    }
}

/// Запланированный звуковой клип со слайда (от `AudioObject` или звуковой дорожки `VideoObject`).
#[derive(Clone, Debug, PartialEq)]
pub struct ScheduledAudioClip {
    pub slide_index: usize,
    pub object_id: ObjectId,
    pub media: MediaId,
    pub source_is_video: bool,
    pub timeline_start_ms: u64,
    pub timeline_end_ms: u64,
    pub initial_offset_ms: u64,
    pub trim_start_ms: u64,
    pub trim_end_ms: Option<u64>,
    pub duration_ms: Option<u64>,
    pub volume: f32,
    pub repeat: MediaRepeat,
    pub play_across_slides: bool,
}

/// Полный план встроенных медиа для экспортируемого фильма.
#[derive(Clone, Debug, Default)]
pub struct MovieMediaPlan {
    pub video_clips: Vec<ScheduledVideoClip>,
    pub audio_clips: Vec<ScheduledAudioClip>,
}

impl MovieMediaPlan {
    pub fn has_videos(&self) -> bool {
        !self.video_clips.is_empty()
    }

    pub fn has_videos_on_slide(&self, slide_index: usize) -> bool {
        self.video_clips.iter().any(|v| v.slide_index == slide_index)
    }

    pub fn has_audio(&self) -> bool {
        !self.audio_clips.is_empty()
    }

    /// Найти все видеоклипы, видимые на слайде `slide_index` в момент `movie_time_ms`.
    pub fn active_videos_for_slide(&self, slide_index: usize, movie_time_ms: f64) -> Vec<&ScheduledVideoClip> {
        self.video_clips
            .iter()
            .filter(|v| {
                v.slide_index == slide_index
                    && movie_time_ms >= v.visible_start_ms as f64
                    && movie_time_ms <= v.visible_end_ms as f64
            })
            .collect()
    }

    /// Построить план видео- и аудиоклипов по документу и уже распланированному таймлайну фильма.
    pub fn build(doc: &Document, timeline: &MovieTimeline) -> Self {
        let mut plan = Self::default();
        let visits = collect_slide_visits(timeline);

        // Для бесшовного переноса видео с `play_across_slides = true` на следующий слайд с тем же `MediaId`.
        let mut carried_video: HashMap<MediaId, (u64, u64)> = HashMap::new(); // media -> (origin_play_start_ms, initial_offset_ms)

        for visit in &visits {
            let Some(slide) = doc.presentation.slides.get(visit.slide_index) else {
                continue;
            };
            let mut next_carried_video: HashMap<MediaId, (u64, u64)> = HashMap::new();

            let mut objects = Vec::new();
            collect_media_objects(&slide.objects, 1.0, false, false, &mut objects);

            for item in objects {
                let (play_start, play_end) = resolve_playback_window(slide, &item.object_id, item.is_video, visit);
                if play_end <= play_start {
                    continue;
                }

                match item.kind {
                    MediaKind::Video {
                        media,
                        trim_start_ms,
                        trim_end_ms,
                        duration_ms,
                        volume,
                        repeat,
                        play_across_slides,
                        frame,
                    } => {
                        let initial_offset_ms = if let Some(&(prev_start, prev_off)) = carried_video.get(&media) {
                            prev_off.saturating_add(play_start.saturating_sub(prev_start))
                        } else {
                            0
                        };

                        if play_across_slides {
                            next_carried_video.insert(media.clone(), (play_start, initial_offset_ms));
                        }

                        plan.video_clips.push(ScheduledVideoClip {
                            slide_index: visit.slide_index,
                            object_id: item.object_id.clone(),
                            media: media.clone(),
                            play_start_ms: play_start,
                            play_end_ms: play_end,
                            visible_start_ms: visit.visible_start_ms,
                            visible_end_ms: visit.end_with_transition_ms,
                            initial_offset_ms,
                            trim_start_ms,
                            trim_end_ms,
                            duration_ms,
                            repeat,
                            play_across_slides,
                            volume,
                            frame,
                            opacity: item.opacity,
                            flip_horizontal: item.flip_horizontal,
                            flip_vertical: item.flip_vertical,
                        });

                        if volume > 0.0 {
                            // Если видео передаётся на следующий слайд с тем же файлом, звук этого клипа
                            // играет до конца этого визита (следующий слайд подхватит с initial_offset_ms без удвоения).
                            plan.audio_clips.push(ScheduledAudioClip {
                                slide_index: visit.slide_index,
                                object_id: item.object_id,
                                media,
                                source_is_video: true,
                                timeline_start_ms: play_start,
                                timeline_end_ms: play_end,
                                initial_offset_ms,
                                trim_start_ms,
                                trim_end_ms,
                                duration_ms,
                                volume,
                                repeat,
                                play_across_slides,
                            });
                        }
                    }
                    MediaKind::Audio {
                        media,
                        trim_start_ms,
                        trim_end_ms,
                        duration_ms,
                        volume,
                        repeat,
                        play_across_slides,
                    } => {
                        if volume <= 0.0 {
                            continue;
                        }
                        // Как в Keynote: аудио с `play_across_slides` продолжает звучать до конца фильма
                        // (или до явного StopAudio на исходном слайде, если он случился раньше).
                        let explicit_stop = has_explicit_stop(slide, &item.object_id);
                        let audio_end = if play_across_slides && !explicit_stop {
                            timeline.duration_ms
                        } else {
                            play_end
                        };
                        if audio_end > play_start {
                            plan.audio_clips.push(ScheduledAudioClip {
                                slide_index: visit.slide_index,
                                object_id: item.object_id,
                                media,
                                source_is_video: false,
                                timeline_start_ms: play_start,
                                timeline_end_ms: audio_end,
                                initial_offset_ms: 0,
                                trim_start_ms,
                                trim_end_ms,
                                duration_ms,
                                volume,
                                repeat,
                                play_across_slides,
                            });
                        }
                    }
                }
            }

            carried_video = next_carried_video;
        }

        plan
    }
}

/// Один показ слайда на таймлайне фильма: начало, конец удержания, видимость с учётом
/// входящего и уходящего переходов, и моменты начала каждой стадии сборки `stage_index`.
#[derive(Clone, Debug)]
struct SlideVisit {
    slide_index: usize,
    visible_start_ms: u64,
    start_ms: u64,
    hold_end_ms: u64,
    end_with_transition_ms: u64,
    stage_starts_ms: HashMap<usize, u64>,
}

fn collect_slide_visits(timeline: &MovieTimeline) -> Vec<SlideVisit> {
    let mut visits: Vec<SlideVisit> = Vec::new();
    let mut pending_incoming_start: Option<(usize, u64)> = None;

    for seg in &timeline.segments {
        match &seg.kind {
            SegmentKind::Hold(key) => {
                let same_visit = visits.last().is_some_and(|v| v.slide_index == key.slide_index);
                if !same_visit {
                    let vis_start = pending_incoming_start
                        .take()
                        .filter(|(idx, _)| *idx == key.slide_index)
                        .map(|(_, s)| s)
                        .unwrap_or(seg.start_ms);
                    visits.push(SlideVisit {
                        slide_index: key.slide_index,
                        visible_start_ms: vis_start,
                        start_ms: seg.start_ms,
                        hold_end_ms: seg.end_ms,
                        end_with_transition_ms: seg.end_ms,
                        stage_starts_ms: HashMap::new(),
                    });
                }
                let v = visits.last_mut().unwrap();
                v.hold_end_ms = v.hold_end_ms.max(seg.end_ms);
                v.end_with_transition_ms = v.end_with_transition_ms.max(seg.end_ms);
                if let Some(st) = key.stage_index {
                    v.stage_starts_ms.entry(st).or_insert(seg.start_ms);
                }
            }
            SegmentKind::ShowSlide { slide_index, steps_done, starts, .. } => {
                let vis_start = pending_incoming_start
                    .take()
                    .filter(|(idx, _)| idx == slide_index)
                    .map(|(_, s)| s)
                    .unwrap_or(seg.start_ms);
                let mut stage_starts_ms = HashMap::from([(*steps_done, seg.start_ms)]);
                for s in starts {
                    stage_starts_ms.entry(s.step + 1).or_insert(seg.start_ms + s.at_ms);
                }
                visits.push(SlideVisit {
                    slide_index: *slide_index,
                    visible_start_ms: vis_start,
                    start_ms: seg.start_ms,
                    hold_end_ms: seg.end_ms,
                    end_with_transition_ms: seg.end_ms,
                    stage_starts_ms,
                });
            }
            SegmentKind::LineDrawBuild { base_key, .. } | SegmentKind::GalleryBuild { base_key, .. } => {
                if let Some(v) = visits.last_mut().filter(|v| v.slide_index == base_key.slide_index) {
                    v.hold_end_ms = v.hold_end_ms.max(seg.end_ms);
                    v.end_with_transition_ms = v.end_with_transition_ms.max(seg.end_ms);
                }
            }
            SegmentKind::Transition { from, to, .. } => {
                if let Some(v) = visits.last_mut().filter(|v| v.slide_index == from.slide_index) {
                    v.end_with_transition_ms = v.end_with_transition_ms.max(seg.end_ms);
                }
                pending_incoming_start = Some((to.slide_index, seg.start_ms));
            }
        }
    }
    visits
}

/// Эффективные длительности не-зацикленного клипа (для расчёта, сколько он играет).
pub fn effective_clip_duration_ms(
    trim_start_ms: u64,
    trim_end_ms: Option<u64>,
    duration_ms: Option<u64>,
) -> Option<u64> {
    let end = trim_end_ms.or(duration_ms)?;
    Some(end.saturating_sub(trim_start_ms))
}

struct CollectedMedia {
    object_id: ObjectId,
    is_video: bool,
    opacity: f64,
    flip_horizontal: bool,
    flip_vertical: bool,
    kind: MediaKind,
}

enum MediaKind {
    Video {
        media: MediaId,
        trim_start_ms: u64,
        trim_end_ms: Option<u64>,
        duration_ms: Option<u64>,
        volume: f32,
        repeat: MediaRepeat,
        play_across_slides: bool,
        frame: Frame,
    },
    Audio {
        media: MediaId,
        trim_start_ms: u64,
        trim_end_ms: Option<u64>,
        duration_ms: Option<u64>,
        volume: f32,
        repeat: MediaRepeat,
        play_across_slides: bool,
    },
}

fn collect_media_objects(
    objects: &[SlideObject],
    parent_opacity: f64,
    parent_flip_h: bool,
    parent_flip_v: bool,
    out: &mut Vec<CollectedMedia>,
) {
    for obj in objects {
        let opacity = (parent_opacity * obj.opacity).clamp(0.0, 1.0);
        let flip_h = parent_flip_h ^ obj.flip_horizontal;
        let flip_v = parent_flip_v ^ obj.flip_vertical;
        match &obj.content {
            ObjectContent::Video(v) => {
                out.push(CollectedMedia {
                    object_id: obj.id.clone(),
                    is_video: true,
                    opacity,
                    flip_horizontal: flip_h,
                    flip_vertical: flip_v,
                    kind: MediaKind::Video {
                        media: v.media.clone(),
                        trim_start_ms: v.trim_start_ms,
                        trim_end_ms: v.trim_end_ms,
                        duration_ms: v.duration_ms,
                        volume: v.volume.clamp(0.0, 1.0) as f32,
                        repeat: v.repeat,
                        play_across_slides: v.play_across_slides,
                        frame: obj.frame,
                    },
                });
            }
            ObjectContent::Audio(a) => {
                out.push(CollectedMedia {
                    object_id: obj.id.clone(),
                    is_video: false,
                    opacity,
                    flip_horizontal: flip_h,
                    flip_vertical: flip_v,
                    kind: MediaKind::Audio {
                        media: a.media.clone(),
                        trim_start_ms: a.trim_start_ms,
                        trim_end_ms: a.trim_end_ms,
                        duration_ms: a.duration_ms,
                        volume: a.volume.clamp(0.0, 1.0) as f32,
                        repeat: a.repeat,
                        play_across_slides: a.play_across_slides,
                    },
                });
            }
            ObjectContent::Group(g) => {
                collect_media_objects(&g.objects, opacity, flip_h, flip_v, out);
            }
            _ => {}
        }
    }
}

fn has_explicit_stop(slide: &Slide, object_id: &ObjectId) -> bool {
    slide.builds.iter().any(|b| {
        b.object == *object_id
            && (matches!(b.effect, BuildEffect::StopMovie | BuildEffect::StopAudio)
                || (!b.effect.is_media_playback() && b.phase == BuildPhase::Out))
    })
}

/// Определить `[play_start_ms, play_end_ms]` для видео/аудио на слайде по его сборкам и стадиям.
fn resolve_playback_window(
    slide: &Slide,
    object_id: &ObjectId,
    is_video: bool,
    visit: &SlideVisit,
) -> (u64, u64) {
    let start_eff = if is_video { BuildEffect::StartMovie } else { BuildEffect::StartAudio };
    let stop_eff = if is_video { BuildEffect::StopMovie } else { BuildEffect::StopAudio };

    // Вычислим номер шага (stage_index) для каждой сборки в `slide.builds` так же, как `build_stages_for_slide`:
    // ведущие автоматические медиа-сборки идут в стадию 0, первая не-медиа (или кликовая) сборка — шаг 1,
    // далее каждый OnClick начинает новый шаг.
    let mut step_index: usize = 0;
    let mut start_ms: Option<u64> = None;
    let mut stop_ms: Option<u64> = None;
    let mut explicit_galleries: Vec<&ObjectId> = Vec::new();
    let mut prev_was_gallery = false;

    for b in &slide.builds {
        if b.phase == BuildPhase::Action {
            let gal_count = slide.objects.iter().find_map(|o| {
                if o.id != b.object {
                    return None;
                }
                match &o.content {
                    ObjectContent::Gallery(g) if g.images.len() >= 2 && !g.transition.is_none() => {
                        Some(g.images.len())
                    }
                    _ => None,
                }
            });
            if let Some(count) = gal_count {
                if !explicit_galleries.iter().any(|id| **id == b.object) {
                    explicit_galleries.push(&b.object);
                    step_index += count - 1;
                    prev_was_gallery = true;
                }
                continue;
            }
        }
        let is_leading_auto_media =
            step_index == 0 && b.effect.is_media_playback() && !matches!(b.trigger, BuildTrigger::OnClick);
        if !is_leading_auto_media {
            let starts_step = step_index == 0 || matches!(b.trigger, BuildTrigger::OnClick) || prev_was_gallery;
            prev_was_gallery = false;
            if starts_step {
                step_index += 1;
            }
        }
        let stage_time = if step_index == 0 {
            visit.start_ms
        } else {
            visit
                .stage_starts_ms
                .get(&step_index)
                .copied()
                .unwrap_or(visit.start_ms)
        };
        let extra_delay = match b.trigger {
            BuildTrigger::AfterPrevious { delay_ms } => delay_ms as u64,
            BuildTrigger::WithPrevious | BuildTrigger::OnClick => 0,
        };

        if b.object == *object_id {
            if b.effect == start_eff {
                start_ms = Some(stage_time.saturating_add(extra_delay));
            } else if b.effect == stop_eff || (!b.effect.is_media_playback() && b.phase == BuildPhase::Out) {
                stop_ms = Some(stage_time.saturating_add(extra_delay));
            }
        }
    }

    // Если явной сборки StartMovie/StartAudio нет, при «Автовоспроизведении» медиа запускается с показом слайда.
    let s = start_ms.unwrap_or(visit.start_ms).min(visit.end_with_transition_ms);
    let e = stop_ms
        .unwrap_or(visit.end_with_transition_ms)
        .min(visit.end_with_transition_ms)
        .max(s);
    (s, e)
}
