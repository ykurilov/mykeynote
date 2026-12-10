//! Логические операции над фигурами, как «Формат › Фигуры и линии» Keynote 14:
//! «Объединить», «Пересечение», «Вычесть», «Исключить». Замер 30.11: результат —
//! одна фигура со стилем нижней, рамка — по самому контуру без поворота,
//! «Вычесть» — нижняя фигура минус все остальные.
use flo_curves::bezier::path::{path_add, path_intersect, path_sub, BezierPath, SimpleBezierPath};
use flo_curves::{Bounds, BoundingBox, Coord2};
use mk_model::{Frame, ObjectContent, ShapeGeometry, SlideObject};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::geometry::shape_path;
use crate::scene::{PathEl, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ShapeCombine {
    Unite,
    Intersect,
    Subtract,
    Exclude,
}

/// Готовый контур: рамка на слайде и `d` в долях рамки (0..1), как у
/// [`ShapeGeometry::Path`].
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CombinedShape {
    pub frame: Frame,
    pub d: String,
}

/// Почему фигуры не объединились.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CombineFailure {
    /// Меньше двух фигур или среди них линия, открытый контур, не фигура.
    NotShapes,
    /// От фигур ничего не осталось (например, они не пересекаются).
    Empty,
    /// Контуры не удалось посчитать (сложное касание или вырожденная фигура).
    Failed,
    /// У фигуры больше `MAX_OUTLINE_POINTS` точек контура: «Разъединить» отказывает, а не виснет.
    TooManyParts,
}

/// Предел для «Разъединить» — сумма точек всех контуров: разбор вложенности сравнивает
/// каждый контур с каждым точку за точкой, и время растёт с этой суммой, а не с числом контуров.
pub const MAX_OUTLINE_POINTS: usize = 10_000;

/// Точность сшивки контуров, пт.
const ACCURACY: f64 = 0.01;

/// Фигура с замкнутым контуром: линии и открытые контуры не участвуют.
/// Как в Keynote 14 (замер 30.11), фигура с текстом внутри тоже не участвует.
pub fn shape_combinable(o: &SlideObject) -> bool {
    match &o.content {
        ObjectContent::Shape(s) if s.text.as_ref().is_some_and(|t| !t.body.is_empty()) => false,
        ObjectContent::Shape(s) => match &s.geometry {
            ShapeGeometry::Line { .. } => false,
            ShapeGeometry::Path { d, .. } => d.contains(['z', 'Z']),
            _ => true,
        },
        _ => false,
    }
}

/// Объединяет фигуры (снизу вверх по слою).
pub fn combine_shapes(objects: &[SlideObject], op: ShapeCombine) -> Result<CombinedShape, CombineFailure> {
    if objects.len() < 2 || !objects.iter().all(shape_combinable) {
        return Err(CombineFailure::NotShapes);
    }
    guarded(|| combine_outlines(objects, op))
}

/// «Разъединить», как у Keynote 14 (замер 30.11): фигура из нескольких отдельных
/// частей — по фигуре на часть, рамка — по контуру части, порядок — как в контуре.
/// Дыра (и всё, что в ней) остаётся в той части, что её окружает. Одна часть,
/// линия или фигура с текстом — `NotShapes`.
pub fn break_apart(o: &SlideObject) -> Result<Vec<CombinedShape>, CombineFailure> {
    if !shape_combinable(o) {
        return Err(CombineFailure::NotShapes);
    }
    let paths = outline(o);
    if paths.iter().map(|p| p.1.len()).sum::<usize>() > MAX_OUTLINE_POINTS {
        return Err(CombineFailure::TooManyParts);
    }
    let parts = std::panic::catch_unwind(|| split_parts(paths)).map_err(|_| CombineFailure::Failed)?;
    if parts.len() < 2 {
        return Err(CombineFailure::NotShapes);
    }
    parts.iter().map(|p| to_shape(p).filter(|c| c.frame.width.is_finite() && c.frame.height.is_finite()).ok_or(CombineFailure::Failed)).collect()
}

