//! Угловая линия ↔ bentConnector3 PowerPoint. У PowerPoint путь всегда начинается в левом
//! верхнем углу и идёт сначала по горизонтали; другой угол начала — отражения, вертикальный
//! первый отрезок — поворот на четверть оборота с переставленными шириной и высотой.
use mk_model::{Elbow, Frame};

/// Рамка и отражения (по горизонтали, по вертикали) bentConnector3 для нашей угловой линии.
pub(crate) fn to_pptx(f: &Frame, e: &Elbow) -> (Frame, (bool, bool)) {
    if !e.vertical {
        return (*f, (e.start_right, e.start_bottom));
    }
    let (cx, cy) = f.center();
    let swapped = Frame { x: cx - f.height / 2.0, y: cy - f.width / 2.0, width: f.height, height: f.width, rotation: (f.rotation + 90.0).rem_euclid(360.0) };
    // Поворот по часовой на 90°: левый верхний угол уходит в правый верхний.
    (swapped, (e.start_bottom, !e.start_right))
}

/// Наша рамка и путь по рамке bentConnector3 (`f` — как в xfrm, с поворотом), отражениям и adj1.
pub(crate) fn from_pptx(f: &Frame, flip_h: bool, flip_v: bool, middle: f64) -> (Frame, Elbow) {
    let r = f.rotation.rem_euclid(360.0);
    let quarter = ((r / 90.0).round() as i64).rem_euclid(4);
    let rest = (r - quarter as f64 * 90.0).rem_euclid(360.0);
    let (cx, cy) = f.center();
    let (frame, vertical) = if quarter % 2 == 1 {
        (Frame { x: cx - f.height / 2.0, y: cy - f.width / 2.0, width: f.height, height: f.width, rotation: rest }, true)
    } else {
        (Frame { rotation: rest, ..*f }, false)
    };
    let (start_right, start_bottom) = match quarter {
        0 => (flip_h, flip_v),
        1 => (!flip_v, flip_h),
        2 => (!flip_h, !flip_v),
        _ => (flip_v, !flip_h),
    };
    (frame, Elbow::new(start_right, start_bottom, vertical, middle))
}

/// Вершины пути bentConnector2…5 в долях его рамки (`adj` — adj1, adj2, adj3 по порядку).
pub(crate) fn bent_points(prst: &str, adj: [Option<f64>; 3]) -> Option<Vec<(f64, f64)>> {
    let [a1, a2, a3] = adj.map(|v| v.unwrap_or(0.5));
    Some(match prst {
        "bentConnector2" => vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)],
        "bentConnector3" => vec![(0.0, 0.0), (a1, 0.0), (a1, 1.0), (1.0, 1.0)],
        "bentConnector4" => vec![(0.0, 0.0), (a1, 0.0), (a1, a2), (1.0, a2), (1.0, 1.0)],
        "bentConnector5" => vec![(0.0, 0.0), (a1, 0.0), (a1, a2), (a3, a2), (a3, 1.0), (1.0, 1.0)],
        _ => return None,
    })
}

/// Угловая линия по готовому пути PowerPoint: точки по рамке xfrm (`f`, с поворотом) с
/// отражениями ставятся на слайд, рамка — их габарит без поворота, путь — в долях рамки.
/// Так линия с любым поворотом и с изломами вне рамки выглядит и выделяется как в PowerPoint.
pub(crate) fn routed_from_pptx(f: &Frame, flip_h: bool, flip_v: bool, points: &[(f64, f64)]) -> (Frame, Elbow) {
    let (cx, cy) = f.center();
    let (s, c) = f.rotation.to_radians().sin_cos();
    let mut placed: Vec<(f64, f64)> = Vec::new();
    for &(u, v) in points {
        let (u, v) = (if flip_h { 1.0 - u } else { u }, if flip_v { 1.0 - v } else { v });
        let (dx, dy) = ((u - 0.5) * f.width, (v - 0.5) * f.height);
        let p = (cx + dx * c - dy * s, cy + dx * s + dy * c);
        if placed.last().is_some_and(|q| (q.0 - p.0).abs() < 1e-6 && (q.1 - p.1).abs() < 1e-6) {
            continue;
        }
        // Три точки на одной прямой — средняя лишняя.
        if placed.len() >= 2 {
            let (a, b) = (placed[placed.len() - 2], placed[placed.len() - 1]);
            if ((b.0 - a.0) * (p.1 - b.1) - (b.1 - a.1) * (p.0 - b.0)).abs() < 1e-6 {
                placed.pop();
            }
        }
        placed.push(p);
    }
    let (x0, y0) = placed.iter().fold((f64::MAX, f64::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1)));
    let (x1, y1) = placed.iter().fold((f64::MIN, f64::MIN), |m, p| (m.0.max(p.0), m.1.max(p.1)));
    let (w, h) = (x1 - x0, y1 - y0);
    let frac = |v: f64, lo: f64, size: f64| if size > 1e-9 { (v - lo) / size } else { 0.0 };
    let mut elbow = Elbow::new(false, false, false, 0.5);
    elbow.route = placed.iter().map(|p| (frac(p.0, x0, w), frac(p.1, y0, h))).collect();
    (Frame::new(x0, y0, w, h), elbow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_corner_and_direction_goes_there_and_back() {
        let f = Frame::new(100.0, 50.0, 120.0, 300.0);
        for sr in [false, true] {
            for sb in [false, true] {
                for vertical in [false, true] {
                    let e = Elbow::new(sr, sb, vertical, 0.3);
                    let (p, (fh, fv)) = to_pptx(&f, &e);
                    assert_eq!(from_pptx(&p, fh, fv, 0.3), (f, e.clone()));
                    // Как PowerPoint: точки пути из левого верхнего угла, отражения, потом поворот по часовой.
                    let place = |u: f64, v: f64| {
                        let (u, v) = (if fh { p.width - u } else { u }, if fv { p.height - v } else { v });
                        let (dx, dy) = (u - p.width / 2.0, v - p.height / 2.0);
                        let (s, c) = p.rotation.to_radians().sin_cos();
                        let (cx, cy) = p.center();
                        ((cx + dx * c - dy * s - f.x).round(), (cy + dx * s + dy * c - f.y).round())
                    };
                    let ours = e.points(f.width, f.height);
                    assert_eq!(place(0.0, 0.0), ours[0], "начало {e:?}");
                    assert_eq!(place(0.3 * p.width, 0.0), ours[1], "первый поворот {e:?}");
                    assert_eq!(place(p.width, p.height), ours[3], "конец {e:?}");
                }
            }
        }
    }
}
