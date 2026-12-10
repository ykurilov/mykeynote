//! Соединительные линии, как в Keynote: после каждой команды концы линии
//! стоят на краях двух соединённых объектов, на прямой между их центрами.
//! Объект удалили — линия остаётся простой на прежнем месте.
use std::collections::HashMap;
use std::sync::Arc;

use mk_model::*;

pub(crate) fn follow_connections(p: &mut Presentation) {
    let size = p.slide_size;
    for slide in p.slides.iter_mut() {
        if !has_connection(&slide.objects) {
            continue;
        }
        let mut frames = HashMap::new();
        collect_frames(&slide.objects, &mut frames);
        let mut changes = Vec::new();
        plan(&slide.objects, &frames, size, &mut changes);
        if !changes.is_empty() {
            apply(&mut Arc::make_mut(slide).objects, &changes);
        }
    }
}

enum Change {
    Frame(ObjectId, Frame, Option<ShapeGeometry>),
    Detach(ObjectId),
}

fn has_connection(objects: &[SlideObject]) -> bool {
    objects.iter().any(|o| match &o.content {
        ObjectContent::Shape(s) => s.connection.is_some(),
        ObjectContent::Group(g) => has_connection(&g.objects),
        _ => false,
    })
}

fn collect_frames(objects: &[SlideObject], out: &mut HashMap<ObjectId, Frame>) {
    for o in objects {
        out.insert(o.id.clone(), o.frame);
        if let ObjectContent::Group(g) = &o.content {
            collect_frames(&g.objects, out);
        }
    }
}

fn plan(objects: &[SlideObject], frames: &HashMap<ObjectId, Frame>, size: Size, out: &mut Vec<Change>) {
    for o in objects {
        match &o.content {
            ObjectContent::Group(g) => plan(&g.objects, frames, size, out),
            ObjectContent::Shape(ShapeObject { connection: Some(c), geometry, .. }) => match (frames.get(&c.start), frames.get(&c.end)) {
                (Some(a), Some(b)) if c.start != o.id && c.end != o.id => match geometry {
                    ShapeGeometry::Line { elbow: Some(old), .. } => {
                        // Обход идёт по видимому габариту повёрнутых объектов.
                        let (a, b) = (&upright(a), &upright(b));
                        let offsets = (c.start_offset, c.end_offset);
                        let (f, e) = match old.via {
                            Some(via) => routed_elbow(a, b, via, Elbow::clearance(size), offsets, old),
                            None => elbow_route(a, b, old.middle, offsets),
                        };
                        if !same_frame(&f, &o.frame) || e != *old {
                            out.push(Change::Frame(o.id.clone(), f, Some(geometry.clone().with_elbow(Some(e)))));
                        }
                    }
                    _ => {
                        let f = connection_frame(a, b, o.frame.height, (c.start_offset, c.end_offset));
                        if !same_frame(&f, &o.frame) {
                            out.push(Change::Frame(o.id.clone(), f, None));
                        }
                    }
                },
                _ => out.push(Change::Detach(o.id.clone())),
            },
            _ => {}
        }
    }
}

fn apply(objects: &mut [SlideObject], changes: &[Change]) {
    for o in objects.iter_mut() {
        for c in changes {
            match c {
                Change::Frame(id, f, g) if *id == o.id => {
                    o.frame = *f;
                    if let (Some(g), ObjectContent::Shape(s)) = (g, &mut o.content) {
                        s.geometry = g.clone();
                    }
                }
                Change::Detach(id) if *id == o.id => {
                    if let ObjectContent::Shape(s) = &mut o.content {
                        s.detach();
                    }
                }
                _ => {}
            }
        }
        if let ObjectContent::Group(g) = &mut o.content {
            apply(&mut g.objects, changes);
        }
    }
}

fn same_frame(a: &Frame, b: &Frame) -> bool {
    let eq = |x: f64, y: f64| (x - y).abs() < 1e-6;
    eq(a.x, b.x) && eq(a.y, b.y) && eq(a.width, b.width) && eq(a.height, b.height) && eq(a.rotation, b.rotation)
}

/// Рамка линии от края `a` до края `b` по прямой между центрами; высота рамки — прежняя.
/// «Сдвиг» `offsets` отодвигает концы от краёв вдоль линии.
pub(crate) fn connection_frame(a: &Frame, b: &Frame, height: f64, offsets: (f64, f64)) -> Frame {
    let (ca, cb) = (a.center(), b.center());
    let (start, end) = (edge_toward(a, cb), edge_toward(b, ca));
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let len = dx.hypot(dy);
    let (ux, uy) = if len < 1e-9 { (0.0, 0.0) } else { (dx / len, dy / len) };
    // Сдвиги длиннее самой линии не разворачивают её назад: концы сходятся в точку в той же пропорции.
    let total = offsets.0.max(0.0) + offsets.1.max(0.0);
    let scale = if total > len && total > 0.0 { len / total } else { 1.0 };
    let offsets = (offsets.0.max(0.0) * scale, offsets.1.max(0.0) * scale);
    let start = (start.0 + ux * offsets.0, start.1 + uy * offsets.0);
    let end = (end.0 - ux * offsets.1, end.1 - uy * offsets.1);
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let width = dx.hypot(dy);
    let rotation = if width < 1e-9 { 0.0 } else { dy.atan2(dx).to_degrees().rem_euclid(360.0) };
    let (cx, cy) = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
    Frame { x: cx - width / 2.0, y: cy - height / 2.0, width, height, rotation }
}

