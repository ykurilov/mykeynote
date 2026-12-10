//! Анимация «Прорисовка линии» (`Line Draw`, как в Keynote 14.5):
//! расчёт прогресса, обрезка контура по длине дуги, движение и проявление наконечников,
//! а также наложение кадра сборки/разборки на сцену `Scene` для экспорта фильма.
//!
//! Константы сняты с `LineDraw.parameterGroup` и покадрового видео Keynote 14.5 (03.12):
//! - `MOVING_END_SCALE_START = 0.3`, `MOVING_END_SCALE_SPAN = 0.2`;
//! - `STATIONARY_POP_AMOUNT = 1.3`, `STATIONARY_POP_WINDOW = 0.18`;
//! - `OBJECT_FADE_DURATION = 0.5` (заливка и текст фигуры проявляются во второй половине хода,
//!   в разборке — гаснут в первой половине).

use std::collections::HashMap;

use mk_model::{Acceleration, BuildPhase, Color, LineDrawDirection, ObjectId};

use crate::build_stage::{stage_scene, BuildStage};
use crate::scene::{GroupNode, LineDrawPart, Node, Paint, PathData, PathEl, PathNode, Scene, StrokePaint, Transform};

/// Начальный масштаб движущегося наконечника (`LineDraw.parameterGroup`: Moving LineEnd Scale Start).
const MOVING_END_SCALE_START: f32 = 0.3;
/// Доля пути, за которую движущийся наконечник вырастает до 1.0 (Moving LineEnd Scale Duration).
const MOVING_END_SCALE_SPAN: f32 = 0.2;
/// Перелёт масштаба при «всплытии» неподвижного конца (Stationary LineEnd Pop Amount).
const STATIONARY_POP_AMOUNT: f32 = 1.3;
/// Доля длительности (в линейном времени `t`), занимаемая «всплытием» неподвижного конца (сверено с видео Keynote 14.5: у `Line In OFF` конец всплывает на `0.86..1.0`).
const STATIONARY_POP_WINDOW: f32 = 0.14;
/// Доля длительности проявления заливки и текста фигуры (Object FadeIn Duration = 0.5).
const OBJECT_FADE_DURATION: f32 = 0.5;

/// Активная сборка/разборка «Прорисовка линии» на текущем кадре фильма.
#[derive(Clone, Debug, PartialEq)]
pub struct LineDrawOverlay {
    pub object: ObjectId,
    pub phase: BuildPhase,
    pub direction: LineDrawDirection,
    pub include_endpoints: bool,
    pub acceleration: Acceleration,
    /// Линейный прогресс кадра `0.0..=1.0`.
    pub progress: f32,
}

/// Состояние одного наконечника (начального или конечного) на кадре «Прорисовки линии».
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadFrame {
    pub visible: bool,
    /// Позиция по длине пути `0.0..=1.0`, в которой стоит остриё наконечника.
    pub u: f32,
    /// Поворачивать ли остриё по ходу касательной (`true` для конца, `false` — навстречу для начала).
    pub forward_tangent: bool,
    pub scale: f32,
    pub opacity: f32,
}

/// Рассчитанное состояние объекта на одном кадре «Прорисовки линии».
#[derive(Clone, Debug, PartialEq)]
pub struct LineDrawFrame {
    /// Видимые отрезки пути в долях длины `[u0, u1]` (обычно один; два — при разборке «От середины к концам»).
    pub segments: Vec<(f32, f32)>,
    pub start_head: HeadFrame,
    pub end_head: HeadFrame,
    /// Непрозрачность заливки и текста фигуры `0.0..=1.0`.
    pub fill_opacity: f32,
}

/// Кривая ускорения Keynote (`Acceleration`).
pub fn apply_acceleration(t: f32, acc: Acceleration) -> f32 {
    let x = t.clamp(0.0, 1.0);
    match acc {
        Acceleration::None => x,
        Acceleration::EaseIn => x * x,
        Acceleration::EaseOut => 1.0 - (1.0 - x) * (1.0 - x),
        Acceleration::EaseInOut => {
            if x < 0.5 {
                2.0 * x * x
            } else {
                1.0 - (-2.0 * x + 2.0).powi(2) * 0.5
            }
        }
    }
}