/// Части контура по вложенности: внешний контур (чётная глубина) со своими
/// дырами — контурами глубже на один уровень, у которых он ближайший окружающий.
fn split_parts(paths: Vec<SimpleBezierPath>) -> Vec<Vec<SimpleBezierPath>> {
    let polys: Vec<Vec<(f64, f64)>> = paths.iter().map(flatten).collect();
    let area: Vec<f64> = polys.iter().map(|p| polygon_area(p).abs()).collect();
    // Окружающие контуры: больше по площади и содержат точку контура.
    let around: Vec<Vec<usize>> = (0..paths.len())
        .map(|i| (0..paths.len()).filter(|&j| j != i && area[j] > area[i] && inside(&polys[j], polys[i][0])).collect())
        .collect();
    let mut parts: Vec<(usize, Vec<SimpleBezierPath>)> = Vec::new();
    for i in 0..paths.len() {
        if around[i].len() % 2 == 0 {
            parts.push((i, vec![paths[i].clone()]));
        }
    }
    for i in 0..paths.len() {
        if around[i].len() % 2 == 1 {
            // Ближайший окружающий — самый маленький из окружающих.
            let owner = around[i].iter().copied().min_by(|&a, &b| area[a].total_cmp(&area[b]));
            if let Some(part) = owner.and_then(|o| parts.iter_mut().find(|(k, _)| *k == o)) {
                part.1.push(paths[i].clone());
            }
        }
    }
    parts.into_iter().map(|(_, p)| p).collect()
}

/// Библиотека контуров может упасть на касаниях и вырожденных контурах:
/// падение — это «не получилось», а не обрушение окна или агента.
fn guarded(f: impl FnOnce() -> Option<CombinedShape>) -> Result<CombinedShape, CombineFailure> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(Some(c)) if c.frame.width.is_finite() && c.frame.height.is_finite() => Ok(c),
        Ok(Some(_)) => Err(CombineFailure::Failed),
        Ok(None) => Err(CombineFailure::Empty),
        Err(_) => Err(CombineFailure::Failed),
    }
}

fn combine_outlines(objects: &[SlideObject], op: ShapeCombine) -> Option<CombinedShape> {
    // Дыры входа (кольцо, контур из PPTX или пера) — в сторону, обратную краю.
    let mut outlines = objects.iter().map(|o| {
        let mut p = outline(o);
        orient_holes(&mut p);
        p
    });
    let mut acc = outlines.next()?;
    for next in outlines {
        acc = match op {
            ShapeCombine::Unite => path_add(&acc, &next, ACCURACY),
            ShapeCombine::Intersect => path_intersect(&acc, &next, ACCURACY),
            ShapeCombine::Subtract => path_sub(&acc, &next, ACCURACY),
            ShapeCombine::Exclude => {
                let only_acc: Vec<SimpleBezierPath> = path_sub(&acc, &next, ACCURACY);
                let only_next: Vec<SimpleBezierPath> = path_sub(&next, &acc, ACCURACY);
                path_add(&only_acc, &only_next, ACCURACY)
            }
        };
        if acc.is_empty() && op != ShapeCombine::Unite {
            return None;
        }
    }
    acc.retain(|p| !p.1.is_empty() && polygon_area(&flatten(p)).abs() > 1e-6);
    if acc.is_empty() {
        return None;
    }
    orient_holes(&mut acc);
    to_shape(&acc)
}

