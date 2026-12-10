//! Кисти обводки — как в списке «Тип линии» Keynote: мел, перьевая кисть,
//! каллиграфия, сухая кисть, перо. Текстур нет: каждая кисть — свой контур,
//! который заливается цветом обводки. Контур строится по осевой линии пути
//! с шумом от длины дуги, поэтому одна и та же фигура рисуется одинаково.
//!
//! Все кольца одного узла идут в одном пути с правилом «ненулевого обхода»:
//! закрашенное — против часовой стрелки (площадь > 0), дырки — по часовой.
use mk_model::{Color, DashStyle};

use crate::scene::*;

type P = (f32, f32);

/// Контур кисти, залитый цветом обводки. `None` — путь пустой.
/// `headed` — на каком конце открытого пути (начало, конец) стоит наконечник.
pub(crate) fn brush_node(path: &PathData, kind: DashStyle, color: Color, width: f32, headed: [bool; 2]) -> Option<Node> {
    let outline = cached_outline(path, kind, width, headed)?;
    Some(Node::Path(PathNode { path: outline, fill: Some(Paint::Solid(color)), stroke: None }))
}

/// Готовые контуры по ключу (путь, кисть, толщина): при перетаскивании сцена строится
/// на каждом кадре, а длинный тонкий путь — тысячи точек.
struct OutlineCache {
    entries: Vec<(PathData, DashStyle, u32, [bool; 2], Option<PathData>)>,
}

const CACHE_SIZE: usize = 64;

static CACHE: std::sync::Mutex<OutlineCache> = std::sync::Mutex::new(OutlineCache { entries: Vec::new() });

// Сколько контуров построено в этом потоке: тесты идут параллельно и рисуют кисти.
#[cfg(test)]
thread_local!(static COMPUTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

fn cached_outline(path: &PathData, kind: DashStyle, width: f32, headed: [bool; 2]) -> Option<PathData> {
    let key = width.to_bits();
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = cache.entries.iter().position(|(p, k, w, h, _)| *k == kind && *w == key && *h == headed && p == path) {
        // Свежий — в конец, вытесняется самый давний.
        let hit = cache.entries.remove(i);
        let out = hit.4.clone();
        cache.entries.push(hit);
        return out;
    }
    drop(cache);
    let out = outline(path, kind, width, headed);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if cache.entries.len() >= CACHE_SIZE {
        cache.entries.remove(0);
    }
    cache.entries.push((path.clone(), kind, key, headed, out.clone()));
    out
}

fn outline(path: &PathData, kind: DashStyle, width: f32, headed: [bool; 2]) -> Option<PathData> {
    #[cfg(test)]
    COMPUTED.set(COMPUTED.get() + 1);
    // Под наконечником линия уходит внутрь стрелки, как у Keynote: острие — только стрелка.
    let tuck = 2.0 * head_width(kind, width);
    let width = keynote_width(kind, width);
    let mut rings: Vec<Vec<P>> = Vec::new();
    let mut lines = polylines(path, width);
    let last = lines.len().saturating_sub(1);
    for (i, (pts, closed)) in lines.iter_mut().enumerate() {
        if !*closed {
            if headed[0] && i == 0 {
                trim_start(pts, tuck);
            }
            if headed[1] && i == last {
                pts.reverse();
                trim_start(pts, tuck);
                pts.reverse();
            }
        }
    }
    for (i, (pts, closed)) in lines.into_iter().enumerate() {
        if pts.len() < 2 {
            continue;
        }
        let seed = i as u32 * 97;
        match kind {
            DashStyle::Chalk => chalk(&pts, closed, width, seed, &mut rings),
            DashStyle::Brush => brush(&pts, closed, width, seed, &mut rings),
            DashStyle::Calligraphy => calligraphy(&pts, closed, width, &mut rings),
            DashStyle::DryBrush => dry_brush(&pts, closed, width, seed, &mut rings),
            _ => pen(&pts, closed, width, seed, headed, &mut rings),
        }
    }
    let mut els = Vec::new();
    for r in rings.iter().filter(|r| r.len() >= 3) {
        els.push(PathEl::MoveTo(r[0].0, r[0].1));
        els.extend(r[1..].iter().map(|p| PathEl::LineTo(p.0, p.1)));
        els.push(PathEl::Close);
    }
    (!els.is_empty()).then_some(PathData(els))
}

/// Толщина, по которой строится наконечник на линии-кисти: у Keynote он крупнее, чем у
/// сплошной линии той же толщины (кадр s71, 8 пт: сплошная 38, перьевая 63, перо 53, мел 69).
pub(super) fn head_width(kind: DashStyle, w: f32) -> f32 {
    w * match kind {
        DashStyle::Brush => 1.66,
        DashStyle::Pen => 1.39,
        DashStyle::Chalk => 1.82,
        _ => 1.5,
    }
}

/// Толщина мазка у Keynote: для перьевой кисти, каллиграфии, сухой кисти и пера растёт
/// медленнее толщины линии (замер s67 при 8 и 24 пт); для мела (Chalk2) по прямому замеру
/// живого Keynote 14.5 на 8, 12 и 22 пт мазок почти линеен (~0,87× толщины: 7,6 / 10,9 / 18,7 пт).
/// До 8 пт — пропорционально, дальше — степенью.
fn keynote_width(kind: DashStyle, w: f32) -> f32 {
    let (k, p) = match kind {
        DashStyle::Chalk => (0.87, 0.97),
        DashStyle::Brush => (1.85, 0.35),
        DashStyle::Calligraphy => (1.5, 0.32),
        DashStyle::DryBrush => (1.35, 0.45),
        _ => (1.06, 0.52),
    };
    if w <= 8.0 {
        k * w
    } else {
        k * 8.0 * (w / 8.0).powf(p)
    }
}

/// Наконечник на линии-кисти — мазком той же кисти, как у Keynote (кадр s75):
/// у перьевой кисти и пера углы скруглены и край неровный, у мела и сухой кисти
/// край рваный и внутри зерно. Каллиграфия — чистый наконечник.
pub(super) fn brush_head(head: &PathData, kind: DashStyle, width: f32) -> PathData {
    let (radius, amp, freq, grain) = match kind {
        DashStyle::Brush => (0.7, 0.1, 0.8, false),
        DashStyle::Pen => (0.8, 0.08, 1.2, false),
        DashStyle::Chalk => (0.3, 0.14, 0.3, true),
        DashStyle::DryBrush => (0.3, 0.14, 0.3, true),
        _ => return head.clone(),
    };
    let w = width;
    let mut rings: Vec<Vec<P>> = Vec::new();
    for (k, (pts, closed)) in polylines(head, w).into_iter().enumerate() {
        if !closed || pts.len() < 3 {
            continue;
        }
        let seed = 700 + k as u32 * 31;
        let round = round_corners(&oriented(pts, true), radius * w);
        let (p, s) = resample(&round, true, (w * 0.12).max(0.4));
        let n = p.len();
        // Край: сдвиг наружу по нормали на шум; у мела ещё мелкая рвань.
        let edge: Vec<P> = (0..n)
            .map(|i| {
                let (a, b) = (p[(i + n - 1) % n], p[(i + 1) % n]);
                let nn = normal(a, b);
                let mut d = amp * w * noise(s[i] / (freq * w), seed);
                if grain {
                    d += amp * w * 0.6 * hash((s[i] / (0.15 * w)) as i64, seed + 1);
                }
                (p[i].0 - nn.0 * d, p[i].1 - nn.1 * d)
            })
            .collect();
        if grain {
            grain_holes(&round, w, seed + 2, &mut rings);
        }
        rings.push(oriented(edge, true));
    }
    let mut els = Vec::new();
    for r in rings.iter().filter(|r| r.len() >= 3) {
        els.push(PathEl::MoveTo(r[0].0, r[0].1));
        els.extend(r[1..].iter().map(|p| PathEl::LineTo(p.0, p.1)));
        els.push(PathEl::Close);
    }
    PathData(els)
}

/// Углы кольца скруглены дугой: на каждом углу срез не больше `r` и не больше трети стороны.
fn round_corners(pts: &[P], r: f32) -> Vec<P> {
    let n = pts.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, v, b) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let (ca, cb) = (r.min(dist(a, v) / 3.0), r.min(dist(v, b) / 3.0));
        let (ua, ub) = (unit(v, a), unit(v, b));
        let (p0, p1) = ((v.0 + ua.0 * ca, v.1 + ua.1 * ca), (v.0 + ub.0 * cb, v.1 + ub.1 * cb));
        for j in 0..=6 {
            let t = j as f32 / 6.0;
            let u = 1.0 - t;
            out.push((u * u * p0.0 + 2.0 * u * t * v.0 + t * t * p1.0, u * u * p0.1 + 2.0 * u * t * v.1 + t * t * p1.1));
        }
    }
    out
}