/// Всплытие неподвижного конца (0 → 1.3 → 1.0) на участке `local ∈ [0, 1]`.
fn pop_scale(local: f32) -> (f32, f32) {
    let u = local.clamp(0.0, 1.0);
    if u <= 1e-4 {
        return (0.0, 0.0);
    }
    if u >= 1.0 - 1e-4 {
        return (1.0, 1.0);
    }
    let scale = if u < 0.55 {
        let k = u / 0.55;
        STATIONARY_POP_AMOUNT * (1.0 - (1.0 - k) * (1.0 - k))
    } else {
        let k = (u - 0.55) / 0.45;
        STATIONARY_POP_AMOUNT + (1.0 - STATIONARY_POP_AMOUNT) * k
    };
    let opacity = (u * 3.0).min(1.0);
    (scale, opacity)
}

/// Масштаб движущегося наконечника по длине пройденного пути `traveled ∈ [0, 1]`.
fn moving_scale(traveled: f32) -> (f32, f32) {
    let u = traveled.clamp(0.0, 1.0);
    if u <= 0.001 {
        return (0.0, 0.0);
    }
    let k = (u / MOVING_END_SCALE_SPAN).min(1.0);
    let ease = 1.0 - (1.0 - k) * (1.0 - k);
    let scale = MOVING_END_SCALE_START + (1.0 - MOVING_END_SCALE_START) * ease;
    let opacity = (u / 0.05).min(1.0);
    (scale, opacity)
}