/// Контур фигуры на слайде: зеркало, поворот вокруг центра, сдвиг — как при отрисовке.
fn outline(o: &SlideObject) -> Vec<SimpleBezierPath> {
    let ObjectContent::Shape(shape) = &o.content else { return Vec::new() };
    let f = &o.frame;
    let (w, h) = (f.width as f32, f.height as f32);
    let t = Transform::flip(o.flip_horizontal, o.flip_vertical, w, h)
        .then(&Transform::rotate_about(f.rotation as f32, w / 2.0, h / 2.0))
        .then(&Transform::translate(f.x as f32, f.y as f32));
    let at = |x: f32, y: f32| {
        let (x, y) = t.apply(x, y);
        Coord2(x as f64, y as f64)
    };
    let mut paths: Vec<SimpleBezierPath> = Vec::new();
    let mut start = Coord2(0.0, 0.0);
    let mut cur = start;
    let mut curves: Vec<(Coord2, Coord2, Coord2)> = Vec::new();
    for el in &shape_path(&shape.geometry, w, h).0 {
        match *el {
            PathEl::MoveTo(x, y) => {
                finish(start, cur, &mut curves, &mut paths);
                start = at(x, y);
                cur = start;
            }
            PathEl::LineTo(x, y) => {
                let p = at(x, y);
                if !same(cur, p) {
                    curves.push(line(cur, p));
                    cur = p;
                }
            }
            PathEl::QuadTo(qx, qy, x, y) => {
                let (q, p) = (at(qx, qy), at(x, y));
                let c1 = Coord2(cur.0 + (q.0 - cur.0) * 2.0 / 3.0, cur.1 + (q.1 - cur.1) * 2.0 / 3.0);
                let c2 = Coord2(p.0 + (q.0 - p.0) * 2.0 / 3.0, p.1 + (q.1 - p.1) * 2.0 / 3.0);
                curves.push((c1, c2, p));
                cur = p;
            }
            PathEl::CubicTo(x1, y1, x2, y2, x, y) => {
                let p = at(x, y);
                curves.push((at(x1, y1), at(x2, y2), p));
                cur = p;
            }
            PathEl::Close => {
                finish(start, cur, &mut curves, &mut paths);
                cur = start;
            }
        }
    }
    finish(start, cur, &mut curves, &mut paths);
    paths
}

/// Замыкает часть контура отрезком к началу; вырожденные части отбрасываются.
fn finish(start: Coord2, cur: Coord2, curves: &mut Vec<(Coord2, Coord2, Coord2)>, paths: &mut Vec<SimpleBezierPath>) {
    if !same(cur, start) {
        curves.push(line(cur, start));
    }
    if curves.len() >= 2 {
        paths.push((start, std::mem::take(curves)));
    }
    curves.clear();
}

fn same(a: Coord2, b: Coord2) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

/// Отрезок как кривая: опорные точки на трети и двух третях.
fn line(a: Coord2, b: Coord2) -> (Coord2, Coord2, Coord2) {
    let d = (b.0 - a.0, b.1 - a.1);
    (Coord2(a.0 + d.0 / 3.0, a.1 + d.1 / 3.0), Coord2(a.0 + d.0 * 2.0 / 3.0, a.1 + d.1 * 2.0 / 3.0), b)
}

/// Кривая лежит на прямой между концами: пишется отрезком.
fn is_straight(a: Coord2, c1: Coord2, c2: Coord2, b: Coord2) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-12 {
        return same(a, c1) && same(a, c2);
    }
    [c1, c2].iter().all(|c| {
        let (px, py) = (c.0 - a.0, c.1 - a.1);
        let off = (px * dy - py * dx).abs() / len2.sqrt();
        let along = (px * dx + py * dy) / len2;
        off < 1e-3 && (-1e-6..=1.0 + 1e-6).contains(&along)
    })
}

fn flatten(p: &SimpleBezierPath) -> Vec<(f64, f64)> {
    let mut pts = vec![(p.0 .0, p.0 .1)];
    let mut cur = p.0;
    for &(c1, c2, e) in &p.1 {
        for i in 1..=16 {
            let t = i as f64 / 16.0;
            let m = 1.0 - t;
            let (a, b, c, d) = (m * m * m, 3.0 * m * m * t, 3.0 * m * t * t, t * t * t);
            pts.push((a * cur.0 + b * c1.0 + c * c2.0 + d * e.0, a * cur.1 + b * c1.1 + c * c2.1 + d * e.1));
        }
        cur = e;
    }
    pts
}