/// Зерно мела: мелкие дырки по сетке внутри кольца, не касаясь края и друг друга.
fn grain_holes(ring: &[P], w: f32, seed: u32, rings: &mut Vec<Vec<P>>) {
    let cell = 0.36 * w;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in ring {
        (x0, y0, x1, y1) = (x0.min(p.0), y0.min(p.1), x1.max(p.0), y1.max(p.1));
    }
    let (nx, ny) = (((x1 - x0) / cell) as i64, ((y1 - y0) / cell) as i64);
    for gy in 0..=ny {
        for gx in 0..=nx {
            let id = gy * 1000 + gx;
            if hash(id, seed) < -0.1 {
                continue;
            }
            let half = cell * (0.13 + 0.09 * hash(id, seed + 1));
            let c = (x0 + (gx as f32 + 0.5) * cell + 0.3 * cell * hash(id, seed + 2), y0 + (gy as f32 + 0.5) * cell + 0.3 * cell * hash(id, seed + 3));
            let hole = vec![(c.0 - half, c.1 - half * 0.7), (c.0 + half * 0.8, c.1 - half), (c.0 + half, c.1 + half * 0.6), (c.0 - half * 0.6, c.1 + half)];
            if hole.iter().all(|&q| inside(ring, q) && edge_distance(ring, q) > 0.12 * w) {
                rings.push(oriented(hole, false));
            }
        }
    }
}

fn inside(ring: &[P], q: P) -> bool {
    let n = ring.len();
    let mut c = false;
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        if (a.1 > q.1) != (b.1 > q.1) && q.0 < a.0 + (q.1 - a.1) * (b.0 - a.0) / (b.1 - a.1) {
            c = !c;
        }
    }
    c
}

