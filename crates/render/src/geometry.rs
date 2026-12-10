//! Контуры фигур в координатах рамки (0..w, 0..h).
use std::f32::consts::PI;

use mk_model::{LineEnd, ShapeGeometry};

use crate::scene::{PathData, PathEl};

/// Коэффициент кубической кривой для четверти окружности.
const K: f32 = 0.552_284_8;

/// Контур фигуры. Для линии возвращается сама линия (без заливки) и наконечники.
pub(crate) fn shape_path(geometry: &ShapeGeometry, w: f32, h: f32) -> PathData {
    use PathEl::*;
    match geometry {
        ShapeGeometry::Rectangle => PathData::rect(0.0, 0.0, w, h),
        ShapeGeometry::RoundedRectangle { corner_radius } => rounded_rect(w, h, *corner_radius as f32),
        ShapeGeometry::Ellipse => ellipse(w / 2.0, h / 2.0, w / 2.0, h / 2.0),
        ShapeGeometry::Triangle => PathData(vec![MoveTo(w / 2.0, 0.0), LineTo(w, h), LineTo(0.0, h), Close]),
        ShapeGeometry::Diamond => PathData(vec![MoveTo(w / 2.0, 0.0), LineTo(w, h / 2.0), LineTo(w / 2.0, h), LineTo(0.0, h / 2.0), Close]),
        ShapeGeometry::Polygon { sides } => {
            let n = (*sides).max(3);
            star_like(w, h, (0..n).map(|_| 1.0).collect())
        }
        ShapeGeometry::Star { points, inner_ratio } => {
            let n = (*points).max(3);
            let inner = (*inner_ratio as f32).clamp(0.05, 1.0);
            star_like(w, h, (0..n * 2).map(|i| if i % 2 == 0 { 1.0 } else { inner }).collect())
        }
        ShapeGeometry::Arrow => {
            let head = (h * 0.8).min(w * 0.5);
            let t = h * 0.25;
            PathData(vec![
                MoveTo(0.0, t),
                LineTo(w - head, t),
                LineTo(w - head, 0.0),
                LineTo(w, h / 2.0),
                LineTo(w - head, h),
                LineTo(w - head, h - t),
                LineTo(0.0, h - t),
                Close,
            ])
        }
        ShapeGeometry::Line { elbow: Some(e), .. } => elbow_path(e, w, h),
        ShapeGeometry::Line { bend: None, .. } => PathData(vec![MoveTo(0.0, h / 2.0), LineTo(w, h / 2.0)]),
        // Кривая проходит через середину, сдвинутую на изгиб: опорная точка — вдвое дальше.
        ShapeGeometry::Line { bend: Some(b), .. } => PathData(vec![MoveTo(0.0, h / 2.0), QuadTo(w / 2.0, h / 2.0 - 2.0 * *b as f32, w, h / 2.0)]),
        ShapeGeometry::Path { d, .. } => custom_path(d, w, h),
        ShapeGeometry::RightTriangle | ShapeGeometry::DoubleArrow | ShapeGeometry::QuoteBubble | ShapeGeometry::Callout => {
            custom_path(&geometry.preset_outline(w as f64, h as f64).unwrap_or_default(), w, h)
        }
    }
}

/// Концы линии, как в списке «Концы» Keynote: что заливается цветом обводки
/// и что обводится ею же (пустые круг, квадрат, открытая стрелка, черта).
/// У кривой концы смотрят вдоль неё.
pub(crate) struct LineHeads {
    pub filled: PathData,
    pub outlined: PathData,
}

/// Один наконечник линии (начальный или конечный) с точкой острия и углом наружу (для «Прорисовки линии»).
pub(crate) struct LineHeadPart {
    pub heads: LineHeads,
    pub tip_x: f32,
    pub tip_y: f32,
    pub angle_deg: f32,
}

/// Раздельно начальный и конечный наконечники линии (используется при сборке сцены для «Прорисовки линии»).
pub(crate) fn line_head_parts(geometry: &ShapeGeometry, w: f32, h: f32, stroke_width: f32) -> Option<(Option<LineHeadPart>, Option<LineHeadPart>)> {
    let (start, end) = geometry.line_ends()?;
    if start == LineEnd::None && end == LineEnd::None {
        return None;
    }
    let tips = match geometry {
        ShapeGeometry::Line { elbow: Some(e), .. } => path_tips(&elbow_path(e, w, h))?,
        ShapeGeometry::Line { bend, .. } => {
            let y = h / 2.0;
            let control = (w / 2.0, y - 2.0 * bend.unwrap_or(0.0) as f32);
            [((0.0, y), control), ((w, y), control)]
        }
        ShapeGeometry::Path { d, .. } => path_tips(&custom_path(d, w, h))?,
        _ => return None,
    };
    let make = |kind: LineEnd, (tip, control): (Pt, Pt)| -> Option<LineHeadPart> {
        if kind == LineEnd::None {
            return None;
        }
        let (dx, dy) = (tip.0 - control.0, tip.1 - control.1);
        let angle_deg = dy.atan2(dx).to_degrees();
        let heads = heads_at([(kind, (tip, control)), (LineEnd::None, (tip, control))], stroke_width);
        Some(LineHeadPart { heads, tip_x: tip.0, tip_y: tip.1, angle_deg })
    };
    Some((make(start, tips[0]), make(end, tips[1])))
}

