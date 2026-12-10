//! Покадровый рендерер всех 2D/3D и процедурных переходов слайдов для экспорта фильма.
//! Общие кривые синхронизированы с `app/src/show/effects.ts` через общий эталон
//! `crates/interop/tests/fixtures/transition_curves.json` (проверяется и в Rust, и в vitest).
use std::f32::consts::PI;
use std::sync::OnceLock;

use mk_model::{Direction, RevolveCorner, ZoomMotion};

use super::timeline::TransitionBlend;

/// Плавная S-кривая (smoothstep), аналог CSS `ease-in-out`.
#[inline]
pub(super) fn ease_in_out(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Единичный вектор направления движения содержимого.
#[inline]
fn dir_vec(d: Direction) -> (f32, f32) {
    match d {
        Direction::Left => (-1.0, 0.0),
        Direction::Right => (1.0, 0.0),
        Direction::Up => (0.0, -1.0),
        Direction::Down => (0.0, 1.0),
    }
}

/// Ось и знак 3D-поворота: `is_y == true` → вокруг Y (`Left`/`Right`), иначе вокруг X (`Up`/`Down`).
#[inline]
fn turn_axis(d: Direction) -> (bool, f32) {
    match d {
        Direction::Left => (true, -1.0),
        Direction::Right => (true, 1.0),
        Direction::Up => (false, 1.0),
        Direction::Down => (false, -1.0),
    }
}

/// Линейная интерполяция по таблице ключевых кадров `(offset, value)`.
#[inline]
fn eval_table(table: &[(f32, f32)], t: f32) -> f32 {
    if table.is_empty() {
        return 0.0;
    }
    let x = t.clamp(0.0, 1.0);
    if x <= table[0].0 {
        return table[0].1;
    }
    for win in table.windows(2) {
        let (t0, v0) = win[0];
        let (t1, v1) = win[1];
        if x <= t1 {
            let span = (t1 - t0).max(1e-6);
            let k = ((x - t0) / span).clamp(0.0, 1.0);
            return v0 + (v1 - v0) * k;
        }
    }
    table[table.len() - 1].1
}

/// Монотонная кубическая интерполяция Эрмита (Фритш–Карлсон, гармоническое среднее касательных),
/// 1:1 с `smoothCurve` в `app/src/show/effects.ts`.
fn eval_smooth_table(table: &[(f32, f32)], t: f32) -> f32 {
    let n = table.len();
    if n == 0 {
        return 0.0;
    }
    if n == 1 || t <= table[0].0 {
        return table[0].1;
    }
    if t >= table[n - 1].0 {
        return table[n - 1].1;
    }
    let slope = |i: usize| -> f32 {
        let (t0, v0) = table[i];
        let (t1, v1) = table[i + 1];
        (v1 - v0) / (t1 - t0).max(1e-6)
    };
    let tangent = |i: usize| -> f32 {
        if i == 0 {
            slope(0)
        } else if i + 1 == n {
            slope(n - 2)
        } else {
            let a = slope(i - 1);
            let b = slope(i);
            if a * b <= 0.0 {
                0.0
            } else {
                (2.0 * a * b) / (a + b)
            }
        }
    };
    for i in 1..n {
        let (t0, v0) = table[i - 1];
        let (t1, v1) = table[i];
        if t <= t1 {
            let h = (t1 - t0).max(1e-6);
            let u = ((t - t0) / h).clamp(0.0, 1.0);
            let u2 = u * u;
            let u3 = u2 * u;
            let m0 = tangent(i - 1);
            let m1 = tangent(i);
            return (2.0 * u3 - 3.0 * u2 + 1.0) * v0
                + (u3 - 2.0 * u2 + u) * h * m0
                + (-2.0 * u3 + 3.0 * u2) * v1
                + (u3 - u2) * h * m1;
        }
    }
    table[n - 1].1
}

/// Линейная интерполяция по таблице `(offset, v1, v2)`.
#[inline]
fn eval_table2(table: &[(f32, f32, f32)], t: f32) -> (f32, f32) {
    if table.is_empty() {
        return (0.0, 0.0);
    }
    let x = t.clamp(0.0, 1.0);
    if x <= table[0].0 {
        return (table[0].1, table[0].2);
    }
    for win in table.windows(2) {
        let (t0, a0, b0) = win[0];
        let (t1, a1, b1) = win[1];
        if x <= t1 {
            let span = (t1 - t0).max(1e-6);
            let k = ((x - t0) / span).clamp(0.0, 1.0);
            return (a0 + (a1 - a0) * k, b0 + (b1 - b0) * k);
        }
    }
    let last = table[table.len() - 1];
    (last.1, last.2)
}

/// Линейная интерполяция по таблице `(offset, v1, v2, v3, v4)`.
#[inline]
fn eval_table5(table: &[(f32, f32, f32, f32, f32)], t: f32) -> (f32, f32, f32, f32) {
    if table.is_empty() {
        return (0.0, 0.0, 0.0, 1.0);
    }
    let x = t.clamp(0.0, 1.0);
    if x <= table[0].0 {
        let p = table[0];
        return (p.1, p.2, p.3, p.4);
    }
    for win in table.windows(2) {
        let a = win[0];
        let b = win[1];
        if x <= b.0 {
            let span = (b.0 - a.0).max(1e-6);
            let k = ((x - a.0) / span).clamp(0.0, 1.0);
            return (
                a.1 + (b.1 - a.1) * k,
                a.2 + (b.2 - a.2) * k,
                a.3 + (b.3 - a.3) * k,
                a.4 + (b.4 - a.4) * k,
            );
        }
    }
    let last = table[table.len() - 1];
    (last.1, last.2, last.3, last.4)
}

#[inline]
pub(super) fn fill_black_opaque(out: &mut [u8]) {
    for px in out.chunks_exact_mut(4) {
        px[0] = 0;
        px[1] = 0;
        px[2] = 0;
        px[3] = 255;
    }
}

/// Билинейная выборка premultiplied RGBA из кадра `src` (`w × h`) в координатах центра пикселя `(u, v)`.
#[inline]
pub(super) fn sample_bilinear(src: &[u8], w: usize, h: usize, u: f32, v: f32) -> [f32; 4] {
    let sx = (u - 0.5).clamp(0.0, (w - 1) as f32);
    let sy = (v - 0.5).clamp(0.0, (h - 1) as f32);
    let x0 = sx.floor() as usize;
    let y0 = sy.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let fx = sx - x0 as f32;
    let fy = sy - y0 as f32;

    let i00 = (y0 * w + x0) * 4;
    let i10 = (y0 * w + x1) * 4;
    let i01 = (y1 * w + x0) * 4;
    let i11 = (y1 * w + x1) * 4;

    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    [
        src[i00] as f32 * w00 + src[i10] as f32 * w10 + src[i01] as f32 * w01 + src[i11] as f32 * w11,
        src[i00 + 1] as f32 * w00 + src[i10 + 1] as f32 * w10 + src[i01 + 1] as f32 * w01 + src[i11 + 1] as f32 * w11,
        src[i00 + 2] as f32 * w00 + src[i10 + 2] as f32 * w10 + src[i01 + 2] as f32 * w01 + src[i11 + 2] as f32 * w11,
        src[i00 + 3] as f32 * w00 + src[i10 + 3] as f32 * w10 + src[i01 + 3] as f32 * w01 + src[i11 + 3] as f32 * w11,
    ]
}

/// Наложить premultiplied RGBA `s` с прозрачностью `alpha` (`0..=1`) и яркостью `brightness` (`0..=1`) поверх `dst`.
#[inline]
fn composite_over_px(dst: &mut [u8], s: [f32; 4], alpha: f32, brightness: f32) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.001 {
        return;
    }
    let sa = (s[3] / 255.0) * a;
    let inv = 1.0 - sa;
    let b = brightness.clamp(0.0, 2.0);
    let r = (s[0] * b * a + dst[0] as f32 * inv).clamp(0.0, 255.0);
    let g = (s[1] * b * a + dst[1] as f32 * inv).clamp(0.0, 255.0);
    let bl = (s[2] * b * a + dst[2] as f32 * inv).clamp(0.0, 255.0);
    let da = (s[3] * a + dst[3] as f32 * inv).clamp(0.0, 255.0);
    dst[0] = (r + 0.5) as u8;
    dst[1] = (g + 0.5) as u8;
    dst[2] = (bl + 0.5) as u8;
    dst[3] = (da + 0.5) as u8;
}

/// Обратная 2D аффинная трансформация из координат экрана `(x, y)` в координаты исходного слайда `(u, v)`.
#[derive(Clone, Copy)]
struct Affine2D {
    // u = a*x + b*y + tx, v = c*x + d*y + ty
    a: f32,
    b: f32,
    tx: f32,
    c: f32,
    d: f32,
    ty: f32,
}

impl Affine2D {
    /// Прямая трансформация: перенос точки опоры `(px, py)` в `(px + dx, py + dy)`, поворот `angle_deg`, масштаб `scale`.
    /// Возвращает обратную матрицу (экран → исходник) и 4 угловые точки на экране.
    fn from_trs(
        w: f32,
        h: f32,
        pivot_x: f32,
        pivot_y: f32,
        dx: f32,
        dy: f32,
        angle_deg: f32,
        scale: f32,
    ) -> Option<(Self, [[f32; 2]; 4])> {
        if scale.abs() < 1e-4 {
            return None;
        }
        let rad = angle_deg * PI / 180.0;
        let cos = rad.cos();
        let sin = rad.sin();
        let fwd = |u: f32, v: f32| -> [f32; 2] {
            let lx = (u - pivot_x) * scale;
            let ly = (v - pivot_y) * scale;
            [
                pivot_x + dx + lx * cos - ly * sin,
                pivot_y + dy + lx * sin + ly * cos,
            ]
        };
        let corners = [fwd(0.0, 0.0), fwd(w, 0.0), fwd(w, h), fwd(0.0, h)];

        let inv_s = 1.0 / scale;
        let a = cos * inv_s;
        let b = sin * inv_s;
        let c = -sin * inv_s;
        let d = cos * inv_s;
        let ox = pivot_x + dx;
        let oy = pivot_y + dy;
        let tx = pivot_x - (a * ox + b * oy);
        let ty = pivot_y - (c * ox + d * oy);
        Some((Self { a, b, tx, c, d, ty }, corners))
    }

    #[inline]
    fn map(&self, x: f32, y: f32) -> (f32, f32) {
        (self.a * x + self.b * y + self.tx, self.c * x + self.d * y + self.ty)
    }
}

/// Наложить исходный кадр `src` поверх `out` с 2D аффинной трансформацией (масштаб / поворот / сдвиг).
#[allow(clippy::too_many_arguments)]
fn composite_affine(
    out: &mut [u8],
    src: &[u8],
    w: usize,
    h: usize,
    pivot_x: f32,
    pivot_y: f32,
    dx: f32,
    dy: f32,
    angle_deg: f32,
    scale: f32,
    opacity: f32,
    brightness: f32,
) {
    if opacity <= 0.001 {
        return;
    }
    let wf = w as f32;
    let hf = h as f32;
    let Some((inv, corners)) = Affine2D::from_trs(wf, hf, pivot_x, pivot_y, dx, dy, angle_deg, scale) else {
        return;
    };
    let (x0, y0, x1, y1) = bbox_clamped(&corners, w, h);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    for y in y0..y1 {
        let py = y as f32 + 0.5;
        let row = y * w * 4;
        for x in x0..x1 {
            let px = x as f32 + 0.5;
            let (u, v) = inv.map(px, py);
            if u < -0.5 || u > wf + 0.5 || v < -0.5 || v > hf + 0.5 {
                continue;
            }
            let cov = edge_cov(u, wf) * edge_cov(v, hf);
            if cov <= 0.001 {
                continue;
            }
            let sample = sample_bilinear(src, w, h, u, v);
            let idx = row + x * 4;
            composite_over_px(&mut out[idx..idx + 4], sample, opacity * cov, brightness);
        }
    }
}

#[inline]
fn edge_cov(coord: f32, max: f32) -> f32 {
    let lo = (coord + 0.5).clamp(0.0, 1.0);
    let hi = (max + 0.5 - coord).clamp(0.0, 1.0);
    lo.min(hi)
}