fn edge_distance(ring: &[P], q: P) -> f32 {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = (((q.0 - a.0) * dx + (q.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
            dist(q, (a.0 + dx * t, a.1 + dy * t))
        })
        .fold(f32::MAX, f32::min)
}

// ---------- Осевая линия

/// Ломаные пути (кривые разбиты на отрезки) и замкнутость каждой.
fn polylines(path: &PathData, width: f32) -> Vec<(Vec<P>, bool)> {
    let tol = (width * 0.1).clamp(0.2, 1.5);
    let mut out = Vec::new();
    let mut cur: Vec<P> = Vec::new();
    let mut push = |cur: &mut Vec<P>, closed: bool, out: &mut Vec<(Vec<P>, bool)>| {
        let mut pts = std::mem::take(cur);
        pts.dedup_by(|a, b| dist(*a, *b) < 1e-3);
        if closed && pts.len() > 2 && dist(pts[0], *pts.last().unwrap()) < 1e-3 {
            pts.pop();
        }
        if pts.len() >= 2 {
            out.push((pts, closed));
        }
    };
    let mut last = (0.0, 0.0);
    for el in &path.0 {
        match *el {
            PathEl::MoveTo(x, y) => {
                push(&mut cur, false, &mut out);
                cur.push((x, y));
                last = (x, y);
            }
            PathEl::LineTo(x, y) => {
                cur.push((x, y));
                last = (x, y);
            }
            PathEl::QuadTo(ax, ay, x, y) => {
                let (p0, c, p1) = (last, (ax, ay), (x, y));
                let n = pieces(dist(p0, c) + dist(c, p1), tol);
                for k in 1..=n {
                    let t = k as f32 / n as f32;
                    let u = 1.0 - t;
                    cur.push((u * u * p0.0 + 2.0 * u * t * c.0 + t * t * p1.0, u * u * p0.1 + 2.0 * u * t * c.1 + t * t * p1.1));
                }
                last = p1;
            }
            PathEl::CubicTo(ax, ay, bx, by, x, y) => {
                let (p0, c1, c2, p1) = (last, (ax, ay), (bx, by), (x, y));
                let n = pieces(dist(p0, c1) + dist(c1, c2) + dist(c2, p1), tol);
                for k in 1..=n {
                    let t = k as f32 / n as f32;
                    let u = 1.0 - t;
                    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    cur.push((a * p0.0 + b * c1.0 + c * c2.0 + d * p1.0, a * p0.1 + b * c1.1 + c * c2.1 + d * p1.1));
                }
                last = p1;
            }
            PathEl::Close => {
                let start = cur.first().copied();
                push(&mut cur, true, &mut out);
                if let Some(s) = start {
                    last = s;
                }
            }
        }
    }
    push(&mut cur, false, &mut out);
    out
}

fn pieces(len: f32, tol: f32) -> usize {
    ((len / (tol * 8.0)).ceil() as usize).clamp(2, 400)
}

/// Точки через шаг не больше `step` с длиной дуги до каждой; вершины ломаной сохраняются.
fn resample(pts: &[P], closed: bool, step: f32) -> (Vec<P>, Vec<f32>) {
    let mut out = vec![pts[0]];
    let mut s = vec![0.0];
    let n = pts.len();
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let len = dist(a, b);
        let k = ((len / step).ceil() as usize).max(1);
        let s0 = *s.last().unwrap();
        for j in 1..=k {
            let t = j as f32 / k as f32;
            out.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            s.push(s0 + len * t);
        }
    }
    if closed {
        // Последняя точка совпала с первой: замкнутое кольцо её не повторяет.
        out.pop();
        s.pop();
    }
    (out, s)
}

fn total_length(pts: &[P], closed: bool) -> f32 {
    let n = pts.len();
    let segs = if closed { n } else { n - 1 };
    (0..segs).map(|i| dist(pts[i], pts[(i + 1) % n])).sum()
}

// ---------- Лента вдоль линии

/// Лента с полутолщинами слева `l` и справа `r` в каждой точке.
fn ribbon(pts: &[P], closed: bool, l: &[f32], r: &[f32], rings: &mut Vec<Vec<P>>) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let prev = if i > 0 { Some(pts[i - 1]) } else if closed { Some(pts[n - 1]) } else { None };
        let next = if i + 1 < n { Some(pts[i + 1]) } else if closed { Some(pts[0]) } else { None };
        let n_in = prev.map(|p| normal(p, pts[i]));
        let n_out = next.map(|q| normal(pts[i], q));
        let (nx, ny, miter) = match (n_in, n_out) {
            (Some(a), Some(b)) => {
                let (sx, sy) = (a.0 + b.0, a.1 + b.1);
                let len = (sx * sx + sy * sy).sqrt();
                if len < 1e-4 {
                    (a.0, a.1, 1.0)
                } else {
                    let (ux, uy) = (sx / len, sy / len);
                    let cos = (ux * a.0 + uy * a.1).max(0.5);
                    (ux, uy, 1.0 / cos)
                }
            }
            (Some(a), None) | (None, Some(a)) => (a.0, a.1, 1.0),
            (None, None) => continue,
        };
        left.push((pts[i].0 + nx * l[i] * miter, pts[i].1 + ny * l[i] * miter));
        right.push((pts[i].0 - nx * r[i] * miter, pts[i].1 - ny * r[i] * miter));
    }
    if closed {
        let (mut a, mut b) = (left, right);
        if area(&a).abs() < area(&b).abs() {
            std::mem::swap(&mut a, &mut b);
        }
        rings.push(oriented(a, true));
        rings.push(oriented(b, false));
    } else {
        right.reverse();
        left.extend(right);
        rings.push(oriented(left, true));
    }
}

/// Многоугольник круга, закрашенный.
fn blob(c: P, r: f32, rings: &mut Vec<Vec<P>>) {
    let n = ((r * 2.0).ceil() as usize).clamp(12, 48);
    let ring = (0..n)
        .map(|k| {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            (c.0 + r * a.cos(), c.1 + r * a.sin())
        })
        .collect();
    rings.push(oriented(ring, true));
}

// ---------- Кисти

