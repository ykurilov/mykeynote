//! Обход угловой соединительной линии, как у Keynote: путь идёт через точку прохода
//! (зелёная ручка Keynote), наименьшим числом прямых отрезков; при равенстве — короче.
//! При равенстве и длины — повороты ближе к точке прохода.
//! Концы входят перпендикулярно в середины сторон, путь не режет объекты и держит от
//! них отступ `clearance`, но может идти вдоль края.
use std::cmp::Reverse;
use std::collections::BinaryHeap;

use mk_model::Frame;

const EPS: f64 = 1e-6;
/// Направления: вправо, вниз, влево, вверх.
const STEP: [(f64, f64); 4] = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];

/// Вершины пути от середины стороны `a` до середины стороны `b` в точках слайда,
/// или `None`, если обойти нельзя (объекты наложены). `offsets` — «Сдвиг» концов от сторон.
pub fn route_elbow(a: &Frame, b: &Frame, via: (f64, f64), clearance: f64, offsets: (f64, f64)) -> Option<Vec<(f64, f64)>> {
    // Узкое место: там, где отступы обоих объектов перекрываются, путь не идёт (k15, зазоры по 30 пт) —
    // Keynote обходит кругом, а точку прохода оттуда сдвигает по горизонтали к краю узкого места в сторону `b`.
    let squeeze = squeeze(a, b, clearance);
    let via = match squeeze {
        Some(z) if inside(&z, via) => (if b.x + b.width / 2.0 >= a.x + a.width / 2.0 { z.x + z.width } else { z.x }, via.1),
        _ => via,
    };
    let via_free = !inside(a, via) && !inside(b, via);
    let mut best: Option<((u64, u64, bool), Vec<(f64, f64)>)> = None;
    for sa in 0..4 {
        for sb in 0..4 {
            if let Some((cost, path)) = route_sides(a, b, squeeze.as_ref(), (sa, sb), via, via_free, clearance, offsets) {
                // При равных поворотах и длине Keynote входит в конечный объект сверху или снизу (замеры a-row и k15),
                // дальше — по порядку «право, низ, лево, верх».
                let rank = (cost.0, cost.1, sb % 2 == 0);
                if best.as_ref().is_none_or(|(r, _)| rank < *r) {
                    best = Some((rank, path));
                }
            }
        }
    }
    best.map(|(_, p)| simplify(p))
}

/// Конец пути у стороны `side` (середина стороны, отодвинутая наружу на `offset`) и точка
/// ещё в `clearance` от него.
fn side_point(f: &Frame, side: usize, clearance: f64, offset: f64) -> ((f64, f64), (f64, f64)) {
    let (cx, cy) = (f.x + f.width / 2.0, f.y + f.height / 2.0);
    let (dx, dy) = STEP[side];
    let p = (cx + dx * (f.width / 2.0 + offset), cy + dy * (f.height / 2.0 + offset));
    (p, (p.0 + dx * clearance, p.1 + dy * clearance))
}

/// Перекрытие полос отступа вокруг `a` и `b`, если оно есть.
fn squeeze(a: &Frame, b: &Frame, c: f64) -> Option<Frame> {
    let x0 = (a.x - c).max(b.x - c);
    let x1 = (a.x + a.width + c).min(b.x + b.width + c);
    let y0 = (a.y - c).max(b.y - c);
    let y1 = (a.y + a.height + c).min(b.y + b.height + c);
    (x1 - x0 > EPS && y1 - y0 > EPS).then(|| Frame::new(x0, y0, x1 - x0, y1 - y0))
}

fn inside(f: &Frame, p: (f64, f64)) -> bool {
    p.0 > f.x + EPS && p.0 < f.x + f.width - EPS && p.1 > f.y + EPS && p.1 < f.y + f.height - EPS
}

/// Отрезок проходит по внутренности рамки (по краю — можно).
fn cuts(f: &Frame, p: (f64, f64), q: (f64, f64)) -> bool {
    let (x0, x1) = (p.0.min(q.0), p.0.max(q.0));
    let (y0, y1) = (p.1.min(q.1), p.1.max(q.1));
    x1 > f.x + EPS && x0 < f.x + f.width - EPS && y1 > f.y + EPS && y0 < f.y + f.height - EPS
}

fn on_segment(p: (f64, f64), q: (f64, f64), m: (f64, f64)) -> bool {
    let within = |a: f64, b: f64, v: f64| v >= a.min(b) - EPS && v <= a.max(b) + EPS;
    within(p.0, q.0, m.0) && within(p.1, q.1, m.1) && ((p.0 - q.0).abs() < EPS || (p.1 - q.1).abs() < EPS)
}

fn axis(values: impl IntoIterator<Item = f64>) -> Vec<f64> {
    let mut v: Vec<f64> = values.into_iter().collect();
    v.sort_by(f64::total_cmp);
    v.dedup_by(|x, y| (*x - *y).abs() < EPS);
    v
}

fn index(v: &[f64], x: f64) -> Option<usize> {
    v.iter().position(|y| (y - x).abs() < EPS)
}

/// Цена пути: число поворотов, длина, удалённость поворотов от точки прохода (в тысячных).
type Cost = (u64, u64, u64);