fn bbox_clamped(pts: &[[f32; 2]; 4], w: usize, h: usize) -> (usize, usize, usize, usize) {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &[x, y] in pts {
        if !x.is_finite() || !y.is_finite() {
            return (0, 0, 0, 0);
        }
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    let x0 = (min_x.floor() as isize - 1).clamp(0, w as isize) as usize;
    let y0 = (min_y.floor() as isize - 1).clamp(0, h as isize) as usize;
    let x1 = (max_x.ceil() as isize + 1).clamp(0, w as isize) as usize;
    let y1 = (max_y.ceil() as isize + 1).clamp(0, h as isize) as usize;
    (x0, y0, x1, y1)
}

/// Проекция 3D-точки `(x, y, z)` на экран с перспективой `persp` вокруг центра `(w/2, h/2)`.
#[inline]
fn project_3d(x: f32, y: f32, z: f32, w: f32, h: f32, persp: f32) -> [f32; 2] {
    let denom = (persp - z).max(1.0);
    let f = persp / denom;
    [w * 0.5 + (x - w * 0.5) * f, h * 0.5 + (y - h * 0.5) * f]
}

/// Повернуть 3D-точку `(x, y, z)` вокруг точки опоры `(ox, oy, oz)` по оси Y (`is_y=true`) или X (`is_y=false`).
#[inline]
fn rotate_3d(
    x: f32,
    y: f32,
    z: f32,
    ox: f32,
    oy: f32,
    oz: f32,
    is_y: bool,
    angle_deg: f32,
) -> (f32, f32, f32) {
    let rad = angle_deg * PI / 180.0;
    let cos = rad.cos();
    let sin = rad.sin();
    let lx = x - ox;
    let ly = y - oy;
    let lz = z - oz;
    if is_y {
        (ox + lx * cos + lz * sin, y, oz - lx * sin + lz * cos)
    } else {
        (x, oy + ly * cos - lz * sin, oz + ly * sin + lz * cos)
    }
}

/// Решить обратную гомографию `H: dst_pts[0..4] → [(0,0), (1,0), (1,1), (0,1)]`.
/// Возвращает 8 коэффициентов `[h0..h7]` (при `h8 = 1.0`):
/// `s = (h0*x + h1*y + h2) / denom`, `t = (h3*x + h4*y + h5) / denom`, `denom = h6*x + h7*y + 1`.
fn solve_inv_homography(dst: &[[f32; 2]; 4]) -> Option<[f64; 8]> {
    let uv = [(0.0f64, 0.0f64), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let mut m = [[0.0f64; 9]; 8];
    for i in 0..4 {
        let x = dst[i][0] as f64;
        let y = dst[i][1] as f64;
        let (u, v) = uv[i];
        let r0 = i * 2;
        m[r0] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
        m[r0 + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
    }
    for c in 0..8 {
        let mut pivot = c;
        let mut best = m[c][c].abs();
        for (r, row) in m.iter().enumerate().skip(c + 1) {
            let val = row[c].abs();
            if val > best {
                best = val;
                pivot = r;
            }
        }
        if best < 1e-12 {
            return None;
        }
        if pivot != c {
            m.swap(c, pivot);
        }
        let diag = m[c][c];
        for r in 0..8 {
            if r == c {
                continue;
            }
            let k = m[r][c] / diag;
            for j in c..9 {
                m[r][j] -= k * m[c][j];
            }
        }
    }
    let mut h = [0.0f64; 8];
    for i in 0..8 {
        let v = m[i][8] / m[i][i];
        if !v.is_finite() {
            return None;
        }
        h[i] = v;
    }
    Some(h)
}

/// Наложить прямоугольник `src_rect = (sx0, sy0, sx1, sy1)` исходного кадра `src`
/// в произвольный перспективный четырёхугольник `dst_pts` (по часовой: TL, TR, BR, BL)
/// с плавным горизонтальным градиентом яркости `bright_l..bright_r`.
#[allow(clippy::too_many_arguments)]
fn composite_quad(
    out: &mut [u8],
    src: &[u8],
    w: usize,
    h: usize,
    src_rect: (f32, f32, f32, f32),
    dst_pts: [[f32; 2]; 4],
    opacity: f32,
    bright_l: f32,
    bright_r: f32,
) {
    if opacity <= 0.001 {
        return;
    }
    // Проверяем площадь, чтобы отсечь вырожденные рёбра (например ровно 90°).
    let area2 = (dst_pts[1][0] - dst_pts[0][0]) * (dst_pts[2][1] - dst_pts[0][1])
        - (dst_pts[1][1] - dst_pts[0][1]) * (dst_pts[2][0] - dst_pts[0][0])
        + (dst_pts[2][0] - dst_pts[0][0]) * (dst_pts[3][1] - dst_pts[0][1])
        - (dst_pts[2][1] - dst_pts[0][1]) * (dst_pts[3][0] - dst_pts[0][0]);
    if area2.abs() < 1.0 {
        return;
    }
    let Some(hm) = solve_inv_homography(&dst_pts) else {
        return;
    };
    let (x0, y0, x1, y1) = bbox_clamped(&dst_pts, w, h);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let (sx0, sy0, sx1, sy1) = src_rect;
    let sw = (sx1 - sx0).max(1.0);
    let sh = (sy1 - sy0).max(1.0);
    let eps_u = 0.5 / sw;
    let eps_v = 0.5 / sh;

    for y in y0..y1 {
        let py = y as f64 + 0.5;
        let row = y * w * 4;
        let base_s = hm[1] * py + hm[2];
        let base_t = hm[4] * py + hm[5];
        let base_w = hm[7] * py + 1.0;
        for x in x0..x1 {
            let px = x as f64 + 0.5;
            let denom = hm[6] * px + base_w;
            if denom.abs() < 1e-9 {
                continue;
            }
            let s = ((hm[0] * px + base_s) / denom) as f32;
            let t = ((hm[3] * px + base_t) / denom) as f32;
            if s < -eps_u || s > 1.0 + eps_u || t < -eps_v || t > 1.0 + eps_v {
                continue;
            }
            let cov_s = ((s + eps_u) / (2.0 * eps_u)).clamp(0.0, 1.0)
                .min(((1.0 + eps_u - s) / (2.0 * eps_u)).clamp(0.0, 1.0));
            let cov_t = ((t + eps_v) / (2.0 * eps_v)).clamp(0.0, 1.0)
                .min(((1.0 + eps_v - t) / (2.0 * eps_v)).clamp(0.0, 1.0));
            let cov = cov_s * cov_t;
            if cov <= 0.001 {
                continue;
            }
            let u = sx0 + s.clamp(0.0, 1.0) * sw;
            let v = sy0 + t.clamp(0.0, 1.0) * sh;
            let sample = sample_bilinear(src, w, h, u, v);
            let bright = bright_l + (bright_r - bright_l) * s.clamp(0.0, 1.0);
            let idx = row + x * 4;
            composite_over_px(&mut out[idx..idx + 4], sample, opacity * cov, bright);
        }
    }
}

/// Проецировать прямоугольный кусок слайда `rect = (x0, y0, x1, y1)` после 3D-поворота вокруг `(ox, oy, oz)`
/// со смещением `z_face` (для граней куба/жалюзи) и перспективой `persp`.
#[allow(clippy::too_many_arguments)]
fn project_rotated_rect(
    rect: (f32, f32, f32, f32),
    w: f32,
    h: f32,
    ox: f32,
    oy: f32,
    oz: f32,
    z_face: f32,
    is_y: bool,
    angle_deg: f32,
    persp: f32,
) -> [[f32; 2]; 4] {
    let (x0, y0, x1, y1) = rect;
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    let mut dst = [[0.0f32; 2]; 4];
    for (i, (cx, cy)) in corners.into_iter().enumerate() {
        let (rx, ry, rz) = rotate_3d(cx, cy, z_face, ox, oy, oz, is_y, angle_deg);
        dst[i] = project_3d(rx, ry, rz, w, h, persp);
    }
    dst
}

// --- Таблицы кривых, снятые с живого Keynote 14 (совпадают с `app/src/show/effects.ts`) ---

const ZOOM_UP_BOUNCE: &[(f32, f32)] = &[
    (0.0, 0.32), (0.23, 0.62), (0.42, 0.88), (0.51, 0.99),
    (0.60, 1.08), (0.76, 1.03), (0.82, 1.0), (0.91, 0.97), (1.0, 1.0),
];
const ZOOM_IN_BOUNCE: &[(f32, f32)] = &[
    (0.0, 4.6), (0.60, 1.0), (0.68, 0.97), (0.86, 1.04), (1.0, 1.0),
];
const TURN_BOUNCE: &[(f32, f32)] = &[
    (0.0, 0.0), (0.50, 90.0), (0.62, 99.0), (0.75, 87.0), (0.87, 91.0), (1.0, 90.0),
];
const FLIP_BOUNCE: &[(f32, f32)] = &[
    (0.50, -90.0), (0.75, 0.0), (0.82, 12.0), (0.90, -4.0), (0.95, 1.0), (1.0, 0.0),
];
const SWING_ANGLES: &[(f32, f32)] = &[
    (0.0, -90.0), (0.55, 0.0), (0.72, 12.0), (0.86, -5.0), (1.0, 0.0),
];
const DROP_Y_PCT: &[(f32, f32)] = &[
    (0.0, -100.0), (0.60, 0.0), (0.80, -4.0), (1.0, 0.0),
];
// «Падение» (K116): угол старого слайда к зрителю по доле пути; камера на 1,47 ширины.
const FALL_ANGLE: &[(f32, f32)] = &[
    (0.0, 0.0), (0.1, 3.5), (0.24, 9.7), (0.38, 15.4), (0.49, 21.6), (0.59, 27.2), (0.66, 31.9),
    (0.75, 39.3), (0.84, 45.8), (0.87, 49.6), (0.91, 56.8), (0.96, 72.0), (1.0, 90.0),
];
const FALL_FOCAL: f32 = 1.47;
// «Выцветание и перемещение» (K116, 1:1 `effects.ts`): сдвиг в долях слайда и непрозрачность старого и нового.
const FADE_MOVE_SHIFT: &[(f32, f32)] = &[
    (0.0, 0.0), (0.025, 0.004), (0.125, 0.046), (0.225, 0.169), (0.325, 0.377), (0.425, 0.583),
    (0.525, 0.765), (0.625, 0.879), (0.725, 0.942), (0.825, 0.981), (0.925, 0.998), (1.0, 1.0),
];
const FADE_MOVE_OUT_OPACITY: &[(f32, f32)] = &[
    (0.0, 1.0), (0.125, 0.945), (0.225, 0.81), (0.325, 0.58), (0.425, 0.37),
    (0.525, 0.205), (0.625, 0.107), (0.725, 0.063), (0.825, 0.03), (1.0, 0.0),
];
const FADE_MOVE_IN_OPACITY: &[(f32, f32)] = &[
    (0.0, 0.25), (0.125, 0.4), (0.225, 0.58), (0.325, 0.7), (0.425, 0.79),
    (0.525, 0.87), (0.625, 0.93), (0.725, 0.96), (0.825, 0.99), (1.0, 1.0),
];
const DOORS_SWING: &[(f32, f32, f32)] = &[
    (0.0, 0.0, 1.0), (0.15, -3.0, 0.96), (0.36, -38.0, 0.84),
    (0.50, -54.0, 0.70), (0.64, -76.0, 0.54), (1.0, -90.0, 0.50),
];
const DOORS_INCOMING: &[(f32, f32, f32)] = &[
    (0.0, 0.42, 0.30), (0.36, 0.48, 0.38), (0.50, 0.58, 0.52),
    (0.65, 0.74, 0.72), (0.85, 0.92, 0.90), (1.0, 1.0, 1.0),
];
// «Жалюзи» (K105, покадровый замер Keynote 14.5): 7 треугольных призм (120° между гранями,
// радиус вписанной окружности r = sw / (2√3)), камера 2667 на 1920 px.
// Поворот до 120° к 0,525, перелёт до 142° к 0,675–0,7 (даёт естественные чёрные щели) и возврат к 120° к 0,925.
// На 47–92 % — по чёрным швам между планками K105 (видимое начало K = точное время + 0,05 пути, как у фильма).
// На 15–50 % призмы повёрнуты дальше, как у Keynote в паре показа M123 (на 35 % 66,5°, а не 48°; среднее двух записей M123).
const BLINDS_PRISM_ANGLE: &[(f32, f32)] = &[
    (0.00, 0.0), (0.10, 3.0), (0.15, 8.0), (0.20, 21.0), (0.25, 35.0),
    (0.30, 49.0), (0.35, 66.5), (0.40, 88.0), (0.45, 101.5), (0.475, 111.5),
    (0.50, 115.5), (0.525, 120.0), (0.55, 125.0), (0.575, 131.0), (0.60, 136.0),
    (0.625, 138.5), (0.65, 141.0), (0.675, 142.0), (0.70, 142.0), (0.725, 141.5),
    (0.75, 140.0), (0.775, 136.0), (0.80, 132.0), (0.85, 128.5), (0.875, 123.5),
    (0.90, 122.0), (0.925, 120.5), (1.00, 120.0),
];
// Освещённость входящей грани «Жалюзи» (K105; на 25–60 % подтянута к записи Keynote по паре показа M123: светлее на 0,05–0,17).
// Уходящая грань остаётся белой (1,0) до ухода за ребро.
const BLINDS_IN_LIGHT: &[(f32, f32)] = &[
    (0.00, 0.14), (0.20, 0.15), (0.25, 0.24), (0.30, 0.35), (0.35, 0.49),
    (0.40, 0.64), (0.45, 0.73), (0.50, 0.83), (0.55, 0.88), (0.60, 0.94),
    (0.65, 0.98), (0.70, 1.00), (1.00, 1.00),
];
// Ширина фаски на ребре старой и новой грани «Жалюзи» (доля ширины полосы, 1:1 `effects.ts`): светлые рёбра K105
// между всеми планками на 45–55 %; в начале и в конце фаски нет.
const BLINDS_BEVEL: &[(f32, f32)] = &[(0.00, 0.0), (0.40, 0.0), (0.47, 0.018), (0.75, 0.018), (0.90, 0.0), (1.00, 0.0)];
// «Сетка» (K101, 1:1 `effects.ts`): масштаб камеры над стеной клеток 3×3, сдвиг стены в клетках и доля чёрного шва (4 %).
const GRID_SCALE: &[(f32, f32)] = &[
    (0.0, 1.0), (0.03, 1.0), (0.07, 0.967), (0.12, 0.905), (0.17, 0.82), (0.22, 0.745),
    (0.27, 0.69), (0.32, 0.669), (0.695, 0.669), (0.745, 0.7), (0.795, 0.765), (0.845, 0.85),
    (0.895, 0.93), (0.945, 0.981), (0.97, 1.0), (1.0, 1.0),
];
const GRID_SHIFT: &[(f32, f32)] = &[
    (0.0, 0.0), (0.32, 0.0), (0.37, 0.02), (0.42, 0.13), (0.47, 0.33), (0.495, 0.5),
    (0.52, 0.6), (0.545, 0.74), (0.57, 0.82), (0.595, 0.9), (0.62, 0.955), (0.645, 0.99),
    (0.67, 1.0), (1.0, 1.0),
];
const GRID_SEAM: f32 = 0.04;
// «Бельевая верёвка» (K101, 1:1 `effects.ts`): сдвиг (% ширины) и наклон (°) старого и нового слайда.
const CLOTHESLINE_OUT: &[(f32, f32, f32)] = &[
    (0.0, 0.0, 0.0), (0.025, 12.0, 6.0), (0.05, 28.0, 12.0), (0.075, 40.0, 11.0),
    (0.1, 62.0, 13.0), (0.125, 72.0, 13.5), (0.15, 95.0, 14.0), (0.19, 125.0, 14.0),
    (1.0, 125.0, 14.0),
];
const CLOTHESLINE_IN: &[(f32, f32, f32)] = &[
    (0.0, -115.0, 12.0), (0.085, -115.0, 12.0), (0.1, -96.0, 12.0), (0.12, -86.0, 12.1),
    (0.14, -75.0, 12.2), (0.16, -65.0, 11.8), (0.175, -55.0, 11.0), (0.2, -32.0, 9.0),
    (0.225, -27.0, 4.5), (0.258, -20.0, -0.3), (0.275, -11.0, -5.7), (0.299, 0.0, -8.0),
    (0.325, 0.0, -11.0), (0.35, 0.0, -11.7), (0.375, 0.0, -11.6), (0.4, 0.0, -10.3),
    (0.425, 0.0, -5.7), (0.45, 0.0, -3.1), (0.475, 0.0, 0.0), (0.5, 0.0, 3.2),
    (0.525, 0.0, 3.8), (0.55, 0.0, 3.5), (0.575, 0.0, 2.3), (0.6, 0.0, 1.0),
    (0.625, 0.0, 0.0), (0.65, 0.0, -0.6), (0.7, 0.0, -0.7), (0.75, 0.0, -0.4),
    (0.775, 0.0, 0.0), (1.0, 0.0, 0.0),
];
// «Кружение» (K116, 1:1 `effects.ts`): два полных оборота по часовой, масштаб и зеркальное притемнение вокруг 48,5 %.
// Середина — по свежим кадрам K116 (`show-next-j`): без замирания, на 50 % — 410°.
const TWIRL_TURN: &[(f32, f32)] = &[
    (0.0, 0.0), (0.05, 4.0), (0.1, 16.0), (0.15, 28.0), (0.2, 53.0), (0.25, 92.0), (0.3, 140.0),
    (0.35, 205.0), (0.4, 276.0), (0.45, 343.0), (0.5, 410.0), (0.55, 484.0), (0.6, 538.0),
    (0.65, 588.0), (0.7, 617.0), (0.75, 660.0), (0.8, 688.0), (0.85, 706.0), (0.9, 716.0),
    (0.95, 719.0), (1.0, 720.0),
];
const TWIRL_SCALE: &[(f32, f32)] = &[
    (0.0, 1.0), (0.05, 0.979), (0.1, 0.896), (0.15, 0.804), (0.2, 0.667), (0.25, 0.551),
    (0.3, 0.401), (0.35, 0.341), (0.4, 0.275), (0.45, 0.259), (0.5, 0.268), (0.55, 0.273),
    (0.6, 0.341), (0.65, 0.417), (0.7, 0.52), (0.75, 0.688), (0.8, 0.819), (0.85, 0.897),
    (0.9, 0.975), (0.95, 0.993), (1.0, 1.0),
];
const TWIRL_LIGHT: &[(f32, f32)] = &[
    (0.0, 1.0), (0.33, 1.0), (0.38, 0.965), (0.4, 0.865),
    (0.42, 0.8), (0.45, 0.76), (0.47, 0.75), (0.5, 0.75),
];
const TWIRL_LIGHT_MIRROR: f32 = 0.97;
// «Переключение» (K116, 1:1 `effects.ts`): ножницы на плоскости — (t, шов v, угол a°, точка на шве q, масштаб s).
const SWITCH_KEYNOTE: &[(f32, f32, f32, f32, f32)] = &[
    (0.0, 0.0, 0.0, 0.375, 1.0), (0.075, 0.08, 0.0, 0.375, 1.0), (0.125, 0.17, 0.0, 0.375, 1.0),
    (0.15, 0.3, 0.0, 0.375, 1.0), (0.18, 0.5, 0.0, 0.375, 1.0), (0.225, 0.5, 13.8, 0.57, 0.95),
    (0.275, 0.5, 18.9, 0.888, 0.909), (0.325, 0.5, 22.9, 1.031, 0.887), (0.375, 0.5, 25.8, 1.1, 0.875),
    (0.425, 0.5, 26.9, 1.131, 0.869), (0.475, 0.5, 27.5, 1.144, 0.865), (0.525, 0.5, 26.9, 1.131, 0.868),
    (0.575, 0.5, 25.2, 1.094, 0.876), (0.625, 0.5, 22.9, 1.031, 0.888), (0.675, 0.5, 18.3, 0.844, 0.914),
    (0.725, 0.5, 13.8, 0.563, 0.95), (0.78, 0.5, 0.0, 0.375, 1.0), (0.825, 0.83, 0.0, 0.375, 1.0),
    (0.875, 0.92, 0.0, 0.375, 1.0), (0.925, 0.98, 0.0, 0.375, 1.0), (0.95, 1.0, 0.0, 0.375, 1.0),
    (1.0, 1.0, 0.0, 0.375, 1.0),
];

/// Отрендерить расширенный переход (`Zoom`, `Cube`, `Flip`, `Iris`, `Doors`, `Blinds`, `Twist`,
/// `PageFlip`, `Droplet`, `Confetti`, `Grid`, `Clothesline`, `Swing`, `Fall`, `Drop`, `Revolve`,
/// `Twirl`, `Switch`, `Swap`, `FadeAndMove`).
pub(super) fn blend_extended(
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    effect: TransitionBlend,
    raw_progress: f32,
    out: &mut [u8],
) {
    let t = raw_progress.clamp(0.0, 1.0);
    let p = ease_in_out(t);
    let wf = w as f32;
    let hf = h as f32;
    // Масштаб перспективы относительно базовой ширины 1920 px (чтобы на 320p, 1080p и 4K угол был один).
    let persp_scale = (wf / 1920.0).max(0.05);

    match effect {
        TransitionBlend::Zoom { motion, bounce } => {
            render_zoom(from, to, w, h, motion, bounce, t, out);
        }
        TransitionBlend::Iris { inward } => {
            render_iris(from, to, w, h, inward, p, out);
        }
        TransitionBlend::FadeAndMove { direction } => {
            // Как показ (Keynote K116): слайды едут вплотную на чёрном, старый гаснет, новый разгорается с 0,25.
            let (vx, vy) = dir_vec(direction);
            let moved = eval_table(FADE_MOVE_SHIFT, t);
            fill_black_opaque(out);
            composite_affine(out, from, w, h, wf * 0.5, hf * 0.5, vx * moved * wf, vy * moved * hf, 0.0, 1.0, eval_table(FADE_MOVE_OUT_OPACITY, t), 1.0);
            composite_affine(out, to, w, h, wf * 0.5, hf * 0.5, vx * (moved - 1.0) * wf, vy * (moved - 1.0) * hf, 0.0, 1.0, eval_table(FADE_MOVE_IN_OPACITY, t), 1.0);
        }
        TransitionBlend::Cube { direction, bounce } => {
            fill_black_opaque(out);
            let (is_y, sign) = turn_axis(direction);
            let depth = if is_y { wf * 0.5 } else { hf * 0.5 };
            let persp = 2000.0 * persp_scale;
            let turned = if bounce { eval_table(TURN_BOUNCE, p) } else { 90.0 * p };
            let a_out = turned * sign;
            let a_in = (turned - 90.0) * sign;
            let rect = (0.0, 0.0, wf, hf);
            let draw_face = |buf: &mut [u8], src: &[u8], angle: f32| {
                if angle.abs() >= 89.5 {
                    return;
                }
                // `translateZ(-depth) rotate(angle) translateZ(+depth)`: вращаем грань z=0 вокруг центра (w/2, h/2, -depth).
                let dst = project_rotated_rect(rect, wf, hf, wf * 0.5, hf * 0.5, -depth, 0.0, is_y, angle, persp);
                let light = 0.65 + 0.35 * (angle * PI / 180.0).cos().abs();
                composite_quad(buf, src, w, h, rect, dst, 1.0, light, light);
            };
            // Рисуем более повёрнутую (дальнюю) грань первой, ближнюю — поверх.
            if a_out.abs() >= a_in.abs() {
                draw_face(out, from, a_out);
                draw_face(out, to, a_in);
            } else {
                draw_face(out, to, a_in);
                draw_face(out, from, a_out);
            }
        }
        TransitionBlend::Flip { direction, bounce } => {
            fill_black_opaque(out);
            let (is_y, sign) = turn_axis(direction);
            let persp = 2000.0 * persp_scale;
            let rect = (0.0, 0.0, wf, hf);
            let draw_flip = |buf: &mut [u8], src: &[u8], a: f32| {
                if a.abs() >= 89.5 {
                    return;
                }
                let rad = a * PI / 180.0;
                // В Keynote карточка при развороте слегка отъезжает в глубину, чтобы ближний край не резался о верх/низ кадра.
                let z_pull = -0.22 * (if is_y { wf } else { hf }) * rad.sin().abs();
                let dst = project_rotated_rect(rect, wf, hf, wf * 0.5, hf * 0.5, z_pull, z_pull, is_y, a, persp);
                let light = 0.55 + 0.45 * rad.cos().abs();
                composite_quad(buf, src, w, h, rect, dst, 1.0, light, light);
            };
            if p < 0.5 {
                let a = (p * 2.0) * 90.0 * sign;
                draw_flip(out, from, a);
            } else {
                let a = if bounce {
                    eval_table(FLIP_BOUNCE, p) * sign
                } else {
                    (-90.0 + (p - 0.5) * 2.0 * 90.0) * sign
                };
                draw_flip(out, to, a);
            }
        }
        TransitionBlend::Swing => {
            out.copy_from_slice(&from[..w * h * 4]);
            let persp = 2000.0 * persp_scale;
            let a = eval_table(SWING_ANGLES, p);
            if a.abs() < 89.5 {
                let rect = (0.0, 0.0, wf, hf);
                let dst = project_rotated_rect(rect, wf, hf, wf * 0.5, 0.0, 0.0, 0.0, false, a, persp);
                composite_quad(out, to, w, h, rect, dst, 1.0, 1.0, 1.0);
            }
        }
        TransitionBlend::Fall => {
            // Как показ (Keynote K116): старый слайд падает к зрителю на петле у нижнего края, всё быстрее, без затухания.
            out.copy_from_slice(&to[..w * h * 4]);
            let a = eval_table(FALL_ANGLE, t);
            if a < 89.5 {
                let rect = (0.0, 0.0, wf, hf);
                let dst = project_rotated_rect(rect, wf, hf, wf * 0.5, hf, 0.0, 0.0, false, -a, FALL_FOCAL * wf);
                composite_quad(out, from, w, h, rect, dst, 1.0, 1.0, 1.0);
            }
        }
        TransitionBlend::Drop => {
            out.copy_from_slice(&from[..w * h * 4]);
            let dy = eval_table(DROP_Y_PCT, p) * 0.01 * hf;
            composite_affine(out, to, w, h, wf * 0.5, hf * 0.5, 0.0, dy, 0.0, 1.0, 1.0, 1.0);
        }
        TransitionBlend::Revolve { direction } => {
            out.copy_from_slice(&from[..w * h * 4]);
            let (ox, oy, start_a) = match direction {
                RevolveCorner::TopLeft => (0.0, 0.0, -90.0),
                RevolveCorner::TopRight => (wf, 0.0, 90.0),
                RevolveCorner::BottomLeft => (0.0, hf, 90.0),
                RevolveCorner::BottomRight => (wf, hf, -90.0),
            };
            let a = start_a * (1.0 - p);
            composite_affine(out, to, w, h, ox, oy, 0.0, 0.0, a, 1.0, 1.0, 1.0);
        }
        TransitionBlend::Twirl => {
            fill_black_opaque(out);
            // 1:1 показ (`effects.ts`, K116): старый раскручивается и сжимается до 0,25 к середине,
            // новый докручивается до 720°; притемнение зеркально вокруг `TWIRL_LIGHT_MIRROR / 2 = 0,485`.
            let scale = eval_table(TWIRL_SCALE, t);
            let light = eval_table(TWIRL_LIGHT, t.min(TWIRL_LIGHT_MIRROR - t));
            if t < 0.5 {
                let angle = eval_table(TWIRL_TURN, t);
                composite_affine(out, from, w, h, wf * 0.5, hf * 0.5, 0.0, 0.0, angle, scale, 1.0, light);
            } else {
                let angle = eval_table(TWIRL_TURN, t) - 720.0;
                composite_affine(out, to, w, h, wf * 0.5, hf * 0.5, 0.0, 0.0, angle, scale, 1.0, light);
            }
        }
        TransitionBlend::Switch => {
            fill_black_opaque(out);
            // 1:1 показ (`effects.ts`, K116): 2D-ножницы на плоскости — стопка едет вверх,
            // слайды раскрываются чёрным клином вокруг точки `qx = q·w` на шве `y = h·(1 − v)`.
            let (v, a, q, s) = eval_table5(SWITCH_KEYNOTE, t);
            let qx = q * wf;
            let pivot_x = wf * 0.5 + (qx - wf * 0.5) / s;
            let seam_y = hf * (1.0 - v);
            let dx = qx - pivot_x;
            // Старый слайд над швом (`pivot_y = h`), новый под швом (`pivot_y = 0`, поверх).
            composite_affine(out, from, w, h, pivot_x, hf, dx, seam_y - hf, a, s, 1.0, 1.0);
            composite_affine(out, to, w, h, pivot_x, 0.0, dx, seam_y, -a, s, 1.0, 1.0);
        }
        TransitionBlend::Swap => {
            fill_black_opaque(out);
            let persp = 2000.0 * persp_scale;
            let ox = eval_table(&[(0.0, 0.0), (0.5, -50.0), (1.0, 0.0)], p) * 0.01 * wf;
            let oa = eval_table(&[(0.0, 0.0), (0.5, 45.0), (1.0, 0.0)], p);
            let os = eval_table(&[(0.0, 1.0), (0.5, 0.7), (1.0, 0.5)], p);
            let ix = eval_table(&[(0.0, 50.0), (0.5, 50.0), (1.0, 0.0)], p) * 0.01 * wf;
            let ia = eval_table(&[(0.0, -45.0), (0.5, -45.0), (1.0, 0.0)], p);
            let is = eval_table(&[(0.0, 0.5), (0.5, 0.7), (1.0, 1.0)], p);
            let draw_card = |buf: &mut [u8], src: &[u8], dx: f32, angle: f32, scale: f32| {
                let hw = wf * 0.5 * scale;
                let hh = hf * 0.5 * scale;
                let cx = wf * 0.5 + dx;
                let cy = hf * 0.5;
                let dst = project_rotated_rect(
                    (cx - hw, cy - hh, cx + hw, cy + hh),
                    wf,
                    hf,
                    cx,
                    cy,
                    0.0,
                    0.0,
                    true,
                    angle,
                    persp,
                );
                composite_quad(buf, src, w, h, (0.0, 0.0, wf, hf), dst, 1.0, 1.0, 1.0);
            };
            if p < 0.5 {
                draw_card(out, to, ix, ia, is);
                draw_card(out, from, ox, oa, os);
            } else {
                draw_card(out, from, ox, oa, os);
                draw_card(out, to, ix, ia, is);
            }
        }
        TransitionBlend::Grid { direction, bg } => {
            render_grid(from, to, w, h, direction, bg, t, out);
        }
        TransitionBlend::Clothesline { direction } => {
            fill_black_opaque(out);
            let dx_sign = if direction == Direction::Right { 1.0 } else { -1.0 };
            let (ox_pct, oa) = eval_table2(CLOTHESLINE_OUT, t);
            let (ix_pct, ia) = eval_table2(CLOTHESLINE_IN, t);
            let pivot_x = wf * 0.5;
            let pivot_y = -hf * 0.6;
            composite_affine(out, from, w, h, pivot_x, pivot_y, ox_pct * 0.01 * dx_sign * wf, 0.0, oa * dx_sign, 1.0, 1.0, 1.0);
            composite_affine(out, to, w, h, pivot_x, pivot_y, ix_pct * 0.01 * dx_sign * wf, 0.0, ia * dx_sign, 1.0, 1.0, 1.0);
        }
        TransitionBlend::Blinds { direction } => {
            render_blinds(from, to, w, h, direction, t, persp_scale, out);
        }
        TransitionBlend::Doors => {
            render_doors(from, to, w, h, t, persp_scale, out);
        }
        TransitionBlend::Twist { direction, tilt } => {
            render_twist(from, to, w, h, direction, tilt, t, persp_scale, out);
        }
        TransitionBlend::Droplet => {
            render_droplet(from, to, w, h, t, out);
        }
        TransitionBlend::Confetti { gravity } => {
            render_confetti(from, to, w, h, gravity, t, out);
        }
        TransitionBlend::PageFlip { direction } => {
            render_page_flip(from, to, w, h, direction, t, out);
        }
        TransitionBlend::Reflection { direction } => {
            super::k108::render_reflection(from, to, w, h, direction, t, out);
        }
        TransitionBlend::RevolvingDoor { direction, bounce } => {
            super::k108::render_revolving_door(from, to, w, h, direction, bounce, t, out);
        }
        TransitionBlend::Swoosh { direction } => {
            super::k108::render_swoosh(from, to, w, h, direction, t, out);
        }
        TransitionBlend::Flop { direction } => {
            super::k108::render_flop(from, to, w, h, direction, t, out);
        }
        TransitionBlend::Mosaic { direction } => {
            super::k108::render_mosaic(from, to, w, h, direction, t, out);
        }
        TransitionBlend::ColorPlanes { direction } => {
            super::k108::render_color_planes(from, to, w, h, direction, t, out);
        }
        // Базовые переходы уже обработаны в `timeline::blend_frames`.
        TransitionBlend::Dissolve
        | TransitionBlend::Push(_)
        | TransitionBlend::MoveIn(_)
        | TransitionBlend::Reveal(_)
        | TransitionBlend::Wipe(_)
        | TransitionBlend::FadeThroughColor(_)
        | TransitionBlend::MagicMove { .. } => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn render_grid(
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    direction: Direction,
    grid_bg: [u8; 3],
    t: f32,
    out: &mut [u8],
) {
    if t <= 1e-4 {
        out.copy_from_slice(from);
        return;
    }
    if t >= 1.0 - 1e-4 {
        out.copy_from_slice(to);
        return;
    }
    let wf = w as f32;
    let hf = h as f32;
    let s = eval_smooth_table(GRID_SCALE, t);
    let k = eval_smooth_table(GRID_SHIFT, t);
    let (dx, dy) = dir_vec(direction);
    let pw = wf * (1.0 + GRID_SEAM);
    let ph = hf * (1.0 + GRID_SEAM);
    let cw = (s * pw).max(1.0);
    let ch = (s * ph).max(1.0);
    let out_dx = dx * k * cw;
    let out_dy = dy * k * ch;
    let in_dx = dx * (k - 1.0) * cw;
    let in_dy = dy * (k - 1.0) * ch;
    let bg = [grid_bg[0] as f32, grid_bg[1] as f32, grid_bg[2] as f32];

    // Плитка стены (cw × ch) с центром в ячейке старого слайда; чёрный шов — края плитки (`edge = GRID_SEAM / (2 * (1 + GRID_SEAM))`).
    let half_seam_x = s * wf * GRID_SEAM * 0.5;
    let half_seam_y = s * hf * GRID_SEAM * 0.5;
    let origin_x = wf * 0.5 + out_dx - cw * 0.5;
    let origin_y = hf * 0.5 + out_dy - ch * 0.5;

    let mut x_cov = vec![0.0f32; w];
    for (x, slot) in x_cov.iter_mut().enumerate() {
        let u = (x as f32 + 0.5 - origin_x).rem_euclid(cw);
        let dist = u.min(cw - u);
        *slot = (half_seam_x + 0.5 - dist).clamp(0.0, 1.0);
    }

    for y in 0..h {
        let v = (y as f32 + 0.5 - origin_y).rem_euclid(ch);
        let dist_y = v.min(ch - v);
        let y_cov = (half_seam_y + 0.5 - dist_y).clamp(0.0, 1.0);
        let row = &mut out[y * w * 4..(y + 1) * w * 4];
        for x in 0..w {
            let seam = y_cov.max(x_cov[x]);
            let keep = 1.0 - seam;
            let o = x * 4;
            row[o] = (bg[0] * keep + 0.5) as u8;
            row[o + 1] = (bg[1] * keep + 0.5) as u8;
            row[o + 2] = (bg[2] * keep + 0.5) as u8;
            row[o + 3] = 255;
        }
    }

    // Старый и новый слайд стоят в соседних клетках стены; новый поверх (`incomingOnTop: true`).
    composite_affine(out, from, w, h, wf * 0.5, hf * 0.5, out_dx, out_dy, 0.0, s, 1.0, 1.0);
    composite_affine(out, to, w, h, wf * 0.5, hf * 0.5, in_dx, in_dy, 0.0, s, 1.0, 1.0);
}

#[allow(clippy::too_many_arguments)]
fn render_zoom(
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    motion: ZoomMotion,
    bounce: bool,
    t: f32,
    out: &mut [u8],
) {
    let wf = w as f32;
    let hf = h as f32;
    let grow = matches!(motion, ZoomMotion::Up | ZoomMotion::Down);
    let moving_incoming = matches!(motion, ZoomMotion::Up | ZoomMotion::In);
    let u = if moving_incoming { t } else { 1.0 - t };

    let (scale, opacity) = if bounce && motion == ZoomMotion::Up {
        (eval_table(ZOOM_UP_BOUNCE, u), (u / 0.5).clamp(0.0, 1.0))
    } else if bounce && motion == ZoomMotion::In {
        (eval_table(ZOOM_IN_BOUNCE, u), (u / 0.5).clamp(0.0, 1.0))
    } else {
        let s = if grow {
            0.07 + 0.93 * (u * PI * 0.5).sin()
        } else {
            1.0 + 3.6 * (1.0 - (u * PI * 0.5).sin())
        };
        let shown_by = if grow { 0.84 } else { 0.60 };
        (s, (u / shown_by).clamp(0.0, 1.0))
    };

    if moving_incoming {
        out.copy_from_slice(&from[..w * h * 4]);
        composite_affine(out, to, w, h, wf * 0.5, hf * 0.5, 0.0, 0.0, 0.0, scale, opacity, 1.0);
    } else {
        out.copy_from_slice(&to[..w * h * 4]);
        composite_affine(out, from, w, h, wf * 0.5, hf * 0.5, 0.0, 0.0, 0.0, scale, opacity, 1.0);
    }
}

fn render_iris(from: &[u8], to: &[u8], w: usize, h: usize, inward: bool, p: f32, out: &mut [u8]) {
    let wf = w as f32;
    let hf = h as f32;
    let cx = wf * 0.5;
    let cy = hf * 0.5;
    let max_r = cx.hypot(cy);
    // В Keynote 14.5 у «Диафрагмы» мягкий размытый край (~8 % ширины слайда).
    let feather = (wf * 0.08).max(4.0);
    let progress = if inward { 1.0 - p } else { p };
    let radius = -feather + progress * (max_r + 2.0 * feather);
    let (inside, outside) = if inward { (from, to) } else { (to, from) };

    for y in 0..h {
        let dy = y as f32 + 0.5 - cy;
        let row = y * w * 4;
        for x in 0..w {
            let dx = x as f32 + 0.5 - cx;
            let dist = dx.hypot(dy);
            let idx = row + x * 4;
            if dist <= radius - feather {
                out[idx..idx + 4].copy_from_slice(&inside[idx..idx + 4]);
            } else if dist >= radius + feather {
                out[idx..idx + 4].copy_from_slice(&outside[idx..idx + 4]);
            } else {
                let k = ease_in_out(((radius + feather - dist) / (2.0 * feather)).clamp(0.0, 1.0));
                let a = (k * 256.0).round() as u32;
                let inv = 256 - a;
                for c in 0..4 {
                    out[idx + c] = ((outside[idx + c] as u32 * inv + inside[idx + c] as u32 * a + 128) >> 8) as u8;
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_blinds(
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    direction: Direction,
    t: f32,
    persp_scale: f32,
    out: &mut [u8],
) {
    const STRIPS: usize = 7;
    // 1 / (2 * sqrt(3)): радиус вписанной окружности правильной треугольной призмы (120° между гранями).
    const TRI_PRISM_INRADIUS: f32 = 0.288_675_13;
    fill_black_opaque(out);
    let wf = w as f32;
    let hf = h as f32;
    let (is_y, sign) = turn_axis(direction);
    let a = eval_table(BLINDS_PRISM_ANGLE, t);
    let light_out = 1.0f32;
    let light_in = eval_table(BLINDS_IN_LIGHT, t);
    let persp = 2667.0 * persp_scale;
    let strip_span = (if is_y { wf } else { hf }) / STRIPS as f32;
    let r_in = strip_span * TRI_PRISM_INRADIUS;
    let a_out = a * sign;
    let a_in = (a - 120.0) * sign;

    let bevel = eval_table(BLINDS_BEVEL, t) * strip_span;
    // Общее ребро старой и новой грани: у старой — конец полосы со знаком `edge`, у новой — с обратным (как `blindsScene`).
    let edge = if is_y { -sign } else { sign };

    for i in 0..STRIPS {
        let (rect, ox, oy) = if is_y {
            let x0 = (i as f32 / STRIPS as f32) * wf;
            let x1 = ((i + 1) as f32 / STRIPS as f32) * wf;
            ((x0, 0.0, x1, hf), (x0 + x1) * 0.5, hf * 0.5)
        } else {
            let y0 = (i as f32 / STRIPS as f32) * hf;
            let y1 = ((i + 1) as f32 / STRIPS as f32) * hf;
            ((0.0, y0, wf, y1), wf * 0.5, (y0 + y1) * 0.5)
        };
        // Участок полосы вдоль её оси (от `lo` до `hi` от середины) — прямоугольник кадра.
        let along = |lo: f32, hi: f32| {
            if is_y {
                (ox + lo, rect.1, ox + hi, rect.3)
            } else {
                (rect.0, oy + lo, rect.2, oy + hi)
            }
        };
        let half = strip_span * 0.5;
        // Грань без полосы фаски у общего ребра (`shared` — знак конца с ребром).
        let cut = |shared: f32| if shared > 0.0 { along(-half, half - bevel) } else { along(-half + bevel, half) };

        let draw_face = |buf: &mut [u8], src: &[u8], geom: (f32, f32, f32, f32), src_rect: (f32, f32, f32, f32), z_face: f32, angle: f32, light: f32| {
            if angle.abs() >= 115.0 {
                return;
            }
            let dst = project_rotated_rect(geom, wf, hf, ox, oy, -r_in, z_face, is_y, angle, persp);
            // Перспективное отсечение обратной стороны грани (как у 3D-призмы Keynote 14.5).
            let visible = if is_y {
                dst[1][0] > dst[0][0] + 0.5
            } else {
                dst[3][1] > dst[0][1] + 0.5
            };
            if !visible {
                return;
            }
            composite_quad(buf, src, w, h, src_rect, dst, 1.0, light, light);
        };
        let (out_rect, in_rect) = (cut(edge), cut(-edge));
        if a_out.abs() >= a_in.abs() {
            draw_face(out, from, out_rect, out_rect, 0.0, a_out, light_out);
            draw_face(out, to, in_rect, in_rect, 0.0, a_in, light_in);
        } else {
            draw_face(out, to, in_rect, in_rect, 0.0, a_in, light_in);
            draw_face(out, from, out_rect, out_rect, 0.0, a_out, light_out);
        }
        // Фаска на ребре старой и новой грани (K105: светлые рёбра между всеми планками на 45–55 %): полоса шириной `bevel`
        // посередине между гранями, на 0,866·bevel ближе к оси, чем вершина призмы; текстура — край старого слайда у ребра.
        if bevel > 0.0 {
            let band = if edge > 0.0 { along(half - bevel, half) } else { along(-half, -half + bevel) };
            let z_bevel = r_in - 0.866_025_4 * bevel;
            draw_face(out, from, along(-bevel * 0.5, bevel * 0.5), band, z_bevel, (a - 60.0) * sign, light_out);
        }
    }
}

fn render_doors(from: &[u8], to: &[u8], w: usize, h: usize, t: f32, persp_scale: f32, out: &mut [u8]) {
    fill_black_opaque(out);
    let wf = w as f32;
    let hf = h as f32;
    let (in_scale, in_light) = eval_table2(DOORS_INCOMING, t);
    composite_affine(out, to, w, h, wf * 0.5, hf * 0.5, 0.0, 0.0, 0.0, in_scale, 1.0, in_light);

    let (angle_abs, door_light) = eval_table2(DOORS_SWING, t);
    let persp = 2400.0 * persp_scale;
    if angle_abs.abs() < 89.0 {
        let left_rect = (0.0, 0.0, wf * 0.5, hf);
        let left_dst = project_rotated_rect(left_rect, wf, hf, 0.0, hf * 0.5, 0.0, 0.0, true, angle_abs, persp);
        if left_dst[1][0] > left_dst[0][0] + 0.5 {
            composite_quad(out, from, w, h, left_rect, left_dst, 1.0, door_light, door_light);
        }

        let right_rect = (wf * 0.5, 0.0, wf, hf);
        let right_dst = project_rotated_rect(right_rect, wf, hf, wf, hf * 0.5, 0.0, 0.0, true, -angle_abs, persp);
        if right_dst[1][0] > right_dst[0][0] + 0.5 {
            composite_quad(out, from, w, h, right_rect, right_dst, 1.0, door_light, door_light);
        }
    }
}

/// Угол ленты «Кручения» в точке `nx ∈ [0..1]` на доле пути `t` (совпадает с `twistAngle` в `app/src/show/effects.ts`).
#[inline]
fn twist_angle(nx: f32, t: f32, direction: Direction, tilt: f32) -> f32 {
    let safe_tilt = if tilt.is_finite() { tilt.clamp(1.0, 10.0) } else { 3.3 };
    let k = (safe_tilt - 3.3) / 6.7;
    let start = 0.10f32;
    let spread = 0.25 + 0.25 * k;
    let span = (0.45 - 0.15 * k).max(0.05);
    let lag = if direction == Direction::Left { 1.0 - nx } else { nx };
    let u = ((t - start - lag * spread) / span).clamp(0.0, 1.0);
    ease_in_out(u) * 180.0
}

#[allow(clippy::too_many_arguments)]
fn render_twist(
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    direction: Direction,
    tilt: f32,
    t: f32,
    persp_scale: f32,
    out: &mut [u8],
) {
    const SLICES: usize = 24;
    fill_black_opaque(out);
    let wf = w as f32;
    let hf = h as f32;
    let persp = 2500.0 * persp_scale;

    let twist_pt = |x: f32, y: f32, a_deg: f32| -> [f32; 2] {
        let r = a_deg * PI / 180.0;
        let dy = y - hf * 0.5;
        project_3d(x, hf * 0.5 + dy * r.cos(), dy * r.sin(), wf, hf, persp)
    };
    let brightness_at = |a_deg: f32| -> f32 {
        1.0 - 0.55 * (1.0 - (a_deg * PI / 180.0).cos().abs())
    };

    for i in 0..SLICES {
        let nx0 = i as f32 / SLICES as f32;
        let nx1 = (i + 1) as f32 / SLICES as f32;
        let x0 = nx0 * wf;
        let x1 = nx1 * wf;
        let a0 = twist_angle(nx0, t, direction, tilt);
        let a1 = twist_angle(nx1, t, direction, tilt);
        let b0 = brightness_at(a0);
        let b1 = brightness_at(a1);
        let rect = (x0, 0.0, x1, hf);

        if a0.min(a1) < 90.0 {
            let ca0 = a0.min(89.0);
            let ca1 = a1.min(89.0);
            let dst = [
                twist_pt(x0, 0.0, ca0),
                twist_pt(x1, 0.0, ca1),
                twist_pt(x1, hf, ca1),
                twist_pt(x0, hf, ca0),
            ];
            composite_quad(out, from, w, h, rect, dst, 1.0, b0, b1);
        }
        if a0.max(a1) > 90.0 {
            let ca0 = (a0 - 180.0).max(-89.0);
            let ca1 = (a1 - 180.0).max(-89.0);
            let dst = [
                twist_pt(x0, 0.0, ca0),
                twist_pt(x1, 0.0, ca1),
                twist_pt(x1, hf, ca1),
                twist_pt(x0, hf, ca0),
            ];
            composite_quad(out, to, w, h, rect, dst, 1.0, b0, b1);
        }
    }
}

// «Капля» (K101, 1:1 `glFlat.ts::dropletScene`): глубина колец, всесторонняя тень первого и второго кольца,
// шаг колец, длина хвоста и радиус первого сильного кольца в долях полудиагонали.
const DROPLET_DEPTH: &[(f32, f32)] = &[
    (0.0, 0.0), (0.05, 0.6), (0.1, 0.9), (0.175, 0.85), (0.25, 0.7), (0.32, 0.4),
    (0.4, 0.3), (0.55, 0.27), (0.7, 0.16), (0.85, 0.08), (1.0, 0.0),
];
// Тень первого кольца со всех сторон: до 15 %, к 20 % — уже нет (эталон `dropletRound`, как в `glFlat.ts`).
const DROPLET_ROUND: &[(f32, f32)] = &[(0.0, 0.0), (0.05, 0.5), (0.1, 0.7), (0.15, 0.25), (0.2, 0.0), (1.0, 0.0)];
const DROPLET_STEP: &[(f32, f32)] = &[
    (0.0, 0.14), (0.15, 0.15), (0.25, 0.167), (0.4, 0.2), (0.55, 0.218), (1.0, 0.218),
];
// Хвост за первым кольцом: с 15 до 40 % четверть шага — снизу за фронтом пусто, как у K101 (эталон `dropletTail`).
const DROPLET_TAIL: &[(f32, f32)] =
    &[(0.0, 0.45), (0.1, 0.45), (0.15, 0.25), (0.4, 0.25), (0.5, 1.25), (1.0, 1.25)];
const DROPLET_CORE: &[(f32, f32)] = &[
    (0.0, 0.0), (0.05, 0.4), (0.1, 0.8), (0.25, 0.8), (0.3, 0.55), (0.36, 0.15), (0.4, 0.0), (1.0, 0.0),
];
const DROPLET_LEAD: &[(f32, f32)] = &[
    (0.0, 0.05), (0.1, 0.153), (0.175, 0.196), (0.25, 0.255), (0.4, 0.36),
    (0.55, 0.447), (0.7, 0.524), (0.85, 0.611), (1.0, 0.69),
];
const DROPLET_TAIL_GROW: f32 = 0.4;
/// С какой доли пути хвост за первым кольцом дорастает ещё на `DROPLET_TAIL_GROW` шага (за 0,15 пути).
const DROPLET_TAIL_GROW_FROM: f32 = 0.45;
/// Линза в середине: картинка внутри первого кольца уменьшена в `1 + L` раз (K101 на 5–8 %: плитка 80 px из 1440 — ≈20),
/// к фронту — от 55 до 85 % его радиуса — сжатие сходит на нет (1:1 `glFlat.ts::DROPLET_LENS`).
const DROPLET_LENS: &[(f32, f32)] = &[(0.0, 0.0), (0.035, 3.0), (0.08, 3.0), (0.1, 1.0), (0.15, 0.15), (0.2, 0.0), (1.0, 0.0)];

/// Доля сжатия линзы «Капли» на расстоянии `s` радиусов фронта: 1 до 0,55, плавно к 0 на 0,85.
fn droplet_lens_fade(s: f32) -> f32 {
    let q = ((s - 0.55) / 0.3).clamp(0.0, 1.0);
    1.0 - q * q * (3.0 - 2.0 * q)
}
/// Степень склона снаружи фронта: до 50 % — 1,5 (слабая рябь за первым кольцом не тянется дальше, чем у K101),
/// к 55 % — 0,75 (внешнее кольцо около трети ведущего, как у K101).
const DROPLET_OUTER_SLOPE_POWER: &[(f32, f32)] = &[(0.0, 1.5), (0.5, 1.5), (0.55, 0.75), (1.0, 0.75)];
// Склон волны темнеет как корень из наклона к свету (широкие кольца с резким краем, K101), сила склона над серединой
// до 35 % — 0,6, к 45 % — 1 (эталон `dropletSlopePower`, `dropletUp` в `transition_curves.json`, как в `glFlat.ts`).
const DROPLET_UP: &[(f32, f32)] = &[(0.0, 0.6), (0.35, 0.6), (0.45, 1.0), (1.0, 1.0)];

/// Преломление старого слайда (шахматка K, 1:1 `glFlat.ts::DROPLET_AMP`): выборка по радиусу на −A·cos(фаза), A — доля полудиагонали.
const DROPLET_AMP: &[(f32, f32)] =
    &[(0.0, 0.0), (0.04, 0.03), (0.1, 0.035), (0.15, 0.07), (0.25, 0.07), (0.35, 0.039), (0.7, 0.039), (1.0, 0.0)];
/// Волна сдвигает по горизонтали сильнее, чем по вертикали, как 16:9 (K101: скобки по бокам плитки на 30 %;
/// 1:1 `glFlat.ts::DROPLET_SHIFT_X`/`DROPLET_SHIFT_Y`). Линза — одинаково по обеим осям.
const DROPLET_SHIFT_X: f32 = 1.2;
const DROPLET_SHIFT_Y: f32 = 0.675;
/// Белый блик на склоне от света (1:1 `glFlat.ts::DROPLET_GLINT`).
const DROPLET_GLINT: &[(f32, f32)] = &[(0.0, 0.0), (0.07, 0.6), (0.15, 0.95), (0.27, 0.45), (0.4, 0.14), (0.75, 0.11), (1.0, 0.0)];
/// Доля блика ниже центра (1:1 `glFlat.ts::DROPLET_GLINT_DOWN`).
const DROPLET_GLINT_DOWN: &[(f32, f32)] = &[(0.0, 1.0), (0.1, 0.55), (0.3, 0.6), (0.4, 1.0), (1.0, 1.0)];
/// Круг у середины без преломления, доля полудиагонали (1:1 `glFlat.ts::DROPLET_SHIFT_CORE`).
const DROPLET_SHIFT_CORE: f32 = 0.1;
/// Преломление гаснет на хвост ряби плюс столько шагов за фронтом (1:1 `glFlat.ts::DROPLET_SHIFT_BEYOND`).
const DROPLET_SHIFT_BEYOND: f32 = 0.25;
/// Пока линза ×4 (до 8 %), старый слайд к середине не тянется: линза у своего края загибает картинку назад, волна
/// добавляет к центру ещё 0,03 полудиагонали, и плитка проступала копией у концов колец (1:1 `glFlat.ts::DROPLET_NO_PULL`).
const DROPLET_NO_PULL: &[(f32, f32)] = &[(0.0, 1.0), (0.08, 1.0), (0.1, 0.0), (1.0, 0.0)];

/// Элемент таблицы «Капли»: `[wave, lens, cos_phase, env_depth, env_round_ring, core_second, outside, env]`,
/// `wave` и `lens` — сдвиг волны и линзы, делённый на расстояние до центра; `outside` — доля склона снаружи фронта
/// (0 внутри, 1 дальше 0,1 шага за фронтом), `env` — сила волны для блика.
type DropletSample = [f32; 8];

/// Откуда «Капля» берёт старый слайд в точке `(px, py)` со смещением `(dx, dy)` от центра: волна и линза
/// (1:1 `glFlat.ts::dropletField`, сверка по `dropletProbes`). Новый слайд не сдвигается.
#[inline]
/// `no_pull` — доля запрета тянуть старый слайд к середине (`DROPLET_NO_PULL`, 1:1 `glFlat.ts::dropletNoPull`).
#[allow(clippy::too_many_arguments)]
/// `ball` — точка внутри шара (`DropletBall::at`): выборка тянется к его картинке с долей `mix`.
fn droplet_source(
    sample: &DropletSample,
    px: f32,
    py: f32,
    dx: f32,
    dy: f32,
    wf: f32,
    hf: f32,
    no_pull: f32,
    ball: Option<&DropletBallPoint>,
) -> [f32; 2] {
    let (wave, lens) = (sample[0], sample[1]);
    let (sx, sy) = (DROPLET_SHIFT_X * wave + lens, DROPLET_SHIFT_Y * wave + lens);
    let (sx, sy) = (sx + no_pull * (-sx).max(0.0), sy + no_pull * (-sy).max(0.0));
    let (mut u, mut v) = (px + dx * sx, py + dy * sy);
    if let Some(b) = ball {
        u += (wf * 0.5 + b.sx - u) * b.mix;
        v += (hf * 0.5 + b.sy - v) * b.mix;
    }
    [u.clamp(0.5, wf - 0.5), v.clamp(0.5, hf - 0.5)]
}

/// Трёхступенчатая таблица по квадрату расстояния `r²` с линейной интерполяцией:
/// убирает `sqrt`/`sin_cos`/деление из попиксельного цикла «Капли» с точностью <= 1 уровня.
struct DropletLut {
    // Ступень 0: r² ∈ [0..2048], шаг 0.25 — при чётных и нечётных размерах кадра 4·(dx²+dy²) всегда целое,
    // поэтому каждый пиксель до r≈45 попадает в узел таблицы точно (включая центр и миниатюры).
    tier0: Vec<DropletSample>,
    // Ступень 1: r² ∈ [2048..65536], шаг 8
    tier1: Vec<DropletSample>,
    // Ступень 2: r² >= 65536, динамический шаг (до 8193 точек)
    tier2: Vec<DropletSample>,
    tier2_inv_step: f32,
}

impl DropletLut {
    const T0_MAX: f32 = 2048.0;
    const T0_STEP: f32 = 0.25;
    const T0_INV_STEP: f32 = 4.0;
    const T1_MAX: f32 = 65536.0;
    const T1_STEP: f32 = 8.0;
    const T1_INV_STEP: f32 = 1.0 / 8.0;

    fn build(reach: f32, t: f32) -> Self {
        let lead = eval_table(DROPLET_LEAD, t) * reach;
        let step = eval_table(DROPLET_STEP, t) * reach;
        let tail = (eval_table(DROPLET_TAIL, t) + DROPLET_TAIL_GROW * ((t - DROPLET_TAIL_GROW_FROM) / 0.15).clamp(0.0, 1.0)) * step;
        let depth = eval_table(DROPLET_DEPTH, t);
        let round = eval_table(DROPLET_ROUND, t);
        let core = eval_table(DROPLET_CORE, t);
        let inner_fade = ((t - 0.3) / 0.25).clamp(0.0, 1.0);
        let lens = eval_table(DROPLET_LENS, t);
        let amp = eval_table(DROPLET_AMP, t) * reach;
        let wave_end = tail + DROPLET_SHIFT_BEYOND * step;
        let core_r = DROPLET_SHIFT_CORE * reach;

        // 1:1 `glFlat.ts::dropletScene`: сдвиг — только старого слайда.
        let eval = |r2: f32| -> DropletSample {
            let dist = r2.sqrt();
            if dist < 1e-4 {
                return [0.0; 8];
            }
            let out = dist - lead;
            let lens_disp = lens * droplet_lens_fade(dist / lead);
            if out >= wave_end {
                return [0.0, lens_disp, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
            }
            let reach_out = if out > 0.0 { out / (1.0 + (0.13 * out) / step) } else { out };
            let cos_p = ((2.0 * PI * reach_out) / step).cos();
            let wenv = if out <= 0.0 { 1.0 } else { 1.0 - out / wave_end };
            let centre = (dist / core_r).clamp(0.0, 1.0);
            let wave = -amp * wenv * cos_p * centre * centre * (3.0 - 2.0 * centre) / dist;
            if depth <= 0.0 || out >= tail {
                return [wave, lens_disp, cos_p, 0.0, 0.0, 0.0, 0.0, 0.0];
            }
            let fade = if out > 0.0 { 1.0 - out / tail } else { 1.0 };
            let env = fade * (1.0 - (1.0 - (dist / (0.12 * reach)).clamp(0.0, 1.0)) * inner_fade);
            let ring = if out > -step * 0.5 { cos_p.max(0.0).powi(2) } else { 0.0 };
            let second = if out <= -step * 0.5 && out > -1.5 * step { cos_p.max(0.0) } else { 0.0 };
            let outside = (out / (0.1 * step)).clamp(0.0, 1.0);
            [wave, lens_disp, cos_p, env * depth, env * round * ring, core * second, outside, env]
        };

        let max_r2 = reach * reach + 2.0;

        let t0_n = ((max_r2.min(Self::T0_MAX) * Self::T0_INV_STEP).ceil() as usize) + 2;
        let mut tier0 = Vec::with_capacity(t0_n);
        for i in 0..t0_n {
            tier0.push(eval(i as f32 * Self::T0_STEP));
        }

        let mut tier1 = Vec::new();
        if max_r2 > Self::T0_MAX {
            let span1 = (max_r2.min(Self::T1_MAX) - Self::T0_MAX).max(0.0);
            let t1_n = ((span1 * Self::T1_INV_STEP).ceil() as usize) + 2;
            tier1.reserve(t1_n);
            for i in 0..t1_n {
                tier1.push(eval(Self::T0_MAX + i as f32 * Self::T1_STEP));
            }
        }

        let mut tier2 = Vec::new();
        let mut tier2_inv_step = 1.0 / Self::T1_STEP;
        if max_r2 > Self::T1_MAX {
            let span2 = max_r2 - Self::T1_MAX;
            let step2 = (span2 / 8192.0).max(Self::T1_STEP);
            tier2_inv_step = 1.0 / step2;
            let t2_n = ((span2 * tier2_inv_step).ceil() as usize) + 2;
            tier2.reserve(t2_n);
            for i in 0..t2_n {
                tier2.push(eval(Self::T1_MAX + i as f32 * step2));
            }
        }

        Self { tier0, tier1, tier2, tier2_inv_step }
    }

    #[inline]
    fn sample(&self, r2: f32) -> DropletSample {
        #[inline]
        fn lerp_lut(lut: &[DropletSample], pos: f32) -> DropletSample {
            let max_i = lut.len().saturating_sub(2);
            let i = (pos as usize).min(max_i);
            let f = (pos - i as f32).clamp(0.0, 1.0);
            let (a, b) = (&lut[i], &lut[i + 1]);
            std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f)
        }

        if r2 < Self::T0_MAX {
            lerp_lut(&self.tier0, r2 * Self::T0_INV_STEP)
        } else if r2 < Self::T1_MAX || self.tier2.is_empty() {
            lerp_lut(&self.tier1, (r2 - Self::T0_MAX) * Self::T1_INV_STEP)
        } else {
            lerp_lut(&self.tier2, (r2 - Self::T1_MAX) * self.tier2_inv_step)
        }
    }
}

/// Склон волны «Капли»: по радиусу внутри фронта корень из наклона (`dropletSlopePower`), снаружи — степень `outer_power`,
/// между ними плавно на 0,1 шага; по углу линейно — `to_light` = −dy/dist, к бокам кольцо бледнеет как косинус угла
/// (K101; 1:1 `glFlat.ts::dropletSlope`).
#[inline]
fn droplet_slope(cos_phase: f32, to_light: f32, outside: f32, outer_power: f32) -> f32 {
    let facing = if to_light >= 0.0 { cos_phase } else { -cos_phase };
    let a = facing.abs();
    let inner = a.sqrt();
    let s = (if outside > 0.0 { inner + (a.powf(outer_power) - inner) * outside } else { inner }) * to_light.abs();
    if facing >= 0.0 { s } else { -0.5 * s }
}

/// Тон кадра «Капли» в одном канале: старый под тенью `keep`, новый с долей `t` ровно, поверх белый блик `white`.
#[inline]
/// Смесь «Капли»: новый слайд с долей `share`, тень `seen` на весь кадр (оба слайда), белый блик поверх (1:1 `glFlat.ts::dropletScene`).
fn droplet_mix(old: f32, new: f32, share: f32, seen: f32, white: f32) -> u8 {
    (((1.0 - share) * old + share * new) * (1.0 - seen) * (1.0 - white) + 255.0 * white + 0.5).clamp(0.0, 255.0) as u8
}

/// Над серединой на 3–15 % новый слайд слабее t (1:1 `glFlat.ts::dropletNewShare`, K101 и шахматка K).
const DROPLET_NEW_DIM_MIX: &[(f32, f32)] = &[(0.0, 0.0), (0.025, 0.0), (0.042, 0.75), (0.117, 0.75), (0.15, 0.0), (1.0, 0.0)];
const DROPLET_NEW_DIM_CORE: (f32, f32) = (0.065, 0.08);
const DROPLET_NEW_DIM_LIGHT: (f32, f32) = (-0.5, 0.5);

fn droplet_new_share(t: f32, dim_mix: f32, rho: f32, to_light: f32) -> f32 {
    if dim_mix <= 0.0 || rho >= DROPLET_NEW_DIM_CORE.1 {
        return t;
    }
    let near = 1.0 - smooth_between(DROPLET_NEW_DIM_CORE.0, DROPLET_NEW_DIM_CORE.1, rho);
    t * (1.0 - dim_mix * near * smooth_between(DROPLET_NEW_DIM_LIGHT.0, DROPLET_NEW_DIM_LIGHT.1, to_light))
}

/// Попиксельные доли «Капли» на кадр: сила бликов сверху и снизу, тень сверху.
/// Ранняя «Капля» (1:1 `glFlat.ts::dropletEarlyShade`, K101 на 3–12 %): два тонких резких кольца R1 и R2, между ними
/// тёмный верх; к низу кольца гаснут. Начало R1, его скорость и зазор до R2 — `DROPLET_EARLY_R1`, `DROPLET_EARLY_GAP`.
const DROPLET_EARLY_R1: (f32, f32, f32) = (0.05, 0.068, 1.04);
const DROPLET_EARLY_GAP: &[(f32, f32)] = &[(0.0, 0.053), (0.085, 0.053), (0.117, 0.04), (0.15, 0.0)];
const DROPLET_EARLY_MIX: &[(f32, f32)] = &[(0.0, 1.0), (0.11, 1.0), (0.15, 0.0), (1.0, 0.0)];
const DROPLET_EARLY_RING: f32 = 0.0135;
const DROPLET_EARLY_LINE: f32 = 0.0035;
/// Чёрный серп под серединой (1:1 `glFlat.ts::dropletCrescent`, K101 вниз на 5–20 %): внешний край и ширина в полудиагоналях.
const DROPLET_CRESCENT_OUTER: &[(f32, f32)] = &[
    (0.0, 0.03),
    (0.05, 0.0508),
    (0.067, 0.069),
    (0.083, 0.086),
    (0.1, 0.1005),
    (0.117, 0.115),
    (0.133, 0.1295),
    (0.15, 0.143),
    (0.167, 0.155),
    (0.183, 0.167),
    (0.2, 0.179),
    (0.25, 0.21),
    (1.0, 0.21),
];
const DROPLET_CRESCENT_WIDTH: f32 = 0.0775;
const DROPLET_CRESCENT_MIX: &[(f32, f32)] = &[(0.0, 1.0), (0.21, 1.0), (0.26, 0.0), (1.0, 0.0)];

fn smooth_between(a: f32, b: f32, x: f32) -> f32 {
    let q = ((x - a) / (b - a)).clamp(0.0, 1.0);
    q * q * (3.0 - 2.0 * q)
}

/// Бледный ореол ранней «Капли» (1:1 `glFlat.ts::dropletHalo`, K101 на 0–12 %): мягкое серое кольцо только снизу.
const DROPLET_HALO_R: &[(f32, f32)] = &[(0.0, 0.126), (0.02, 0.145), (0.04, 0.165), (0.07, 0.189), (0.1, 0.213), (0.13, 0.235), (1.0, 0.235)];
const DROPLET_HALO_DARK: &[(f32, f32)] = &[(0.0, 0.0), (0.02, 0.5), (0.04, 0.58), (0.07, 0.39), (0.1, 0.13), (0.13, 0.0), (1.0, 0.0)];
const DROPLET_HALO_WIDTH: &[(f32, f32)] = &[(0.0, 0.02), (0.025, 0.02), (0.042, 0.016), (0.067, 0.0095), (0.083, 0.0075), (0.1, 0.0055), (1.0, 0.0055)];
/// Боковая дуга «Капли» (1:1 `glFlat.ts::dropletArc`, K101 на 11,7–15 %): ранние кольца сливаются в сплошную чёрную полосу.
const DROPLET_ARC_IN: &[(f32, f32)] = &[(0.0, 0.1295), (0.117, 0.1295), (0.133, 0.149), (0.15, 0.168), (1.0, 0.168)];
const DROPLET_ARC_OUT: &[(f32, f32)] = &[(0.0, 0.179), (0.117, 0.179), (0.133, 0.184), (0.15, 0.19), (1.0, 0.19)];
const DROPLET_ARC_END: &[(f32, f32)] = &[(0.0, 0.68), (0.117, 0.68), (0.133, 0.62), (0.15, 0.52), (1.0, 0.52)];
const DROPLET_ARC_MIX: &[(f32, f32)] = &[(0.0, 0.0), (0.108, 0.0), (0.112, 1.0), (0.15, 1.0), (0.158, 0.0), (1.0, 0.0)];
const DROPLET_ARC_FADE: f32 = 0.85;
/// Шар «Капли» (1:1 `glFlat.ts::dropletBall`, K101 на 12–28 %): стеклянный шар у середины.
const DROPLET_BALL_R: &[(f32, f32)] = &[
    (0.0, 0.041),
    (0.12, 0.041),
    (0.13, 0.044),
    (0.15, 0.053),
    (0.17, 0.063),
    (0.19, 0.073),
    (0.21, 0.085),
    (0.23, 0.097),
    (0.25, 0.115),
    (0.27, 0.118),
    (1.0, 0.118),
];
const DROPLET_BALL_A: &[(f32, f32)] = &[
    (0.0, 2.5),
    (0.12, 2.5),
    (0.13, 3.0),
    (0.15, 4.17),
    (0.17, 3.44),
    (0.19, 2.19),
    (0.21, 1.71),
    (0.23, 1.5),
    (0.25, 1.2),
    (0.26, 1.0),
    (0.27, 1.55),
    (1.0, 1.55),
];
const DROPLET_BALL_B: &[(f32, f32)] = &[
    (0.0, 3.6),
    (0.12, 3.6),
    (0.13, 4.2),
    (0.15, 7.76),
    (0.17, 5.01),
    (0.19, 2.48),
    (0.21, 1.79),
    (0.23, 1.8),
    (0.25, 1.6),
    (0.26, 1.0),
    (0.27, 3.0),
    (1.0, 3.0),
];
const DROPLET_BALL_MIX: &[(f32, f32)] = &[(0.0, 0.0), (0.11, 0.0), (0.12, 1.0), (0.27, 1.0), (0.285, 0.0), (1.0, 0.0)];
const DROPLET_BALL_SQUASH_Y: f32 = 0.42;
const DROPLET_BALL_OVAL: f32 = 0.5;
/// Мягкий край шара снаружи его радиуса, в долях полудиагонали (1:1 `glFlat.ts::DROPLET_BALL_EDGE`).
const DROPLET_BALL_EDGE: f32 = 0.009;
const DROPLET_BALL_GLOW: &[(f32, f32)] = &[(0.0, 0.0), (0.17, 0.0), (0.21, 0.3), (0.25, 0.45), (0.285, 0.45), (1.0, 0.45)];
const DROPLET_BALL_TOP: &[(f32, f32)] = &[(0.0, 0.0), (0.13, 0.0), (0.15, 0.9), (0.23, 0.9), (0.25, 0.0), (1.0, 0.0)];

/// Шар «Капли» на кадр (1:1 `glFlat.ts::dropletBall`); радиусы — в пикселях.
struct DropletBall {
    mix: f32,
    r: f32,
    a: f32,
    b: f32,
    glow: f32,
    top: f32,
    /// Внутри этого радиуса тень волн гасится: между шаром и серпом чисто (K101 на 15–25 %).
    clear: f32,
    clear_edge: f32,
    edge: f32,
}

/// Точка внутри шара: смещение выборки старого слайда от центра (px), тень и блик.
struct DropletBallPoint {
    sx: f32,
    sy: f32,
    shade: f32,
    white: f32,
    mix: f32,
}

impl DropletBall {
    fn new(t: f32, reach: f32) -> Self {
        let r = eval_table(DROPLET_BALL_R, t);
        let inner = eval_table(DROPLET_CRESCENT_OUTER, t) - DROPLET_CRESCENT_WIDTH;
        Self {
            mix: eval_table(DROPLET_BALL_MIX, t),
            r: r * reach,
            a: eval_table(DROPLET_BALL_A, t),
            b: eval_table(DROPLET_BALL_B, t),
            glow: eval_table(DROPLET_BALL_GLOW, t),
            top: eval_table(DROPLET_BALL_TOP, t),
            clear: r.max(inner) * reach,
            clear_edge: 0.01 * reach,
            edge: DROPLET_BALL_EDGE * reach,
        }
    }

    /// Дальше этого расстояния (px) шар и его чистая зона ничего не меняют.
    fn extent(&self) -> f32 {
        if self.mix > 0.0 { self.clear.max(self.r + self.edge) } else { 0.0 }
    }

    /// Доля, на которую гасится тень волн в точке на расстоянии `dist`.
    fn clearing(&self, dist: f32) -> f32 {
        if self.mix > 0.0 && dist < self.clear {
            self.mix * (1.0 - smooth_between(self.clear - self.clear_edge, self.clear, dist))
        } else {
            0.0
        }
    }

    fn at(&self, dx: f32, dy: f32, dist: f32) -> Option<DropletBallPoint> {
        if self.mix <= 0.0 || dist >= self.r + self.edge {
            return None;
        }
        // В полосе снаружи — картина с самого края шара, без продолжения формулы за ним.
        let on = if dist > self.r { self.r / dist } else { 1.0 };
        let (ex, ey) = (dx * on, dy * on);
        let q = dist * on / self.r;
        let p = ex.hypot(DROPLET_BALL_OVAL * ey) / self.r;
        let k = if p > 1e-6 { self.a - self.b * p * p } else { self.a };
        let rim = smooth_between(0.75, 0.95, q) * 0.85;
        let top = self.top * smooth_between(0.25, 0.6, -ey / self.r);
        let white = self.glow * smooth_between(0.3, 0.9, ey / self.r) * (1.0 - rim);
        Some(DropletBallPoint { sx: ex * k, sy: ey * k * DROPLET_BALL_SQUASH_Y, shade: rim.max(top), white, mix: self.mix * smooth_between(self.r + self.edge, self.r, dist) })
    }
}

/// Ранние кольца и серп «Капли» на долю пути `t` (1:1 `glFlat.ts::dropletField`).
struct DropletEarly {
    t: f32,
    r1: f32,
    r2: f32,
    early: f32,
    crescent_mix: f32,
    outer: f32,
    inner: f32,
    halo_r: f32,
    halo_dark: f32,
    halo_width: f32,
    arc_mix: f32,
    arc_in: f32,
    arc_out: f32,
    arc_end: f32,
}

impl DropletEarly {
    fn new(t: f32) -> Self {
        let r1 = DROPLET_EARLY_R1.1 + DROPLET_EARLY_R1.2 * (t - DROPLET_EARLY_R1.0);
        let outer = eval_table(DROPLET_CRESCENT_OUTER, t);
        Self {
            t,
            r1,
            r2: r1 + eval_table(DROPLET_EARLY_GAP, t),
            early: eval_table(DROPLET_EARLY_MIX, t),
            crescent_mix: eval_table(DROPLET_CRESCENT_MIX, t),
            outer,
            inner: (outer - DROPLET_CRESCENT_WIDTH).max(0.0),
            halo_r: eval_table(DROPLET_HALO_R, t),
            halo_dark: eval_table(DROPLET_HALO_DARK, t),
            halo_width: eval_table(DROPLET_HALO_WIDTH, t),
            arc_mix: eval_table(DROPLET_ARC_MIX, t),
            arc_in: eval_table(DROPLET_ARC_IN, t),
            arc_out: eval_table(DROPLET_ARC_OUT, t),
            arc_end: eval_table(DROPLET_ARC_END, t),
        }
    }

    fn active(&self) -> bool {
        self.early > 0.0 || self.crescent_mix > 0.0 || self.halo_dark > 0.0 || self.arc_mix > 0.0
    }

    /// Дальше этого расстояния (в полудиагоналях) ранняя картина ничего не меняет.
    fn extent(&self) -> f32 {
        let halo = if self.halo_dark > 0.0 { self.halo_r + 5.0 * self.halo_width + 0.01 } else { 0.0 };
        let arc = if self.arc_mix > 0.0 { self.arc_out + 0.01 } else { 0.0 };
        (self.r2 + 0.08).max(self.outer + 0.01).max(halo).max(arc)
    }

    fn halo(&self, rho: f32, down: f32) -> f32 {
        if self.halo_dark <= 0.0 || down <= 0.0 {
            return 0.0;
        }
        let d = (rho - self.halo_r) / self.halo_width;
        self.halo_dark * down * (-0.5 * d * d).exp()
    }

    fn arc(&self, rho: f32, down: f32) -> f32 {
        if self.arc_mix <= 0.0 || rho >= self.arc_out {
            return 0.0;
        }
        let edge = 0.004;
        let band = smooth_between(self.arc_in, self.arc_in + edge, rho).min(smooth_between(self.arc_out, self.arc_out - edge, rho));
        let below = if down > 0.0 { (1.0 - DROPLET_ARC_FADE * down) * smooth_between(self.arc_end + 0.03, self.arc_end - 0.03, down) } else { 1.0 };
        self.arc_mix * band * below
    }

    fn rings(&self, rho: f32, down: f32) -> f32 {
        let (half, aa) = (DROPLET_EARLY_RING / 2.0, 0.0012);
        let band = |c: f32| {
            let e = ((half - (rho - c).abs()) / aa + 0.5).clamp(0.0, 1.0);
            e * (1.0 - 0.4 * ((DROPLET_EARLY_LINE / 2.0 - (rho - c).abs()) / aa + 0.5).clamp(0.0, 1.0))
        };
        let between = if rho > self.r1 && rho < self.r2 { smooth_between(0.1, 0.4, -down) } else { 0.0 };
        let rings = band(self.r1).max(band(self.r2)) * (1.0 - smooth_between(0.2, 0.75, down));
        (between.max(rings) * smooth_between(0.0, 0.02, self.t)).min(1.0)
    }

    fn crescent(&self, rho: f32, down: f32) -> f32 {
        let side = ((down + 0.1) / 0.6).clamp(0.0, 1.0).sqrt();
        if side <= 0.0 {
            return 0.0;
        }
        let mid = (self.outer + self.inner) / 2.0;
        let half = (self.outer - self.inner) / 2.0 * side;
        let edge = 0.008;
        let from = if self.inner > 0.0 { mid - half } else { -1.0 };
        let e = smooth_between(mid + half, mid + half - edge, rho).min(if self.inner > 0.0 { smooth_between(from, from + edge, rho) } else { 1.0 });
        e * smooth_between(-0.1, 0.15, down) * smooth_between(0.0, 0.02, self.t)
    }

    /// Тень (уже делённая на `under`) и блик после ранних колец и серпа.
    fn light(&self, rho: f32, down: f32, under: f32, shade: f32, white: f32) -> (f32, f32) {
        let (mut shade, mut white) = (shade, white);
        let k = self.early * (1.0 - ((rho - self.r2 - 0.06) / 0.02).clamp(0.0, 1.0));
        if k > 0.0 {
            shade = shade * (1.0 - k) + (self.rings(rho, down) / under).min(1.0) * k;
            white *= 1.0 - k;
        }
        let c = if self.crescent_mix > 0.0 { self.crescent_mix * self.crescent(rho, down) } else { 0.0 };
        if c > 0.0 {
            shade = shade.max((c / under).min(1.0));
            white *= 1.0 - c;
        }
        let halo = self.halo(rho, down);
        if halo > 0.0 {
            shade = shade.max((halo / under).min(1.0));
        }
        let arc = self.arc(rho, down);
        if arc > 0.0 {
            shade = shade.max((arc / under).min(1.0));
            white *= 1.0 - arc;
        }
        (shade, white)
    }
}

struct DropletLight {
    up: f32,
    outer_power: f32,
    glint_top: f32,
    glint_down: f32,
}

/// Тень (доля затемнения старого слайда, 0…1) и белый блик «Капли» в точке со смещением `dy` и расстоянием `dist`
/// от центра (1:1 `glFlat.ts::dropletField`, сверка по `dropletShadeProbes`).
#[allow(clippy::too_many_arguments)]
fn droplet_shade_white(
    sample: &DropletSample,
    dy: f32,
    dist: f32,
    under: f32,
    light: &DropletLight,
    early: &DropletEarly,
    ball: &DropletBall,
    near_early: bool,
    reach: f32,
) -> (f32, f32) {
    let [_, _, cos_phase, env_depth, env_round_ring, core_second, outside, env] = *sample;
    let to_light = -dy / dist;
    let slope_shade = droplet_slope(cos_phase, to_light, outside, light.outer_power);
    let wave = env_depth * (if dy < 0.0 { light.up } else { 1.0 }) * slope_shade + env_round_ring;
    let shade = if core_second > 0.0 { wave.max(core_second) } else { wave };
    let facing = if to_light >= 0.0 { cos_phase } else { -cos_phase };
    // Блик — только на светлой стороне (1:1 `glFlat.ts`): тёмное пятно и кольцо он не высветляет.
    let white = if facing < 0.0 && shade <= 0.0 && env > 0.0 {
        light.glint_top * (if dy < 0.0 { 1.0 } else { light.glint_down }) * -facing * to_light.abs() * env
    } else {
        0.0
    };
    let shade = (shade.max(0.0) / under).min(1.0);
    let clear = ball.clearing(dist);
    let (shade, white) = (shade * (1.0 - clear), white * (1.0 - clear));
    if near_early {
        early.light(dist / reach, dy / dist, under, shade, white)
    } else {
        (shade, white)
    }
}

fn render_droplet_rows(
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    y_start: usize,
    out_slice: &mut [u8],
    lut: &DropletLut,
    t: f32,
    light: &DropletLight,
    early: &DropletEarly,
    ball: &DropletBall,
) {
    let wf = w as f32;
    let hf = h as f32;
    let cx = wf * 0.5;
    let cy = hf * 0.5;
    let ma = (t * 256.0).round() as u32;
    let inv_ma = 256 - ma;
    let under = (1.0 - t).max(1e-3);
    let row_bytes = w * 4;
    let rows = out_slice.len() / row_bytes;
    let reach = (cx * cx + cy * cy).sqrt().max(1.0);
    let (early_on, early_far) = (early.active(), early.extent() * reach);
    let ball_far = ball.extent();
    let no_pull = eval_table(DROPLET_NO_PULL, t);
    let dim_mix = eval_table(DROPLET_NEW_DIM_MIX, t);

    for ry in 0..rows {
        let y = y_start + ry;
        let dy = y as f32 + 0.5 - cy;
        let dy2 = dy * dy;
        let src_row = y * row_bytes;
        let dst_row = ry * row_bytes;
        for x in 0..w {
            let dx = x as f32 + 0.5 - cx;
            let sample = lut.sample(dx * dx + dy2);
            let [wave_disp, lens_disp, _, env_depth, env_round_ring, core_second, _, env] = sample;
            let dst_idx = dst_row + x * 4;
            let src_idx = src_row + x * 4;

            let dist = (dx * dx + dy2).sqrt();
            let near_early = early_on && dist < early_far && dist >= 1e-4;
            if !near_early && dist >= ball_far && wave_disp == 0.0 && lens_disp == 0.0 && env_depth == 0.0 && env_round_ring == 0.0 && core_second == 0.0 && env == 0.0 {
                for c in 0..4 {
                    out_slice[dst_idx + c] =
                        ((from[src_idx + c] as u32 * inv_ma + to[src_idx + c] as u32 * ma + 128) >> 8) as u8;
                }
                continue;
            }

            let (mut shade, mut white) = droplet_shade_white(&sample, dy, dist, under, light, early, ball, near_early, reach);
            let ball_point = ball.at(dx, dy, dist);
            if let Some(b) = &ball_point {
                shade += ((b.shade / under).min(1.0) - shade) * b.mix;
                white += (b.white - white) * b.mix;
            }
            let seen = shade * (1.0 - t);
            let share = droplet_new_share(t, dim_mix, dist / reach, if dist >= 1e-4 { -dy / dist } else { 1.0 });

            let [su, sv] = droplet_source(&sample, x as f32 + 0.5, y as f32 + 0.5, dx, dy, wf, hf, no_pull, ball_point.as_ref());
            let sf = sample_bilinear(from, w, h, su, sv);
            for c in 0..3 {
                out_slice[dst_idx + c] = droplet_mix(sf[c], to[src_idx + c] as f32, share, seen, white);
            }
            out_slice[dst_idx + 3] = (sf[3] * (1.0 - share) + to[src_idx + 3] as f32 * share + 0.5).clamp(0.0, 255.0) as u8;
        }
    }
}

fn render_droplet(from: &[u8], to: &[u8], w: usize, h: usize, t: f32, out: &mut [u8]) {
    if t <= 1e-4 {
        out.copy_from_slice(&from[..w * h * 4]);
        return;
    }
    if t >= 0.9999 {
        out.copy_from_slice(&to[..w * h * 4]);
        return;
    }
    let wf = w as f32;
    let hf = h as f32;
    let cx = wf * 0.5;
    let cy = hf * 0.5;
    let max_r = (cx * cx + cy * cy).sqrt().max(1.0);
    // В Keynote 14.5 новый слайд «Капли» не преломляется и проступает с долей t (шахматка K),
    // над серединой на 4–12 % вчетверо слабее; тень ложится на весь кадр (K101), сдвиг и блик — только у старого.
    let lut = DropletLut::build(max_r, t);
    let light = DropletLight {
        up: eval_table(DROPLET_UP, t),
        outer_power: eval_table(DROPLET_OUTER_SLOPE_POWER, t),
        glint_top: eval_table(DROPLET_GLINT, t),
        glint_down: eval_table(DROPLET_GLINT_DOWN, t),
    };
    let early = DropletEarly::new(t);
    let ball = DropletBall::new(t, max_r);
    let total_bytes = w * h * 4;
    let out_frame = &mut out[..total_bytes];

    // `movie/mod.rs` и `movie/avfoundation.rs` кодируют кадры строго последовательно в одном потоке,
    // поэтому разбиение строк через `available_parallelism()` не даёт вложенного N×N.
    let threads = if w * h >= 65_536 {
        std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(h)
    } else {
        1
    };

    if threads <= 1 {
        render_droplet_rows(from, to, w, h, 0, out_frame, &lut, t, &light, &early, &ball);
    } else {
        let rows_per_chunk = h.div_ceil(threads);
        let chunk_bytes = rows_per_chunk * w * 4;
        std::thread::scope(|scope| {
            for (idx, chunk) in out_frame.chunks_mut(chunk_bytes).enumerate() {
                let y_start = idx * rows_per_chunk;
                let (lut_ref, light_ref, early_ref, ball_ref) = (&lut, &light, &early, &ball);
                scope.spawn(move || {
                    render_droplet_rows(from, to, w, h, y_start, chunk, lut_ref, t, light_ref, early_ref, ball_ref);
                });
            }
        });
    }
}

const CONFETTI_COLS: usize = 112;
const CONFETTI_ROWS: usize = 63;
/// Доля видимых кусочков, половина длины и половина ширины осколка в ширинах клетки (1:1 `glFlat.ts`, K101: крупнее и квадратнее).
const CONFETTI_KEEP: f32 = 0.52;
const CONFETTI_LONG: f32 = 0.64;
const CONFETTI_THIN: f32 = 0.44;

struct ConfettiTile {
    gx: u16,
    gy: u16,
    delay: f32,
    inv_life: f32,
    vx: f32,
    vy_float: f32,
    grav_drop: f32,
    spin_vel: f32,
    flip_phase: f32,
    flip_vel: f32,
    tone: f32,
    keep: f32,
}

fn fmix32(mut x: u32) -> u32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    x ^ (x >> 16)
}

fn build_confetti_tiles() -> Vec<ConfettiTile> {
    let mut tiles = Vec::with_capacity(CONFETTI_COLS * CONFETTI_ROWS);
    for gy in 0..CONFETTI_ROWS {
        for gx in 0..CONFETTI_COLS {
            let idx = (gy * CONFETTI_COLS + gx) as u32;
            // Перемешивание битов (fmix32), как в показе: без него у соседних кусочков близкие числа и видна сетка.
            let h1 = fmix32(idx.wrapping_mul(2654435761) ^ (idx.wrapping_mul(374761393) >> 13));
            let h2 = h1.wrapping_mul(2246822519) ^ (h1 >> 16);
            let h3 = h2.wrapping_mul(3266489917) ^ (h2 >> 15);
            let h4 = h3.wrapping_mul(668265263) ^ (h3 >> 14);
            let r0 = (h1 & 0xffff) as f32 / 65535.0;
            let r1 = ((h1 >> 16) & 0xffff) as f32 / 65535.0;
            let r2 = (h2 & 0xffff) as f32 / 65535.0;
            let r3 = ((h2 >> 16) & 0xffff) as f32 / 65535.0;
            let r4 = (h3 & 0xffff) as f32 / 65535.0;
            let r5 = ((h3 >> 16) & 0xffff) as f32 / 65535.0;
            let r6 = (h4 & 0xffff) as f32 / 65535.0;
            let keep = ((h4 >> 16) & 0xffff) as f32 / 65535.0;

            let delay = r0 * 0.08;
            // Keynote (K101, 1:1 `glFlat.ts::CONFETTI_PIECES`): кусочки живут до конца перехода (не редеют к 85 %) и гаснут плавно.
            let life = (0.99 - delay).min(0.86 + r4 * 0.13);
            tiles.push(ConfettiTile {
                gx: gx as u16,
                gy: gy as u16,
                delay,
                inv_life: 1.0 / life,
                vx: (r1 - 0.5) * 0.24,
                vy_float: (r2 - 0.5) * 0.24,
                grav_drop: 0.14 + 0.90 * r2,
                spin_vel: (r3 - 0.5) * 6.0 * PI,
                flip_phase: r5 * PI,
                flip_vel: (2.0 + 3.5 * r4) * PI,
                tone: r6,
                keep,
            });
        }
    }
    tiles
}

fn confetti_tiles() -> &'static [ConfettiTile] {
    static TILES: OnceLock<Vec<ConfettiTile>> = OnceLock::new();
    TILES.get_or_init(build_confetti_tiles)
}

fn render_confetti_bg(to: &[u8], w: usize, h: usize, t: f32, out: &mut [u8]) {
    let in_scale = eval_table(&[(0.0, 0.88), (0.30, 0.93), (0.70, 1.0), (1.0, 1.0)], t);
    if (in_scale - 1.0).abs() < 1e-4 {
        out[..w * h * 4].copy_from_slice(&to[..w * h * 4]);
    } else {
        fill_black_opaque(out);
        composite_affine(out, to, w, h, w as f32 * 0.5, h as f32 * 0.5, 0.0, 0.0, 0.0, in_scale, 1.0, 1.0);
    }
}

#[inline]
fn confetti_piece_scale(u: f32) -> f32 {
    // Мельчают быстро до 40 % жизни, потом медленно (1:1 `glFlat.ts`, `show-rest-j`):
    // у K101 на 80 % пятна 6,2 px², при линейном `1 - 0.4*u` было 4,0.
    1.0 - 0.4 * u.min(0.4) - 0.15 * (u - 0.4).max(0.0)
}

#[inline]
fn confetti_piece_bright(flip_cos: f32, tone: f32, u: f32) -> f32 {
    0.15 + 0.5 * flip_cos * flip_cos * (0.8 + 0.2 * tone) + 0.22 * u
}

fn render_confetti_tiles(from: &[u8], w: usize, h: usize, gravity: bool, t: f32, out: &mut [u8]) {
    // Мелкие плотные кувыркающиеся частицы конфетти (~10-12 px на 1080p, ~2 px на превью 320p):
    // как в Keynote 14.5, при кувыркании тёмная изнанка и светлые блики дают чёрно-белую россыпь.
    let wf = w as f32;
    let hf = h as f32;
    let cw = wf / CONFETTI_COLS as f32;
    let ch = hf / CONFETTI_ROWS as f32;
    let wi = w as isize;
    let hi = h as isize;

    for tile in confetti_tiles() {
        if tile.keep >= CONFETTI_KEEP {
            continue;
        }
        let u = ((t - tile.delay) * tile.inv_life).clamp(0.0, 1.0);
        if u >= 0.99 {
            continue;
        }
        let cx = (tile.gx as f32 + 0.5) * cw;
        let cy = (tile.gy as f32 + 0.5) * ch;
        let sx = (cx as usize).min(w - 1);
        let sy = (cy as usize).min(h - 1);
        let si = (sy * w + sx) * 4;
        let sr = from[si] as f32;
        let sg = from[si + 1] as f32;
        let sb = from[si + 2] as f32;
        let sa = from[si + 3] as f32;

        let (dx, dy) = if gravity {
            (tile.vx * wf * u, tile.grav_drop * hf * u * u)
        } else {
            (tile.vx * wf * u, tile.vy_float * hf * u)
        };
        let ncx = cx + dx;
        let ncy = cy + dy;

        // 1:1 показ (`glFlat.ts::confettiScene` + `sceneGl.ts`, `show-rest-j`): тонкие тёмные щепочки
        // (видна ≈0,8 сетки), быстро мельчают до 40 % жизни и дальше медленно, светлеют к концу.
        let scale = confetti_piece_scale(u);
        let flip_cos = (tile.flip_phase + tile.flip_vel * u).cos().abs();
        let hw = (CONFETTI_LONG * cw * scale).max(0.55);
        let hh = (CONFETTI_THIN * cw * scale * flip_cos.max(0.25)).max(0.45);
        let (sin_s, cos_s) = (tile.spin_vel * u).sin_cos();

        let fade = ((1.0 - u) / 0.15).clamp(0.0, 1.0);
        let opacity = fade * 0.95 * (1.0 - 0.78 * u);

        let lum = 0.299 * sr + 0.587 * sg + 0.114 * sb;
        let dark_mul = if flip_cos < 0.45 {
            0.08 + flip_cos * 0.35
        } else {
            0.28 + (flip_cos - 0.45) * 0.65 * (0.70 + 0.30 * tile.tone)
        };
        let bright = confetti_piece_bright(flip_cos, tile.tone, u);
        let (color, opacity) = if lum > 180.0 {
            (
                [
                    (sr * bright).clamp(0.0, 255.0),
                    (sg * bright).clamp(0.0, 255.0),
                    (sb * bright).clamp(0.0, 255.0),
                    sa,
                ],
                opacity,
            )
        } else {
            // Тёмные осколки (1:1 с `sceneGl.ts`): до `1 - opacity = 0,25` (t <= 0,30) не трогаем —
            // сохраняем начальный тёмный разлёт K101; на интервале шириной `0,25` (к 0,60+, где `1 - opacity >= 0,50`)
            // сбавляем прозрачность на `62 %`, чтобы даже наложившиеся чёрные осколки на белом давали `>= 60` на 0,40
            // и `>= 140` на 0,70 (K101: 153), не пересветляя край самой чёрной плитки.
            let dark_fade = 1.0 - 0.62 * (((1.0 - opacity) - 0.25) / 0.25).clamp(0.0, 1.0);
            (
                [
                    (sr * dark_mul).clamp(0.0, 255.0),
                    (sg * dark_mul).clamp(0.0, 255.0),
                    (sb * dark_mul).clamp(0.0, 255.0),
                    sa,
                ],
                opacity * dark_fade,
            )
        };

        let ex = hw * cos_s.abs() + hh * sin_s.abs() + 0.8;
        let ey = hw * sin_s.abs() + hh * cos_s.abs() + 0.8;
        let x0 = ((ncx - ex).floor() as isize).clamp(0, wi) as usize;
        let x1 = ((ncx + ex).ceil() as isize).clamp(0, wi) as usize;
        let y0 = ((ncy - ey).floor() as isize).clamp(0, hi) as usize;
        let y1 = ((ncy + ey).ceil() as isize).clamp(0, hi) as usize;
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        for y in y0..y1 {
            let ry = y as f32 + 0.5 - ncy;
            let row = y * w * 4;
            for x in x0..x1 {
                let rx = x as f32 + 0.5 - ncx;
                let lx = (rx * cos_s + ry * sin_s).abs();
                let ly = (-rx * sin_s + ry * cos_s).abs();
                let cov_x = (hw + 0.45 - lx).clamp(0.0, 1.0);
                let cov_y = (hh + 0.45 - ly).clamp(0.0, 1.0);
                let cov = cov_x * cov_y;
                if cov <= 0.001 {
                    continue;
                }
                let idx = row + x * 4;
                composite_over_px(&mut out[idx..idx + 4], color, opacity * cov, 1.0);
            }
        }
    }
}

fn render_confetti(from: &[u8], to: &[u8], w: usize, h: usize, gravity: bool, t: f32, out: &mut [u8]) {
    if t <= 1e-4 {
        out.copy_from_slice(&from[..w * h * 4]);
        return;
    }
    if t >= 0.9999 {
        out.copy_from_slice(&to[..w * h * 4]);
        return;
    }
    render_confetti_bg(to, w, h, t, out);
    render_confetti_tiles(from, w, h, gravity, t, out);
}

// «Перелистывание» (K105, 1:1 `glFlat.ts::pageFlipScene` + `effects.ts::PAGE_FLIP*`):
// 3D-конический загиб страницы с оборотом `PAGE_BACK_WHITE = 0.45`.
const PAGE_FLIP_TILT_DEG: &[(f32, f32)] = &[
    (0.0, 44.0), (0.2, 44.0), (0.222, 44.9), (0.246, 46.3), (0.279, 48.1), (0.332, 51.3),
    (0.386, 52.9), (0.425, 55.4), (0.507, 60.4), (0.6, 63.0), (0.68, 67.0), (0.8, 76.0), (1.0, 80.0),
];
const PAGE_FLIP_PACE: &[(f32, f32)] = &[
    (0.0, 0.0), (0.45, 0.0), (0.465, 0.2), (0.475, 0.222), (0.5, 0.246), (0.55, 0.279),
    (0.6, 0.332), (0.65, 0.386), (0.7, 0.425), (0.75, 0.507), (0.8, 0.6), (0.85, 0.68),
    (0.9, 0.735), (0.95, 0.8), (0.975, 0.84), (1.0, 1.0),
];
const PAGE_RADIUS: f32 = 0.028;
const PAGE_TIP_INSET: f32 = 0.1;
const PAGE_CONE: f32 = 0.2;
/// Вначале загиб — широкий светлый конус (1:1 `PAGE_EARLY` в `glFlat.ts`, K105 на 0,50–0,55):
/// до `from` трубка в `radius` раз толще, конус от вершины `cone`, поднятый край откинут вперёд на `lean`,
/// у края с углом трубки нет до `base_0`, полная с `base_1`.
const PAGE_EARLY_FROM: f32 = 0.28;
const PAGE_EARLY_TO: f32 = 0.42;
const PAGE_EARLY_RADIUS: f32 = 1.75;
const PAGE_EARLY_CONE: f32 = 0.44;
const PAGE_EARLY_BASE_0: f32 = 0.045;
const PAGE_EARLY_BASE_1: f32 = 0.17;
const PAGE_EARLY_LEAN: f32 = 1.1;

fn render_page_flip(from: &[u8], to: &[u8], w: usize, h: usize, direction: Direction, t: f32, out: &mut [u8]) {
    let k = eval_table(PAGE_FLIP_PACE, t);
    if k <= 1e-4 {
        out.copy_from_slice(&from[..w * h * 4]);
        return;
    }
    if t >= 0.9999 {
        out.copy_from_slice(&to[..w * h * 4]);
        return;
    }

    let wf = w as f32;
    let hf = h as f32;
    let tilt = eval_table(PAGE_FLIP_TILT_DEG, k) * PI / 180.0;
    let (st, ct) = tilt.sin_cos();
    let (cx, cy, nx, ny, ex, ey, fx, fy) = match direction {
        Direction::Left => (wf, hf, -st, -ct, -1.0f32, 0.0f32, 0.0f32, -1.0f32),
        Direction::Right => (0.0, hf, st, -ct, 1.0f32, 0.0f32, 0.0f32, -1.0f32),
        Direction::Up => (wf, hf, -ct, -st, 0.0f32, -1.0f32, -1.0f32, 0.0f32),
        Direction::Down => (wf, 0.0, -ct, st, 0.0f32, 1.0f32, -1.0f32, 0.0f32),
    };

    let early = ((PAGE_EARLY_TO - k) / (PAGE_EARLY_TO - PAGE_EARLY_FROM)).clamp(0.0, 1.0);
    let r = PAGE_RADIUS * wf * (1.0 + (PAGE_EARLY_RADIUS - 1.0) * early);
    let far = [(0.0, 0.0), (wf, 0.0), (0.0, hf), (wf, hf)]
        .into_iter()
        .map(|(x, y)| (x - cx) * nx + (y - cy) * ny)
        .fold(f32::NEG_INFINITY, f32::max);
    let fold = k * (far + 1.3 * r);

    let side = if ex != 0.0 { wf } else { hf };
    let (mut ax, mut ay) = (-ny, nx);
    if ax * ex + ay * ey > 0.0 {
        ax = -ax;
        ay = -ay;
    }
    let denom = ax * ex + ay * ey;
    let reach = if denom.abs() > 1e-6 {
        (PAGE_TIP_INSET * side - fold * (nx * ex + ny * ey)) / denom
    } else {
        0.0
    };
    let cone = (PAGE_CONE + (PAGE_EARLY_CONE - PAGE_CONE) * early) * wf;
    let base_denom = ax * fx + ay * fy;
    let base_at = if base_denom.abs() > 1e-6 {
        (-fold * (nx * fx + ny * fy)) / base_denom
    } else {
        0.0
    };
    let to_tip = if reach > base_at {
        1.0f32
    } else if reach < base_at {
        -1.0f32
    } else {
        0.0f32
    };
    let base_span = (PAGE_EARLY_BASE_1 - PAGE_EARLY_BASE_0) * wf;

    const COLS: usize = 160;
    const ROWS: usize = 90;
    let inv_hw = 2.0 / wf;
    let inv_hh = 2.0 / hf;
    let inv_w = 1.0 / wf;
    let inv_h = 1.0 / hf;
    let two_pi = 2.0 * PI;

    let mut vertices = Vec::with_capacity((COLS + 1) * (ROWS + 1));
    for row in 0..=ROWS {
        let y = (row as f32 / ROWS as f32) * hf;
        let v_uv = y * inv_h;
        for col in 0..=COLS {
            let x = (col as f32 / COLS as f32) * wf;
            let u_uv = x * inv_w;
            let s = fold - ((x - cx) * nx + (y - cy) * ny);
            let at = (x - cx - nx * fold) * ax + (y - cy - ny * fold) * ay;
            let from_base = (((at - base_at) * to_tip - PAGE_EARLY_BASE_0 * wf) / base_span).clamp(0.0, 1.0);
            let fade_in = 1.0 - early * (1.0 - from_base);
            let from_tip = ((reach - at) / cone).clamp(0.0, 1.0);
            let grown = from_tip * from_tip * (3.0 - 2.0 * from_tip) * fade_in;
            let (px, py, lift, shade) = if s <= 0.0 {
                (x, y, 0.0, 0.0)
            } else if grown <= 0.0 {
                (x + nx * s, y + ny * s, 0.0, 0.0)
            } else {
                let rr = r * grown;
                let a = s / rr;
                if a >= two_pi {
                    (x + nx * s, y + ny * s, 0.0, 0.325 * fade_in)
                } else {
                    let rho = rr * (1.0 + (0.02 * a) / two_pi);
                    let (sa, ca) = a.sin_cos();
                    let back = s - rho * sa;
                    let lift = rho * (1.0 - ca);
                    let shift = PAGE_EARLY_LEAN * early * lift;
                    let base_shade = (1.0 - (0.675 - 0.29 * sa)) * a.min(1.0) * fade_in;
                    let shade = if early > 0.0 {
                        base_shade * (1.0 - 0.38 * early * ((1.0 - ca) * 0.5).clamp(0.0, 1.0))
                    } else {
                        base_shade
                    };
                    (x + nx * back + ex * shift, y + ny * back + ey * shift, lift, shade)
                }
            };
            vertices.push(super::k108::Vertex {
                x: px * inv_hw - 1.0,
                y: 1.0 - py * inv_hh,
                z: -lift * inv_w,
                w: 1.0,
                u: u_uv,
                v: v_uv,
                shade,
                alpha: 1.0,
            });
        }
    }

    // Под перелистываемой страницей лежит новый слайд.
    out[..w * h * 4].copy_from_slice(&to[..w * h * 4]);
    let mut zbuf = vec![1.0f32; w * h];
    let mesh = super::k108::SceneMesh {
        source: super::k108::MeshSource::Page,
        cols: COLS,
        rows: ROWS,
        blend: false,
        vertices,
    };
    super::k108::draw_meshes(&[mesh], from, to, w, h, &mut zbuf, out);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct TwistMid {
        x0: f32,
        x05: f32,
        x1: f32,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Midpoints {
        swing_deg: f32,
        cube_linear_deg: f32,
        cube_bounce_deg: f32,
        twist_tilt33_right: TwistMid,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct CurvesFixture {
        zoom_up_bounce: Vec<(f32, f32)>,
        zoom_in_bounce: Vec<(f32, f32)>,
        turn_bounce: Vec<(f32, f32)>,
        flip_bounce: Vec<(f32, f32)>,
        swing_angles: Vec<(f32, f32)>,
        drop_y_pct: Vec<(f32, f32)>,
        fall_angle: Vec<(f32, f32)>,
        fade_move_shift_keynote: Vec<(f32, f32)>,
        fade_move_out_opacity_keynote: Vec<(f32, f32)>,
        fade_move_in_opacity_keynote: Vec<(f32, f32)>,
        blinds_prism_angle: Vec<(f32, f32)>,
        blinds_in_light: Vec<(f32, f32)>,
        blinds_bevel: Vec<(f32, f32)>,
        droplet_slope_power: f32,
        droplet_up: Vec<(f32, f32)>,
        droplet_outer_slope_power: Vec<(f32, f32)>,
        droplet_tail: Vec<(f32, f32)>,
        droplet_tail_grow_from: f32,
        droplet_lens: Vec<(f32, f32)>,
        droplet_round: Vec<(f32, f32)>,
        droplet_amp: Vec<(f32, f32)>,
        droplet_glint: Vec<(f32, f32)>,
        droplet_glint_down: Vec<(f32, f32)>,
        droplet_shift_core: f32,
        droplet_shift_beyond: f32,
        droplet_shift_x: f32,
        droplet_shift_y: f32,
        droplet_probes: Vec<[f32; 7]>,
        droplet_no_pull: Vec<(f32, f32)>,
        droplet_early_r1: [f32; 3],
        droplet_early_gap: Vec<(f32, f32)>,
        droplet_early_mix: Vec<(f32, f32)>,
        droplet_early_ring: f32,
        droplet_early_line: f32,
        droplet_crescent_outer: Vec<(f32, f32)>,
        droplet_crescent_width: f32,
        droplet_crescent_mix: Vec<(f32, f32)>,
        droplet_halo_r: Vec<(f32, f32)>,
        droplet_halo_dark: Vec<(f32, f32)>,
        droplet_halo_width: Vec<(f32, f32)>,
        droplet_arc_in: Vec<(f32, f32)>,
        droplet_arc_out: Vec<(f32, f32)>,
        droplet_arc_end: Vec<(f32, f32)>,
        droplet_arc_mix: Vec<(f32, f32)>,
        droplet_arc_fade: f32,
        droplet_new_dim_mix: Vec<(f32, f32)>,
        droplet_new_dim_core: (f32, f32),
        droplet_new_dim_light: (f32, f32),
        droplet_new_share_probes: Vec<[f32; 4]>,
        droplet_ball_r: Vec<(f32, f32)>,
        droplet_ball_a: Vec<(f32, f32)>,
        droplet_ball_b: Vec<(f32, f32)>,
        droplet_ball_mix: Vec<(f32, f32)>,
        droplet_ball_squash_y: f32,
        droplet_ball_oval: f32,
        droplet_ball_edge: f32,
        droplet_ball_glow: Vec<(f32, f32)>,
        droplet_ball_top: Vec<(f32, f32)>,
        droplet_shade_probes: Vec<[f32; 5]>,
        grid_scale: Vec<(f32, f32)>,
        grid_shift: Vec<(f32, f32)>,
        grid_seam: f32,
        doors_swing: Vec<(f32, f32, f32)>,
        doors_incoming: Vec<(f32, f32, f32)>,
        clothesline_out_keynote: Vec<(f32, f32, f32)>,
        clothesline_in_keynote: Vec<(f32, f32, f32)>,
        twirl_turn: Vec<(f32, f32)>,
        twirl_scale: Vec<(f32, f32)>,
        twirl_light: Vec<(f32, f32)>,
        twirl_light_mirror: f32,
        switch_keynote: Vec<(f32, f32, f32, f32, f32)>,
        midpoints_at_half: Midpoints,
    }

    fn assert_table5_eq(actual: &[(f32, f32, f32, f32, f32)], expected: &[(f32, f32, f32, f32, f32)], name: &str) {
        assert_eq!(actual.len(), expected.len(), "{name}: length mismatch");
        for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
            assert!(
                (a.0 - e.0).abs() < 1e-5
                    && (a.1 - e.1).abs() < 1e-4
                    && (a.2 - e.2).abs() < 1e-4
                    && (a.3 - e.3).abs() < 1e-4
                    && (a.4 - e.4).abs() < 1e-4,
                "{name}[{i}]: {a:?} != {e:?}"
            );
        }
    }

    fn assert_table3_eq(actual: &[(f32, f32, f32)], expected: &[(f32, f32, f32)], name: &str) {
        assert_eq!(actual.len(), expected.len(), "{name}: length mismatch");
        for (i, (a, e)) in actual.iter().zip(expected).enumerate() {
            assert!((a.0 - e.0).abs() < 1e-5 && (a.1 - e.1).abs() < 1e-4 && (a.2 - e.2).abs() < 1e-4, "{name}[{i}]: {a:?} != {e:?}");
        }
    }

    fn assert_table2_eq(actual: &[(f32, f32)], expected: &[(f32, f32)], name: &str) {
        assert_eq!(actual.len(), expected.len(), "{name}: length mismatch");
        for (i, (&(at, av), &(et, ev))) in actual.iter().zip(expected).enumerate() {
            assert!((at - et).abs() < 1e-5, "{name}[{i}].t: {at} != {et}");
            assert!((av - ev).abs() < 1e-4, "{name}[{i}].v: {av} != {ev}");
        }
    }

    #[derive(Deserialize)]
    struct ConfettiPieceFixture {
        index: usize,
        delay: f32,
        vx: f32,
        drop: f32,
    }

    #[derive(Deserialize)]
    struct ConfettiPiecesFixture {
        pieces: Vec<ConfettiPieceFixture>,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct ConfettiRoot {
        confetti_pieces: ConfettiPiecesFixture,
    }

    #[test]
    fn confetti_hash_matches_json_fixture_shared_with_show() {
        let raw = include_str!("../../tests/fixtures/transition_curves.json");
        let root: ConfettiRoot = serde_json::from_str(raw).expect("valid transition_curves.json");
        let tiles = confetti_tiles();
        assert!(!root.confetti_pieces.pieces.is_empty());
        for p in &root.confetti_pieces.pieces {
            let tile = &tiles[p.index];
            assert_eq!(tile.gy as usize * CONFETTI_COLS + tile.gx as usize, p.index);
            assert!((tile.delay - p.delay).abs() < 1e-5, "delay[{}]: {} != {}", p.index, tile.delay, p.delay);
            assert!((tile.vx - p.vx).abs() < 1e-5, "vx[{}]: {} != {}", p.index, tile.vx, p.vx);
            assert!((tile.grav_drop - p.drop).abs() < 1e-5, "drop[{}]: {} != {}", p.index, tile.grav_drop, p.drop);
        }
    }

    #[test]
    fn shared_transition_curves_and_midpoints_match_json_fixture() {
        let raw = include_str!("../../tests/fixtures/transition_curves.json");
        let fixture: CurvesFixture = serde_json::from_str(raw).expect("valid transition_curves.json");

        assert_table2_eq(ZOOM_UP_BOUNCE, &fixture.zoom_up_bounce, "ZOOM_UP_BOUNCE");
        assert_table2_eq(ZOOM_IN_BOUNCE, &fixture.zoom_in_bounce, "ZOOM_IN_BOUNCE");
        assert_table2_eq(TURN_BOUNCE, &fixture.turn_bounce, "TURN_BOUNCE");
        assert_table2_eq(FLIP_BOUNCE, &fixture.flip_bounce, "FLIP_BOUNCE");
        assert_table2_eq(SWING_ANGLES, &fixture.swing_angles, "SWING_ANGLES");
        assert_table2_eq(DROP_Y_PCT, &fixture.drop_y_pct, "DROP_Y_PCT");
        assert_table2_eq(FALL_ANGLE, &fixture.fall_angle, "FALL_ANGLE");
        assert_table2_eq(FADE_MOVE_SHIFT, &fixture.fade_move_shift_keynote, "FADE_MOVE_SHIFT");
        assert_table2_eq(FADE_MOVE_OUT_OPACITY, &fixture.fade_move_out_opacity_keynote, "FADE_MOVE_OUT_OPACITY");
        assert_table2_eq(FADE_MOVE_IN_OPACITY, &fixture.fade_move_in_opacity_keynote, "FADE_MOVE_IN_OPACITY");
        assert_table2_eq(BLINDS_PRISM_ANGLE, &fixture.blinds_prism_angle, "BLINDS_PRISM_ANGLE");
        assert_table2_eq(BLINDS_IN_LIGHT, &fixture.blinds_in_light, "BLINDS_IN_LIGHT");
        assert_table2_eq(BLINDS_BEVEL, &fixture.blinds_bevel, "BLINDS_BEVEL");
        // Фильм считает склон «Капли» через `sqrt` — степень в эталоне должна оставаться 0,5.
        assert_eq!(fixture.droplet_slope_power, 0.5, "dropletSlopePower: фильм считает склон через sqrt");
        assert_table2_eq(DROPLET_UP, &fixture.droplet_up, "DROPLET_UP");
        assert_table2_eq(DROPLET_OUTER_SLOPE_POWER, &fixture.droplet_outer_slope_power, "DROPLET_OUTER_SLOPE_POWER");
        assert_eq!(fixture.droplet_tail_grow_from, DROPLET_TAIL_GROW_FROM, "dropletTailGrowFrom");
        assert_table2_eq(DROPLET_TAIL, &fixture.droplet_tail, "DROPLET_TAIL");
        assert_table2_eq(DROPLET_LENS, &fixture.droplet_lens, "DROPLET_LENS");
        assert_table2_eq(DROPLET_ROUND, &fixture.droplet_round, "DROPLET_ROUND");
        assert_table2_eq(DROPLET_AMP, &fixture.droplet_amp, "DROPLET_AMP");
        assert_table2_eq(DROPLET_NO_PULL, &fixture.droplet_no_pull, "DROPLET_NO_PULL");
        assert_table2_eq(DROPLET_GLINT, &fixture.droplet_glint, "DROPLET_GLINT");
        assert_table2_eq(DROPLET_GLINT_DOWN, &fixture.droplet_glint_down, "DROPLET_GLINT_DOWN");
        assert_eq!(fixture.droplet_shift_core, DROPLET_SHIFT_CORE, "dropletShiftCore");
        assert_eq!(fixture.droplet_shift_beyond, DROPLET_SHIFT_BEYOND, "dropletShiftBeyond");
        assert_eq!(fixture.droplet_shift_x, DROPLET_SHIFT_X, "dropletShiftX");
        assert_eq!(fixture.droplet_shift_y, DROPLET_SHIFT_Y, "dropletShiftY");
        // «Капля»: фильм берёт картинку из тех же точек, что показ (`glFlat.ts::dropletField`).
        let reach = (960.0f32 * 960.0 + 540.0 * 540.0).sqrt();
        for [t, x, y, old_x, old_y, new_x, new_y] in fixture.droplet_probes.iter().copied() {
            let (dx, dy) = (x - 960.0, y - 540.0);
            let sample = DropletLut::build(reach, t).sample(dx * dx + dy * dy);
            let ball = DropletBall::new(t, reach).at(dx, dy, (dx * dx + dy * dy).sqrt());
            let [su, sv] = droplet_source(&sample, x, y, dx, dy, 1920.0, 1080.0, eval_table(DROPLET_NO_PULL, t), ball.as_ref());
            for (got, want, what) in [(su, old_x, "старый x"), (sv, old_y, "старый y"), (x, new_x, "новый x"), (y, new_y, "новый y")] {
                assert!((got - want).abs() < 0.3, "dropletProbes t={t} ({x}, {y}) {what}: {got} против {want}");
            }
        }
        // Ранние кольца и чёрный серп «Капли» (K101 на 5–20 %): те же таблицы и та же тень, что у показа.
        let (at, r, speed) = DROPLET_EARLY_R1;
        assert_eq!(fixture.droplet_early_r1, [at, r, speed], "dropletEarlyR1");
        assert_table2_eq(DROPLET_EARLY_GAP, &fixture.droplet_early_gap, "DROPLET_EARLY_GAP");
        assert_table2_eq(DROPLET_EARLY_MIX, &fixture.droplet_early_mix, "DROPLET_EARLY_MIX");
        assert_eq!(fixture.droplet_early_ring, DROPLET_EARLY_RING, "dropletEarlyRing");
        assert_eq!(fixture.droplet_early_line, DROPLET_EARLY_LINE, "dropletEarlyLine");
        assert_table2_eq(DROPLET_CRESCENT_OUTER, &fixture.droplet_crescent_outer, "DROPLET_CRESCENT_OUTER");
        assert_eq!(fixture.droplet_crescent_width, DROPLET_CRESCENT_WIDTH, "dropletCrescentWidth");
        assert_table2_eq(DROPLET_CRESCENT_MIX, &fixture.droplet_crescent_mix, "DROPLET_CRESCENT_MIX");
        // Ореол и шар «Капли» (K101 на 0–12 % и 12–28 %).
        assert_table2_eq(DROPLET_HALO_R, &fixture.droplet_halo_r, "DROPLET_HALO_R");
        assert_table2_eq(DROPLET_HALO_DARK, &fixture.droplet_halo_dark, "DROPLET_HALO_DARK");
        assert_table2_eq(DROPLET_HALO_WIDTH, &fixture.droplet_halo_width, "DROPLET_HALO_WIDTH");
        assert_table2_eq(DROPLET_ARC_IN, &fixture.droplet_arc_in, "DROPLET_ARC_IN");
        assert_table2_eq(DROPLET_ARC_OUT, &fixture.droplet_arc_out, "DROPLET_ARC_OUT");
        assert_table2_eq(DROPLET_ARC_END, &fixture.droplet_arc_end, "DROPLET_ARC_END");
        assert_table2_eq(DROPLET_ARC_MIX, &fixture.droplet_arc_mix, "DROPLET_ARC_MIX");
        assert_eq!(fixture.droplet_arc_fade, DROPLET_ARC_FADE, "dropletArcFade");
        assert_table2_eq(DROPLET_NEW_DIM_MIX, &fixture.droplet_new_dim_mix, "DROPLET_NEW_DIM_MIX");
        assert_eq!(fixture.droplet_new_dim_core, DROPLET_NEW_DIM_CORE, "dropletNewDimCore");
        assert_eq!(fixture.droplet_new_dim_light, DROPLET_NEW_DIM_LIGHT, "dropletNewDimLight");
        for [t, x, y, want] in fixture.droplet_new_share_probes.iter().copied() {
            let (dx, dy) = (x - 960.0, y - 540.0);
            let dist = (dx * dx + dy * dy).sqrt();
            let share = droplet_new_share(t, eval_table(DROPLET_NEW_DIM_MIX, t), dist / reach, if dist >= 1e-4 { -dy / dist } else { 1.0 });
            assert!((share - want).abs() < 1e-4, "dropletNewShareProbes t={t} ({x}, {y}): {share} против {want}");
        }
        assert_table2_eq(DROPLET_BALL_R, &fixture.droplet_ball_r, "DROPLET_BALL_R");
        assert_table2_eq(DROPLET_BALL_A, &fixture.droplet_ball_a, "DROPLET_BALL_A");
        assert_table2_eq(DROPLET_BALL_B, &fixture.droplet_ball_b, "DROPLET_BALL_B");
        assert_table2_eq(DROPLET_BALL_MIX, &fixture.droplet_ball_mix, "DROPLET_BALL_MIX");
        assert_eq!(fixture.droplet_ball_squash_y, DROPLET_BALL_SQUASH_Y, "dropletBallSquashY");
        assert_eq!(fixture.droplet_ball_oval, DROPLET_BALL_OVAL, "dropletBallOval");
        assert_eq!(fixture.droplet_ball_edge, DROPLET_BALL_EDGE, "dropletBallEdge");
        assert_table2_eq(DROPLET_BALL_GLOW, &fixture.droplet_ball_glow, "DROPLET_BALL_GLOW");
        assert_table2_eq(DROPLET_BALL_TOP, &fixture.droplet_ball_top, "DROPLET_BALL_TOP");
        for [t, x, y, want_shade, want_white] in fixture.droplet_shade_probes.iter().copied() {
            let (dx, dy) = (x - 960.0, y - 540.0);
            let dist = (dx * dx + dy * dy).sqrt();
            let sample = DropletLut::build(reach, t).sample(dx * dx + dy * dy);
            let light = DropletLight {
                up: eval_table(DROPLET_UP, t),
                outer_power: eval_table(DROPLET_OUTER_SLOPE_POWER, t),
                glint_top: eval_table(DROPLET_GLINT, t),
                glint_down: eval_table(DROPLET_GLINT_DOWN, t),
            };
            let early = DropletEarly::new(t);
            let ball = DropletBall::new(t, reach);
            let near = early.active() && dist < early.extent() * reach;
            let under = (1.0 - t).max(1e-3);
            let (mut shade, mut white) = droplet_shade_white(&sample, dy, dist, under, &light, &early, &ball, near, reach);
            if let Some(b) = ball.at(dx, dy, dist) {
                shade += ((b.shade / under).min(1.0) - shade) * b.mix;
                white += (b.white - white) * b.mix;
            }
            assert!((shade - want_shade).abs() < 0.03, "dropletShadeProbes t={t} ({x}, {y}) тень: {shade} против {want_shade}");
            assert!((white - want_white).abs() < 0.03, "dropletShadeProbes t={t} ({x}, {y}) блик: {white} против {want_white}");
        }
        assert_table2_eq(GRID_SCALE, &fixture.grid_scale, "GRID_SCALE");
        assert_table2_eq(GRID_SHIFT, &fixture.grid_shift, "GRID_SHIFT");
        assert!((GRID_SEAM - fixture.grid_seam).abs() < 1e-5, "GRID_SEAM mismatch");
        assert_table3_eq(DOORS_SWING, &fixture.doors_swing, "DOORS_SWING");
        assert_table3_eq(DOORS_INCOMING, &fixture.doors_incoming, "DOORS_INCOMING");
        assert_table3_eq(CLOTHESLINE_OUT, &fixture.clothesline_out_keynote, "CLOTHESLINE_OUT");
        assert_table3_eq(CLOTHESLINE_IN, &fixture.clothesline_in_keynote, "CLOTHESLINE_IN");
        assert_table2_eq(TWIRL_TURN, &fixture.twirl_turn, "TWIRL_TURN");
        assert_table2_eq(TWIRL_SCALE, &fixture.twirl_scale, "TWIRL_SCALE");
        assert_table2_eq(TWIRL_LIGHT, &fixture.twirl_light, "TWIRL_LIGHT");
        assert!((TWIRL_LIGHT_MIRROR - fixture.twirl_light_mirror).abs() < 1e-5, "TWIRL_LIGHT_MIRROR mismatch");
        assert_table5_eq(SWITCH_KEYNOTE, &fixture.switch_keynote, "SWITCH_KEYNOTE");

        // Проверки середины кривых при t = 0.5 (p = ease_in_out(0.5) = 0.5).
        let p = ease_in_out(0.5);
        assert!((p - 0.5).abs() < 1e-6);

        let swing_mid = eval_table(SWING_ANGLES, p);
        assert!(
            (swing_mid - fixture.midpoints_at_half.swing_deg).abs() < 1e-3,
            "Swing@0.5: {swing_mid} != {}",
            fixture.midpoints_at_half.swing_deg
        );

        let cube_lin = 90.0 * p;
        assert!(
            (cube_lin - fixture.midpoints_at_half.cube_linear_deg).abs() < 1e-4,
            "Cube linear@0.5: {cube_lin}"
        );
        let cube_bounce = eval_table(TURN_BOUNCE, p);
        assert!(
            (cube_bounce - fixture.midpoints_at_half.cube_bounce_deg).abs() < 1e-4,
            "Cube bounce@0.5: {cube_bounce}"
        );

        let tw0 = twist_angle(0.0, 0.5, Direction::Right, 3.3);
        let tw05 = twist_angle(0.5, 0.5, Direction::Right, 3.3);
        let tw1 = twist_angle(1.0, 0.5, Direction::Right, 3.3);
        assert!(
            (tw0 - fixture.midpoints_at_half.twist_tilt33_right.x0).abs() < 1e-3,
            "Twist@0.5 x=0: {tw0}"
        );
        assert!(
            (tw05 - fixture.midpoints_at_half.twist_tilt33_right.x05).abs() < 1e-3,
            "Twist@0.5 x=0.5: {tw05}"
        );
        assert!(
            (tw1 - fixture.midpoints_at_half.twist_tilt33_right.x1).abs() < 1e-3,
            "Twist@0.5 x=1: {tw1}"
        );
    }

    #[test]
    fn clothesline_non_right_directions_match_left_like_ts() {
        let (w, h) = (96, 54);
        let mut from = vec![0u8; w * h * 4];
        let mut to = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                from[i] = ((x * 2) as u8).saturating_add(20);
                from[i + 1] = 40;
                from[i + 2] = 180;
                from[i + 3] = 255;
                to[i] = 200;
                to[i + 1] = ((y * 3) as u8).saturating_add(30);
                to[i + 2] = 50;
                to[i + 3] = 255;
            }
        }
        let render = |direction| {
            let mut out = vec![0u8; w * h * 4];
            blend_extended(&from, &to, w, h, TransitionBlend::Clothesline { direction }, 0.14, &mut out);
            out
        };
        let left = render(Direction::Left);
        let right = render(Direction::Right);
        let up = render(Direction::Up);
        let down = render(Direction::Down);
        assert_eq!(up, left, "Clothesline Up должен совпадать с Left, как в effects.ts");
        assert_eq!(down, left, "Clothesline Down должен совпадать с Left, как в effects.ts");
        assert_ne!(right, left, "Clothesline Right должен идти в противоположную сторону");
    }

    #[test]
    fn blinds_120_prism_shows_both_faces_midway_and_culls_backface() {
        let (w, h) = (210usize, 105usize);
        let mut from = vec![0u8; w * h * 4];
        let mut to = vec![0u8; w * h * 4];
        for px in from.chunks_exact_mut(4) {
            px.copy_from_slice(&[220, 30, 30, 255]);
        }
        for px in to.chunks_exact_mut(4) {
            px.copy_from_slice(&[30, 80, 235, 255]);
        }
        let mut out = vec![0u8; w * h * 4];

        for direction in [Direction::Left, Direction::Down] {
            // t = 0.0: входящая грань на ±120° (|angle| >= 115°) пропущена — ни одного синего пикселя.
            blend_extended(&from, &to, w, h, TransitionBlend::Blinds { direction }, 0.0, &mut out);
            assert!(
                !out.chunks_exact(4).any(|p| p[2] > p[0] + 20),
                "Blinds {direction:?} t=0.0: обратная входящая грань не должна рисоваться"
            );

            // Середина поворота t = 0.35 (a = 66,5°): видны одновременно уходящая красная и входящая синяя грани.
            blend_extended(&from, &to, w, h, TransitionBlend::Blinds { direction }, 0.35, &mut out);
            let has_red = out.chunks_exact(4).any(|p| p[0] > 150 && p[2] < 60);
            let has_blue = out.chunks_exact(4).any(|p| p[2] > 40 && p[2] > p[0] + 20);
            assert!(has_red && has_blue, "Blinds {direction:?} t=0.35: должны быть видны обе грани");

            // Перелёт t = 0.70 (a = 142°, |a_out| >= 115°): уходящая красная грань отброшена — от неё остаются только
            // узкие фаски рёбер `BLINDS_BEVEL` (меньше 5 % кадра); видна входящая синяя грань и чёрные щели между призмами.
            blend_extended(&from, &to, w, h, TransitionBlend::Blinds { direction }, 0.70, &mut out);
            let red = out.chunks_exact(4).filter(|p| p[0] > p[2] + 20).count();
            assert!(
                red * 20 < w * h,
                "Blinds {direction:?} t=0.70: обратная уходящая грань при |угол|>=115° не должна рисоваться ({red} красных)"
            );
            assert!(
                out.chunks_exact(4).any(|p| p[2] > 150 && p[0] < 60),
                "Blinds {direction:?} t=0.70: должна быть видна входящая синяя грань"
            );
            assert!(
                out.chunks_exact(4).any(|p| p[0] < 10 && p[1] < 10 && p[2] < 10),
                "Blinds {direction:?} t=0.70: при перелёте должны быть чёрные щели"
            );
        }
    }

    #[test]
    fn blinds_bevel_draws_thin_light_edge_between_every_strip_midway() {
        // K105 на 45–55 %: между всеми планками светлые рёбра — у нас фаска на ребре старой и новой грани (край старого слайда).
        let (w, h) = (1920usize, 1080usize);
        let mut from = vec![0u8; w * h * 4];
        let mut to = vec![0u8; w * h * 4];
        for px in from.chunks_exact_mut(4) {
            px.copy_from_slice(&[220, 30, 30, 255]);
        }
        for px in to.chunks_exact_mut(4) {
            px.copy_from_slice(&[30, 80, 235, 255]);
        }
        let mut out = vec![0u8; w * h * 4];
        let red_runs = |buf: &[u8], line: Vec<usize>| -> Vec<usize> {
            let mut runs = Vec::new();
            let mut run = 0usize;
            for idx in line {
                let p = &buf[idx * 4..idx * 4 + 4];
                if p[0] > p[2] + 20 {
                    run += 1;
                } else if run > 0 {
                    runs.push(run);
                    run = 0;
                }
            }
            if run > 0 {
                runs.push(run);
            }
            runs
        };
        for direction in [Direction::Left, Direction::Down] {
            let line: Vec<usize> = match direction {
                Direction::Left => (0..w).map(|x| (h / 2) * w + x).collect(),
                _ => (0..h).map(|y| y * w + w / 2).collect(),
            };
            // t = 0.5 (115,5°): старая грань уже за ребром, видны только узкие красные фаски — по одной у каждой призмы.
            blend_extended(&from, &to, w, h, TransitionBlend::Blinds { direction }, 0.5, &mut out);
            let runs = red_runs(&out, line.clone());
            assert!(runs.len() >= 5, "Blinds {direction:?} t=0.5: фаски между планками — {runs:?}");
            assert!(runs.iter().all(|&r| r <= 6), "Blinds {direction:?} t=0.5: фаски узкие — {runs:?}");
            // В начале и в конце фасок нет: на t = 1 только новый слайд.
            blend_extended(&from, &to, w, h, TransitionBlend::Blinds { direction }, 1.0, &mut out);
            assert!(red_runs(&out, line).is_empty(), "Blinds {direction:?} t=1: без фасок");
        }
    }

    #[test]
    fn page_flip_early_tapers_out_at_corner_edge_and_becomes_full_by_42pct() {
        let (w, h) = (320usize, 180usize);
        let from = vec![255u8; w * h * 4];
        let to = vec![255u8; w * h * 4];
        let mut out = vec![0u8; w * h * 4];

        let min_row_r = |buf: &[u8], y: usize| -> u8 {
            (0..w).map(|x| buf[(y * w + x) * 4]).min().unwrap_or(255)
        };
        let min_col_r = |buf: &[u8], x: usize| -> u8 {
            (0..h).map(|y| buf[(y * w + x) * 4]).min().unwrap_or(255)
        };

        // 1. Горизонтальные направления (`Left`, `Right`): край с углом — нижняя кромка (`y = h - 3`).
        for direction in [Direction::Left, Direction::Right] {
            // t = 0.50 (≈10 % видимого хода, k = 0.246 < 0.28, early = 1):
            // у нижнего края трубка сходит на нет (`fade_in = 0`), тёмной полосы нет;
            // если убрать `fade_in`, у нижнего края рисуется полная трубка с яркостью ~100..172 (< 250).
            blend_extended(&from, &to, w, h, TransitionBlend::PageFlip { direction }, 0.50, &mut out);
            let bottom_early = min_row_r(&out, h - 3);
            assert!(
                bottom_early >= 250,
                "PageFlip {direction:?} t=0.50: у края с углом трубки быть не должно (fade_in), min_r={bottom_early}"
            );
            // Выше по загибу (y = 3/4 высоты) сама трубка видна и даёт тень.
            let mid_early = min_row_r(&out, h * 3 / 4);
            assert!(
                mid_early < 200,
                "PageFlip {direction:?} t=0.50: выше края с углом трубка должна быть видна, min_r={mid_early}"
            );

            // t = 0.70 (k = 0.425 >= 0.42, early = 0): к 42 % хода трубка у нижнего края уже полная.
            blend_extended(&from, &to, w, h, TransitionBlend::PageFlip { direction }, 0.70, &mut out);
            let bottom_full = min_row_r(&out, h - 3);
            assert!(
                bottom_full < 180,
                "PageFlip {direction:?} t=0.70: к 42 % хода трубка у края с углом должна быть полной, min_r={bottom_full}"
            );
        }

        // 2. Вертикальные направления (`Up`, `Down`): край с углом — правая кромка (`x = w - 3`).
        for direction in [Direction::Up, Direction::Down] {
            blend_extended(&from, &to, w, h, TransitionBlend::PageFlip { direction }, 0.50, &mut out);
            let right_early = min_col_r(&out, w - 3);
            assert!(
                right_early >= 250,
                "PageFlip {direction:?} t=0.50: у правого края с углом трубки быть не должно (fade_in), min_r={right_early}"
            );
            blend_extended(&from, &to, w, h, TransitionBlend::PageFlip { direction }, 0.70, &mut out);
            let right_full = min_col_r(&out, w - 3);
            assert!(
                right_full < 180,
                "PageFlip {direction:?} t=0.70: к 42 % хода трубка у правого края должна быть полной, min_r={right_full}"
            );
        }
    }

    #[test]
    fn page_flip_early_cone_is_wide_toward_bottom_like_show() {
        // 1:1 с `glFlat.test.ts` (`show-rest-j`, K105 на 10 % / t=0.50): гладкий конус, широкий книзу
        // на строках 780–900 (в масштабе 1920×1080), а не симметричное веретено.
        let (w, h) = (640usize, 360usize);
        let white = vec![255u8; w * h * 4];
        let mut out = vec![0u8; w * h * 4];
        blend_extended(&white, &white, w, h, TransitionBlend::PageFlip { direction: Direction::Left }, 0.50, &mut out);

        let tube_width_1920 = |buf: &[u8], y1080: usize| -> f32 {
            let y = y1080 * h / 1080;
            let mut min_x = None;
            let mut max_x = None;
            for x in 0..w {
                if buf[(y * w + x) * 4] < 248 {
                    min_x = Some(min_x.map_or(x, |m: usize| m.min(x)));
                    max_x = Some(max_x.map_or(x, |m: usize| m.max(x)));
                }
            }
            match (min_x, max_x) {
                (Some(a), Some(b)) => (b - a) as f32 * (1920.0 / w as f32),
                _ => 0.0,
            }
        };

        let w540 = tube_width_1920(&out, 540);
        let w660 = tube_width_1920(&out, 660);
        let w780 = tube_width_1920(&out, 780);
        let w900 = tube_width_1920(&out, 900);
        // Пороги мягче vitest (<25, <110, >180 по сырым вершинам сетки 1920 px): здесь измеряется растр 640×360
        // (шаг 1 px = 3 px на 1920), и маска `r < 248` не захватывает самый светлый передний гребень (`shade < 0.03`).
        assert!(
            w540 < 40.0 && w660 < 120.0,
            "PageFlip Left t=0.50: у вершины конус должен быть узким (w540={w540:.1}, w660={w660:.1})"
        );
        assert!(
            w780 > 150.0 && w900 > w660 * 1.35,
            "PageFlip Left t=0.50: книзу конус должен быть заметно шире, чем на 660 (w660={w660:.1}, w780={w780:.1}, w900={w900:.1})"
        );

        // На t=0.55 у основания (y=840) конус широкий (K105 ≈282 px; раньше без откидывания было ≈130 px).
        blend_extended(&white, &white, w, h, TransitionBlend::PageFlip { direction: Direction::Left }, 0.55, &mut out);
        let w840_55 = tube_width_1920(&out, 840);
        assert!(
            w840_55 > 190.0,
            "PageFlip Left t=0.55: у основания конус должен быть широким (w840_55={w840_55:.1})"
        );
    }

    #[test]
    fn confetti_tiles_cached_in_once_lock() {
        let a = confetti_tiles();
        let b = confetti_tiles();
        assert_eq!(a.len(), CONFETTI_COLS * CONFETTI_ROWS);
        assert!(std::ptr::eq(a.as_ptr(), b.as_ptr()));
    }

    #[test]
    fn confetti_late_pieces_shrink_slower_and_brighten_like_show() {
        let cw = 1920.0f32 / CONFETTI_COLS as f32;
        let stats = |t: f32| -> (f32, f32) {
            let mut count = 0usize;
            let mut sum_area = 0.0f32;
            let mut sum_bright = 0.0f32;
            for tile in confetti_tiles() {
                if tile.keep >= CONFETTI_KEEP {
                    continue;
                }
                let u = ((t - tile.delay) * tile.inv_life).clamp(0.0, 1.0);
                if u >= 0.99 {
                    continue;
                }
                let scale = confetti_piece_scale(u);
                let flip_cos = (tile.flip_phase + tile.flip_vel * u).cos().abs();
                let hw = (CONFETTI_LONG * cw * scale).max(0.55);
                let hh = (CONFETTI_THIN * cw * scale * flip_cos.max(0.25)).max(0.45);
                sum_area += 4.0 * hw * hh;
                sum_bright += confetti_piece_bright(flip_cos, tile.tone, u);
                count += 1;
            }
            assert!(count > 100, "ожидались живые кусочки конфетти на t={t}");
            (sum_area / count as f32, sum_bright / count as f32)
        };

        let (area_40, bright_40) = stats(0.40);
        let (area_80, bright_80) = stats(0.80);
        let live_count = |t: f32| -> usize {
            confetti_tiles()
                .iter()
                .filter(|tile| tile.keep < CONFETTI_KEEP && ((t - tile.delay) * tile.inv_life).clamp(0.0, 1.0) < 0.99)
                .count()
        };
        let live_ratio_85 = live_count(0.85) as f32 / live_count(0.40) as f32;
        assert!(
            live_ratio_85 > 0.85,
            "Confetti: на 85 % большинство кусочков ещё должны быть живы как в K101 (live_ratio_85={live_ratio_85:.3})"
        );
        let ratio = area_80 / area_40;
        // 1:1 с `glFlat.test.ts` (`show-rest-j`): при прежнем линейном `1 - 0.4*u` отношение < 0.72, а светлота < 0.50.
        assert!(
            ratio > 0.75 && ratio < 0.95,
            "Confetti: на 80 % кусочки должны мельчать медленнее (ratio={ratio:.3}, area40={area_40:.2}, area80={area_80:.2})"
        );
        assert!(
            bright_80 > 0.53 && bright_80 > bright_40 + 0.08,
            "Confetti: на 80 % кусочки должны быть светлее как в показе (bright40={bright_40:.3}, bright80={bright_80:.3})"
        );

        // Форма на 70 % (K101, пара R): осколки крупные и квадратнее (площадь ~138 px², медиана short/long ~0,50,
        // а не тонкие иглы 0,25 при 0 % >= 0,45), при этом кувыркающиеся ребром (< 0,25) сохраняются.
        let mut aspects70 = Vec::new();
        let mut area70_sum = 0.0f32;
        for tile in confetti_tiles() {
            if tile.keep >= CONFETTI_KEEP {
                continue;
            }
            let u = ((0.70 - tile.delay) * tile.inv_life).clamp(0.0, 1.0);
            if u >= 0.99 {
                continue;
            }
            let scale = confetti_piece_scale(u);
            let flip_cos = (tile.flip_phase + tile.flip_vel * u).cos().abs();
            let hw = (CONFETTI_LONG * cw * scale).max(0.55);
            let hh = (CONFETTI_THIN * cw * scale * flip_cos.max(0.25)).max(0.45);
            aspects70.push(hh / hw);
            area70_sum += 4.0 * hw * hh;
        }
        aspects70.sort_by(|a, b| a.total_cmp(b));
        let med_aspect = aspects70[aspects70.len() / 2];
        let chunky = aspects70.iter().filter(|&&a| a >= 0.45).count() as f32 / aspects70.len() as f32;
        let edge_on = aspects70.iter().filter(|&&a| a < 0.25).count() as f32 / aspects70.len() as f32;
        let mean_area70 = area70_sum / aspects70.len() as f32;
        assert!(
            med_aspect > 0.42 && med_aspect < 0.65 && chunky > 0.45 && edge_on > 0.10 && mean_area70 > 115.0,
            "Confetti t=0.70: форма должна быть крупнее и квадратнее как у K101 (med_aspect={med_aspect:.2}, chunky={chunky:.2}, edge_on={edge_on:.2}, mean_area={mean_area70:.1})"
        );

        // Живой рендер на белых слайдах: к 80 % конфетти ещё заметно, но светлее/мягче, чем на 40 %.
        let (w, h) = (320usize, 180usize);
        let white = vec![255u8; w * h * 4];
        let mut out40 = vec![0u8; w * h * 4];
        let mut out80 = vec![0u8; w * h * 4];
        blend_extended(&white, &white, w, h, TransitionBlend::Confetti { gravity: false }, 0.40, &mut out40);
        blend_extended(&white, &white, w, h, TransitionBlend::Confetti { gravity: false }, 0.80, &mut out80);
        let dark_sum = |buf: &[u8]| -> u64 {
            buf.chunks_exact(4).map(|p| (255 - p[0]) as u64).sum()
        };
        let d40 = dark_sum(&out40);
        let d80 = dark_sum(&out80);
        assert!(d80 > 0 && d40 > d80, "Confetti: затенение на 40 % ({d40}) должно быть выше, чем на 80 % ({d80}) > 0");
    }

    #[test]
    fn confetti_dark_tile_leaves_no_pitch_black_crumbs_at_mid_and_late() {
        // Белый слайд с чёрной центральной плиткой (как в паре K101): на 0,40–0,70 вокруг плитки
        // не должно быть угольно-чёрных крошек (R: у Keynote на 0,70 min >= 153, на 0,40 без чёрных точек).
        let (w, h) = (320usize, 180usize);
        let mut slide = vec![255u8; w * h * 4];
        let (bx0, bx1, by0, by1) = (w / 2 - 16, w / 2 + 16, h / 2 - 16, h / 2 + 16);
        for y in by0..by1 {
            for x in bx0..bx1 {
                let i = (y * w + x) * 4;
                slide[i] = 0;
                slide[i + 1] = 0;
                slide[i + 2] = 0;
            }
        }
        let mut out = vec![0u8; w * h * 4];

        let ring_stats = |buf: &[u8]| -> (u8, usize) {
            let mut min_r = 255u8;
            let mut pitch_black = 0usize;
            for y in (by0 - 36)..(by1 + 36) {
                for x in (bx0 - 36)..(bx1 + 36) {
                    // Пропускаем саму центральную плитку и узкий 4 px запас вокруг неё.
                    if x >= bx0 - 4 && x < bx1 + 4 && y >= by0 - 4 && y < by1 + 4 {
                        continue;
                    }
                    let r = buf[(y * w + x) * 4];
                    min_r = min_r.min(r);
                    if r < 60 {
                        pitch_black += 1;
                    }
                }
            }
            (min_r, pitch_black)
        };

        blend_extended(&slide, &slide, w, h, TransitionBlend::Confetti { gravity: false }, 0.40, &mut out);
        let (min40, black40) = ring_stats(&out);
        assert_eq!(
            black40, 0,
            "Confetti t=0.40: вокруг чёрной плитки не должно быть угольно-чёрных крошек (<60), найдено {black40}, min_r={min40}"
        );

        blend_extended(&slide, &slide, w, h, TransitionBlend::Confetti { gravity: false }, 0.70, &mut out);
        let (min70, black70) = ring_stats(&out);
        assert!(
            min70 >= 140 && black70 == 0,
            "Confetti t=0.70: вокруг чёрной плитки крошки должны светлеть как в Keynote (min_r={min70}, black={black70})"
        );

        // Внутри самой чёрной плитки на 0,70 не должно быть яркой «мохнатости» от пересветлённых чёрных осколков.
        let mut inside_sum = 0u64;
        let mut inside_count = 0u64;
        for y in by0..by1 {
            for x in bx0..bx1 {
                inside_sum += out[(y * w + x) * 4] as u64;
                inside_count += 1;
            }
        }
        let inside_mean = inside_sum as f32 / inside_count as f32;
        assert!(
            inside_mean < 12.0,
            "Confetti t=0.70: чёрная плитка не должна зарастать светлой мохнатостью (inside_mean={inside_mean:.2})"
        );
    }

    /// Эталонный попиксельный расчёт «Капли» (1:1 `glFlat.ts::dropletScene`) через `sqrt`/`sin_cos`
    /// для проверки точности таблицы `DropletLut`.
    fn render_droplet_reference(from: &[u8], to: &[u8], w: usize, h: usize, t: f32, out: &mut [u8]) {
        let wf = w as f32;
        let hf = h as f32;
        let cx = wf * 0.5;
        let cy = hf * 0.5;
        let reach = (cx * cx + cy * cy).sqrt().max(1.0);
        let lead = eval_table(DROPLET_LEAD, t) * reach;
        let step = eval_table(DROPLET_STEP, t) * reach;
        let tail = (eval_table(DROPLET_TAIL, t) + DROPLET_TAIL_GROW * ((t - DROPLET_TAIL_GROW_FROM) / 0.15).clamp(0.0, 1.0)) * step;
        let depth = eval_table(DROPLET_DEPTH, t);
        let round = eval_table(DROPLET_ROUND, t);
        let core = eval_table(DROPLET_CORE, t);
        let inner_fade = ((t - 0.3) / 0.25).clamp(0.0, 1.0);
        let up = eval_table(DROPLET_UP, t);
        let lens = eval_table(DROPLET_LENS, t);
        let amp = eval_table(DROPLET_AMP, t) * reach;
        let (glint_top, glint_down) = (eval_table(DROPLET_GLINT, t), eval_table(DROPLET_GLINT_DOWN, t));
        let wave_end = tail + DROPLET_SHIFT_BEYOND * step;
        let under = (1.0 - t).max(1e-3);
        let early = DropletEarly::new(t);
        let ball = DropletBall::new(t, reach);
        let no_pull = eval_table(DROPLET_NO_PULL, t);

        for y in 0..h {
            let dy = y as f32 + 0.5 - cy;
            let row = y * w * 4;
            for x in 0..w {
                let dx = x as f32 + 0.5 - cx;
                let dist = (dx * dx + dy * dy).sqrt();
                let out_d = dist - lead;
                let idx = row + x * 4;
                let (mut shift, mut lens_shift, mut shade, mut white) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                if dist >= 1e-4 {
                    lens_shift = lens * dist * droplet_lens_fade(dist / lead);
                }
                if dist >= 1e-4 && out_d < wave_end {
                    let reach_out = if out_d > 0.0 { out_d / (1.0 + (0.13 * out_d) / step) } else { out_d };
                    let cos_p = ((2.0 * PI * reach_out) / step).cos();
                    let wenv = if out_d <= 0.0 { 1.0 } else { 1.0 - out_d / wave_end };
                    let centre = (dist / (DROPLET_SHIFT_CORE * reach)).clamp(0.0, 1.0);
                    shift = -amp * wenv * cos_p * centre * centre * (3.0 - 2.0 * centre);
                    if depth > 0.0 && out_d < tail {
                        let fade = if out_d > 0.0 { 1.0 - out_d / tail } else { 1.0 };
                        let env = fade * (1.0 - (1.0 - (dist / (0.12 * reach)).clamp(0.0, 1.0)) * inner_fade);
                        let to_light = -dy / dist;
                        let facing = if to_light >= 0.0 { cos_p } else { -cos_p };
                        // Эталон без таблицы: степень склона прямо через powf (0,5 внутри фронта, снаружи по таблице, плавно на 0,1 шага).
                        let outside = (out_d / (0.1 * step)).clamp(0.0, 1.0);
                        let a = facing.abs();
                        let inner = a.powf(0.5);
                        let s = (inner + (a.powf(eval_table(DROPLET_OUTER_SLOPE_POWER, t)) - inner) * outside) * to_light.abs();
                        let slope_shade = (if dy < 0.0 { up } else { 1.0 }) * if facing >= 0.0 { s } else { -0.5 * s };
                        let ring = if out_d > -step * 0.5 { cos_p.max(0.0).powi(2) } else { 0.0 };
                        let second = if out_d <= -step * 0.5 && out_d > -1.5 * step { cos_p.max(0.0) } else { 0.0 };
                        let wave = env * (depth * slope_shade + round * ring);
                        let cs = core * second;
                        shade = if cs > 0.0 { wave.max(cs) } else { wave };
                        if facing < 0.0 && shade <= 0.0 {
                            white = glint_top * (if dy < 0.0 { 1.0 } else { glint_down }) * -facing * to_light.abs() * env;
                        }
                    }
                }
                let shade = (shade.max(0.0) / under).min(1.0);
                let clear = ball.clearing(dist);
                let (shade, white) = (shade * (1.0 - clear), white * (1.0 - clear));
                let (shade, white) = if dist >= 1e-4 && early.active() { early.light(dist / reach, dy / dist, under, shade, white) } else { (shade, white) };
                let ball_point = ball.at(dx, dy, dist);
                let (shade, white) = match &ball_point {
                    Some(b) => (shade + ((b.shade / under).min(1.0) - shade) * b.mix, white + (b.white - white) * b.mix),
                    None => (shade, white),
                };
                let seen = shade * (1.0 - t);
                let share = droplet_new_share(t, eval_table(DROPLET_NEW_DIM_MIX, t), dist / reach, if dist >= 1e-4 { -dy / dist } else { 1.0 });
                let (ux, uy) = if dist >= 1e-4 { (dx / dist, dy / dist) } else { (0.0, 0.0) };
                let (mx, my) = (DROPLET_SHIFT_X * shift + lens_shift, DROPLET_SHIFT_Y * shift + lens_shift);
                let (mx, my) = (mx + no_pull * (-mx).max(0.0), my + no_pull * (-my).max(0.0));
                let (mut su, mut sv) = (x as f32 + 0.5 + ux * mx, y as f32 + 0.5 + uy * my);
                if let Some(b) = &ball_point {
                    su += (cx + b.sx - su) * b.mix;
                    sv += (cy + b.sy - sv) * b.mix;
                }
                let (su, sv) = (su.clamp(0.5, wf - 0.5), sv.clamp(0.5, hf - 0.5));
                let sf = sample_bilinear(from, w, h, su, sv);
                for c in 0..3 {
                    out[idx + c] = droplet_mix(sf[c], to[idx + c] as f32, share, seen, white);
                }
                out[idx + 3] = (sf[3] * (1.0 - share) + to[idx + 3] as f32 * share + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
    }

    #[test]
    fn droplet_lut_matches_reference_within_one_level() {
        // Проверяем большой кадр (> 65_536 px: все ступени таблицы + несколько потоков),
        // миниатюру 160×90 (один поток) и совсем мелкий кадр 48×27 (одна ступень, один поток),
        // включая края перехода t=0.02 и t=0.95.
        for &(w, h) in &[(640usize, 360usize), (160, 90), (48, 27)] {
            let mut from = vec![0u8; w * h * 4];
            let mut to = vec![0u8; w * h * 4];
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) * 4;
                    let border = x > w / 5 && x < w * 4 / 5 && y > h / 3 && y < h * 2 / 3;
                    from[i] = if border { 220 } else { 180 };
                    from[i + 1] = if border { 220 } else { 30 };
                    from[i + 2] = if border { 220 } else { 116 };
                    from[i + 3] = 255;
                    to[i] = if border { 240 } else { 42 };
                    to[i + 1] = if border { 240 } else { 70 };
                    to[i + 2] = if border { 240 } else { 140 };
                    to[i + 3] = 255;
                }
            }
            let mut fast = vec![0u8; w * h * 4];
            let mut ref_buf = vec![0u8; w * h * 4];
            for &t in &[0.02f32, 0.05, 0.15, 0.2, 0.27, 0.35, 0.55, 0.75, 0.95] {
                render_droplet(&from, &to, w, h, t, &mut fast);
                render_droplet_reference(&from, &to, w, h, t, &mut ref_buf);
                let max_diff = fast
                    .iter()
                    .zip(ref_buf.iter())
                    .map(|(&a, &b)| a.abs_diff(b))
                    .max()
                    .unwrap_or(0);
                assert!(max_diff <= 1, "Droplet LUT diff at {w}x{h} t={t} is {max_diff} (> 1)");
            }
        }
    }

    #[test]
    fn droplet_shade_covers_both_slides_and_new_is_weak_above_centre() {
        // 1:1 с `glFlat.test.ts` (K101 и шахматка K): тень ложится на весь кадр — под чёрным серпом белый и чёрный новый
        // слайд почти неразличимы; над серединой на 4–12 % новый слайд вчетверо слабее t.
        let (w, h) = (640usize, 360usize);
        let white = vec![255u8; w * h * 4];
        let mut black = vec![255u8; w * h * 4];
        for px in black.chunks_mut(4) {
            px[..3].fill(0);
        }
        let (mut on_white, mut on_black) = (vec![0u8; w * h * 4], vec![0u8; w * h * 4]);
        let at = |buf: &[u8], dx: i32, dy: i32| buf[((h as i32 / 2 + dy) as usize * w + (w as i32 / 2 + dx) as usize) * 4] as i32;
        render_droplet(&white, &white, w, h, 0.117, &mut on_white);
        render_droplet(&white, &black, w, h, 0.117, &mut on_black);
        // Серп на 11,7 %: чёрный низ под серединой (≈26 px из 640).
        assert!(at(&on_white, 0, 26) < 60, "серп на белом: {}", at(&on_white, 0, 26));
        assert!((at(&on_white, 0, 26) - at(&on_black, 0, 26)).abs() <= 6, "серп: белый новый {} против чёрного {}", at(&on_white, 0, 26), at(&on_black, 0, 26));
        for &t in &[0.05f32, 0.083, 0.1] {
            render_droplet(&white, &black, w, h, t, &mut on_black);
            let top = at(&on_black, 0, -15);
            assert!(top as f32 > 255.0 * (1.0 - 0.3 * t), "t={t}: над серединой {top}");
            let far = at(&on_black, 0, -110);
            assert!((far as f32 - 255.0 * (1.0 - t)).abs() <= 2.0, "t={t}: вдали {far}");
        }
    }

    #[test]
    fn droplet_center_lens_shrinks_picture_four_times_early_like_show() {
        // 1:1 с `glFlat.test.ts`: на 6 % пиксель в 10 px правее центра (из 640) берёт картинку в 4 раза дальше, на 25 % — почти на месте.
        let (w, h) = (640usize, 360usize);
        let mut ramp = vec![255u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                ramp[(y * w + x) * 4] = (x * 255 / (w - 1)) as u8;
            }
        }
        let mut out = vec![0u8; w * h * 4];
        let sampled_x = |out: &[u8]| {
            let i = ((h / 2) * w + w / 2 + 10) * 4;
            // Тень делит красный и зелёный одинаково: их отношение — координата выборки.
            out[i] as f32 / out[i + 1].max(1) as f32 * (w - 1) as f32 - (w / 2) as f32
        };
        // Новый слайд чёрный: линза только у старого, новый лишь гасит его (вдали от середины — ровно по кадру).
        let black = vec![0u8; w * h * 4];
        render_droplet(&ramp, &black, w, h, 0.06, &mut out);
        let early = sampled_x(&out);
        assert!((36.0..48.0).contains(&early), "на 6 %: выборка {early} px от центра, ждём ≈40");
        render_droplet(&ramp, &black, w, h, 0.25, &mut out);
        let late = sampled_x(&out);
        assert!((0.0..20.0).contains(&late), "на 25 %: выборка {late} px от центра, ждём ≈10 и обычный сдвиг волны");
    }

    #[test]
    fn droplet_ripple_down_ends_where_k101_does_like_show() {
        // 1:1 с `glFlat.test.ts`: на 20/30/40/50 % край ряби вниз от центра 207/281/337/396 px из 1920 (−40…+30).
        let (w, h) = (640usize, 360usize);
        let white = vec![255u8; w * h * 4];
        let mut out = vec![0u8; w * h * 4];
        for (t, k) in [(0.2f32, 207), (0.3, 281), (0.4, 337), (0.5, 396)] {
            render_droplet(&white, &white, w, h, t, &mut out);
            // Затенение больше 0,08 — пиксель темнее 235.
            let last = (0..h / 2)
                .filter(|i| out[((h / 2 + i) * w + w / 2) * 4] < 235)
                .max()
                .unwrap_or(0) as i32
                * 3;
            assert!(last > k - 40 && last < k + 30, "на {t}: край {last} px из 1920, у K101 {k}");
        }
    }

    #[test]
    fn droplet_ring_fades_to_sides_like_cosine_like_show() {
        // 1:1 с `glFlat.test.ts`: к бокам кольцо бледнеет как косинус угла (K101: на 65° ≈0,44, на 82° ≈0,16 от низа).
        let (w, h) = (640usize, 360usize);
        let white = vec![255u8; w * h * 4];
        let mut out = vec![0u8; w * h * 4];
        let darkest = |out: &[u8], deg: f32| {
            let a = deg.to_radians();
            (40..=133)
                .map(|r| {
                    let x = (w as f32 / 2.0 - r as f32 * a.sin()) as usize;
                    let y = (h as f32 / 2.0 + r as f32 * a.cos()) as usize;
                    255 - out[(y * w + x) * 4] as i32
                })
                .max()
                .unwrap() as f32
        };
        for t in [0.4f32, 0.5] {
            render_droplet(&white, &white, w, h, t, &mut out);
            let down = darkest(&out, 0.0);
            let (side65, side82) = (darkest(&out, 65.0) / down, darkest(&out, 82.0) / down);
            assert!(side65 > 0.3 && side65 < 0.58, "на {t}: 65° — {side65} от низа, ждём ≈0,44");
            assert!(side82 < 0.25, "на {t}: 82° — {side82} от низа, ждём ≈0,16");
        }
    }

    #[test]
    fn droplet_nothing_below_front_until_40_percent_like_show() {
        // 1:1 с `glFlat.test.ts`: бледная рябь вниз кончается на 20 % у ≈210, на 30 % у ≈285 px из 1920;
        // порог тот же — на белом пиксель темнее 250 из 255 (затенение больше 5/255).
        let (w, h) = (640usize, 360usize);
        let white = vec![255u8; w * h * 4];
        let mut out = vec![0u8; w * h * 4];
        let px = |out: &[u8], x: usize, y: usize| out[(y * w + x) * 4] as i32;
        for (t, k) in [(0.2f32, 209), (0.3, 285)] {
            render_droplet(&white, &white, w, h, t, &mut out);
            let last = (0..h / 2).filter(|&i| px(&out, w / 2, h / 2 + i) < 250).max().unwrap_or(0) as i32 * 3;
            assert!(last > k - 50 && last < k + 30, "на {t}: рябь вниз до {last} px из 1920, у K101 {k}");
        }
    }

    #[test]
    fn droplet_upper_rings_lighter_until_35_percent_like_show() {
        // 1:1 с `glFlat.test.ts` («кадры J»): на 20 % верхнее кольцо светлее нижнего, на 50 % — такое же.
        let (w, h) = (640usize, 360usize);
        let white = vec![255u8; w * h * 4];
        let mut out = vec![0u8; w * h * 4];
        let darkest = |out: &[u8], up: bool| {
            (44..180)
                .map(|i| {
                    let y = if up { h / 2 - i } else { h / 2 + i - 1 };
                    255 - out[(y * w + w / 2) * 4] as i32
                })
                .max()
                .unwrap()
        };
        render_droplet(&white, &white, w, h, 0.2, &mut out);
        let (top, low) = (darkest(&out, true), darkest(&out, false));
        assert!((top as f32) < 0.92 * low as f32, "на 20 %: сверху {top}, снизу {low}");
        render_droplet(&white, &white, w, h, 0.5, &mut out);
        let (top, low) = (darkest(&out, true), darkest(&out, false));
        assert!((top as f32) > 0.85 * low as f32, "на 50 %: сверху {top}, снизу {low}");
    }

    #[test]
    fn droplet_new_slide_fades_in_linearly_unshifted_like_show() {
        // 1:1 с `glFlat.test.ts` (шахматка K): за волной новый слайд просто проступает с долей t, без сдвига и тени.
        let (w, h) = (640usize, 360usize);
        let black = vec![0u8; w * h * 4];
        let mut ramp = vec![255u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                ramp[(y * w + x) * 4] = (x * 255 / (w - 1)) as u8;
            }
        }
        let mut out = vec![0u8; w * h * 4];
        for t in [0.06f32, 0.3, 0.5] {
            render_droplet(&black, &ramp, w, h, t, &mut out);
            for &(x, y) in &[(5usize, 5usize), (600, 20), (630, 350), (40, 300)] {
                let i = (y * w + x) * 4;
                let want = ramp[i] as f32 * t;
                assert!((out[i] as f32 - want).abs() <= 1.0, "на {t}: ({x},{y}) {} вместо {want}", out[i]);
            }
        }
    }

    #[test]
    fn droplet_old_slide_refracts_toward_centre_at_lead_ring_like_show() {
        // 1:1 с `glFlat.test.ts` (шахматка K): на 50 % у ведущего кольца старый слайд берётся ближе к центру
        // на ≈0,039 полудиагонали, по вертикали ×0,675 (≈9,5 px из 640). Красный — строка картинки, зелёный — 255, синий — 0:
        // синий показывает белый блик, а тень делит красный и зелёный одинаково.
        let (w, h) = (640usize, 360usize);
        let black = vec![0u8; w * h * 4];
        let mut rows = vec![255u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                rows[(y * w + x) * 4] = (y * 255 / (h - 1)) as u8;
                rows[(y * w + x) * 4 + 2] = 0;
            }
        }
        let mut out = vec![0u8; w * h * 4];
        render_droplet(&rows, &black, w, h, 0.5, &mut out);
        let reach = ((w * w + h * h) as f32).sqrt() / 2.0;
        let y = (h as f32 / 2.0 + 0.418 * reach) as usize;
        let i = (y * w + w / 2) * 4;
        let (r, g, b) = (out[i] as f32, out[i + 1] as f32, out[i + 2] as f32);
        let sampled = (r - b) / (g - b).max(1.0) * (h - 1) as f32;
        let shift = sampled - y as f32;
        assert!((-11.5..-7.5).contains(&shift), "сдвиг {shift} px (к центру — вверх), ждём ≈−9,5");
    }

    #[test]
    #[ignore = "ручной замер скорости 1080p × 150 кадров (--release -- --ignored --nocapture)"]
    fn bench_1080p_150_frames_confetti_droplet_page_flip() {
        let (w, h) = (1920, 1080);
        let mut from = vec![0u8; w * h * 4];
        let mut to = vec![0u8; w * h * 4];
        for (i, px) in from.chunks_exact_mut(4).enumerate() {
            px[0] = (i & 255) as u8;
            px[1] = 120;
            px[2] = 60;
            px[3] = 255;
        }
        for (i, px) in to.chunks_exact_mut(4).enumerate() {
            px[0] = 60;
            px[1] = 90;
            px[2] = (i & 255) as u8;
            px[3] = 255;
        }
        let mut out = vec![0u8; w * h * 4];

        // Раздельный замер Confetti: перерисовка фона `to` vs частицы vs целиком.
        let t0 = std::time::Instant::now();
        for frame in 0..150 {
            let t = frame as f32 / 149.0;
            if t > 1e-4 && t < 0.9999 {
                render_confetti_bg(&to, w, h, t, &mut out);
            }
        }
        let bg_ms = t0.elapsed().as_secs_f64() * 1000.0;
        eprintln!("BENCH 1080p x150 Confetti to_bg: total={bg_ms:.1} ms ({:.2} ms/frame)", bg_ms / 150.0);

        let t1 = std::time::Instant::now();
        for frame in 0..150 {
            let t = frame as f32 / 149.0;
            if t > 1e-4 && t < 0.9999 {
                render_confetti_tiles(&from, w, h, true, t, &mut out);
            }
        }
        let tiles_ms = t1.elapsed().as_secs_f64() * 1000.0;
        eprintln!("BENCH 1080p x150 Confetti tiles: total={tiles_ms:.1} ms ({:.2} ms/frame)", tiles_ms / 150.0);

        let cases: &[(&str, TransitionBlend)] = &[
            ("Confetti(gravity=true)", TransitionBlend::Confetti { gravity: true }),
            ("Droplet", TransitionBlend::Droplet),
            ("PageFlip(Left)", TransitionBlend::PageFlip { direction: Direction::Left }),
        ];
        for &(name, effect) in cases {
            let start = std::time::Instant::now();
            for frame in 0..150 {
                let t = frame as f32 / 149.0;
                blend_extended(&from, &to, w, h, effect, t, &mut out);
            }
            let total_ms = start.elapsed().as_secs_f64() * 1000.0;
            eprintln!("BENCH 1080p x150 {name}: total={total_ms:.1} ms ({:.2} ms/frame)", total_ms / 150.0);
        }
    }

    #[test]
    fn grid_renders_wall_of_cells_with_black_seams_matching_k101() {
        // Белые слайды с ярким маркером в центре: красный на `from`, синий на `to`.
        let (w, h) = (320usize, 180usize);
        let make_slide = |mark: [u8; 3]| -> Vec<u8> {
            let mut buf = vec![255u8; w * h * 4];
            for y in (h / 2 - 20)..(h / 2 + 20) {
                for x in (w / 2 - 20)..(w / 2 + 20) {
                    let i = (y * w + x) * 4;
                    buf[i] = mark[0];
                    buf[i + 1] = mark[1];
                    buf[i + 2] = mark[2];
                }
            }
            buf
        };
        let from = make_slide([230, 30, 30]);
        let to = make_slide([30, 60, 230]);
        let mut out = vec![0u8; w * h * 4];
        let px = |buf: &[u8], x: usize, y: usize| -> [u8; 3] {
            let i = (y * w + x) * 4;
            [buf[i], buf[i + 1], buf[i + 2]]
        };

        // 1) Крайние точки t = 0 и t = 1 чистые.
        let white = [255, 255, 255];
        blend_extended(&from, &to, w, h, TransitionBlend::Grid { direction: Direction::Right, bg: white }, 0.0, &mut out);
        assert_eq!(out, from, "Grid t=0.0 должен совпадать с from");
        blend_extended(&from, &to, w, h, TransitionBlend::Grid { direction: Direction::Right, bg: white }, 1.0, &mut out);
        assert_eq!(out, to, "Grid t=1.0 должен совпадать с to");

        // 2) t = 0.32 (K101: камера на 0.669, сдвиг k=0): центр красный, вокруг чёрная рамка шва и белые пустые клетки 3×3!
        blend_extended(&from, &to, w, h, TransitionBlend::Grid { direction: Direction::Right, bg: white }, 0.32, &mut out);
        let c = px(&out, w / 2, h / 2);
        assert!(c[0] > 200 && c[2] < 60, "Grid@0.32 центр должен быть красным (from): {c:?}");
        // Швы вокруг центральной клетки (ширина клетки = 0.669*320 ≈ 214, высота = 0.669*180 ≈ 120, шов ≈ 8.5×4.8 px).
        let seam_l = px(&out, 49, h / 2);
        let seam_r = px(&out, 271, h / 2);
        let seam_t = px(&out, w / 2, 28);
        let seam_b = px(&out, w / 2, 152);
        assert!(seam_l[0] < 25 && seam_r[0] < 25 && seam_t[0] < 25 && seam_b[0] < 25,
            "Grid@0.32 должны быть чёрные швы вокруг центральной клетки: L={seam_l:?} R={seam_r:?} T={seam_t:?} B={seam_b:?}");
        // Пустые клетки стены за швами — белые (фон старого слайда), а НЕ чёрная пустота!
        for (name, (x, y)) in [("left_cell", (15, h / 2)), ("right_cell", (305, h / 2)), ("top_cell", (w / 2, 8)), ("bottom_cell", (w / 2, 172)), ("corner_cell", (15, 8))] {
            let p = px(&out, x, y);
            assert!(p[0] > 235 && p[1] > 235 && p[2] > 235, "Grid@0.32 пустая клетка {name} должна быть белой, не чёрной: {p:?}");
        }

        // 3) t = 0.495 (K101: k=0.5, s=0.669, Direction::Right): по центру x=w/2 чёрный вертикальный шов,
        // слева новый синий слайд `to`, справа старый красный `from`, сверху/снизу пустые белые клетки со швом посередине.
        blend_extended(&from, &to, w, h, TransitionBlend::Grid { direction: Direction::Right, bg: white }, 0.495, &mut out);
        let mid_seam = px(&out, w / 2, h / 2);
        let top_seam = px(&out, w / 2, 8);
        assert!(mid_seam[0] < 25 && top_seam[0] < 25, "Grid@0.495 по центру должен идти сквозной вертикальный чёрный шов: mid={mid_seam:?} top={top_seam:?}");
        let left_mark = px(&out, 49, h / 2);
        let right_mark = px(&out, 271, h / 2);
        assert!(left_mark[2] > 180 && left_mark[0] < 70, "Grid@0.495 Right: слева новый синий слайд: {left_mark:?}");
        assert!(right_mark[0] > 180 && right_mark[2] < 70, "Grid@0.495 Right: справа старый красный слайд: {right_mark:?}");
        let top_left_cell = px(&out, 80, 8);
        assert!(top_left_cell[0] > 235 && top_left_cell[1] > 235, "Grid@0.495 сверху над слайдом белая пустая клетка: {top_left_cell:?}");

        // 4) Все 4 направления на t = 0.495: шов точно по центру, `to` и `from` на нужных сторонах.
        blend_extended(&from, &to, w, h, TransitionBlend::Grid { direction: Direction::Left, bg: white }, 0.495, &mut out);
        assert!(px(&out, w / 2, h / 2)[0] < 25, "Grid Left@0.495 центральный шов");
        assert!(px(&out, 49, h / 2)[0] > 180 && px(&out, 271, h / 2)[2] > 180, "Grid Left@0.495: from слева, to справа");

        blend_extended(&from, &to, w, h, TransitionBlend::Grid { direction: Direction::Down, bg: white }, 0.495, &mut out);
        assert!(px(&out, w / 2, h / 2)[0] < 25, "Grid Down@0.495 горизонтальный центральный шов");
        assert!(px(&out, w / 2, 28)[2] > 180 && px(&out, w / 2, 152)[0] > 180, "Grid Down@0.495: to сверху, from снизу");

        blend_extended(&from, &to, w, h, TransitionBlend::Grid { direction: Direction::Up, bg: white }, 0.495, &mut out);
        assert!(px(&out, w / 2, h / 2)[0] < 25, "Grid Up@0.495 горизонтальный центральный шов");
        assert!(px(&out, w / 2, 28)[0] > 180 && px(&out, w / 2, 152)[2] > 180, "Grid Up@0.495: from сверху, to снизу");

        // 5) Переданный фон `bg` красит пустые клетки стены (даже если углы растра `from` другого цвета),
        // а в левой соседней клетке при Direction::Right уже виден входящий слайд `to` (белый).
        let mut red_raster = vec![0u8; w * h * 4];
        for p in red_raster.chunks_exact_mut(4) {
            p[0] = 220;
            p[1] = 30;
            p[2] = 30;
            p[3] = 255;
        }
        blend_extended(&red_raster, &to, w, h, TransitionBlend::Grid { direction: Direction::Right, bg: [30, 110, 200] }, 0.32, &mut out);
        for (name, (x, y)) in [("right_cell", (305, h / 2)), ("top_cell", (w / 2, 8)), ("bottom_cell", (w / 2, 172)), ("corner", (15, 8))] {
            let cell_bg = px(&out, x, y);
            assert!(
                (cell_bg[0] as i32 - 30).abs() <= 2 && (cell_bg[1] as i32 - 110).abs() <= 2 && (cell_bg[2] as i32 - 200).abs() <= 2,
                "Grid@0.32 пустая клетка {name} должна брать переданный bg (30,110,200), а не углы растра: {cell_bg:?}"
            );
        }
        let incoming_cell = px(&out, 15, h / 2);
        assert!(incoming_cell[0] > 235 && incoming_cell[1] > 235 && incoming_cell[2] > 235,
            "Grid@0.32 Right: в левой соседней клетке виден входящий слайд `to`: {incoming_cell:?}");
    }
}