/// Мел: рваная по краям полоса с пятнистым зерном бумаги внутри (поры собираются
/// в сухие пятна, как у Chalk2/Crayon в Keynote 14.5) и крошками мела по кромке.
fn chalk(pts: &[P], closed: bool, w: f32, seed: u32, rings: &mut Vec<Vec<P>>) {
    let len = total_length(pts, closed).max(1.0);
    let edge_step = (w * 0.075).max(0.45).max(len / 1100.0);
    let (p, s) = resample(pts, closed, edge_step);
    // Рваный край: базовая ширина чуть уже (0.80), поверх — высокочастотные зубцы и лёгкая волна.
    let edge = |sv: f32, k: u32| {
        let m = 0.80
            + 0.10 * noise(sv / (w * 0.55), seed + k)
            + 0.16 * noise(sv / (w * 0.16), seed + k + 1)
            + 0.24 * hash((sv / (w * 0.075)) as i64, seed + k + 2);
        (w * 0.5 * m).max(w * 0.14)
    };
    let l: Vec<f32> = s.iter().map(|&sv| edge(sv, 1)).collect();
    let r: Vec<f32> = s.iter().map(|&sv| edge(sv, 3)).collect();
    ribbon(&p, closed, &l, &r, rings);

    // Недавние дырки (sv, x, y, радиус): при правиле NonZero перекрытие двух дырок снова закрасится,
    // поэтому поры внутри пятна жмутся рядом без наложения друг на друга.
    let mut patch_holes: Vec<(f32, f32, f32, f32)> = Vec::new();
    let mut fine_holes: Vec<(f32, f32, f32, f32)> = Vec::new();
    let overlaps = |list: &[(f32, f32, f32, f32)], at: P, rad: f32| -> bool {
        list.iter().any(|&(_, px, py, pr)| {
            let dx = at.0 - px;
            let dy = at.1 - py;
            let min_d = rad + pr + 0.08;
            dx * dx + dy * dy < min_d * min_d
        })
    };
    let make_hole = |at: P, d: P, nrm: P, rx: f32, ry: f32, k: i64, jagged: bool| -> Vec<P> {
        let hole = if jagged {
            // 7-вершинное рваное сухое пятно бумаги, слегка вытянутое вдоль мазка (как у Chalk2/Crayon).
            let mut pts_h = Vec::with_capacity(7);
            for v in 0..7i64 {
                let ang = v as f32 * (std::f32::consts::TAU / 7.0) + hash(k * 7 + v, seed + 51) * 0.24;
                let jr = 0.62 + 0.52 * (hash(k * 11 + v, seed + 52) + 1.0) * 0.5;
                let lx = ang.cos() * rx * jr;
                let ly = ang.sin() * ry * jr;
                pts_h.push((at.0 + d.0 * lx + nrm.0 * ly, at.1 + d.1 * lx + nrm.1 * ly));
            }
            pts_h
        } else {
            let skew = hash(k, seed + 16) * 0.35;
            vec![
                (at.0 - d.0 * rx + nrm.0 * ry * (0.6 + skew), at.1 - d.1 * rx + nrm.1 * ry * (0.6 + skew)),
                (at.0 - d.0 * rx * 0.3 - nrm.0 * ry * 0.9, at.1 - d.1 * rx * 0.3 - nrm.1 * ry * 0.9),
                (at.0 + d.0 * rx - nrm.0 * ry * (0.5 - skew), at.1 + d.1 * rx - nrm.1 * ry * (0.5 - skew)),
                (at.0 + d.0 * rx * 0.4 + nrm.0 * ry * 0.95, at.1 + d.1 * rx * 0.4 + nrm.1 * ry * 0.95),
            ]
        };
        oriented(hole, false)
    };

    let dir_at = |pts_s: &[P], i: usize| -> P {
        let n = pts_s.len();
        if i + 1 < n {
            unit(pts_s[i], pts_s[i + 1])
        } else if closed && n > 1 {
            unit(pts_s[i], pts_s[0])
        } else {
            unit(pts_s[i.saturating_sub(1)], pts_s[i])
        }
    };

    // 1) Пятна-скопления пор в «сухих» зонах мазка (как на бумаге Keynote 14.5: ~70–95 пятен на штрих).
    let patch_step = (w * 0.28).max(2.2).max(len / 420.0);
    let (pp, ps) = resample(pts, closed, patch_step);
    let win = (w * 1.4).max(8.0);
    let mut p_start = 0usize;
    for (i, (&c, &sv)) in pp.iter().zip(&ps).enumerate() {
        while p_start < patch_holes.len() && sv - patch_holes[p_start].0 > win {
            p_start += 1;
        }
        let d = dir_at(&pp, i);
        let nrm = (-d.1, d.0);
        // Медленная волна «сухости» бумаги: собирает поры в пятна и оставляет плотные участки между ними.
        let dry = 0.55 * noise(sv / (w * 1.25), seed + 9) + 0.45 * noise(sv / (w * 0.48), seed + 10);
        let k0 = i as i64 * 29;
        if dry + 0.35 * hash(k0, seed + 31) < -0.25 {
            continue;
        }
        let scale = 0.85 + 0.42 * (dry + 0.25).clamp(0.0, 1.0);
        // Основное ядро пятна — 1–2 рваные вытянутые поры внутри полосы (без влияния на внешнюю толщину).
        let cores = if dry > 0.12 { 2 } else { 1 };
        for core in 0..cores {
            let k = k0 + core * 53;
            let raw_u = hash(k, seed + 32);
            let off = raw_u.signum() * raw_u.abs().powf(0.85) * w * 0.28;
            let along = hash(k, seed + 33) * patch_step * 0.45;
            let rx = (w * (0.110 + 0.085 * (hash(k, seed + 34) + 1.0) * 0.5) * scale).max((w * 0.16).min(0.85));
            let ry = (w * (0.078 + 0.060 * (hash(k, seed + 35) + 1.0) * 0.5) * scale).max((w * 0.13).min(0.62));
            let at = (c.0 + nrm.0 * off + d.0 * along, c.1 + nrm.1 * off + d.1 * along);
            let main_r = (rx * 0.65 + ry * 0.50).max(ry * 1.15);
            if overlaps(&patch_holes[p_start..], at, main_r) {
                continue;
            }
            patch_holes.push((sv, at.0, at.1, main_r));
            rings.push(make_hole(at, d, nrm, rx, ry, k, true));
            // Вокруг ядра — 2–3 мелкие поры-спутники, чтобы пятно читалось как россыпь пор.
            for sat in 0..3i64 {
                let ks = k * 5 + sat * 17 + 3;
                if hash(ks, seed + 41) < -0.35 {
                    continue;
                }
                let rx_s = (w * (0.052 + 0.036 * (hash(ks, seed + 42) + 1.0) * 0.5)).max((w * 0.12).min(0.62));
                let ry_s = (w * (0.042 + 0.030 * (hash(ks, seed + 43) + 1.0) * 0.5)).max((w * 0.10).min(0.50));
                let sat_r = rx_s.max(ry_s);
                let ang = sat as f32 * (std::f32::consts::TAU / 3.0) + hash(ks, seed + 44) * 0.9;
                let gap = main_r + sat_r + w * (0.015 + 0.045 * (hash(ks, seed + 45) + 1.0) * 0.5);
                let s_along = along + ang.cos() * gap;
                let s_off = (off + ang.sin() * gap).clamp(-w * 0.34, w * 0.34);
                let sat_at = (c.0 + nrm.0 * s_off + d.0 * s_along, c.1 + nrm.1 * s_off + d.1 * s_along);
                if !overlaps(&patch_holes[p_start..], sat_at, sat_r) {
                    patch_holes.push((sv, sat_at.0, sat_at.1, sat_r));
                    rings.push(make_hole(sat_at, d, nrm, rx_s, ry_s, ks, false));
                }
            }
        }
    }

    // 2) Редкое мелкое фоновое зерно + крошки мела снаружи рваного края (толщину не меняем).
    let grain_step = (w * 0.13).max(1.4).max(len / 650.0);
    let (gp, gs) = resample(pts, closed, grain_step);
    let mut p_lo = 0usize;
    let mut p_hi = 0usize;
    let mut f_lo = 0usize;
    for (i, (&c, &sv)) in gp.iter().zip(&gs).enumerate() {
        while p_lo < patch_holes.len() && patch_holes[p_lo].0 < sv - win {
            p_lo += 1;
        }
        while p_hi < patch_holes.len() && patch_holes[p_hi].0 <= sv + win {
            p_hi += 1;
        }
        while f_lo < fine_holes.len() && sv - fine_holes[f_lo].0 > win {
            f_lo += 1;
        }
        let d = dir_at(&gp, i);
        let nrm = (-d.1, d.0);

        let kf = i as i64 * 17;
        let raw_u = hash(kf, seed + 12);
        let edge_bias = raw_u.signum() * raw_u.abs().powf(0.75);
        if hash(kf, seed + 11) > if edge_bias.abs() < 0.35 { 0.35 } else { -0.05 } {
            let off = edge_bias * w * 0.35;
            let along = hash(kf, seed + 13) * grain_step * 0.45;
            let rx = (w * (0.036 + 0.026 * (hash(kf, seed + 14) + 1.0) * 0.5)).max((w * 0.12).min(0.60));
            let ry = (w * (0.030 + 0.022 * (hash(kf, seed + 15) + 1.0) * 0.5)).max((w * 0.10).min(0.50));
            let at = (c.0 + nrm.0 * off + d.0 * along, c.1 + nrm.1 * off + d.1 * along);
            let rad = rx.max(ry);
            if !overlaps(&patch_holes[p_lo..p_hi], at, rad) && !overlaps(&fine_holes[f_lo..], at, rad) {
                fine_holes.push((sv, at.0, at.1, rad));
                rings.push(make_hole(at, d, nrm, rx, ry, kf, false));
            }
        }

        // Мелкие крошки мела по обеим кромкам (рваная осыпь, как у Chalk2/Crayon в Keynote).
        for (side_idx, side) in [-1.0_f32, 1.0_f32].into_iter().enumerate() {
            let k = i as i64 * 19 + side_idx as i64 * 43;
            if hash(k, seed + 21) < -0.15 {
                continue;
            }
            let dist_out = w * (0.40 + 0.14 * (hash(k, seed + 22) + 1.0) * 0.5);
            let along = hash(k, seed + 23) * grain_step * 0.5 + (sv.fract() - 0.5) * 0.4;
            let rx = (w * (0.036 + 0.032 * (hash(k, seed + 24) + 1.0) * 0.5)).max((w * 0.10).min(0.50));
            let ry = (w * (0.028 + 0.026 * (hash(k, seed + 25) + 1.0) * 0.5)).max((w * 0.08).min(0.42));
            let at = (c.0 + nrm.0 * (side * dist_out) + d.0 * along, c.1 + nrm.1 * (side * dist_out) + d.1 * along);
            let crumb = vec![
                (at.0 - d.0 * rx + nrm.0 * ry * 0.5, at.1 - d.1 * rx + nrm.1 * ry * 0.5),
                (at.0 - d.0 * rx * 0.2 - nrm.0 * ry, at.1 - d.1 * rx * 0.2 - nrm.1 * ry),
                (at.0 + d.0 * rx - nrm.0 * ry * 0.4, at.1 + d.1 * rx - nrm.1 * ry * 0.4),
                (at.0 + d.0 * rx * 0.3 + nrm.0 * ry * 0.9, at.1 + d.1 * rx * 0.3 + nrm.1 * ry * 0.9),
            ];
            rings.push(oriented(crumb, true));
        }
    }
}