fn milli(v: f64) -> u64 {
    (v * 1000.0).round() as u64
}

/// Шаг пути длиной `len` с поворотом в точке `at` или без него.
fn add(c: Cost, turn: bool, at: (f64, f64), via: (f64, f64), len: f64) -> Cost {
    let near = if turn { milli((at.0 - via.0).abs() + (at.1 - via.1).abs()) } else { 0 };
    (c.0 + turn as u64, c.1 + milli(len), c.2 + near)
}

fn route_sides(a: &Frame, b: &Frame, squeeze: Option<&Frame>, (sa, sb): (usize, usize), via: (f64, f64), via_free: bool, c: f64, offsets: (f64, f64)) -> Option<(Cost, Vec<(f64, f64)>)> {
    let (s, s1) = side_point(a, sa, c, offsets.0);
    let (e, e1) = side_point(b, sb, c, offsets.1);
    if inside(a, s1) || inside(b, s1) || inside(a, e1) || inside(b, e1) || cuts(b, s, s1) || cuts(a, e, e1) {
        return None;
    }
    // Встречные входы, сошедшиеся вплотную, Keynote не берёт: между объектами нужно больше двух отступов.
    let (dx, dy) = STEP[sa];
    if sb == (sa + 2) % 4 && ((e1.0 - s1.0) * dx + (e1.1 - s1.1) * dy).abs() < EPS && ((e1.0 - s1.0) * dy).abs() + ((e1.1 - s1.1) * dx).abs() > EPS {
        return None;
    }
    let xs = axis([s1.0, e1.0, via.0, a.x - c, a.x + a.width + c, b.x - c, b.x + b.width + c]);
    let ys = axis([s1.1, e1.1, via.1, a.y - c, a.y + a.height + c, b.y - c, b.y + b.height + c]);
    let (nx, ny) = (xs.len(), ys.len());
    // Состояние: узел сетки, направление движения, пройдена ли точка прохода.
    let id = |i: usize, j: usize, d: usize, t: bool| ((j * nx + i) * 4 + d) * 2 + t as usize;
    let mut dist = vec![(u64::MAX, 0, 0); nx * ny * 8];
    let mut prev = vec![usize::MAX; nx * ny * 8];
    let mut heap = BinaryHeap::new();
    let (i0, j0) = (index(&xs, s1.0)?, index(&ys, s1.1)?);
    let t0 = !via_free || on_segment(s, s1, via);
    let start = id(i0, j0, sa, t0);
    dist[start] = (0, milli(c), 0);
    heap.push(Reverse((dist[start], start)));
    let (ie, je) = (index(&xs, e1.0)?, index(&ys, e1.1)?);
    let arrive = (sb + 2) % 4;
    let mut best: Option<(Cost, usize)> = None;
    while let Some(Reverse((d0, st))) = heap.pop() {
        if d0 > dist[st] {
            continue;
        }
        let t = st % 2 == 1;
        let dir = (st / 2) % 4;
        let node = st / 8;
        let (i, j) = (node % nx, node / nx);
        if i == ie && j == je && t && dir != sb {
            let total = add(d0, dir != arrive, (xs[i], ys[j]), via, c);
            if best.is_none_or(|(b, _)| total < b) {
                best = Some((total, st));
            }
        }
        for nd in 0..4 {
            if nd == (dir + 2) % 4 {
                continue;
            }
            let (ni, nj) = match nd {
                0 if i + 1 < nx => (i + 1, j),
                1 if j + 1 < ny => (i, j + 1),
                2 if i > 0 => (i - 1, j),
                3 if j > 0 => (i, j - 1),
                _ => continue,
            };
            let (p, q) = ((xs[i], ys[j]), (xs[ni], ys[nj]));
            if cuts(a, p, q) || cuts(b, p, q) || squeeze.is_some_and(|z| cuts(z, p, q)) {
                continue;
            }
            let nt = t || ((q.0 - via.0).abs() < EPS && (q.1 - via.1).abs() < EPS);
            let len = (q.0 - p.0).abs() + (q.1 - p.1).abs();
            let next = id(ni, nj, nd, nt);
            let nc = add(d0, nd != dir, p, via, len);
            if nc < dist[next] {
                dist[next] = nc;
                prev[next] = st;
                heap.push(Reverse((nc, next)));
            }
        }
    }
    let (total, mut st) = best?;
    let mut nodes = vec![e];
    loop {
        let node = st / 8;
        nodes.push((xs[node % nx], ys[node / nx]));
        if st == start {
            break;
        }
        st = prev[st];
    }
    nodes.push(s);
    nodes.reverse();
    Some((total, nodes))
}

/// Убирает повторы и вершины посреди прямой.
fn simplify(points: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(points.len());
    for p in points {
        if out.last().is_some_and(|q| (q.0 - p.0).abs() < EPS && (q.1 - p.1).abs() < EPS) {
            continue;
        }
        if out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            if ((a.0 - b.0).abs() < EPS && (b.0 - p.0).abs() < EPS) || ((a.1 - b.1).abs() < EPS && (b.1 - p.1).abs() < EPS) {
                out.pop();
            }
        }
        out.push(p);
    }
    out
}