/// Рассчитать геометрию кадра «Прорисовки линии» по параметрам Keynote 14.5.
pub fn line_draw_frame(
    t: f32,
    phase: BuildPhase,
    direction: LineDrawDirection,
    include_endpoints: bool,
    acceleration: Acceleration,
) -> LineDrawFrame {
    let p = apply_acceleration(t, acceleration);
    let is_out = phase == BuildPhase::Out;

    let mut segments = Vec::with_capacity(2);
    if !is_out {
        match direction {
            LineDrawDirection::StartToEnd | LineDrawDirection::Clockwise => {
                if p > 1e-4 {
                    segments.push((0.0, p));
                }
            }
            LineDrawDirection::EndToStart | LineDrawDirection::CounterClockwise => {
                if p > 1e-4 {
                    segments.push((1.0 - p, 1.0));
                }
            }
            LineDrawDirection::FromCenter => {
                if p > 1e-4 {
                    let half = 0.5 * p;
                    segments.push((0.5 - half, 0.5 + half));
                }
            }
        }
    } else {
        match direction {
            LineDrawDirection::StartToEnd | LineDrawDirection::Clockwise => {
                if p < 1.0 - 1e-4 {
                    segments.push((p, 1.0));
                }
            }
            LineDrawDirection::EndToStart | LineDrawDirection::CounterClockwise => {
                if p < 1.0 - 1e-4 {
                    segments.push((0.0, 1.0 - p));
                }
            }
            LineDrawDirection::FromCenter => {
                if p < 1.0 - 1e-4 {
                    let rem = 0.5 * (1.0 - p);
                    segments.push((0.0, rem));
                    segments.push((1.0 - rem, 1.0));
                }
            }
        }
    }

    let hidden_head = |u: f32, fwd: bool| HeadFrame { visible: false, u, forward_tangent: fwd, scale: 0.0, opacity: 0.0 };

    let t_lin = t.clamp(0.0, 1.0);
    let (start_head, end_head) = if !is_out {
        match direction {
            LineDrawDirection::StartToEnd | LineDrawDirection::Clockwise => {
                let (ss, so) = pop_scale(t_lin / STATIONARY_POP_WINDOW);
                let start = HeadFrame { visible: so > 0.0, u: 0.0, forward_tangent: false, scale: ss, opacity: so };
                let end = if include_endpoints {
                    let (es, eo) = moving_scale(p);
                    HeadFrame { visible: eo > 0.0, u: p, forward_tangent: true, scale: es, opacity: eo }
                } else {
                    let local = (t_lin - (1.0 - STATIONARY_POP_WINDOW)) / STATIONARY_POP_WINDOW;
                    let (es, eo) = pop_scale(local);
                    HeadFrame { visible: eo > 0.0, u: 1.0, forward_tangent: true, scale: es, opacity: eo }
                };
                (start, end)
            }
            LineDrawDirection::EndToStart | LineDrawDirection::CounterClockwise => {
                let (es, eo) = pop_scale(t_lin / STATIONARY_POP_WINDOW);
                let end = HeadFrame { visible: eo > 0.0, u: 1.0, forward_tangent: true, scale: es, opacity: eo };
                let start = if include_endpoints {
                    let (ss, so) = moving_scale(p);
                    HeadFrame { visible: so > 0.0, u: 1.0 - p, forward_tangent: false, scale: ss, opacity: so }
                } else {
                    let local = (t_lin - (1.0 - STATIONARY_POP_WINDOW)) / STATIONARY_POP_WINDOW;
                    let (ss, so) = pop_scale(local);
                    HeadFrame { visible: so > 0.0, u: 0.0, forward_tangent: false, scale: ss, opacity: so }
                };
                (start, end)
            }
            LineDrawDirection::FromCenter => {
                if include_endpoints {
                    let (s, o) = moving_scale(p);
                    let half = 0.5 * p;
                    (
                        HeadFrame { visible: o > 0.0, u: 0.5 - half, forward_tangent: false, scale: s, opacity: o },
                        HeadFrame { visible: o > 0.0, u: 0.5 + half, forward_tangent: true, scale: s, opacity: o },
                    )
                } else {
                    let local = (t_lin - (1.0 - STATIONARY_POP_WINDOW)) / STATIONARY_POP_WINDOW;
                    let (s, o) = pop_scale(local);
                    (
                        HeadFrame { visible: o > 0.0, u: 0.0, forward_tangent: false, scale: s, opacity: o },
                        HeadFrame { visible: o > 0.0, u: 1.0, forward_tangent: true, scale: s, opacity: o },
                    )
                }
            }
        }
    } else {
        // Разборка (Build Out): сверено с покадровым видео Keynote 14.5 (`seg1`).
        match direction {
            LineDrawDirection::StartToEnd | LineDrawDirection::Clockwise => {
                let start = if include_endpoints {
                    let (ss, so) = moving_scale(1.0 - p);
                    HeadFrame { visible: so > 0.0, u: p, forward_tangent: false, scale: ss, opacity: so }
                } else {
                    let local = 1.0 - (t_lin / STATIONARY_POP_WINDOW);
                    let (ss, so) = pop_scale(local);
                    HeadFrame { visible: so > 0.0, u: 0.0, forward_tangent: false, scale: ss, opacity: so }
                };
                let end_local = 1.0 - ((t_lin - (1.0 - STATIONARY_POP_WINDOW)) / STATIONARY_POP_WINDOW);
                let (es, eo) = pop_scale(end_local);
                let end = HeadFrame { visible: eo > 0.0, u: 1.0, forward_tangent: true, scale: es, opacity: eo };
                (start, end)
            }
            LineDrawDirection::EndToStart | LineDrawDirection::CounterClockwise => {
                let end = if include_endpoints {
                    let (es, eo) = moving_scale(1.0 - p);
                    HeadFrame { visible: eo > 0.0, u: 1.0 - p, forward_tangent: true, scale: es, opacity: eo }
                } else {
                    let local = 1.0 - (t_lin / STATIONARY_POP_WINDOW);
                    let (es, eo) = pop_scale(local);
                    HeadFrame { visible: eo > 0.0, u: 1.0, forward_tangent: true, scale: es, opacity: eo }
                };
                let start_local = 1.0 - ((t_lin - (1.0 - STATIONARY_POP_WINDOW)) / STATIONARY_POP_WINDOW);
                let (ss, so) = pop_scale(start_local);
                let start = HeadFrame { visible: so > 0.0, u: 0.0, forward_tangent: false, scale: ss, opacity: so };
                (start, end)
            }
            LineDrawDirection::FromCenter => {
                let local = 1.0 - ((t_lin - (1.0 - STATIONARY_POP_WINDOW)) / STATIONARY_POP_WINDOW);
                let (s, o) = pop_scale(local);
                if o <= 0.0 {
                    (hidden_head(0.0, false), hidden_head(1.0, true))
                } else {
                    (
                        HeadFrame { visible: true, u: 0.0, forward_tangent: false, scale: s, opacity: o },
                        HeadFrame { visible: true, u: 1.0, forward_tangent: true, scale: s, opacity: o },
                    )
                }
            }
        }
    };

    let fill_opacity = if !is_out {
        ((p - (1.0 - OBJECT_FADE_DURATION)) / OBJECT_FADE_DURATION).clamp(0.0, 1.0)
    } else {
        (1.0 - p / OBJECT_FADE_DURATION).clamp(0.0, 1.0)
    };

    LineDrawFrame { segments, start_head, end_head, fill_opacity }
}