/// Перьевая кисть: весь путь — один мазок. Острый кончик в начале, полная
/// толщина, с 60 % длины сходит на нет. Замкнутый путь тоже мазок: конец у начала.
fn brush(pts: &[P], closed: bool, w: f32, seed: u32, rings: &mut Vec<Vec<P>>) {
    let mut open = pts.to_vec();
    if closed {
        open.push(pts[0]);
    }
    let (p, s) = resample(&open, false, (w * 0.25).max(0.5));
    let len = total_length(&open, false).max(1e-3);
    // Кадр s67: самое толстое место около четверти длины, к трём четвертям — 0,73 от него, дальше сходит на нет.
    let tip = (w * 3.0).min(len * 0.12);
    let profile = |s: f32| {
        let t = s / len;
        let rise = if s < tip { 0.15 + 0.85 * (s / tip).sqrt() } else { 1.0 };
        let body = if t < 0.25 {
            1.0
        } else if t < 0.75 {
            1.0 - 0.27 * (t - 0.25) / 0.5
        } else {
            // Хвост сходит выпуклой дугой, без острого клина.
            let u = ((t - 0.75) / 0.25).min(1.0);
            0.73 * (1.0 - u * u)
        };
        rise * body.max(0.04)
    };
    let l: Vec<f32> = s.iter().map(|&s| w * 0.5 * profile(s) * (1.0 + 0.05 * noise(s / w, seed + 21))).collect();
    let r: Vec<f32> = s.iter().map(|&s| w * 0.5 * profile(s) * (1.0 + 0.05 * noise(s / w, seed + 22))).collect();
    ribbon(&p, false, &l, &r, rings);
}