fn polygon_area(pts: &[(f64, f64)]) -> f64 {
    (0..pts.len()).map(|i| { let (a, b) = (pts[i], pts[(i + 1) % pts.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f64>() / 2.0
}

fn inside(pts: &[(f64, f64)], (px, py): (f64, f64)) -> bool {
    let mut odd = false;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        if (a.1 > py) != (b.1 > py) && px < a.0 + (py - a.1) / (b.1 - a.1) * (b.0 - a.0) {
            odd = !odd;
        }
    }
    odd
}

/// Части контура читаются по правилу «чётно-нечётно». Внешние контуры
/// обходятся в одну сторону, дыры — в другую: тогда и ненулевое правило
/// заливки (отрисовка, PPTX) оставляет дыры пустыми.
fn orient_holes(paths: &mut [SimpleBezierPath]) {
    let polys: Vec<Vec<(f64, f64)>> = paths.iter().map(flatten).collect();
    for i in 0..paths.len() {
        // Середина первого отрезка ломаной, чуть сдвинутая внутрь части:
        // на общем крае с соседней частью проверка «внутри» неоднозначна.
        let positive = polygon_area(&polys[i]) > 0.0;
        let (a, b) = (polys[i][0], polys[i][1]);
        let side = if positive { 1e-3 } else { -1e-3 };
        let probe = ((a.0 + b.0) / 2.0 - (b.1 - a.1) * side, (a.1 + b.1) / 2.0 + (b.0 - a.0) * side);
        // Вложить часть может только бо́льшая: на общем крае точка меньшей
        // части лежит и «внутри» соседней, хотя та в ней не помещается.
        let size = polygon_area(&polys[i]).abs();
        let depth = (0..polys.len()).filter(|&j| j != i && polygon_area(&polys[j]).abs() > size && inside(&polys[j], probe)).count();
        if positive != (depth % 2 == 0) {
            paths[i] = reversed(&paths[i]);
        }
    }
}

fn reversed(p: &SimpleBezierPath) -> SimpleBezierPath {
    let mut points = vec![p.0];
    points.extend(p.1.iter().map(|c| c.2));
    let end = *points.last().unwrap();
    let mut curves = Vec::with_capacity(p.1.len());
    for i in (0..p.1.len()).rev() {
        let (c1, c2, _) = p.1[i];
        curves.push((c2, c1, points[i]));
    }
    (end, curves)
}

fn to_shape(paths: &[SimpleBezierPath]) -> Option<CombinedShape> {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for p in paths {
        let b: Bounds<Coord2> = p.bounding_box();
        let (lo, hi) = (b.min(), b.max());
        x0 = x0.min(lo.0);
        y0 = y0.min(lo.1);
        x1 = x1.max(hi.0);
        y1 = y1.max(hi.1);
    }
    let (w, h) = (x1 - x0, y1 - y0);
    if !(w > 1e-6 && h > 1e-6) {
        return None;
    }
    let n = |c: Coord2| format!("{} {}", num((c.0 - x0) / w), num((c.1 - y0) / h));
    let mut d = String::new();
    for p in paths {
        if !d.is_empty() {
            d.push(' ');
        }
        d.push_str(&format!("M{}", n(p.0)));
        let mut cur = p.0;
        for &(c1, c2, e) in &p.1 {
            if is_straight(cur, c1, c2, e) {
                d.push_str(&format!(" L{}", n(e)));
            } else {
                d.push_str(&format!(" C{} {} {}", n(c1), n(c2), n(e)));
            }
            cur = e;
        }
        d.push_str(" Z");
    }
    Some(CombinedShape { frame: Frame::new(x0, y0, w, h), d })
}

/// Доля рамки: шесть знаков, без лишних нулей.
fn num(v: f64) -> String {
    let s = format!("{:.6}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_panic_is_a_failure() {
        assert_eq!(guarded(|| panic!("сбой контуров")), Err(CombineFailure::Failed));
        assert_eq!(guarded(|| None), Err(CombineFailure::Empty));
        let bad = CombinedShape { frame: Frame::new(0.0, 0.0, f64::NAN, 1.0), d: String::new() };
        assert_eq!(guarded(|| Some(bad)), Err(CombineFailure::Failed));
    }

    #[test]
    fn probe_sits_inside_the_part() {
        // Квадрат и дыра, касающаяся его края: дыра должна обходиться против края.
        let sq = |x0: f64, y0: f64, s: f64| -> SimpleBezierPath {
            let pts = [Coord2(x0, y0), Coord2(x0 + s, y0), Coord2(x0 + s, y0 + s), Coord2(x0, y0 + s)];
            (pts[0], (0..4).map(|i| line(pts[i], pts[(i + 1) % 4])).collect())
        };
        let mut paths = vec![sq(0.0, 0.0, 100.0), sq(0.0, 0.0, 50.0)];
        orient_holes(&mut paths);
        let a: Vec<f64> = paths.iter().map(|p| polygon_area(&flatten(p))).collect();
        assert!(a[0].signum() != a[1].signum(), "{a:?}");
    }
}