/// Отрезок аппроксимированной ломаной пути с накопленной длиной дуги.
#[derive(Clone, Copy)]
struct PolySeg {
    a: (f32, f32),
    b: (f32, f32),
    start_len: f32,
    end_len: f32,
    subpath: usize,
}

fn flatten_path(path: &PathData) -> (Vec<PolySeg>, f32) {
    let mut segs = Vec::new();
    let mut cur = (0.0f32, 0.0f32);
    let mut sub_start = (0.0f32, 0.0f32);
    let mut total = 0.0f32;
    let mut subpath = 0usize;

    let push_line = |from: (f32, f32), to: (f32, f32), sp: usize, segs: &mut Vec<PolySeg>, total: &mut f32| {
        let len = (to.0 - from.0).hypot(to.1 - from.1);
        if len > 1e-4 {
            let s0 = *total;
            *total += len;
            segs.push(PolySeg { a: from, b: to, start_len: s0, end_len: *total, subpath: sp });
        }
    };

    for el in &path.0 {
        match *el {
            PathEl::MoveTo(x, y) => {
                if !segs.is_empty() {
                    subpath += 1;
                }
                cur = (x, y);
                sub_start = cur;
            }
            PathEl::LineTo(x, y) => {
                let to = (x, y);
                push_line(cur, to, subpath, &mut segs, &mut total);
                cur = to;
            }
            PathEl::QuadTo(cx, cy, x, y) => {
                let steps = 20;
                let p0 = cur;
                let mut prev = p0;
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let mt = 1.0 - t;
                    let px = mt * mt * p0.0 + 2.0 * mt * t * cx + t * t * x;
                    let py = mt * mt * p0.1 + 2.0 * mt * t * cy + t * t * y;
                    push_line(prev, (px, py), subpath, &mut segs, &mut total);
                    prev = (px, py);
                }
                cur = (x, y);
            }
            PathEl::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                let steps = 24;
                let p0 = cur;
                let mut prev = p0;
                for i in 1..=steps {
                    let t = i as f32 / steps as f32;
                    let mt = 1.0 - t;
                    let px = mt * mt * mt * p0.0 + 3.0 * mt * mt * t * c1x + 3.0 * mt * t * t * c2x + t * t * t * x;
                    let py = mt * mt * mt * p0.1 + 3.0 * mt * mt * t * c1y + 3.0 * mt * t * t * c2y + t * t * t * y;
                    push_line(prev, (px, py), subpath, &mut segs, &mut total);
                    prev = (px, py);
                }
                cur = (x, y);
            }
            PathEl::Close => {
                push_line(cur, sub_start, subpath, &mut segs, &mut total);
                cur = sub_start;
            }
        }
    }
    (segs, total)
}