/// Каллиграфия: плоское перо шириной w·√2 под 45° («/») протянуто вдоль пути.
/// Горизонталь и вертикаль — полной толщины, концы срезаны наискось.
fn calligraphy(pts: &[P], closed: bool, w: f32, rings: &mut Vec<Vec<P>>) {
    let v = (-w * 0.5, w * 0.5);
    let n = pts.len();
    let segs = if closed { n } else { n - 1 };
    for i in 0..segs {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        let quad = vec![(a.0 - v.0, a.1 - v.1), (b.0 - v.0, b.1 - v.1), (b.0 + v.0, b.1 + v.1), (a.0 + v.0, a.1 + v.1)];
        if area(&quad).abs() > 1e-4 {
            rings.push(oriented(quad, true));
        }
    }
}

/// Сухая кисть: несколько тонких штрихов поперёк толщины, каждый с разрывами.
fn dry_brush(pts: &[P], closed: bool, w: f32, seed: u32, rings: &mut Vec<Vec<P>>) {
    let (p, s) = resample(pts, closed, (w * 0.25).max(0.5));
    let len = total_length(pts, closed).max(1e-3);
    let count = ((w / 1.6).round() as usize).clamp(3, 16);
    let spacing = w * 0.95 / count as f32;
    for k in 0..count {
        let ks = seed + 31 + k as u32 * 7;
        let center = -w * 0.475 + spacing * (k as f32 + 0.5) + spacing * 0.15 * hash(k as i64, ks);
        let half = spacing * (0.42 + 0.12 * (hash(k as i64, ks + 1) + 1.0));
        // Крайние штрихи рвутся чаще, средние почти сплошные; у открытого пути концы светлее.
        let edge = (center.abs() / (w * 0.5)).min(1.0);
        let cut = -1.05 + 0.75 * edge + 0.15 * hash(k as i64, ks + 2);
        let ends = |sv: f32| if closed { 0.0 } else { (1.0 - (sv.min(len - sv) / (len * 0.12)).min(1.0)) * 0.9 };
        let on: Vec<bool> = s.iter().map(|&sv| noise(sv / (w * 2.5), ks + 3) > cut + ends(sv) * (1.0 + edge)).collect();
        // Отрезки, где штрих виден; концы отрезков сужаются.
        let mut i = 0;
        while i < p.len() {
            if !on[i] {
                i += 1;
                continue;
            }
            let start = i;
            while i < p.len() && on[i] {
                i += 1;
            }
            let piece = &p[start..i];
            if piece.len() < 2 {
                continue;
            }
            let m = piece.len();
            let taper = |j: usize| (j.min(m - 1 - j) as f32 / 3.0).min(1.0);
            // Штрих неровный: толщина гуляет вдвое, сам он слегка виляет поперёк.
            let wob = |j: usize| spacing * 0.35 * noise(s[start + j] / (w * 1.5), ks + 5);
            let thick = |j: usize, k: u32| half * taper(j) * (1.05 + 0.5 * noise(s[start + j] / (w * 0.4), ks + k)).max(0.2);
            let l: Vec<f32> = (0..m).map(|j| center + wob(j) + thick(j, 4)).collect();
            let r: Vec<f32> = (0..m).map(|j| -center - wob(j) + thick(j, 6)).collect();
            ribbon(piece, false, &l, &r, rings);
        }
    }
}

