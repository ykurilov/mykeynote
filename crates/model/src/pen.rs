//! Контур по точкам, как правка точек Keynote: острые вершины и округлые.
//! Округлая вершина — по замеру Keynote («Сделать округлой вершиной»):
//! ручки на касательной из направлений к соседям с весом 1/длина^наклон; у вытянутой
//! вершины острый сосед на длинной стороне получает ручку-хвост. То же правило — в
//! приложении (`app/src/editor/logic/penPath.ts`, `setNodeKind`).

/// Точка контура в долях рамки; `round` — округлая вершина.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PenNode {
    pub x: f64,
    pub y: f64,
    pub round: bool,
}

/// SVG-путь в долях рамки (0..1). Ручки считаются в пунктах рамки `w × h`:
/// у вытянутой фигуры доли по осям не равны.
pub fn pen_path_d(nodes: &[PenNode], closed: bool, w: f64, h: f64) -> String {
    let n = nodes.len();
    let pt = |p: &PenNode| (p.x * w, p.y * h);
    let neighbour = |i: usize, next: bool| -> Option<usize> {
        match (next, i) {
            (true, i) if i + 1 < n => Some(i + 1),
            (false, i) if i > 0 => Some(i - 1),
            _ if closed && n > 1 => Some(if next { 0 } else { n - 1 }),
            _ => None,
        }
    };
    // Ручки «в» и «из» каждой точки, в пунктах.
    let mut handles: Vec<(Option<P>, Option<P>)> = vec![(None, None); n];
    let mut tails: Vec<(usize, bool, P)> = Vec::new();
    for i in 0..n {
        if !nodes[i].round {
            continue;
        }
        let (prev, next) = (neighbour(i, false), neighbour(i, true));
        let (h, tail) = round_handles(pt(&nodes[i]), prev.map(|j| pt(&nodes[j])), next.map(|j| pt(&nodes[j])));
        handles[i] = h;
        // Хвост у острого соседа на длинной стороне — по продолжению его другой стороны.
        if let Some((long_is_next, len)) = tail {
            let ci = if long_is_next { next } else { prev }.unwrap();
            let far = neighbour(ci, long_is_next);
            let holds = !nodes[ci].round && neighbour(ci, false).is_some() && neighbour(ci, true).is_some();
            if let (true, Some(far)) = (holds, far.filter(|&f| f != i)) {
                let (c, f) = (pt(&nodes[ci]), pt(&nodes[far]));
                let d = ((c.0 - f.0).powi(2) + (c.1 - f.1).powi(2)).sqrt();
                if d > 1e-9 {
                    tails.push((ci, long_is_next, (c.0 + (c.0 - f.0) / d * len, c.1 + (c.1 - f.1) / d * len)));
                }
            }
        }
    }
    for (ci, as_in, p) in tails {
        if as_in { handles[ci].0 = Some(p) } else { handles[ci].1 = Some(p) }
    }
    let f = |(x, y): (f64, f64)| format!("{} {}", num(x / w.max(1e-9)), num(y / h.max(1e-9)));
    let mut d = String::new();
    if n == 0 {
        return d;
    }
    d.push_str(&format!("M{}", f(pt(&nodes[0]))));
    let count = if closed { n } else { n.saturating_sub(1) };
    for i in 0..count {
        let j = (i + 1) % n;
        let (a, b) = (pt(&nodes[i]), pt(&nodes[j]));
        match (handles[i].1, handles[j].0) {
            (None, None) => d.push_str(&format!("L{}", f(b))),
            (o, inn) => d.push_str(&format!("C{} {} {}", f(o.unwrap_or(a)), f(inn.unwrap_or(b)), f(b))),
        }
    }
    if closed {
        d.push('Z');
    }
    d
}

type P = (f64, f64);

/// Подбор по кадрам Keynote (прямоугольники 300×200 … 600×100); то же в app penPath.ts.
/// Ручка к длинной стороне: касательная с весом 1/длина^(1+наклон), длина k·длина²/(сумма длин).
/// Ручка к короткой стороне круче и длиной 0,625·её длины.
/// Хвост острого соседа на длинной стороне — t·(длинная − 0,64·короткая).
/// До 1,5:1 — постоянные обычных фигур (300×200, 200×300), от 3:1 — вытянутых
/// (400×120, 300×100, 120×400), между ними — плавный переход.
const ROUND_SHORT_HANDLE: f64 = 0.625;
const ROUND_TAIL_FROM: f64 = 0.64;
/// (k, наклон к длинной, наклон к короткой, t)
const ROUND_PLAIN: [f64; 4] = [1.3, 0.2, 1.0, 0.0];
const ROUND_STRETCHED: [f64; 4] = [1.02, 0.48, 1.13, 0.21];
const ROUND_PLAIN_UP_TO: f64 = 1.5;
const ROUND_STRETCHED_FROM: f64 = 3.0;