/// Обрезать путь до участка `[u0, u1]` (в долях полной длины `0.0..=1.0`).
pub fn trim_path(path: &PathData, u0: f32, u1: f32) -> PathData {
    let (a, b) = (u0.clamp(0.0, 1.0), u1.clamp(0.0, 1.0));
    if b <= a + 1e-5 {
        return PathData::default();
    }
    if a <= 1e-5 && b >= 1.0 - 1e-5 {
        return path.clone();
    }
    let (segs, total) = flatten_path(path);
    if total <= 1e-4 {
        return PathData::default();
    }
    let d0 = a * total;
    let d1 = b * total;
    let mut out = Vec::new();
    let mut last_sp: Option<usize> = None;
    let mut last_pt: Option<(f32, f32)> = None;

    for s in segs {
        if s.end_len <= d0 || s.start_len >= d1 {
            continue;
        }
        let seg_len = (s.end_len - s.start_len).max(1e-5);
        let t0 = ((d0 - s.start_len) / seg_len).clamp(0.0, 1.0);
        let t1 = ((d1 - s.start_len) / seg_len).clamp(0.0, 1.0);
        let p0 = (s.a.0 + (s.b.0 - s.a.0) * t0, s.a.1 + (s.b.1 - s.a.1) * t0);
        let p1 = (s.a.0 + (s.b.0 - s.a.0) * t1, s.a.1 + (s.b.1 - s.a.1) * t1);
        let continuous = last_sp == Some(s.subpath)
            && last_pt.is_some_and(|lp| (lp.0 - p0.0).hypot(lp.1 - p0.1) < 0.05);
        if !continuous {
            out.push(PathEl::MoveTo(p0.0, p0.1));
        }
        out.push(PathEl::LineTo(p1.0, p1.1));
        last_sp = Some(s.subpath);
        last_pt = Some(p1);
    }
    PathData(out)
}

/// Вычислить точку и угол касательной (в градусах, по направлению вперёд) в доле длины `u ∈ [0, 1]`.
pub fn sample_path(path: &PathData, u: f32) -> Option<((f32, f32), f32)> {
    let (segs, total) = flatten_path(path);
    if segs.is_empty() || total <= 1e-4 {
        return None;
    }
    let d = u.clamp(0.0, 1.0) * total;
    let seg = segs.iter().find(|s| d <= s.end_len + 1e-4).unwrap_or_else(|| segs.last().unwrap());
    let seg_len = (seg.end_len - seg.start_len).max(1e-5);
    let k = ((d - seg.start_len) / seg_len).clamp(0.0, 1.0);
    let pt = (seg.a.0 + (seg.b.0 - seg.a.0) * k, seg.a.1 + (seg.b.1 - seg.a.1) * k);
    let angle = (seg.b.1 - seg.a.1).atan2(seg.b.0 - seg.a.0).to_degrees();
    Some((pt, angle))
}

/// Найти первый путь внутри группы `LineDrawPart::Stroke` или `LineDrawPart::Fill`.
fn find_part_path(nodes: &[Node], want_stroke: bool) -> Option<(PathData, Option<Color>)> {
    for n in nodes {
        let Node::Group(g) = n else { continue };
        let matches_part = if want_stroke {
            matches!(g.line_draw_part, Some(LineDrawPart::Stroke))
        } else {
            matches!(g.line_draw_part, Some(LineDrawPart::Fill))
        };
        if matches_part {
            if let Some(found) = first_path_in(&g.children) {
                return Some(found);
            }
        }
        if let Some(found) = find_part_path(&g.children, want_stroke) {
            return Some(found);
        }
    }
    None
}

fn first_path_in(nodes: &[Node]) -> Option<(PathData, Option<Color>)> {
    for n in nodes {
        match n {
            Node::Path(p) if !p.path.0.is_empty() => {
                let col = p.stroke.as_ref().map(|s| s.color).or_else(|| match &p.fill {
                    Some(Paint::Solid(c)) => Some(*c),
                    Some(Paint::LinearGradient { stops, .. } | Paint::RadialGradient { stops, .. }) => stops.first().map(|(_, c)| *c),
                    None => None,
                });
                return Some((p.path.clone(), col));
            }
            Node::Group(g) => {
                if let Some(found) = first_path_in(&g.children) {
                    return Some(found);
                }
            }
            _ => {}
        }
    }
    None
}