/// Перо: толщина плавно гуляет, на концах открытого пути и в острых углах — капли.
fn pen(pts: &[P], closed: bool, w: f32, seed: u32, headed: [bool; 2], rings: &mut Vec<Vec<P>>) {
    let (p, s) = resample(pts, closed, (w * 0.25).max(0.5));
    let half = |s: f32, k: u32| w * 0.5 * (1.0 + 0.16 * noise(s / (w * 2.5), seed + k) + 0.06 * noise(s / (w * 0.8), seed + k + 1));
    // Линия слегка волнистая: ось уходит в сторону на десятую толщины.
    let wave = |s: f32| w * 0.12 * noise(s / (w * 4.0), seed + 45);
    let l: Vec<f32> = s.iter().map(|&s| half(s, 41) + wave(s)).collect();
    let r: Vec<f32> = s.iter().map(|&s| half(s, 43) - wave(s)).collect();
    ribbon(&p, closed, &l, &r, rings);
    // Капли: у Keynote 15,5 пт при линии 8 пт и 23 пт при 24 (кадр s67).
    let drop = 0.55 * w + 3.1 * w.min(8.0) / 8.0;
    let n = pts.len();
    // Под наконечником капли нет, как у Keynote; у линии короче наконечника — и на другом конце.
    let short = !closed && (headed[0] || headed[1]) && total_length(pts, false) < 4.0 * w;
    if !closed && !headed[0] && !short {
        blob(pts[0], drop, rings);
    }
    if !closed && !headed[1] && !short {
        blob(pts[n - 1], drop, rings);
    }
    for i in 0..n {
        if !closed && (i == 0 || i == n - 1) {
            continue;
        }
        let (a, b) = (pts[(i + n - 1) % n], pts[(i + 1) % n]);
        let (u, v) = (unit(a, pts[i]), unit(pts[i], b));
        if u.0 * v.0 + u.1 * v.1 < 0.8 {
            blob(pts[i], drop, rings);
        }
    }
}

// ---------- Мелочи

/// Срезать начало ломаной на `d`. Линия короче — целиком под наконечником, как у Keynote:
/// её не рисуем.
fn trim_start(pts: &mut Vec<P>, d: f32) {
    let total: f32 = pts.windows(2).map(|s| dist(s[0], s[1])).sum();
    if total <= d + 1.0 {
        pts.clear();
        return;
    }
    let mut left = d;
    while pts.len() >= 2 {
        let seg = dist(pts[0], pts[1]);
        if seg > left {
            let t = left / seg;
            pts[0] = (pts[0].0 + (pts[1].0 - pts[0].0) * t, pts[0].1 + (pts[1].1 - pts[0].1) * t);
            return;
        }
        left -= seg;
        pts.remove(0);
    }
}

fn dist(a: P, b: P) -> f32 {
    ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt()
}

fn unit(a: P, b: P) -> P {
    let d = dist(a, b).max(1e-6);
    ((b.0 - a.0) / d, (b.1 - a.1) / d)
}

/// Нормаль отрезка — влево от направления.
fn normal(a: P, b: P) -> P {
    let u = unit(a, b);
    (-u.1, u.0)
}

/// Площадь со знаком (ось y вниз: против часовой на экране — меньше нуля).
fn area(r: &[P]) -> f32 {
    let n = r.len();
    (0..n).map(|i| r[i].0 * r[(i + 1) % n].1 - r[(i + 1) % n].0 * r[i].1).sum::<f32>() * 0.5
}

/// Закрашенное кольцо — с площадью > 0, дырка — с площадью < 0.
fn oriented(mut r: Vec<P>, filled: bool) -> Vec<P> {
    if (area(&r) > 0.0) != filled {
        r.reverse();
    }
    r
}