#[allow(dead_code)]
pub(crate) fn line_heads(geometry: &ShapeGeometry, w: f32, h: f32, stroke_width: f32) -> Option<LineHeads> {
    let (start, end) = geometry.line_ends()?;
    if start == LineEnd::None && end == LineEnd::None {
        return None;
    }
    // Концы: где остриё и откуда к нему подходит линия.
    let tips = match geometry {
        ShapeGeometry::Line { elbow: Some(e), .. } => path_tips(&elbow_path(e, w, h))?,
        ShapeGeometry::Line { bend, .. } => {
            let y = h / 2.0;
            let control = (w / 2.0, y - 2.0 * bend.unwrap_or(0.0) as f32);
            [((0.0, y), control), ((w, y), control)]
        }
        ShapeGeometry::Path { d, .. } => path_tips(&custom_path(d, w, h))?,
        _ => return None,
    };
    Some(heads_at([(start, tips[0]), (end, tips[1])], stroke_width))
}

/// Концы `kind` у острия `tip`, к которому линия подходит от `control`.
pub(crate) fn heads_at(ends: [(LineEnd, (Pt, Pt)); 2], stroke_width: f32) -> LineHeads {
    use PathEl::*;
    let len = (stroke_width * 4.0).max(8.0);
    let half = len * 0.6;
    let r = half * 0.75;
    let mut heads = LineHeads { filled: PathData::default(), outlined: PathData::default() };
    for (kind, (tip, control)) in ends {
        if kind == LineEnd::None {
            continue;
        }
        // u — наружу вдоль линии, n — поперёк; p(a, b): на a назад от конца и на b вбок.
        let (dx, dy) = (tip.0 - control.0, tip.1 - control.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (ux, uy) = (dx / l, dy / l);
        let p = |a: f32, b: f32| (tip.0 - ux * a - uy * b, tip.1 - uy * a + ux * b);
        let poly = |pts: &[(f32, f32)], close: bool| {
            let mut v: Vec<PathEl> = pts.iter().enumerate().map(|(i, q)| if i == 0 { MoveTo(q.0, q.1) } else { LineTo(q.0, q.1) }).collect();
            if close {
                v.push(Close);
            }
            v
        };
        let els = match kind {
            LineEnd::None => continue,
            LineEnd::Arrow => poly(&[p(0.0, 0.0), p(len, half), p(len, -half)], true),
            LineEnd::BarbedArrow => poly(&[p(0.0, 0.0), p(len, half), p(len * 0.7, 0.0), p(len, -half)], true),
            LineEnd::OpenArrow => poly(&[p(len, half), p(0.0, 0.0), p(len, -half)], false),
            LineEnd::InvertedArrow => poly(&[p(0.0, half), p(len, 0.0), p(0.0, -half)], true),
            LineEnd::Diamond => poly(&[p(-r, 0.0), p(0.0, r), p(r, 0.0), p(0.0, -r)], true),
            LineEnd::Square | LineEnd::OpenSquare => poly(&[p(-r, r), p(r, r), p(r, -r), p(-r, -r)], true),
            LineEnd::Circle | LineEnd::OpenCircle => ellipse(tip.0, tip.1, r, r).0,
            LineEnd::Bar => poly(&[p(0.0, half), p(0.0, -half)], false),
        };
        let into = if kind.is_open() { &mut heads.outlined } else { &mut heads.filled };
        into.0.extend(els);
    }
    heads
}

/// Угловая линия: ломаная от угла рамки к противоположному.
fn elbow_path(e: &mk_model::Elbow, w: f32, h: f32) -> PathData {
    use PathEl::*;
    let pts = e.points(w as f64, h as f64);
    PathData(pts.iter().enumerate().map(|(i, &(x, y))| if i == 0 { MoveTo(x as f32, y as f32) } else { LineTo(x as f32, y as f32) }).collect())
}

type Pt = (f32, f32);

/// Начало и конец открытого контура: остриё и ближайшая точка, отличная от него, — по ней
/// конец смотрит вдоль кривой.
fn path_tips(path: &PathData) -> Option<[(Pt, Pt); 2]> {
    use PathEl::*;
    let far = |tip: Pt, pts: &[Pt]| pts.iter().copied().find(|p| (p.0 - tip.0).hypot(p.1 - tip.1) > 1e-3);
    // Точки каждого отрезка по порядку: от начала к концу.
    let mut segs: Vec<(Pt, Vec<Pt>)> = Vec::new();
    let mut at: Pt = (0.0, 0.0);
    for el in &path.0 {
        let pts = match *el {
            MoveTo(x, y) => {
                at = (x, y);
                continue;
            }
            LineTo(x, y) => vec![(x, y)],
            QuadTo(a, b, x, y) => vec![(a, b), (x, y)],
            CubicTo(a, b, c, d, x, y) => vec![(a, b), (c, d), (x, y)],
            Close => continue,
        };
        let from = at;
        at = *pts.last()?;
        segs.push((from, pts));
    }
    let (first_from, first_pts) = segs.first()?;
    let (last_from, last_pts) = segs.last()?;
    let start = (*first_from, far(*first_from, first_pts)?);
    let end_tip = *last_pts.last()?;
    let mut back: Vec<Pt> = last_pts.iter().rev().skip(1).copied().collect();
    back.push(*last_from);
    let end = (end_tip, far(end_tip, &back)?);
    Some([start, end])
}

pub(crate) fn rounded_rect(w: f32, h: f32, r: f32) -> PathData {
    use PathEl::*;
    let r = r.clamp(0.0, w.min(h) / 2.0);
    if r == 0.0 {
        return PathData::rect(0.0, 0.0, w, h);
    }
    let k = r * K;
    PathData(vec![
        MoveTo(r, 0.0),
        LineTo(w - r, 0.0),
        CubicTo(w - r + k, 0.0, w, r - k, w, r),
        LineTo(w, h - r),
        CubicTo(w, h - r + k, w - r + k, h, w - r, h),
        LineTo(r, h),
        CubicTo(r - k, h, 0.0, h - r + k, 0.0, h - r),
        LineTo(0.0, r),
        CubicTo(0.0, r - k, r - k, 0.0, r, 0.0),
        Close,
    ])
}

pub(crate) fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> PathData {
    use PathEl::*;
    let (kx, ky) = (rx * K, ry * K);
    PathData(vec![
        MoveTo(cx + rx, cy),
        CubicTo(cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry),
        CubicTo(cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy),
        CubicTo(cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry),
        CubicTo(cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy),
        Close,
    ])
}

/// Многоугольник с вершинами по кругу (начиная сверху), радиусы — доли от рамки.
fn star_like(w: f32, h: f32, radii: Vec<f32>) -> PathData {
    let n = radii.len();
    let mut els = Vec::with_capacity(n + 1);
    for (i, r) in radii.iter().enumerate() {
        let a = -PI / 2.0 + 2.0 * PI * i as f32 / n as f32;
        let x = w / 2.0 + a.cos() * w / 2.0 * r;
        let y = h / 2.0 + a.sin() * h / 2.0 * r;
        els.push(if i == 0 { PathEl::MoveTo(x, y) } else { PathEl::LineTo(x, y) });
    }
    els.push(PathEl::Close);
    PathData(els)
}

/// SVG path в координатах 0..1 → координаты рамки. Неверный путь даёт пустой контур.
fn custom_path(d: &str, w: f32, h: f32) -> PathData {
    use svgtypes::SimplePathSegment as S;
    let mut els = Vec::new();
    for seg in svgtypes::SimplifyingPathParser::from(d) {
        let Ok(seg) = seg else { return PathData::default() };
        let (sx, sy) = (|x: f64| x as f32 * w, |y: f64| y as f32 * h);
        els.push(match seg {
            S::MoveTo { x, y } => PathEl::MoveTo(sx(x), sy(y)),
            S::LineTo { x, y } => PathEl::LineTo(sx(x), sy(y)),
            S::Quadratic { x1, y1, x, y } => PathEl::QuadTo(sx(x1), sy(y1), sx(x), sy(y)),
            S::CurveTo { x1, y1, x2, y2, x, y } => PathEl::CubicTo(sx(x1), sy(y1), sx(x2), sy(y2), sx(x), sy(y)),
            S::ClosePath => PathEl::Close,
        });
    }
    PathData(els)
}

/// «Сбросить манипуляторы текста и объекта» (замер Keynote 14 k12): контур фигуры
/// того же вида в долях рамки (0..1), как `d` у [`ShapeGeometry::Path`]. Линия и
/// готовый контур ручек не имеют — `None`.
pub fn handles_reset_d(geometry: &ShapeGeometry, w: f64, h: f64) -> Option<String> {
    use std::fmt::Write;
    if matches!(geometry, ShapeGeometry::Line { .. } | ShapeGeometry::Path { .. }) || !(w > 0.0 && h > 0.0) {
        return None;
    }
    let (w, h) = (w as f32, h as f32);
    let p = |x: f32, y: f32| format!("{} {}", unit(x / w), unit(y / h));
    let mut d = String::new();
    for el in shape_path(geometry, w, h).0 {
        let _ = match el {
            PathEl::MoveTo(x, y) => write!(d, "M{}", p(x, y)),
            PathEl::LineTo(x, y) => write!(d, "L{}", p(x, y)),
            PathEl::QuadTo(a, b, x, y) => write!(d, "Q{} {}", p(a, b), p(x, y)),
            PathEl::CubicTo(a, b, c, e, x, y) => write!(d, "C{} {} {}", p(a, b), p(c, e), p(x, y)),
            PathEl::Close => write!(d, "Z"),
        };
    }
    (!d.is_empty()).then_some(d)
}

/// Доля рамки с точностью до десятитысячной, без лишних нулей.
fn unit(v: f32) -> String {
    let r = (v as f64 * 10_000.0).round() / 10_000.0;
    if r == 0.0 { "0".into() } else { format!("{r}") }
}