/// Наложить активные сборки/разборки «Прорисовка линии» на базовую сцену слайда (для экспорта фильма).
pub fn apply_line_draw_to_scene(base: &Scene, stage: &BuildStage, active: &[LineDrawOverlay]) -> Scene {
    if active.is_empty() {
        return stage_scene(base, stage);
    }
    let active_map: HashMap<&ObjectId, &LineDrawOverlay> = active.iter().map(|a| (&a.object, a)).collect();
    // Объекты, которые сейчас прорисовываются, не должны быть скрыты стадией до завершения сборки.
    let mut visible_stage = stage.clone();
    visible_stage.hidden.retain(|h| !active_map.contains_key(&ObjectId(h.clone())));
    let mut staged = stage_scene(base, &visible_stage);
    transform_nodes_for_line_draw(&mut staged.nodes, &active_map);
    staged
}

fn transform_nodes_for_line_draw(nodes: &mut [Node], active: &HashMap<&ObjectId, &LineDrawOverlay>) {
    for n in nodes {
        let Node::Group(g) = n else { continue };
        if let Some(id) = &g.object {
            if let Some(ov) = active.get(id) {
                let frame = line_draw_frame(ov.progress, ov.phase, ov.direction, ov.include_endpoints, ov.acceleration);
                apply_line_draw_to_object_group(g, &frame);
                continue;
            }
        }
        transform_nodes_for_line_draw(&mut g.children, active);
    }
}

fn apply_line_draw_to_object_group(g: &mut GroupNode, frame: &LineDrawFrame) {
    let stroke_info = find_part_path(&g.children, true);
    let fill_info = find_part_path(&g.children, false);
    let master_path = stroke_info.as_ref().or(fill_info.as_ref()).map(|(p, _)| p.clone());
    let synth_stroke = if stroke_info.is_none() {
        fill_info.as_ref().map(|(fill_path, col)| {
            let stroke_color = col.unwrap_or(Color::rgb(0, 122, 255));
            let mut synth_children = Vec::new();
            for &(u0, u1) in &frame.segments {
                let trimmed = trim_path(fill_path, u0, u1);
                if !trimmed.0.is_empty() {
                    synth_children.push(Node::Path(PathNode {
                        path: trimmed,
                        fill: None,
                        stroke: Some(StrokePaint { color: stroke_color, width: 2.0, dash: Vec::new(), round: false, round_join: true }),
                    }));
                }
            }
            synth_children
        })
    } else {
        None
    };

    rewrite_ld_children(&mut g.children, frame, master_path.as_ref(), synth_stroke.as_deref());
}

fn rewrite_ld_children(nodes: &mut Vec<Node>, frame: &LineDrawFrame, master_path: Option<&PathData>, synth_stroke: Option<&[Node]>) {
    let mut i = 0;
    while i < nodes.len() {
        let mut insert_synth = false;
        let remove = match &mut nodes[i] {
            Node::Group(g) => match g.line_draw_part {
                Some(LineDrawPart::Fill) => {
                    insert_synth = synth_stroke.is_some_and(|s| !s.is_empty());
                    if frame.fill_opacity <= 1e-4 {
                        true
                    } else {
                        g.opacity *= frame.fill_opacity;
                        false
                    }
                }
                Some(LineDrawPart::Text) => {
                    if frame.fill_opacity <= 1e-4 {
                        true
                    } else {
                        g.opacity *= frame.fill_opacity;
                        false
                    }
                }
                Some(LineDrawPart::Stroke) => {
                    if frame.segments.is_empty() {
                        true
                    } else {
                        trim_stroke_group(g, &frame.segments);
                        g.children.is_empty()
                    }
                }
                Some(LineDrawPart::HeadStart { tip_x, tip_y, angle_deg }) => {
                    apply_head_transform(g, &frame.start_head, master_path, tip_x, tip_y, angle_deg)
                }
                Some(LineDrawPart::HeadEnd { tip_x, tip_y, angle_deg }) => {
                    apply_head_transform(g, &frame.end_head, master_path, tip_x, tip_y, angle_deg)
                }
                None => {
                    rewrite_ld_children(&mut g.children, frame, master_path, synth_stroke);
                    false
                }
            },
            _ => false,
        };
        if remove {
            nodes.remove(i);
        } else {
            i += 1;
        }
        if insert_synth {
            if let Some(synth) = synth_stroke {
                nodes.insert(
                    i,
                    Node::Group(GroupNode {
                        line_draw_part: Some(LineDrawPart::Stroke),
                        children: synth.to_vec(),
                        ..GroupNode::default()
                    }),
                );
                i += 1;
            }
        }
    }
}