/// Случайное число −1..1 для целого и зерна — всегда одно и то же.
fn hash(i: i64, seed: u32) -> f32 {
    let mut x = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (seed as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    (x >> 40) as f32 / (1u64 << 23) as f32 - 1.0
}

/// Плавный шум −1..1: случайные значения в целых точках, гладко между ними.
fn noise(x: f32, seed: u32) -> f32 {
    let i = x.floor();
    let t = x - i;
    let t = t * t * (3.0 - 2.0 * t);
    let (a, b) = (hash(i as i64, seed), hash(i as i64 + 1, seed));
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_path_kind_and_width_are_drawn_once() {
        // Путь, которого нет в других тестах: память контуров общая на процесс.
        let path = PathData(vec![PathEl::MoveTo(3.0, 7.0), PathEl::LineTo(913.0, 7.5)]);
        let before = COMPUTED.get();
        let a = brush_node(&path, DashStyle::Pen, Color::BLACK, 3.0, [false; 2]);
        let b = brush_node(&path, DashStyle::Pen, Color::rgb(200, 0, 0), 3.0, [false; 2]);
        assert_eq!(COMPUTED.get() - before, 1, "второй раз — из памяти, цвет не важен");
        let (Some(Node::Path(a)), Some(Node::Path(b))) = (a, b) else { panic!() };
        assert_eq!(a.path, b.path);
        brush_node(&path, DashStyle::Pen, Color::BLACK, 4.0, [false; 2]);
        brush_node(&path, DashStyle::Chalk, Color::BLACK, 3.0, [false; 2]);
        assert_eq!(COMPUTED.get() - before, 3, "другая толщина или кисть — новый контур");
    }

    #[test]
    fn pen_has_no_drop_under_an_arrow_head() {
        // У Keynote перо со стрелкой — без капли на этом конце.
        let path = PathData(vec![PathEl::MoveTo(0.0, 0.0), PathEl::LineTo(600.0, 0.0)]);
        let rings = |o: Option<PathData>| o.unwrap().0.iter().filter(|e| matches!(e, PathEl::Close)).count();
        let free = rings(outline(&path, DashStyle::Pen, 8.0, [false, false]));
        let headed = rings(outline(&path, DashStyle::Pen, 8.0, [true, false]));
        assert_eq!(headed + 1, free, "на конце со стрелкой капли нет");
    }

    #[test]
    fn chalk_has_fine_grain_holes_and_edge_crumbs_for_lines_and_closed_shapes() {
        // Проверяем, что новая текстура мела даёт частые мелкие поры и осыпь по кромкам
        // и на открытых линиях, и на замкнутых фигурах, оставаясь ограниченной по числу колец.
        let line = PathData(vec![PathEl::MoveTo(0.0, 0.0), PathEl::LineTo(800.0, 0.0)]);
        let out = outline(&line, DashStyle::Chalk, 22.0, [false, false]).expect("контур мела");
        let mut filled_rings = 0usize;
        let mut hole_rings = 0usize;
        let mut cur = Vec::new();
        for el in &out.0 {
            match *el {
                PathEl::MoveTo(x, y) => {
                    cur.clear();
                    cur.push((x, y));
                }
                PathEl::LineTo(x, y) => cur.push((x, y)),
                PathEl::Close => {
                    if cur.len() >= 3 {
                        if area(&cur) > 0.0 {
                            filled_rings += 1;
                        } else {
                            hole_rings += 1;
                        }
                    }
                    cur.clear();
                }
                _ => {}
            }
        }
        assert!(hole_rings >= 150, "ожидалось плотное мелкое зерно, получено {hole_rings} пор");
        assert!(filled_rings >= 100, "ожидалась лента + крошки по кромкам, получено {filled_rings}");
        assert!(hole_rings + filled_rings < 4500, "число колец должно быть ограничено");

        // Замкнутый контур (рамка фигуры) тоже рендерится с зерном и кромкой без паники.
        let rect = PathData(vec![
            PathEl::MoveTo(0.0, 0.0),
            PathEl::LineTo(400.0, 0.0),
            PathEl::LineTo(400.0, 200.0),
            PathEl::LineTo(0.0, 200.0),
            PathEl::Close,
        ]);
        let r_out = outline(&rect, DashStyle::Chalk, 12.0, [false, false]).expect("контур рамки мелом");
        let r_closes = r_out.0.iter().filter(|e| matches!(e, PathEl::Close)).count();
        assert!(r_closes >= 200, "на замкнутой фигуре тоже должно быть мелкое зерно: {r_closes}");
    }

    #[test]
    fn chalk_width_tracks_keynote_across_small_and_large_strokes() {
        // Прямой замер живого Keynote 14.5 (Chalk2): 8 пт → ~7 пт, 12 пт → ~10,3 пт, 22 пт → ~18,6 пт.
        let w4 = keynote_width(DashStyle::Chalk, 4.0);
        let w8 = keynote_width(DashStyle::Chalk, 8.0);
        let w12 = keynote_width(DashStyle::Chalk, 12.0);
        let w22 = keynote_width(DashStyle::Chalk, 22.0);
        assert!((w4 - 3.48).abs() < 0.2, "w4={w4}");
        assert!((w8 - 6.96).abs() < 0.2, "w8={w8}");
        assert!((w12 - 10.31).abs() < 0.3, "w12={w12}");
        assert!((w22 - 18.57).abs() < 0.3, "w22={w22}");
        assert!(w4 < w8 && w8 < w12 && w12 < w22);
    }

    #[test]
    fn chalk_grain_clusters_into_uneven_patches() {
        // Проверяем, что поры мела бывают разных размеров (ядра пятен + мелкие спутники)
        // и распределены неравномерно по длине (есть сухие пятна и более плотные участки).
        let line = PathData(vec![PathEl::MoveTo(0.0, 0.0), PathEl::LineTo(900.0, 0.0)]);
        let out = outline(&line, DashStyle::Chalk, 22.0, [false, false]).expect("контур мела");
        let mut bins = [0.0_f32; 18]; // по 50 пт вдоль линии
        let mut big_holes = 0usize;
        let mut small_holes = 0usize;
        let mut cur = Vec::new();
        for el in &out.0 {
            match *el {
                PathEl::MoveTo(x, y) => {
                    cur.clear();
                    cur.push((x, y));
                }
                PathEl::LineTo(x, y) => cur.push((x, y)),
                PathEl::Close => {
                    if cur.len() >= 3 {
                        let a = area(&cur);
                        if a < 0.0 {
                            let hole_area = -a;
                            if cur.len() >= 6 {
                                big_holes += 1;
                            } else {
                                small_holes += 1;
                            }
                            let cx = cur.iter().map(|p| p.0).sum::<f32>() / cur.len() as f32;
                            let idx = ((cx / 50.0).floor() as isize).clamp(0, (bins.len() - 1) as isize) as usize;
                            bins[idx] += hole_area;
                        }
                    }
                    cur.clear();
                }
                _ => {}
            }
        }
        assert!(big_holes >= 40, "ожидались 6-вершинные ядра пятен, получено {big_holes}");
        assert!(small_holes >= 80, "ожидались мелкие поры-спутники, получено {small_holes}");
        let min_bin = bins.iter().copied().fold(f32::INFINITY, f32::min);
        let max_bin = bins.iter().copied().fold(0.0_f32, f32::max);
        assert!(
            max_bin > min_bin * 2.0,
            "зерно должно собираться в пятна неравномерно: min={min_bin:.1}, max={max_bin:.1}"
        );
    }
}