/// Угловая линия между `a` и `b`, как «Углом» у Keynote: от середины стороны `a`, обращённой
/// к `b`, к середине обращённой стороны `b`. Объекты дальше друг от друга по горизонтали —
/// стороны левая и правая, первый отрезок горизонтальный; иначе верх и низ. Место поворота
/// (`middle`) прежнее. Рамка линии — габарит двух концов, без поворота.
pub(crate) fn elbow_route(a: &Frame, b: &Frame, middle: f64, offsets: (f64, f64)) -> (Frame, Elbow) {
    let (ca, cb) = (a.center(), b.center());
    let (dx, dy) = (cb.0 - ca.0, cb.1 - ca.1);
    let vertical = dy.abs() > dx.abs();
    // Середина стороны, отодвинутая наружу на «Сдвиг».
    let side = |f: &Frame, toward: f64, offset: f64| {
        let (cx, cy) = f.center();
        if vertical {
            (cx, cy + toward.signum() * (f.height / 2.0 + offset))
        } else {
            (cx + toward.signum() * (f.width / 2.0 + offset), cy)
        }
    };
    let toward = if vertical { dy } else { dx };
    let (s, e) = (side(a, toward, offsets.0), side(b, -toward, offsets.1));
    let frame = Frame::new(s.0.min(e.0), s.1.min(e.1), (e.0 - s.0).abs(), (e.1 - s.1).abs());
    (frame, Elbow::new(s.0 > e.0, s.1 > e.1, vertical, middle))
}

/// Угловая линия между `a` и `b` в обход через точку прохода `via` (см. `route_elbow`):
/// рамка — габарит пути, вершины — в долях рамки. Обойти нельзя — три отрезка, как раньше.
fn routed_elbow(a: &Frame, b: &Frame, via: (f64, f64), clearance: f64, offsets: (f64, f64), old: &Elbow) -> (Frame, Elbow) {
    let Some(path) = crate::route_elbow(a, b, via, clearance, offsets) else {
        let (f, e) = elbow_route(a, b, old.middle, offsets);
        return (f, e.with_via(Some(via)));
    };
    let (x0, x1) = path.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.0), hi.max(p.0)));
    let (y0, y1) = path.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
    let share = |v: f64, lo: f64, hi: f64| if hi - lo > 1e-9 { (v - lo) / (hi - lo) } else { 0.0 };
    let (s, e) = (path[0], path[path.len() - 1]);
    let mut elbow = Elbow::new(s.0 > e.0, s.1 > e.1, (path[1].0 - s.0).abs() < 1e-9, old.middle).with_via(Some(via));
    elbow.route = path.iter().map(|p| (share(p.0, x0, x1), share(p.1, y0, y1))).collect();
    (Frame::new(x0, y0, x1 - x0, y1 - y0), elbow)
}

/// Габарит повёрнутой рамки на слайде, без поворота.
fn upright(f: &Frame) -> Frame {
    if f.rotation.rem_euclid(360.0).abs() < 1e-9 {
        return *f;
    }
    let (s, c) = f.rotation.to_radians().sin_cos();
    let (w, h) = (f.width * c.abs() + f.height * s.abs(), f.width * s.abs() + f.height * c.abs());
    let (cx, cy) = f.center();
    Frame::new(cx - w / 2.0, cy - h / 2.0, w, h)
}

/// Точка, где луч из центра рамки к `target` выходит из рамки (с её поворотом).
fn edge_toward(f: &Frame, target: (f64, f64)) -> (f64, f64) {
    let (cx, cy) = f.center();
    let (sin, cos) = f.rotation.to_radians().sin_cos();
    // Направление в осях рамки.
    let (gx, gy) = (target.0 - cx, target.1 - cy);
    let (lx, ly) = (gx * cos + gy * sin, -gx * sin + gy * cos);
    let (hw, hh) = (f.width / 2.0, f.height / 2.0);
    let t = match (lx.abs() > 1e-12, ly.abs() > 1e-12) {
        (false, false) => return (cx, cy),
        (true, false) => hw / lx.abs(),
        (false, true) => hh / ly.abs(),
        (true, true) => (hw / lx.abs()).min(hh / ly.abs()),
    };
    (cx + gx * t, cy + gy * t)
}