fn apply_head_transform(
    g: &mut GroupNode,
    head: &HeadFrame,
    master_path: Option<&PathData>,
    tip_x: f32,
    tip_y: f32,
    base_angle_deg: f32,
) -> bool {
    if !head.visible || head.opacity <= 1e-4 || head.scale <= 1e-4 {
        return true;
    }
    let Some(path) = master_path else {
        g.opacity *= head.opacity;
        return false;
    };
    let Some((pt, fwd_deg)) = sample_path(path, head.u) else {
        return true;
    };
    let target_deg = if head.forward_tangent { fwd_deg } else { fwd_deg + 180.0 };
    let delta = target_deg - base_angle_deg;
    let s = head.scale;
    let scale = Transform { a: s, d: s, ..Transform::IDENTITY };
    g.transform = Transform::translate(-tip_x, -tip_y)
        .then(&scale)
        .then(&Transform::rotate_about(delta, 0.0, 0.0))
        .then(&Transform::translate(pt.0, pt.1));
    g.opacity *= head.opacity;
    false
}

fn trim_stroke_group(g: &mut GroupNode, segments: &[(f32, f32)]) {
    let orig = std::mem::take(&mut g.children);
    let mut next = Vec::new();
    for child in orig {
        match child {
            Node::Path(p) => {
                // Обычная обводка (`stroke.is_some()`): обрезаем путь точно по длине.
                if p.stroke.is_some() {
                    for &(u0, u1) in segments {
                        let trimmed = trim_path(&p.path, u0, u1);
                        if !trimmed.0.is_empty() {
                            next.push(Node::Path(PathNode { path: trimmed, fill: p.fill.clone(), stroke: p.stroke.clone() }));
                        }
                    }
                } else {
                    // Кистевая обводка (залитый полигон без `stroke`): проявляем по прогрессу.
                    let frac: f32 = segments.iter().map(|(a, b)| (b - a).max(0.0)).sum();
                    if frac > 1e-4 {
                        next.push(Node::Path(p));
                    }
                }
            }
            Node::Group(mut sub) => {
                trim_stroke_group(&mut sub, segments);
                if !sub.children.is_empty() {
                    next.push(Node::Group(sub));
                }
            }
            other => next.push(other),
        }
    }
    g.children = next;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_and_sample_straight_line() {
        let line = PathData(vec![PathEl::MoveTo(0.0, 10.0), PathEl::LineTo(100.0, 10.0)]);
        let half = trim_path(&line, 0.0, 0.5);
        assert_eq!(half.0, vec![PathEl::MoveTo(0.0, 10.0), PathEl::LineTo(50.0, 10.0)]);

        let mid = trim_path(&line, 0.25, 0.75);
        assert_eq!(mid.0, vec![PathEl::MoveTo(25.0, 10.0), PathEl::LineTo(75.0, 10.0)]);

        let (pt, deg) = sample_path(&line, 0.6).unwrap();
        assert!((pt.0 - 60.0).abs() < 1e-3 && (pt.1 - 10.0).abs() < 1e-3);
        assert!(deg.abs() < 1e-3);
    }

    #[test]
    fn line_draw_frame_endpoints_on_vs_off_matches_keynote() {
        // Build In с включёнными концами: конечная стрелка едет за растущим кончиком.
        let f_on = line_draw_frame(0.5, BuildPhase::In, LineDrawDirection::StartToEnd, true, Acceleration::None);
        assert_eq!(f_on.segments, vec![(0.0, 0.5)]);
        assert!(f_on.end_head.visible);
        assert!((f_on.end_head.u - 0.5).abs() < 1e-4);

        // Build In с выключенными концами: конечная стрелка скрыта на 50%, появляется в конце.
        let f_off_mid = line_draw_frame(0.5, BuildPhase::In, LineDrawDirection::StartToEnd, false, Acceleration::None);
        assert_eq!(f_off_mid.segments, vec![(0.0, 0.5)]);
        assert!(!f_off_mid.end_head.visible);

        let f_off_end = line_draw_frame(1.0, BuildPhase::In, LineDrawDirection::StartToEnd, false, Acceleration::None);
        assert!(f_off_end.end_head.visible);
        assert!((f_off_end.end_head.u - 1.0).abs() < 1e-4);

        // Build Out «От начала к концу»: стирается от 0 к 1, конечная стрелка держится в конце до конца хода.
        let f_out = line_draw_frame(0.5, BuildPhase::Out, LineDrawDirection::StartToEnd, true, Acceleration::None);
        assert_eq!(f_out.segments, vec![(0.5, 1.0)]);
        assert!(f_out.end_head.visible);
        assert!((f_out.end_head.u - 1.0).abs() < 1e-4);
    }

    #[test]
    fn line_draw_frame_fill_fades_in_second_half() {
        let early = line_draw_frame(0.3, BuildPhase::In, LineDrawDirection::Clockwise, true, Acceleration::None);
        assert_eq!(early.fill_opacity, 0.0);
        let late = line_draw_frame(0.75, BuildPhase::In, LineDrawDirection::Clockwise, true, Acceleration::None);
        assert!((late.fill_opacity - 0.5).abs() < 1e-4);
        let done = line_draw_frame(1.0, BuildPhase::In, LineDrawDirection::Clockwise, true, Acceleration::None);
        assert!((done.fill_opacity - 1.0).abs() < 1e-4);
    }

    #[test]
    fn line_draw_frame_matches_shared_fixture() {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct HeadExpected {
            visible: bool,
            u: f32,
            forward_tangent: bool,
            scale: f32,
            opacity: f32,
        }
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Case {
            t: f32,
            phase: BuildPhase,
            direction: LineDrawDirection,
            include_endpoints: bool,
            acceleration: Acceleration,
            segments: Vec<(f32, f32)>,
            start_head: HeadExpected,
            end_head: HeadExpected,
            fill_opacity: f32,
        }
        #[derive(serde::Deserialize)]
        struct Fixture {
            cases: Vec<Case>,
        }
        let fixture: Fixture = serde_json::from_str(include_str!("../../../app/src/show/fixtures/lineDrawCases.json"))
            .expect("общий эталон lineDrawCases.json должен читаться");
        assert!(fixture.cases.len() >= 30);

        let check_head = |label: &str, got: HeadFrame, exp: &HeadExpected| {
            assert_eq!(got.visible, exp.visible, "{label}: visible");
            assert_eq!(got.forward_tangent, exp.forward_tangent, "{label}: forward_tangent");
            assert!((got.u - exp.u).abs() < 1e-4, "{label}: u got={} exp={}", got.u, exp.u);
            assert!((got.scale - exp.scale).abs() < 1e-4, "{label}: scale got={} exp={}", got.scale, exp.scale);
            assert!((got.opacity - exp.opacity).abs() < 1e-4, "{label}: opacity got={} exp={}", got.opacity, exp.opacity);
        };

        for (i, c) in fixture.cases.iter().enumerate() {
            let got = line_draw_frame(c.t, c.phase, c.direction, c.include_endpoints, c.acceleration);
            assert_eq!(got.segments.len(), c.segments.len(), "case #{i}: segments len");
            for (s, (&(ga, gb), &(ea, eb))) in got.segments.iter().zip(&c.segments).enumerate() {
                assert!((ga - ea).abs() < 1e-4 && (gb - eb).abs() < 1e-4, "case #{i} seg {s}: got=({ga},{gb}) exp=({ea},{eb})");
            }
            check_head(&format!("case #{i} start"), got.start_head, &c.start_head);
            check_head(&format!("case #{i} end"), got.end_head, &c.end_head);
            assert!(
                (got.fill_opacity - c.fill_opacity).abs() < 1e-4,
                "case #{i}: fill_opacity got={} exp={}",
                got.fill_opacity,
                c.fill_opacity
            );
        }
    }
}