fn round_rule(la: f64, lb: f64) -> [f64; 4] {
    let ratio = la.max(lb) / la.min(lb);
    let w = ((ratio - ROUND_PLAIN_UP_TO) / (ROUND_STRETCHED_FROM - ROUND_PLAIN_UP_TO)).clamp(0.0, 1.0);
    std::array::from_fn(|k| ROUND_PLAIN[k] + (ROUND_STRETCHED[k] - ROUND_PLAIN[k]) * w)
}

/// Ручки округлой вершины и хвост соседа: (длинная сторона — следующая, длина хвоста).
fn round_handles(c: P, prev: Option<P>, next: Option<P>) -> ((Option<P>, Option<P>), Option<(bool, f64)>) {
    let len = |q: P| ((q.0 - c.0).powi(2) + (q.1 - c.1).powi(2)).sqrt();
    let toward = |q: P, l: f64| {
        let d = len(q).max(1e-9);
        (c.0 + (q.0 - c.0) / d * l, c.1 + (q.1 - c.1) / d * l)
    };
    match (prev, next) {
        (Some(p), Some(q)) if len(p) > 1e-9 && len(q) > 1e-9 => {
            let (la, lb) = (len(p), len(q));
            // Касательная — сумма направлений к соседям с весом 1/длина^наклон; разворот назад даёт ноль.
            let tangent = |tilt: f64| {
                let (wa, wb) = (la.powf(1.0 + tilt), lb.powf(1.0 + tilt));
                let (tx, ty) = ((c.0 - p.0) / wa + (q.0 - c.0) / wb, (c.1 - p.1) / wa + (q.1 - c.1) / wb);
                let tl = (tx * tx + ty * ty).sqrt();
                (tl >= 1e-9).then(|| (tx / tl, ty / tl))
            };
            let [handle, long_tilt, short_tilt, tail_k] = round_rule(la, lb);
            let tilt = |short: bool| if short { short_tilt } else { long_tilt };
            match (tangent(tilt(la < lb)), tangent(tilt(lb < la))) {
                (Some(ti), Some(to)) => {
                    let a = if la < lb { ROUND_SHORT_HANDLE * la } else { handle * la * la / (la + lb) };
                    let b = if lb < la { ROUND_SHORT_HANDLE * lb } else { handle * lb * lb / (la + lb) };
                    let tail = tail_k * (la.max(lb) - ROUND_TAIL_FROM * la.min(lb)).max(0.0);
                    let handles = (Some((c.0 - ti.0 * a, c.1 - ti.1 * a)), Some((c.0 + to.0 * b, c.1 + to.1 * b)));
                    (handles, (la != lb && tail > 1e-9).then_some((lb > la, tail)))
                }
                // Разворот назад: касательной нет — ручки к соседям.
                _ => ((Some(toward(p, la / 3.0)), Some(toward(q, lb / 3.0))), None),
            }
        }
        // Конец открытого контура: сосед один — ручка смотрит на него.
        (p, q) => ((p.map(|p| toward(p, len(p) / 3.0)), q.map(|q| toward(q, len(q) / 3.0))), None),
    }
}

fn num(v: f64) -> String {
    let r = (v * 10000.0).round() / 10000.0;
    if r == 0.0 { "0".into() } else { format!("{r}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(round: usize) -> Vec<PenNode> {
        [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| PenNode { x, y, round: i == round })
            .collect()
    }

    /// 400×120, как кадр Keynote: острый левый нижний угол получает хвост вниз 0,21·(400 − 0,64·120) ≈ 67,9 пт.
    #[test]
    fn stretched_round_node_gives_tail_to_sharp_neighbour() {
        let d = pen_path_d(&rect(2), true, 400.0, 120.0);
        assert!(d.contains(" 0 1.5656 0 1"), "{d}");
        // 300×200 (1,5:1) — хвоста нет.
        assert!(pen_path_d(&rect(2), true, 300.0, 200.0).contains(" 0 1 0 1"));
    }

    /// 450×200 (2,25:1) — середина перехода: хвост вдвое короче, 0,105·(450 − 0,64·200) ≈ 33,8 пт;
    /// то же число — в penPath.test.ts.
    #[test]
    fn halfway_round_node_gives_half_tail() {
        let d = pen_path_d(&rect(2), true, 450.0, 200.0);
        assert!(d.contains(" 0 1.169"), "{d}");
    }
}
