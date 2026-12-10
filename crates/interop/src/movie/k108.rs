//! Четыре перехода K108 для покадрового экспорта фильма:
//! - «Отражение» (`Reflection`)
//! - «Дверь-вертушка» (`RevolvingDoor`)
//! - «Со свистом» (`Swoosh`)
//! - «Зеркальное отображение» (`Flop`)
//!
//! Геометрия сцен, фокус камеры, освещение и кривые перенесены из показа
//! (`app/src/show/glScenes.ts`, `app/src/show/sceneGl.ts`, `app/src/show/effects.ts`),
//! где они промерены по кадрам Keynote 14.5 (K108) с точностью до долей пикселя.
use mk_model::{Direction, SwooshFrom};

use super::transitions::{fill_black_opaque, sample_bilinear};

type Vec3 = [f32; 3];

/// Плавная кривая через опорные точки `(t, v)` без проскоков между ними
/// (монотонный кубический сплайн — 1:1 `smoothCurve` в `app/src/show/effects.ts`).
pub(super) fn smooth_curve(points: &[(f32, f32)], t: f32) -> f32 {
    let n = points.len();
    debug_assert!(n >= 2);
    if t <= points[0].0 {
        return points[0].1;
    }
    if t >= points[n - 1].0 {
        return points[n - 1].1;
    }

    let slope = |i: usize| -> f32 {
        (points[i + 1].1 - points[i].1) / (points[i + 1].0 - points[i].0)
    };
    let tangent = |i: usize| -> f32 {
        if i == 0 {
            slope(0)
        } else if i == n - 1 {
            slope(n - 2)
        } else {
            let (a, b) = (slope(i - 1), slope(i));
            if a * b <= 0.0 {
                0.0
            } else {
                (2.0 * a * b) / (a + b)
            }
        }
    };

    for i in 1..n {
        let (t0, v0) = points[i - 1];
        let (t1, v1) = points[i];
        if t > t1 {
            continue;
        }
        let h = t1 - t0;
        let u = (t - t0) / h;
        let u2 = u * u;
        let u3 = u2 * u;
        let m0 = tangent(i - 1);
        let m1 = tangent(i);
        return (2.0 * u3 - 3.0 * u2 + 1.0) * v0
            + (u3 - 2.0 * u2 + u) * h * m0
            + (-2.0 * u3 + 3.0 * u2) * v1
            + (u3 - u2) * h * m1;
    }
    points[n - 1].1
}

/// Линейная интерполяция CSS-градиента по стопам `(alpha, percent_0_100)`.
fn eval_gradient_stops(stops: &[(f32, f32)], pct: f32) -> f32 {
    if stops.is_empty() {
        return 0.0;
    }
    if pct <= stops[0].1 {
        return stops[0].0.clamp(0.0, 1.0);
    }
    for i in 1..stops.len() {
        let (a0, p0) = stops[i - 1];
        let (a1, p1) = stops[i];
        if pct <= p1 {
            let span = p1 - p0;
            if span.abs() < 1e-6 {
                return a1.clamp(0.0, 1.0);
            }
            let u = ((pct - p0) / span).clamp(0.0, 1.0);
            return (a0 + (a1 - a0) * u).clamp(0.0, 1.0);
        }
    }
    stops[stops.len() - 1].0.clamp(0.0, 1.0)
}

// ============================================================================
// Мини-3D-растеризатор сеток (аналог `sceneGl.ts` + `glScenes.ts` без WebGL)
// ============================================================================

const NEAR: f32 = 10.0;
const FAR: f32 = 1e8;

#[derive(Clone, Copy)]
struct Camera {
    at: Vec3,
    yaw: f32,
    focal: f32,
}

#[derive(Clone, Copy)]
struct Quad {
    origin: Vec3,
    across: Vec3,
    down: Vec3,
}

#[derive(Clone, Copy)]
pub(super) struct Vertex {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) z: f32,
    pub(super) w: f32,
    pub(super) u: f32,
    pub(super) v: f32,
    pub(super) shade: f32,
    pub(super) alpha: f32,
}

#[derive(Clone, Copy)]
pub(super) enum MeshSource {
    Outgoing,
    Incoming,
    Color([u8; 3]),
    /// Страница «Перелистывания»: лицо — `from`, оборот (`!front_facing`) — `from`,
    /// выбеленный к белому на `PAGE_BACK_WHITE` (0,45), как в `sceneGl.ts` (uMode == 4).
    Page,
    /// Отдельный RGB-канал (`0 = R, 1 = G, 2 = B`) для «Цветовых плоскостей»: пишет только в свой канал поверх чёрного фона.
    OutgoingChannel(usize),
    IncomingChannel(usize),
}

/// Оборот страницы «Перелистывания» — бледная копия лица (K105, 1:1 `sceneGl.ts`).
const PAGE_BACK_WHITE: f32 = 0.45;

pub(super) struct SceneMesh {
    pub(super) source: MeshSource,
    pub(super) cols: usize,
    pub(super) rows: usize,
    pub(super) blend: bool,
    pub(super) vertices: Vec<Vertex>,
}

fn project(cam: Camera, w: f32, h: f32, p: Vec3) -> [f32; 4] {
    let a = cam.yaw.to_radians();
    let (s, c) = a.sin_cos();
    let (dx, dy, dz) = (p[0] - cam.at[0], p[1] - cam.at[1], p[2] - cam.at[2]);
    let right = dx * c - dz * s;
    let depth = -dx * s - dz * c;
    let big_a = (FAR + NEAR) / (cam.focal * (FAR - NEAR));
    let big_b = -NEAR / cam.focal - big_a * NEAR;
    [right / (w * 0.5), -dy / (h * 0.5), big_a * depth + big_b, depth / cam.focal]
}

fn quad_mesh<F>(cam: Camera, w: f32, h: f32, q: Quad, cols: usize, rows: usize, look: F) -> Vec<Vertex>
where
    F: Fn(f32, f32) -> [f32; 4],
{
    let mut out = Vec::with_capacity((cols + 1) * (rows + 1));
    for r in 0..=rows {
        let v = r as f32 / rows as f32;
        for k in 0..=cols {
            let u = k as f32 / cols as f32;
            let p = [
                q.origin[0] + q.across[0] * u + q.down[0] * v,
                q.origin[1] + q.across[1] * u + q.down[1] * v,
                q.origin[2] + q.across[2] * u + q.down[2] * v,
            ];
            let clip = project(cam, w, h, p);
            let attr = look(u, v);
            out.push(Vertex {
                x: clip[0],
                y: clip[1],
                z: clip[2],
                w: clip[3],
                u: attr[0],
                v: attr[1],
                shade: attr[2],
                alpha: attr[3],
            });
        }
    }
    out
}

#[inline]
fn lerp_vertex(a: Vertex, b: Vertex, t: f32) -> Vertex {
    Vertex {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
        z: a.z + (b.z - a.z) * t,
        w: a.w + (b.w - a.w) * t,
        u: a.u + (b.u - a.u) * t,
        v: a.v + (b.v - a.v) * t,
        shade: a.shade + (b.shade - a.shade) * t,
        alpha: a.alpha + (b.alpha - a.alpha) * t,
    }
}

/// Отсечь треугольник в clip-space по ближней плоскости `z + w >= 0` (как в WebGL).
/// Возвращает число вершин выпуклого многоугольника: 0, 3 или 4.
fn clip_near(tri: [Vertex; 3], out: &mut [Vertex; 4]) -> usize {
    let mut count = 0usize;
    let dist = |v: Vertex| v.z + v.w;
    for i in 0..3 {
        let cur = tri[i];
        let nxt = tri[(i + 1) % 3];
        let dc = dist(cur);
        let dn = dist(nxt);
        let cur_in = dc >= 0.0;
        let nxt_in = dn >= 0.0;
        if cur_in {
            out[count] = cur;
            count += 1;
        }
        if cur_in != nxt_in {
            let denom = dc - dn;
            if denom.abs() > 1e-12 {
                let t = (dc / denom).clamp(0.0, 1.0);
                out[count] = lerp_vertex(cur, nxt, t);
                count += 1;
            }
        }
    }
    count
}

#[allow(clippy::too_many_arguments)]
fn rasterize_triangle(
    v0: Vertex,
    v1: Vertex,
    v2: Vertex,
    source: MeshSource,
    blend: bool,
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    zbuf: &mut [f32],
    out: &mut [u8],
) {
    if v0.w <= 1e-6 || v1.w <= 1e-6 || v2.w <= 1e-6 {
        return;
    }
    let wf = w as f32;
    let hf = h as f32;

    let inv_w0 = 1.0 / v0.w;
    let inv_w1 = 1.0 / v1.w;
    let inv_w2 = 1.0 / v2.w;

    let sx0 = (v0.x * inv_w0 + 1.0) * 0.5 * wf;
    let sy0 = (1.0 - v0.y * inv_w0) * 0.5 * hf;
    let sz0 = v0.z * inv_w0;

    let sx1 = (v1.x * inv_w1 + 1.0) * 0.5 * wf;
    let sy1 = (1.0 - v1.y * inv_w1) * 0.5 * hf;
    let sz1 = v1.z * inv_w1;

    let sx2 = (v2.x * inv_w2 + 1.0) * 0.5 * wf;
    let sy2 = (1.0 - v2.y * inv_w2) * 0.5 * hf;
    let sz2 = v2.z * inv_w2;

    let area = (sx1 - sx0) * (sy2 - sy0) - (sy1 - sy0) * (sx2 - sx0);
    if area.abs() < 1e-5 {
        return;
    }
    // В экранных координатах (Y вниз) обход сетки слева направо и сверху вниз даёт `area > 0`
    // (соответствует `gl.frontFace(gl.CW)` и `gl_FrontFacing` в `sceneGl.ts`).
    let front_facing = area > 0.0;
    let inv_area = 1.0 / area;

    let min_x = sx0.min(sx1).min(sx2).floor().max(0.0) as isize;
    let max_x = sx0.max(sx1).max(sx2).ceil().min(wf) as isize;
    let min_y = sy0.min(sy1).min(sy2).floor().max(0.0) as isize;
    let max_y = sy0.max(sy1).max(sy2).ceil().min(hf) as isize;
    if min_x >= max_x || min_y >= max_y {
        return;
    }

    let u0_w = v0.u * inv_w0;
    let u1_w = v1.u * inv_w1;
    let u2_w = v2.u * inv_w2;
    let v0_w = v0.v * inv_w0;
    let v1_w = v1.v * inv_w1;
    let v2_w = v2.v * inv_w2;
    let sh0_w = v0.shade * inv_w0;
    let sh1_w = v1.shade * inv_w1;
    let sh2_w = v2.shade * inv_w2;
    let al0_w = v0.alpha * inv_w0;
    let al1_w = v1.alpha * inv_w1;
    let al2_w = v2.alpha * inv_w2;

    // Коэффициенты линейных edge-функций (нормализованные знаком `area`, чтобы внутри всегда `>= 0`).
    let sign = if area > 0.0 { 1.0 } else { -1.0 };
    let e0_dx = (sy1 - sy2) * sign;
    let e0_dy = (sx2 - sx1) * sign;
    let e1_dx = (sy2 - sy0) * sign;
    let e1_dy = (sx0 - sx2) * sign;
    let e2_dx = (sy0 - sy1) * sign;
    let e2_dy = (sx1 - sx0) * sign;
    let abs_inv_area = inv_area.abs();

    let x_start = min_x as f32 + 0.5;
    let y_start = min_y as f32 + 0.5;
    let mut e0_row = ((x_start - sx1) * (sy2 - sy1) - (y_start - sy1) * (sx2 - sx1)) * (-sign);
    let mut e1_row = ((x_start - sx2) * (sy0 - sy2) - (y_start - sy2) * (sx0 - sx2)) * (-sign);
    let mut e2_row = ((x_start - sx0) * (sy1 - sy0) - (y_start - sy0) * (sx1 - sx0)) * (-sign);

    // Проверка ориентации edge-функций: у центра треугольника все три должны быть > 0.
    let cx = (sx0 + sx1 + sx2) / 3.0;
    let cy = (sy0 + sy1 + sy2) / 3.0;
    let test_e0 = ((cx - sx1) * (sy2 - sy1) - (cy - sy1) * (sx2 - sx1)) * (-sign);
    let flip = if test_e0 < 0.0 { -1.0 } else { 1.0 };
    e0_row *= flip;
    e1_row *= flip;
    e2_row *= flip;
    let (e0_dx, e0_dy) = (e0_dx * flip, e0_dy * flip);
    let (e1_dx, e1_dy) = (e1_dx * flip, e1_dy * flip);
    let (e2_dx, e2_dy) = (e2_dx * flip, e2_dy * flip);

    let is_channel = matches!(source, MeshSource::OutgoingChannel(_) | MeshSource::IncomingChannel(_));
    let eps = if blend && !is_channel { 0.0 } else { -1e-4 };
    for py in min_y..max_y {
        let mut e0 = e0_row;
        let mut e1 = e1_row;
        let mut e2 = e2_row;
        let row_base = py as usize * w;
        for px in min_x..max_x {
            if e0 >= eps && e1 >= eps && e2 >= eps {
                let b0 = e0 * abs_inv_area;
                let b1 = e1 * abs_inv_area;
                let b2 = 1.0 - b0 - b1;
                let z = b0 * sz0 + b1 * sz1 + b2 * sz2;
                let idx = row_base + px as usize;
                if z >= -1.0 && (is_channel || z <= zbuf[idx]) {
                    let inv_w = b0 * inv_w0 + b1 * inv_w1 + b2 * inv_w2;
                    if inv_w > 1e-12 {
                        let w_rec = 1.0 / inv_w;
                        let u = ((b0 * u0_w + b1 * u1_w + b2 * u2_w) * w_rec).clamp(0.0, 1.0);
                        let v = ((b0 * v0_w + b1 * v1_w + b2 * v2_w) * w_rec).clamp(0.0, 1.0);
                        let shade = ((b0 * sh0_w + b1 * sh1_w + b2 * sh2_w) * w_rec).clamp(0.0, 1.0);
                        let alpha = ((b0 * al0_w + b1 * al1_w + b2 * al2_w) * w_rec).clamp(0.0, 1.0);
                        let light = 1.0 - shade;

                        if let MeshSource::OutgoingChannel(ch) | MeshSource::IncomingChannel(ch) = source {
                            let src = if matches!(source, MeshSource::OutgoingChannel(_)) { from } else { to };
                            let p = sample_bilinear(src, w, h, u * wf, v * hf);
                            let o = idx * 4;
                            out[o + ch] = (p[ch] * light + 0.5).clamp(0.0, 255.0) as u8;
                            out[o + 3] = 255;
                            e0 += e0_dx;
                            e1 += e1_dx;
                            e2 += e2_dx;
                            continue;
                        }

                        let src_rgb: [f32; 3] = match source {
                            MeshSource::Outgoing => {
                                let p = sample_bilinear(from, w, h, u * wf, v * hf);
                                [p[0] * light, p[1] * light, p[2] * light]
                            }
                            MeshSource::Incoming => {
                                let p = sample_bilinear(to, w, h, u * wf, v * hf);
                                [p[0] * light, p[1] * light, p[2] * light]
                            }
                            MeshSource::Color(c) => {
                                [c[0] as f32 * light, c[1] as f32 * light, c[2] as f32 * light]
                            }
                            MeshSource::Page => {
                                let p = sample_bilinear(from, w, h, u * wf, v * hf);
                                if front_facing {
                                    [p[0] * light, p[1] * light, p[2] * light]
                                } else {
                                    let keep = 1.0 - PAGE_BACK_WHITE;
                                    let add = 255.0 * PAGE_BACK_WHITE;
                                    [
                                        (p[0] * keep + add) * light,
                                        (p[1] * keep + add) * light,
                                        (p[2] * keep + add) * light,
                                    ]
                                }
                            }
                            MeshSource::OutgoingChannel(_) | MeshSource::IncomingChannel(_) => unreachable!(),
                        };

                        let o = idx * 4;
                        if blend {
                            if alpha > 0.001 {
                                let inv_a = 1.0 - alpha;
                                out[o] = (out[o] as f32 * inv_a + src_rgb[0] * alpha + 0.5).clamp(0.0, 255.0) as u8;
                                out[o + 1] =
                                    (out[o + 1] as f32 * inv_a + src_rgb[1] * alpha + 0.5).clamp(0.0, 255.0) as u8;
                                out[o + 2] =
                                    (out[o + 2] as f32 * inv_a + src_rgb[2] * alpha + 0.5).clamp(0.0, 255.0) as u8;
                                out[o + 3] = 255;
                            }
                        } else {
                            zbuf[idx] = z;
                            out[o] = (src_rgb[0] + 0.5).clamp(0.0, 255.0) as u8;
                            out[o + 1] = (src_rgb[1] + 0.5).clamp(0.0, 255.0) as u8;
                            out[o + 2] = (src_rgb[2] + 0.5).clamp(0.0, 255.0) as u8;
                            out[o + 3] = 255;
                        }
                    }
                }
            }
            e0 += e0_dx;
            e1 += e1_dx;
            e2 += e2_dx;
        }
        e0_row += e0_dy;
        e1_row += e1_dy;
        e2_row += e2_dy;
    }
}

pub(super) fn draw_meshes(
    meshes: &[SceneMesh],
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    zbuf: &mut [f32],
    out: &mut [u8],
) {
    let mut clipped = [Vertex { x: 0.0, y: 0.0, z: 0.0, w: 1.0, u: 0.0, v: 0.0, shade: 0.0, alpha: 1.0 }; 4];
    // Как в `sceneGl.ts`: сначала непрозрачные (пишут глубину), затем полупрозрачные (читают глубину, не пишут).
    for pass_blend in [false, true] {
        for m in meshes.iter().filter(|m| m.blend == pass_blend) {
            let stride = m.cols + 1;
            for r in 0..m.rows {
                for c in 0..m.cols {
                    let a = r * stride + c;
                    let b = a + 1;
                    let d = a + stride;
                    let e = d + 1;
                    for tri in [
                        [m.vertices[a], m.vertices[b], m.vertices[d]],
                        [m.vertices[b], m.vertices[e], m.vertices[d]],
                    ] {
                        let n = clip_near(tri, &mut clipped);
                        if n >= 3 {
                            rasterize_triangle(
                                clipped[0], clipped[1], clipped[2], m.source, m.blend, from, to, w, h, zbuf, out,
                            );
                        }
                        if n == 4 {
                            rasterize_triangle(
                                clipped[0], clipped[2], clipped[3], m.source, m.blend, from, to, w, h, zbuf, out,
                            );
                        }
                    }
                }
            }
        }
    }
}

// ============================================================================
// 1. «Отражение» (Reflection) — 1:1 `reflectionScene` в `glScenes.ts`
// ============================================================================

const REFLECTION_FOCAL: f32 = 1.611;
/// Калибровка фазы экспорта фильма против Keynote 14.5 (`kn_k108.mov`, 1,5 с):
/// базовые кривые K108 из `glScenes.ts` сдвинуты вперёд на ≈2 кадра (0,044 от 1,5 с —
/// `turn = 45°` и пик отъезда приходятся на `t = 0,456` вместо симметричного `0,50`).
pub(super) const REFLECTION_MOVIE_WARP: &[(f32, f32)] = &[
    (0.0, 0.0), (0.08, 0.036), (0.50, 0.456), (0.85, 0.806), (1.0, 1.0),
];
pub(super) const REFLECTION_TURN_PTS: &[(f32, f32)] = &[
    (0.0, 0.0), (0.1, 6.3), (0.2, 15.2), (0.3, 26.4), (0.4, 37.7), (0.5, 50.6),
    (0.6, 64.0), (0.65, 69.7), (0.7, 75.1), (0.8, 84.5), (0.9, 89.1), (1.0, 90.0),
];
pub(super) const REFLECTION_BACK_PTS: &[(f32, f32)] = &[
    (0.0, 0.0), (0.1, 0.157), (0.2, 0.375), (0.3, 0.593), (0.4, 0.721), (0.5, 0.735),
    (0.6, 0.588), (0.65, 0.484), (0.7, 0.368), (0.8, 0.137), (0.9, 0.016), (1.0, 0.0),
];

#[inline]
fn wall_light(a_deg: f32) -> f32 {
    1.0 - 0.588 * (1.0 - a_deg.to_radians().cos()).max(0.0).powf(0.6)
}

#[inline]
fn floor_reflection(below: f32) -> f32 {
    0.45 * (-below / 0.35).exp()
}

pub(super) fn render_reflection(
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    direction: Direction,
    t: f32,
    out: &mut [u8],
) {
    fill_black_opaque(out);
    let (wf, hf) = (w as f32, h as f32);
    let t = smooth_curve(REFLECTION_MOVIE_WARP, t).clamp(0.0, 1.0);
    let sign = if direction == Direction::Right { -1.0 } else { 1.0 };
    let turn = smooth_curve(REFLECTION_TURN_PTS, t);
    let yaw = sign * turn;
    let focal = REFLECTION_FOCAL * wf;
    let radius = focal - wf * 0.5 + wf * smooth_curve(REFLECTION_BACK_PTS, t);
    let (sin_a, cos_a) = yaw.to_radians().sin_cos();
    let cam = Camera { at: [radius * sin_a, 0.0, wf * 0.5 + radius * cos_a], yaw, focal };

    let front = Quad { origin: [-wf * 0.5, -hf * 0.5, 0.0], across: [wf, 0.0, 0.0], down: [0.0, hf, 0.0] };
    let side = if sign > 0.0 {
        Quad { origin: [-wf * 0.5, -hf * 0.5, wf], across: [0.0, 0.0, -wf], down: [0.0, hf, 0.0] }
    } else {
        Quad { origin: [wf * 0.5, -hf * 0.5, 0.0], across: [0.0, 0.0, wf], down: [0.0, hf, 0.0] }
    };

    let walls = [(MeshSource::Outgoing, front, wall_light(turn)), (MeshSource::Incoming, side, wall_light(90.0 - turn))];
    let mut meshes = Vec::with_capacity(4);
    for (source, q, light) in walls {
        meshes.push(SceneMesh {
            source,
            cols: 8,
            rows: 1,
            blend: false,
            vertices: quad_mesh(cam, wf, hf, q, 8, 1, |u, v| [u, v, 1.0 - light, 1.0]),
        });
        let mirror = Quad { origin: [q.origin[0], hf * 0.5, q.origin[2]], across: q.across, down: [0.0, hf, 0.0] };
        meshes.push(SceneMesh {
            source,
            cols: 8,
            rows: 12,
            blend: false,
            vertices: quad_mesh(cam, wf, hf, mirror, 8, 12, |u, v| [u, 1.0 - v, 1.0 - light * floor_reflection(v), 1.0]),
        });
    }

    let mut zbuf = vec![1.0f32; w * h];
    draw_meshes(&meshes, from, to, w, h, &mut zbuf, out);
}

// ============================================================================
// 2. «Дверь-вертушка» (RevolvingDoor) — 1:1 `doorScene` в `glScenes.ts`
// ============================================================================

const DOOR_FOCAL: f32 = 1.605;
const DOOR_GAP: f32 = 70.6;
const DOOR_SWAP: f32 = 0.466;
/// Калибровка фазы экспорта фильма против Keynote 14.5 (`kn_k108.mov`, 2,0 с):
/// сдвиг базовой кривой K108 на ≈2 кадра (0,035 от 2,0 с), чтобы уход старой створки
/// совпадал с Keynote (виден на `0.50`, исчезает на `0.517`), а на `0.30` створка уже
/// прошла `0°` вперёд и заполняет кадр без чёрной кромки справа и сверху.
pub(super) const DOOR_MOVIE_WARP: &[(f32, f32)] = &[
    (0.0, 0.0), (0.07, 0.034), (0.30, 0.270), (0.50, 0.464), (0.93, 0.896), (1.0, 1.0),
];

pub(super) const DOOR_TURN_BOUNCE_PTS: &[(f32, f32)] = &[
    (0.0, 0.0), (0.025, -1.1), (0.041, -3.0), (0.067, -4.8), (0.083, -6.4), (0.1, -7.8),
    (0.116, -8.8), (0.141, -9.7), (0.166, -9.8), (0.183, -9.6), (0.208, -8.9), (0.225, -6.8),
    (0.241, -4.6), (0.258, -1.8), (0.275, 1.9), (0.291, 6.0), (0.308, 11.3), (0.325, 17.5),
    (0.341, 24.4), (0.358, 32.0), (0.375, 39.5), (0.4, 50.4), (0.425, 59.0), (0.458, 69.7),
    (0.492, 74.0), (0.533, 78.4), (0.57, 79.0), (0.617, 77.9), (0.65, 74.3), (0.692, 69.7),
    (0.725, 66.5), (0.77, 66.0), (0.808, 66.2), (0.841, 66.9), (0.875, 68.7), (0.9, 69.6),
    (0.93, DOOR_GAP), (1.0, DOOR_GAP),
];
pub(super) const DOOR_TURN_CALM_PTS: &[(f32, f32)] = &[
    (0.0, 0.0), (0.025, -1.1), (0.041, -3.0), (0.067, -4.8), (0.083, -6.4), (0.1, -7.8),
    (0.116, -8.8), (0.141, -9.7), (0.166, -9.8), (0.183, -9.6), (0.208, -8.9), (0.225, -6.8),
    (0.241, -4.6), (0.258, -1.8), (0.275, 1.9), (0.291, 6.0), (0.308, 11.3), (0.325, 17.5),
    (0.341, 24.4), (0.358, 32.0), (0.375, 39.5), (0.4, 50.4), (0.425, 59.0), (0.458, 69.7),
    (0.49, DOOR_GAP), (1.0, DOOR_GAP),
];
const DOOR_OLD_ALPHA_PTS: &[(f32, f32)] = &[
    (0.0, 1.0), (0.1, 0.996), (0.175, 0.988), (0.225, 0.976), (0.275, 0.96), (0.308, 0.945),
    (0.341, 0.933), (0.375, 0.917), (0.41, 0.909), (0.45, 0.905), (1.0, 0.9),
];

#[inline]
fn door_floor(below: f32) -> f32 {
    0.44 * (-below / 0.125).exp()
}

pub(super) fn render_revolving_door(
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    direction: Direction,
    bounce: bool,
    t: f32,
    out: &mut [u8],
) {
    fill_black_opaque(out);
    let (wf, hf) = (w as f32, h as f32);
    let t = smooth_curve(DOOR_MOVIE_WARP, t).clamp(0.0, 1.0);
    let sign = if direction == Direction::Right { -1.0 } else { 1.0 };
    let focal = DOOR_FOCAL * wf;
    let cam = Camera { at: [0.0, 0.0, focal], yaw: 0.0, focal };

    let leaf = |turn: f32, top: f32| -> Quad {
        let (sin_a, cos_a) = turn.to_radians().sin_cos();
        let across = [wf * cos_a, 0.0, wf * sin_a];
        if sign > 0.0 {
            Quad { origin: [-wf * 0.5, top, 0.0], across, down: [0.0, hf, 0.0] }
        } else {
            Quad { origin: [wf * 0.5 - across[0], top, across[2]], across: [across[0], 0.0, -across[2]], down: [0.0, hf, 0.0] }
        }
    };

    let turn = smooth_curve(if bounce { DOOR_TURN_BOUNCE_PTS } else { DOOR_TURN_CALM_PTS }, t);
    let mut leaves = vec![(MeshSource::Incoming, turn - DOOR_GAP, 1.0f32)];
    if t < DOOR_SWAP {
        leaves.push((MeshSource::Outgoing, turn, smooth_curve(DOOR_OLD_ALPHA_PTS, t)));
    }

    let mut meshes = Vec::with_capacity(4);
    for (source, angle, opacity) in leaves {
        let blend = opacity < 1.0;
        meshes.push(SceneMesh {
            source,
            cols: 8,
            rows: 1,
            blend,
            vertices: quad_mesh(cam, wf, hf, leaf(angle, -hf * 0.5), 8, 1, |u, v| [u, v, 0.0, opacity]),
        });
        meshes.push(SceneMesh {
            source,
            cols: 8,
            rows: 12,
            blend,
            vertices: quad_mesh(cam, wf, hf, leaf(angle, hf * 0.5), 8, 12, |u, v| [u, 1.0 - v, 1.0 - door_floor(v), opacity]),
        });
    }

    let mut zbuf = vec![1.0f32; w * h];
    draw_meshes(&meshes, from, to, w, h, &mut zbuf, out);
}

// ============================================================================
// 3. «Со свистом» (Swoosh) — 1:1 `swooshScene` в `glScenes.ts`
// ============================================================================

/// Калибровка фазы экспорта фильма против Keynote 14.5 (`kn_k108.mov`, 1,0 с):
/// в Keynote переход карточки из «стоймя» в «плашмя» проходит на `t = 0.567` (кадр 17 из 30),
/// на `0.50` карточка ещё ребром стоймя, а на `0.70` совпадает с `0.667` базовой кривой K108.
pub(super) const SWOOSH_MOVIE_WARP: &[(f32, f32)] = &[
    (0.0, 0.0), (0.10, 0.067), (0.30, 0.267), (0.45, 0.405), (0.50, 0.440),
    (0.567, 0.500), (0.60, 0.565), (0.70, 0.667), (0.85, 0.815), (1.0, 1.0),
];
pub(super) const SWOOSH_X_PTS: &[(f32, f32)] = &[
    (0.0, 600.0), (0.05, 600.0), (0.12, 792.0), (0.16, 894.0), (0.24, 1125.0), (0.35, 1371.0),
    (0.4, 1431.0), (0.45, 1455.0), (0.5, 1461.0), (0.55, 1413.0), (0.57, 1398.0), (0.6, 1382.0),
    (0.65, 1293.0), (0.7, 1248.0), (0.75, 1155.0), (0.8, 1107.0), (0.85, 1020.0), (0.95, 960.0), (1.0, 960.0),
];
pub(super) const SWOOSH_Y_PTS: &[(f32, f32)] = &[
    (0.0, 420.0), (0.05, 420.0), (0.12, 471.0), (0.16, 501.0), (0.24, 495.0), (0.35, 615.0),
    (0.4, 660.0), (0.45, 681.0), (0.5, 690.0), (0.55, 663.0), (0.57, 651.0), (0.6, 644.0),
    (0.65, 588.0), (0.7, 576.0), (0.75, 555.0), (0.8, 552.0), (0.85, 549.0), (0.95, 540.0), (1.0, 540.0),
];
pub(super) const SWOOSH_SCALE_PTS: &[(f32, f32)] = &[
    (0.0, 0.005), (0.05, 0.012), (0.12, 0.04), (0.16, 0.06), (0.24, 0.1), (0.35, 0.26),
    (0.4, 0.38), (0.45, 0.5), (0.5, 0.36), (0.55, 0.56), (0.63, 0.6), (0.65, 0.66),
    (0.67, 0.67), (0.7, 0.69), (0.75, 0.77), (0.8, 0.87), (0.85, 0.96), (0.95, 1.0), (1.0, 1.0),
];
const SWOOSH_EDGE_YAW: &[(f32, f32)] = &[(0.0, 79.0), (0.24, 79.0), (0.35, 81.0), (0.45, 85.0), (0.5, 88.0)];
const SWOOSH_EDGE_SPIN: &[(f32, f32)] = &[(0.0, 0.0), (0.45, 0.0), (0.5, 90.0)];
const SWOOSH_EDGE_ROLL: &[(f32, f32)] = &[(0.0, 0.0), (0.24, 10.0), (0.35, 25.0), (0.45, 45.0), (0.48, 49.0), (0.5, 52.0)];
/// Освещённость карточки ребром стоймя (1:1 `SWOOSH.edge.light` в `glScenes.ts`): ровно серая, к линии светлеет почти до белого.
const SWOOSH_EDGE_LIGHT: &[(f32, f32)] = &[(0.0, 0.49), (0.46, 0.49), (0.48, 0.66), (0.5, 0.96)];
const SWOOSH_FLAT_PITCH: &[(f32, f32)] = &[
    (0.5, 88.0), (0.53, 86.0), (0.55, 83.0), (0.57, 79.0), (0.6, 75.0), (0.62, 64.0),
    (0.65, 50.0), (0.7, 43.0), (0.75, 28.0), (0.8, 18.0), (0.85, 5.0), (0.95, 0.0), (1.0, 0.0),
];
const SWOOSH_FLAT_ROLL: &[(f32, f32)] = &[
    (0.5, -38.0), (0.53, -34.0), (0.55, -32.0), (0.57, -30.0), (0.6, -28.0), (0.62, -24.0),
    (0.65, -19.0), (0.7, -14.0), (0.75, -8.0), (0.8, -5.5), (0.85, -2.5), (0.95, 0.0), (1.0, 0.0),
];

const SHADOW_TL_X: &[(f32, f32)] = &[
    (0.25, 1076.0), (0.3, 1218.0), (0.35, 1236.0), (0.4, 1248.0), (0.45, 1232.0), (0.5, 1168.0),
    (0.55, 1082.0), (0.6, 1012.0), (0.65, 850.0), (0.7, 770.0), (0.75, 580.0), (0.78, 540.0),
];
const SHADOW_TL_Y: &[(f32, f32)] = &[
    (0.25, 992.0), (0.3, 1046.0), (0.35, 1022.0), (0.4, 1032.0), (0.45, 1028.0), (0.5, 1022.0),
    (0.55, 1008.0), (0.6, 998.0), (0.65, 994.0), (0.7, 1008.0), (0.75, 1068.0), (0.78, 1100.0),
];
const SHADOW_TR_X: &[(f32, f32)] = &[
    (0.25, 1092.0), (0.3, 1272.0), (0.35, 1326.0), (0.4, 1414.0), (0.45, 1458.0), (0.5, 1568.0),
    (0.55, 1632.0), (0.6, 1675.0), (0.65, 1745.0), (0.7, 1760.0), (0.75, 1830.0), (0.78, 1840.0),
];
const SHADOW_TR_Y: &[(f32, f32)] = &[
    (0.25, 988.0), (0.3, 1040.0), (0.35, 1011.0), (0.4, 1010.0), (0.45, 1005.0), (0.5, 996.0),
    (0.55, 982.0), (0.6, 972.0), (0.65, 976.0), (0.7, 984.0), (0.75, 1054.0), (0.78, 1100.0),
];
const SHADOW_BL_X: &[(f32, f32)] = &[
    (0.25, 1098.0), (0.3, 1230.0), (0.35, 1227.0), (0.4, 1259.0), (0.45, 1243.0), (0.5, 1166.0),
    (0.55, 1069.0), (0.6, 992.0), (0.65, 790.0), (0.7, 698.0), (0.75, 480.0), (0.78, 440.0),
];
const SHADOW_BR_X: &[(f32, f32)] = &[
    (0.25, 1113.0), (0.3, 1262.0), (0.35, 1371.0), (0.4, 1446.0), (0.45, 1497.0), (0.5, 1588.0),
    (0.55, 1646.0), (0.6, 1680.0), (0.65, 1742.0), (0.7, 1764.0), (0.75, 1850.0), (0.78, 1860.0),
];
const SHADOW_BOTTOM_Y: &[(f32, f32)] = &[(0.25, 1017.0), (0.3, 1078.0), (0.35, 1120.0), (0.78, 1120.0)];
const SHADOW_BLUR_PTS: &[(f32, f32)] = &[
    (0.25, 4.0), (0.35, 5.0), (0.45, 6.0), (0.5, 7.0), (0.55, 8.0),
    (0.6, 10.0), (0.65, 14.0), (0.7, 16.0), (0.75, 14.0), (0.78, 14.0),
];

const SWOOSH_FLAT: f32 = 0.5;
const SWOOSH_LIGHT: Vec3 = [0.0, -0.8, 0.6];
const SHADOW_ALPHA: f32 = 0.71;
const SHADOW_FROM: f32 = 0.25;
const SHADOW_TO: f32 = 0.78;
const BACK_DEPTH: f32 = 0.9999;
const SHADOW_DEPTH: f32 = 0.9995;

#[inline]
fn rotate_vec(v: Vec3, yaw: f32, pitch: f32, roll: f32) -> Vec3 {
    let (mut x, mut y, mut z) = (v[0], v[1], v[2]);
    let (sa, ca) = yaw.to_radians().sin_cos();
    let (sb, cb) = pitch.to_radians().sin_cos();
    let (sc, cc) = roll.to_radians().sin_cos();
    (x, z) = (x * ca + z * sa, -x * sa + z * ca);
    (y, z) = (y * cb - z * sb, y * sb + z * cb);
    (x, y) = (x * cc - y * sc, x * sc + y * cc);
    [x, y, z]
}

#[inline]
fn add_vec(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn shadow_mesh(wf: f32, hf: f32, tl: [f32; 2], tr: [f32; 2], bottom: f32, bl: f32, br: f32, blur: f32, alpha: f32) -> Vec<Vertex> {
    let (x0, y0) = (tl[0], tl[1]);
    let (x1, y1) = (tr[0], tr[1]);
    let dx_top = x1 - x0;
    let slope = if dx_top.abs() > 1e-6 { (y1 - y0) / dx_top } else { 0.0 };
    let rows = [
        (y0 - blur, slope, x0),
        (y0 + blur, slope, x0),
        (bottom - blur, 0.0, 0.0),
        (bottom + blur, 0.0, 0.0),
    ];
    let side = |top: [f32; 2], bot_x: f32| -> (f32, f32, f32) {
        let dy = bottom - top[1];
        let run = if dy.abs() > 1e-6 { (bot_x - top[0]) / dy } else { 0.0 };
        (top[0], top[1], run)
    };
    let ls = side(tl, bl);
    let rs = side(tr, br);
    let cols = [
        (ls.0 - blur, ls.1, ls.2),
        (ls.0 + blur, ls.1, ls.2),
        (rs.0 - blur, rs.1, rs.2),
        (rs.0 + blur, rs.1, rs.2),
    ];

    let mut out = Vec::with_capacity(16);
    for (r, &(row_y, row_slope, row_x)) in rows.iter().enumerate() {
        for (c, &(col_x, col_y, col_run)) in cols.iter().enumerate() {
            let denom = 1.0 - row_slope * col_run;
            let y = if denom.abs() > 1e-6 {
                (row_y + row_slope * (col_x - col_run * col_y - row_x)) / denom
            } else {
                row_y
            };
            let x = col_x + col_run * (y - col_y);
            let inner = (r == 1 || r == 2) && (c == 1 || c == 2);
            out.push(Vertex {
                x: x / (wf * 0.5) - 1.0,
                y: 1.0 - y / (hf * 0.5),
                z: SHADOW_DEPTH,
                w: 1.0,
                u: 0.0,
                v: 0.0,
                shade: 0.0,
                alpha: if inner { alpha } else { 0.0 },
            });
        }
    }
    out
}

pub(super) fn render_swoosh(
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    direction: SwooshFrom,
    t: f32,
    out: &mut [u8],
) {
    // Старый слайд стоит на фоне в самой глубине (`BACK_DEPTH`): копируем его напрямую без растеризации фона.
    out.copy_from_slice(from);
    let mut zbuf = vec![BACK_DEPTH; w * h];

    let (wf, hf) = (w as f32, h as f32);
    let t = smooth_curve(SWOOSH_MOVIE_WARP, t).clamp(0.0, 1.0);
    let k = wf / 1920.0;
    let mirror = if direction == SwooshFrom::Right { -1.0 } else { 1.0 };
    let sw_x = smooth_curve(SWOOSH_X_PTS, t);
    let sw_y = smooth_curve(SWOOSH_Y_PTS, t);
    let x = if direction == SwooshFrom::Center {
        wf * 0.5
    } else {
        wf * 0.5 + mirror * (sw_x * k - wf * 0.5)
    };
    let s = smooth_curve(SWOOSH_SCALE_PTS, t);
    let focal = 8.0 * wf;
    let cam = Camera { at: [0.0, 0.0, focal], yaw: 0.0, focal };
    let centre = [(x - wf * 0.5) / s, (sw_y * k - hf * 0.5) / s, focal - focal / s];

    let flat = t >= SWOOSH_FLAT;
    let (yaw_deg, tilt_deg, roll_deg) = if flat {
        (0.0, smooth_curve(SWOOSH_FLAT_PITCH, t), smooth_curve(SWOOSH_FLAT_ROLL, t))
    } else {
        (
            smooth_curve(SWOOSH_EDGE_YAW, t),
            smooth_curve(SWOOSH_EDGE_SPIN, t),
            smooth_curve(SWOOSH_EDGE_ROLL, t),
        )
    };
    let yaw = mirror * yaw_deg - (centre[0].atan2(focal / s)).to_degrees();
    let pitch = tilt_deg + (centre[1].atan2(focal / s)).to_degrees();
    let turn = |v: Vec3| rotate_vec(v, yaw, pitch, mirror * roll_deg);
    let card = Quad {
        origin: add_vec(centre, turn([-wf * 0.5, -hf * 0.5, 0.0])),
        across: turn([wf, 0.0, 0.0]),
        down: turn([0.0, hf, 0.0]),
    };

    let light = if flat {
        let normal = rotate_vec([0.0, 0.0, 1.0], yaw_deg, tilt_deg, 0.0);
        let dot = (normal[0] * SWOOSH_LIGHT[0] + normal[1] * SWOOSH_LIGHT[1] + normal[2] * SWOOSH_LIGHT[2]).abs();
        (1.0 - 1.14 * (0.6 - dot)).min(1.0)
    } else {
        smooth_curve(SWOOSH_EDGE_LIGHT, t)
    };

    let mut meshes = Vec::with_capacity(2);
    meshes.push(SceneMesh {
        source: MeshSource::Incoming,
        cols: 2,
        rows: 2,
        blend: false,
        vertices: quad_mesh(cam, wf, hf, card, 2, 2, |u, v| [u, v, 1.0 - light, 1.0]),
    });

    if (SHADOW_FROM..=SHADOW_TO).contains(&t) {
        let place = |px: f32| -> f32 {
            match direction {
                SwooshFrom::Center => px * k - sw_x * k + wf * 0.5,
                SwooshFrom::Right => wf - px * k,
                SwooshFrom::Left => px * k,
            }
        };
        let (left_x, left_y, right_x, right_y, bl_pts, br_pts) = if direction == SwooshFrom::Right {
            (SHADOW_TR_X, SHADOW_TR_Y, SHADOW_TL_X, SHADOW_TL_Y, SHADOW_BR_X, SHADOW_BL_X)
        } else {
            (SHADOW_TL_X, SHADOW_TL_Y, SHADOW_TR_X, SHADOW_TR_Y, SHADOW_BL_X, SHADOW_BR_X)
        };
        let tl = [place(smooth_curve(left_x, t)), smooth_curve(left_y, t) * k];
        let tr = [place(smooth_curve(right_x, t)), smooth_curve(right_y, t) * k];
        let bottom = smooth_curve(SHADOW_BOTTOM_Y, t) * k;
        let bl = place(smooth_curve(bl_pts, t));
        let br = place(smooth_curve(br_pts, t));
        let blur = smooth_curve(SHADOW_BLUR_PTS, t) * k;
        meshes.push(SceneMesh {
            source: MeshSource::Color([0, 0, 0]),
            cols: 3,
            rows: 3,
            blend: true,
            vertices: shadow_mesh(wf, hf, tl, tr, bottom, bl, br, blur, SHADOW_ALPHA),
        });
    }

    draw_meshes(&meshes, from, to, w, h, &mut zbuf, out);
}

// ============================================================================
// 4. «Зеркальное отображение» (Flop) — 1:1 `flopPose` + `flopFrames` в `effects.ts`
// ============================================================================

const FLOP_FOCAL: f32 = 1.61;
/// Калибровка фазы экспорта фильма против Keynote 14.5 (`kn_k108.mov`, 1,0 с):
/// на `0.30` и `0.50` затенение совпадает с `effects.ts`, а на `0.70` край створки в фильме
/// Keynote проходит на уровне `t = 0.66` (`61,5°`, открывая верхний край нового слайда).
pub(super) const FLOP_MOVIE_WARP: &[(f32, f32)] = &[
    (0.0, 0.0), (0.30, 0.28), (0.50, 0.50), (0.70, 0.66), (0.85, 0.82), (1.0, 1.0),
];
/// Ранний подъём створки в Keynote 14.5 (`0.30` ≈ 9,5°, `0.50` ≈ 29,6°) сверх оценки `FLOP_TURN`
/// (в `effects.ts` до `0.49` угол оценивался по тени, когда край створки был за кадром).
const FLOP_MOVIE_EARLY_LIFT: &[(f32, f32)] = &[
    (0.0, 0.0), (0.15, 2.5), (0.30, 7.5), (0.50, 2.5), (0.66, 0.0), (1.0, 0.0),
];
/// Гибкий прогиб перекидывающейся створки Keynote 14.5 (квадратичный прогиб Безье `s·(1−s)·sin(lift)`):
/// на `0.30–0.70` середина створки выгибается к камере и опускается к сгибу, создавая перспективную
/// трапецию карточки при сохранении верхнего края створки.
const FLOP_FLEX_Y_FRONT: f32 = 1.05;
const FLOP_FLEX_Z_FRONT: f32 = 0.60;
const FLOP_FLEX_Z_BACK: f32 = 0.25;

pub(super) const FLOP_TURN_PTS: &[(f32, f32)] = &[
    (0.0, 0.0), (0.2, 0.5), (0.3, 2.0), (0.343, 6.0), (0.385, 10.0), (0.418, 14.5),
    (0.451, 20.0), (0.49, 25.5), (0.525, 31.5), (0.55, 35.5), (0.575, 41.5), (0.6, 46.0),
    (0.625, 51.0), (0.65, 58.5), (0.675, 66.0), (0.7, 74.0), (0.725, 83.0), (0.765, 90.0),
    (0.793, 104.5), (0.818, 116.0), (0.843, 127.0), (0.868, 138.0), (0.893, 149.0),
    (0.925, 157.0), (0.96, 170.0), (1.0, 180.0),
];
#[cfg(test)]
const FLOP_FACE_HINGE: &[(f32, f32)] = &[
    (0.0, 0.0), (0.1, 0.09), (0.2, 0.24), (0.325, 0.51), (0.45, 0.75),
    (0.55, 0.83), (0.625, 0.87), (0.7, 0.905), (0.77, 0.91), (1.0, 0.91),
];
#[cfg(test)]
const FLOP_FACE_MID: &[(f32, f32)] = &[
    (0.0, 0.0), (0.1, 0.03), (0.2, 0.08), (0.325, 0.17), (0.45, 0.31),
    (0.55, 0.41), (0.625, 0.59), (0.7, 0.815), (0.77, 0.87), (1.0, 0.87),
];
#[cfg(test)]
const FLOP_FACE_FAR: &[(f32, f32)] = &[
    (0.0, 0.0), (0.2, 0.01), (0.325, 0.02), (0.45, 0.06), (0.55, 0.21),
    (0.625, 0.46), (0.7, 0.735), (0.75, 0.8), (0.77, 0.85), (1.0, 0.85),
];
/// Чернота лица поднятой створки у Keynote по видимой высоте (0, 25, 50, 75, 100 % над сгибом, 1:1 `FLOP_FACE_KEYNOTE` в `glScenes.ts`).
const FLOP_FACE_KEYNOTE_STOPS: [&[(f32, f32)]; 5] = [
    &[
        (0.0, 0.0), (0.064, 0.03), (0.137, 0.12), (0.202, 0.23), (0.28, 0.37),
        (0.334, 0.49), (0.392, 0.58), (0.449, 0.72), (0.5, 0.77), (0.542, 0.81),
        (0.58, 0.83), (0.618, 0.85), (0.66, 0.86), (0.709, 0.87), (0.741, 0.87),
    ],
    &[
        (0.0, 0.0), (0.064, 0.02), (0.137, 0.07), (0.202, 0.14), (0.28, 0.22),
        (0.334, 0.29), (0.392, 0.35), (0.449, 0.44), (0.5, 0.49), (0.542, 0.56),
        (0.58, 0.64), (0.618, 0.69), (0.66, 0.77), (0.709, 0.84), (0.741, 0.86),
    ],
    &[
        (0.0, 0.0), (0.064, 0.01), (0.137, 0.03), (0.202, 0.07), (0.28, 0.12),
        (0.334, 0.16), (0.392, 0.19), (0.449, 0.27), (0.5, 0.32), (0.542, 0.4),
        (0.58, 0.49), (0.618, 0.55), (0.66, 0.67), (0.709, 0.8), (0.741, 0.85),
    ],
    &[
        (0.0, 0.0), (0.064, 0.0), (0.137, 0.01), (0.202, 0.02), (0.28, 0.04),
        (0.334, 0.07), (0.392, 0.09), (0.449, 0.15), (0.5, 0.19), (0.542, 0.27),
        (0.58, 0.37), (0.618, 0.44), (0.66, 0.58), (0.709, 0.76), (0.741, 0.84),
    ],
    &[
        (0.0, 0.0), (0.064, 0.0), (0.137, 0.0), (0.202, 0.0), (0.28, 0.01),
        (0.334, 0.02), (0.392, 0.03), (0.449, 0.07), (0.5, 0.11), (0.542, 0.17),
        (0.58, 0.27), (0.618, 0.36), (0.66, 0.5), (0.709, 0.72), (0.741, 0.83),
    ],
];

fn flop_face_keynote(t: f32) -> [(f32, f32); 5] {
    [
        (smooth_curve(FLOP_FACE_KEYNOTE_STOPS[0], t).clamp(0.0, 1.0), 0.0),
        (smooth_curve(FLOP_FACE_KEYNOTE_STOPS[1], t).clamp(0.0, 1.0), 25.0),
        (smooth_curve(FLOP_FACE_KEYNOTE_STOPS[2], t).clamp(0.0, 1.0), 50.0),
        (smooth_curve(FLOP_FACE_KEYNOTE_STOPS[3], t).clamp(0.0, 1.0), 75.0),
        (smooth_curve(FLOP_FACE_KEYNOTE_STOPS[4], t).clamp(0.0, 1.0), 100.0),
    ]
}
const FLOP_BACK_HINGE: &[(f32, f32)] = &[
    (0.0, 0.2), (0.765, 0.2), (0.8, 0.12), (0.825, 0.1), (0.85, 0.07),
    (0.875, 0.05), (0.9, 0.03), (0.95, 0.0), (1.0, 0.0),
];
const FLOP_BACK_FAR: &[(f32, f32)] = &[
    (0.0, 0.22), (0.765, 0.22), (0.8, 0.38), (0.825, 0.44), (0.84, 0.44),
    (0.855, 0.35), (0.87, 0.3), (0.885, 0.25), (0.9, 0.17), (0.925, 0.13), (0.95, 0.03), (1.0, 0.0),
];
const FLOP_SHADOW_DARK: &[(f32, f32)] = &[
    (0.0, 0.0), (25.0, 0.0), (28.0, 0.005), (34.0, 0.012), (38.6, 0.02), (42.0, 0.03),
    (45.6, 0.04), (49.0, 0.047), (53.0, 0.062), (57.0, 0.077), (64.0, 0.101), (71.0, 0.131),
    (76.0, 0.158), (84.0, 0.203), (90.0, 0.225),
];
const FLOP_SHADOW_END: &[(f32, f32)] = &[
    (0.0, 0.0), (2.0, 0.002), (6.0, 0.01), (10.0, 0.02), (14.5, 0.035), (20.0, 0.057),
    (25.6, 0.082), (31.0, 0.114), (38.6, 0.163), (45.6, 0.213), (53.0, 0.272), (64.0, 0.363),
    (76.0, 0.475), (84.0, 0.551), (90.0, 0.585),
];
const FLOP_SHADOW_STRENGTH: &[(f32, f32)] = &[
    (0.0, 0.0), (2.0, 0.18), (6.0, 0.45), (10.0, 0.66), (14.5, 0.8), (20.0, 0.9), (28.0, 1.0), (180.0, 1.0),
];

struct FlopPose {
    angle: f32,
    back: Vec<(f32, f32)>,
    rest: Vec<(f32, f32)>,
}

fn flop_pose(t: f32, perspective: f32, half: f32) -> FlopPose {
    let a = smooth_curve(FLOP_TURN_PTS, t).clamp(0.0, 180.0);
    let b = 180.0 - a;
    let shown = a < 90.0;

    let hinge = smooth_curve(FLOP_BACK_HINGE, t);
    let far_edge = smooth_curve(FLOP_BACK_FAR, t);
    let back = vec![(hinge, 0.0), (hinge + 0.3 * (far_edge - hinge), 50.0), (far_edge, 100.0)];

    let lift = if shown { a } else { b };
    if lift < 1.0 {
        return FlopPose { angle: a, back, rest: vec![(0.0, 0.0), (0.0, 100.0)] };
    }
    let edge = if shown {
        0.0
    } else {
        let (sb, cb) = b.to_radians().sin_cos();
        (cb * perspective) / (perspective - half * sb)
    };
    let dark = smooth_curve(FLOP_SHADOW_DARK, lift);
    let end = (dark + 0.02).max(smooth_curve(FLOP_SHADOW_END, lift));
    let strength = smooth_curve(FLOP_SHADOW_STRENGTH, lift).min(1.0);
    let at = |x: f32| 100.0 * (edge + x);
    let fade = |x: f32| dark + x * (end - dark);
    let top = 0.8 + 0.1 * ((lift - 28.0) / 30.0).clamp(0.0, 1.0);
    let raw_stops: Vec<(f32, f32)> = if shown {
        vec![
            (top, at(0.0)),
            (top, at((dark - 0.005).max(0.0))),
            (top - 0.06, at(dark + 0.015)),
            ((top - 0.07).min(0.77), at(end - (0.6 * (end - dark)).min(0.08))),
            (0.45, at(end - (0.3 * (end - dark)).min(0.035))),
            (0.0, at(end)),
        ]
    } else {
        vec![
            (0.81, at(0.0)),
            (0.81, at(dark)),
            (0.7, at(fade(0.2))),
            (0.52, at(fade(0.4))),
            (0.3, at(fade(0.6))),
            (0.11, at(fade(0.8))),
            (0.0, at(end)),
        ]
    };
    let mut rest = Vec::with_capacity(raw_stops.len() + 1);
    rest.push((0.0, (at(0.0) - 0.5).max(0.0)));
    for (v, x) in raw_stops {
        rest.push((v * strength, x));
    }
    FlopPose { angle: a, back, rest }
}

pub(super) fn render_flop(
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    direction: Direction,
    t: f32,
    out: &mut [u8],
) {
    let (wf, hf) = (w as f32, h as f32);
    let hw = (wf * 0.5).round() as usize;
    let hh = (hf * 0.5).round() as usize;
    let horizontal_hinge = matches!(direction, Direction::Down | Direction::Up);
    let half = if horizontal_hinge { hh as f32 } else { hw as f32 };
    let perspective = (wf * FLOP_FOCAL).round();
    let t = smooth_curve(FLOP_MOVIE_WARP, t).clamp(0.0, 1.0);
    let pose = flop_pose(t, perspective, half);
    let shown = pose.angle < 90.0;

    // 1. Неподвижный слой: под створкой (`flap`) лежит половина `to`, на неподвижной половине (`rest`) —
    //    половина `from`, затемнённая тенью `pose.rest`.
    for y in 0..h {
        let row_o = y * w * 4;
        for x in 0..w {
            let (is_flap, rest_pct) = match direction {
                Direction::Down => (y < hh, ((y as f32 + 0.5 - hh as f32) / (h - hh).max(1) as f32) * 100.0),
                Direction::Up => (y >= hh, ((hh as f32 - (y as f32 + 0.5)) / hh.max(1) as f32) * 100.0),
                Direction::Right => (x < hw, ((x as f32 + 0.5 - hw as f32) / (w - hw).max(1) as f32) * 100.0),
                Direction::Left => (x >= hw, ((hw as f32 - (x as f32 + 0.5)) / hw.max(1) as f32) * 100.0),
            };
            let o = row_o + x * 4;
            if is_flap {
                out[o..o + 4].copy_from_slice(&to[o..o + 4]);
            } else {
                let shade = eval_gradient_stops(&pose.rest, rest_pct.clamp(0.0, 100.0));
                let light = 1.0 - shade;
                out[o] = (from[o] as f32 * light + 0.5).clamp(0.0, 255.0) as u8;
                out[o + 1] = (from[o + 1] as f32 * light + 0.5).clamp(0.0, 255.0) as u8;
                out[o + 2] = (from[o + 2] as f32 * light + 0.5).clamp(0.0, 255.0) as u8;
                out[o + 3] = 255;
            }
        }
    }

    // 2. Поворачивающаяся створка (слой 2): при `a < 90°` — лицо `from` на половине `flap`,
    //    при `a >= 90°` — оборот `to` на половине `rest`. У самой кромки `a ≈ 90°` створка ребром.
    let base_lift = if shown { pose.angle } else { 180.0 - pose.angle };
    let lift_deg = if shown {
        (base_lift + smooth_curve(FLOP_MOVIE_EARLY_LIFT, t)).min(89.9)
    } else {
        base_lift
    };
    if (90.0 - lift_deg).abs() < 0.05 {
        return;
    }

    let (sin_l, cos_l) = lift_deg.to_radians().sin_cos();
    let flex_ky = if shown { FLOP_FLEX_Y_FRONT } else { 0.0 };
    let flex_kz = if shown { FLOP_FLEX_Z_FRONT } else { FLOP_FLEX_Z_BACK };
    let cam = Camera { at: [0.0, 0.0, perspective], yaw: 0.0, focal: perspective };
    let src = if shown { MeshSource::Outgoing } else { MeshSource::Incoming };
    let face_stops = flop_face_keynote(t);
    let shade_at = |s: f32, hinge_len: f32| -> f32 {
        if shown {
            let seen = |x: f32| {
                let bend = x * (1.0 - x) * sin_l;
                let along = x * cos_l - flex_ky * bend;
                let z = x * sin_l + flex_kz * bend;
                (along * perspective) / (perspective - hinge_len * z).max(1e-6)
            };
            let far_seen = seen(1.0);
            let pct = if far_seen > 1e-6 {
                (seen(s) / far_seen).clamp(0.0, 1.0) * 100.0
            } else {
                100.0
            };
            eval_gradient_stops(&face_stops, pct)
        } else {
            eval_gradient_stops(&pose.back, s * 100.0)
        }
    };

    // Определяем, с какой стороны от сгиба лежит видимая створка и её UV-окно в слайде.
    // При `shown=true` створка лежит на половине `flap`, при `shown=false` — уже перекинута на `rest`.
    let side_is_top_or_left = match direction {
        Direction::Down => shown,   // flap=top -> rest=bottom
        Direction::Up => !shown,    // flap=bottom -> rest=top
        Direction::Right => shown,  // flap=left -> rest=right
        Direction::Left => !shown,  // flap=right -> rest=left
    };

    // Рисуем створку мелкой сеткой (32 полосы) с гибким прогибом Безье вдоль направления от сгиба,
    // чтобы передать и перспективное сужение карточки Keynote 14.5, и многостопный градиент.
    const BANDS: usize = 32;
    let (cols, rows, vertices) = if horizontal_hinge {
        let (h_len, v0, v1, dir_y) = if side_is_top_or_left {
            (hh as f32, 0.0f32, hh as f32 / hf, -1.0f32)
        } else {
            ((h - hh) as f32, hh as f32 / hf, 1.0f32, 1.0f32)
        };
        let hinge_y = hh as f32 - hf * 0.5;
        let mut verts = Vec::with_capacity((BANDS + 1) * 2);
        for r in 0..=BANDS {
            let v_loc = r as f32 / BANDS as f32;
            let s = if dir_y < 0.0 { 1.0 - v_loc } else { v_loc };
            let bend = s * (1.0 - s) * sin_l;
            let y_world = hinge_y + dir_y * h_len * (s * cos_l - flex_ky * bend);
            let z_world = h_len * (s * sin_l + flex_kz * bend);
            let v_tex = v0 + (v1 - v0) * v_loc;
            let shade = shade_at(s, h_len);
            for (u, x_world) in [(0.0f32, -wf * 0.5), (1.0f32, wf * 0.5)] {
                let clip = project(cam, wf, hf, [x_world, y_world, z_world]);
                verts.push(Vertex { x: clip[0], y: clip[1], z: clip[2], w: clip[3], u, v: v_tex, shade, alpha: 1.0 });
            }
        }
        (1usize, BANDS, verts)
    } else {
        let (w_len, u0, u1, dir_x) = if side_is_top_or_left {
            (hw as f32, 0.0f32, hw as f32 / wf, -1.0f32)
        } else {
            ((w - hw) as f32, hw as f32 / wf, 1.0f32, 1.0f32)
        };
        let hinge_x = hw as f32 - wf * 0.5;
        let mut verts = Vec::with_capacity((BANDS + 1) * 2);
        for (v, y_world) in [(0.0f32, -hf * 0.5), (1.0f32, hf * 0.5)] {
            for c in 0..=BANDS {
                let u_loc = c as f32 / BANDS as f32;
                let s = if dir_x < 0.0 { 1.0 - u_loc } else { u_loc };
                let bend = s * (1.0 - s) * sin_l;
                let x_world = hinge_x + dir_x * w_len * (s * cos_l - flex_ky * bend);
                let z_world = w_len * (s * sin_l + flex_kz * bend);
                let u_tex = u0 + (u1 - u0) * u_loc;
                let shade = shade_at(s, w_len);
                let clip = project(cam, wf, hf, [x_world, y_world, z_world]);
                verts.push(Vertex { x: clip[0], y: clip[1], z: clip[2], w: clip[3], u: u_tex, v, shade, alpha: 1.0 });
            }
        }
        (BANDS, 1usize, verts)
    };

    let mesh = SceneMesh { source: src, cols, rows, blend: false, vertices };
    let mut zbuf = vec![1.0f32; w * h];
    draw_meshes(&[mesh], from, to, w, h, &mut zbuf, out);
}

// ============================================================================
// 5. «Мозаика» (`Mosaic`) — 1:1 `mosaicScene` в `app/src/show/glScenes.ts`
// ============================================================================

const MOSAIC_COLS: usize = 8;
const MOSAIC_ROWS: usize = 5;
const MOSAIC_FOCAL: f32 = 1.611;
const MOSAIC_START_OFFSET: f32 = 0.0;
const MOSAIC_WAVE_SPAN: f32 = 0.44;
const MOSAIC_JITTER_SPAN: f32 = 0.2;
const MOSAIC_TILE_DUR: f32 = 0.36;
const MOSAIC_LINEAR_MIX: f32 = 0.7;
const MOSAIC_SHADE_AMP: f32 = 0.34;

/// Детерминированный 32-битный разброс старта плитки в `[0, 1)` — 1:1 `mosaicTileJitter` в `glScenes.ts`.
fn mosaic_tile_jitter(col: usize, row: usize) -> f32 {
    let mut h = ((col as u32 + 1).wrapping_mul(374_761_393))
        .wrapping_add((row as u32 + 1).wrapping_mul(668_265_263))
        .wrapping_add(1_544_638_776);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65_536.0
}

fn mosaic_tile_angle(col: usize, row: usize, direction: Direction, t: f32) -> f32 {
    let wave = match direction {
        Direction::Left => (MOSAIC_COLS - 1 - col) as f32 / (MOSAIC_COLS - 1) as f32,
        Direction::Right => col as f32 / (MOSAIC_COLS - 1) as f32,
        Direction::Down => row as f32 / (MOSAIC_ROWS - 1) as f32,
        Direction::Up => (MOSAIC_ROWS - 1 - row) as f32 / (MOSAIC_ROWS - 1) as f32,
    };
    let start = MOSAIC_START_OFFSET + MOSAIC_WAVE_SPAN * wave + MOSAIC_JITTER_SPAN * mosaic_tile_jitter(col, row);
    let u = ((t - start) / MOSAIC_TILE_DUR).clamp(0.0, 1.0);
    let smooth = u * u * (3.0 - 2.0 * u);
    (MOSAIC_LINEAR_MIX * u + (1.0 - MOSAIC_LINEAR_MIX) * smooth) * 180.0
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_mosaic(
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    direction: Direction,
    t: f32,
    out: &mut [u8],
) {
    fill_black_opaque(out);
    let wf = w as f32;
    let hf = h as f32;
    let focal = MOSAIC_FOCAL * wf;
    let cam = Camera { at: [0.0, 0.0, focal], yaw: 0.0, focal };
    let tw = wf / MOSAIC_COLS as f32;
    let th = hf / MOSAIC_ROWS as f32;
    let horizontal = matches!(direction, Direction::Left | Direction::Right);
    let sign = if matches!(direction, Direction::Left | Direction::Up) { 1.0f32 } else { -1.0 };

    let mut meshes = Vec::with_capacity(MOSAIC_COLS * MOSAIC_ROWS);
    for r in 0..MOSAIC_ROWS {
        let cy = (r as f32 + 0.5) * th - hf * 0.5;
        let v0 = r as f32 / MOSAIC_ROWS as f32;
        let v1 = (r + 1) as f32 / MOSAIC_ROWS as f32;
        for c in 0..MOSAIC_COLS {
            let angle = mosaic_tile_angle(c, r, direction, t);
            if (angle - 90.0).abs() < 0.2 {
                continue;
            }
            let incoming = angle > 90.0;
            let (sin, cos) = angle.to_radians().sin_cos();
            let shade = MOSAIC_SHADE_AMP * (1.0 - cos.abs());
            let cx = (c as f32 + 0.5) * tw - wf * 0.5;
            let u0 = c as f32 / MOSAIC_COLS as f32;
            let u1 = (c + 1) as f32 / MOSAIC_COLS as f32;
            let hw = tw * 0.5;
            let hh = th * 0.5;
            let pt = |lx: f32, ly: f32| -> Vec3 {
                if horizontal {
                    [cx + lx * cos, cy + ly, sign * lx * sin]
                } else {
                    [cx + lx, cy + ly * cos, sign * ly * sin]
                }
            };
            let (u_l, u_r) = if incoming && horizontal { (u1, u0) } else { (u0, u1) };
            let (v_t, v_b) = if incoming && !horizontal { (v1, v0) } else { (v0, v1) };
            let corners = [
                (pt(-hw, -hh), u_l, v_t),
                (pt(hw, -hh), u_r, v_t),
                (pt(-hw, hh), u_l, v_b),
                (pt(hw, hh), u_r, v_b),
            ];
            let mut vertices = Vec::with_capacity(4);
            for (p, u, v) in corners {
                let clip = project(cam, wf, hf, p);
                vertices.push(Vertex {
                    x: clip[0],
                    y: clip[1],
                    z: clip[2],
                    w: clip[3],
                    u,
                    v,
                    shade,
                    alpha: 1.0,
                });
            }
            meshes.push(SceneMesh {
                source: if incoming { MeshSource::Incoming } else { MeshSource::Outgoing },
                cols: 1,
                rows: 1,
                blend: false,
                vertices,
            });
        }
    }

    let mut zbuf = vec![1.0f32; w * h];
    draw_meshes(&meshes, from, to, w, h, &mut zbuf, out);
}

// ============================================================================
// 6. «Цветовые плоскости» (`ColorPlanes`) — 1:1 `colorPlanesScene` в `glScenes.ts`
// ============================================================================

const COLOR_PLANES_FOCAL: f32 = 1.611;
const COLOR_PLANES_ANGLE_PTS: &[(f32, f32)] = &[
    (0.0, 0.0), (0.033, 1.5), (0.067, 3.5), (0.1, 5.7), (0.133, 8.5),
    (0.167, 12.1), (0.2, 17.5), (0.233, 23.6), (0.267, 30.0), (0.3, 37.5),
    (0.333, 45.5), (0.367, 53.8), (0.4, 62.6), (0.433, 71.6), (0.467, 80.8),
    (0.5, 90.0), (0.533, 99.2), (0.567, 108.4), (0.6, 117.4), (0.633, 126.2),
    (0.667, 134.5), (0.7, 142.5), (0.733, 150.0), (0.767, 156.4), (0.8, 162.5),
    (0.833, 167.9), (0.867, 171.5), (0.9, 174.3), (0.933, 176.5), (0.967, 178.5),
    (1.0, 180.0),
];
const COLOR_PLANES_Z_PTS: &[(f32, f32)] = &[
    (0.0, 0.0), (0.033, -0.1), (0.067, -0.16), (0.1, -0.211), (0.133, -0.268),
    (0.167, -0.292), (0.2, -0.278), (0.233, -0.215), (0.267, -0.106), (0.3, 0.042),
    (0.333, 0.203), (0.367, 0.363), (0.4, 0.513), (0.433, 0.636), (0.467, 0.725),
    (0.5, 0.792), (0.533, 0.787), (0.567, 0.768), (0.6, 0.727), (0.633, 0.661),
    (0.667, 0.587), (0.7, 0.5), (0.733, 0.41), (0.767, 0.325), (0.8, 0.245),
    (0.833, 0.173), (0.867, 0.114), (0.9, 0.065), (0.933, 0.035), (0.967, 0.012),
    (1.0, 0.0),
];
const COLOR_PLANES_SEP_PTS: &[(f32, f32)] = &[
    (0.0, 0.0), (0.067, 0.014), (0.1, 0.021), (0.133, 0.039), (0.167, 0.063),
    (0.2, 0.085), (0.233, 0.109), (0.267, 0.136), (0.3, 0.161), (0.333, 0.184),
    (0.367, 0.206), (0.4, 0.222), (0.433, 0.236), (0.5, 0.242), (0.567, 0.236),
    (0.6, 0.222), (0.633, 0.206), (0.667, 0.184), (0.7, 0.161), (0.733, 0.136),
    (0.767, 0.109), (0.8, 0.085), (0.833, 0.063), (0.867, 0.039), (0.9, 0.021),
    (0.933, 0.014), (1.0, 0.0),
];

#[allow(clippy::too_many_arguments)]
pub(super) fn render_color_planes(
    from: &[u8],
    to: &[u8],
    w: usize,
    h: usize,
    direction: Direction,
    t: f32,
    out: &mut [u8],
) {
    fill_black_opaque(out);
    let wf = w as f32;
    let hf = h as f32;
    let focal = COLOR_PLANES_FOCAL * wf;
    let cam = Camera { at: [0.0, 0.0, focal], yaw: 0.0, focal };
    let angle = smooth_curve(COLOR_PLANES_ANGLE_PTS, t);
    let (sin, cos) = angle.to_radians().sin_cos();
    let z0 = smooth_curve(COLOR_PLANES_Z_PTS, t) * wf;
    let horizontal = matches!(direction, Direction::Right | Direction::Left);
    let sep = smooth_curve(COLOR_PLANES_SEP_PTS, t) * if horizontal { wf } else { hf };
    let sign = if matches!(direction, Direction::Right | Direction::Down) { 1.0f32 } else { -1.0 };
    let incoming = t >= 0.5;

    let mut meshes = Vec::with_capacity(3);
    for (ch, z_sign) in [(0usize, -1.0f32), (1usize, 0.0f32), (2usize, 1.0f32)] {
        let zl = z_sign * sep;
        let q = if horizontal {
            Quad {
                origin: [(-wf * 0.5) * cos + sign * zl * sin, -hf * 0.5, z0 + sign * (wf * 0.5) * sin + zl * cos],
                across: [wf * cos, 0.0, -sign * wf * sin],
                down: [0.0, hf, 0.0],
            }
        } else {
            Quad {
                origin: [-wf * 0.5, (-hf * 0.5) * cos + sign * zl * sin, z0 + sign * (hf * 0.5) * sin + zl * cos],
                across: [wf, 0.0, 0.0],
                down: [0.0, hf * cos, -sign * hf * sin],
            }
        };
        let source = if incoming {
            MeshSource::IncomingChannel(ch)
        } else {
            MeshSource::OutgoingChannel(ch)
        };
        let vertices = quad_mesh(cam, wf, hf, q, 4, 4, |u, v| {
            [
                if incoming && horizontal { 1.0 - u } else { u },
                if incoming && !horizontal { 1.0 - v } else { v },
                0.0,
                1.0,
            ]
        });
        meshes.push(SceneMesh { source, cols: 4, rows: 4, blend: true, vertices });
    }

    let mut zbuf = vec![1.0f32; w * h];
    draw_meshes(&meshes, from, to, w, h, &mut zbuf, out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn k108_curves_match_transition_curves_fixture() {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct FlopFlexFixture {
            y_front: f32,
            z_front: f32,
            z_back: f32,
        }
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct K108Fixture {
            reflection_turn: Vec<[f32; 2]>,
            reflection_back: Vec<[f32; 2]>,
            door_turn_bounce: Vec<[f32; 2]>,
            door_turn_calm: Vec<[f32; 2]>,
            flop_turn: Vec<[f32; 2]>,
            flop_early_lift: Vec<[f32; 2]>,
            flop_flex: FlopFlexFixture,
            flop_face_hinge: Vec<[f32; 2]>,
            flop_face_mid: Vec<[f32; 2]>,
            flop_face_far: Vec<[f32; 2]>,
            flop_back_hinge: Vec<[f32; 2]>,
            flop_back_far: Vec<[f32; 2]>,
            flop_shadow_dark: Vec<[f32; 2]>,
            flop_shadow_end: Vec<[f32; 2]>,
            flop_shadow_strength: Vec<[f32; 2]>,
            swoosh_x: Vec<[f32; 2]>,
            swoosh_y: Vec<[f32; 2]>,
            swoosh_scale_keynote: Vec<[f32; 2]>,
        }
        #[derive(serde::Deserialize)]
        struct K108WarpFixture {
            reflection: Vec<[f32; 2]>,
            door: Vec<[f32; 2]>,
            swoosh: Vec<[f32; 2]>,
            flop: Vec<[f32; 2]>,
        }
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct MosaicFixture {
            cols: usize,
            rows: usize,
            focal: f32,
            start_offset: f32,
            wave_span: f32,
            jitter_span: f32,
            tile_dur: f32,
            linear_mix: f32,
            shade_amp: f32,
            jitter_probes: Vec<(usize, usize, f32)>,
        }
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct ColorPlanesFixture {
            focal: f32,
            angle: Vec<[f32; 2]>,
            z: Vec<[f32; 2]>,
            sep: Vec<[f32; 2]>,
        }
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct RootFixture {
            k108: K108Fixture,
            k108_movie_warp: K108WarpFixture,
            mosaic: MosaicFixture,
            color_planes: ColorPlanesFixture,
        }

        let raw = include_str!("../../tests/fixtures/transition_curves.json");
        let root: RootFixture = serde_json::from_str(raw).expect("valid transition_curves.json");
        let f = root.k108;
        let w = root.k108_movie_warp;
        let mf = root.mosaic;
        let cp = root.color_planes;

        let check = |name: &str, pts: &[(f32, f32)], expected: &[[f32; 2]]| {
            for &[t, val] in expected {
                let got = smooth_curve(pts, t);
                assert!((got - val).abs() < 1e-2, "{name}({t}): got={got}, expected={val}");
            }
        };
        check("reflectionTurn", REFLECTION_TURN_PTS, &f.reflection_turn);
        check("reflectionBack", REFLECTION_BACK_PTS, &f.reflection_back);
        check("doorTurnBounce", DOOR_TURN_BOUNCE_PTS, &f.door_turn_bounce);
        check("doorTurnCalm", DOOR_TURN_CALM_PTS, &f.door_turn_calm);
        check("flopTurn", FLOP_TURN_PTS, &f.flop_turn);
        check("flopEarlyLift", FLOP_MOVIE_EARLY_LIFT, &f.flop_early_lift);
        assert!((FLOP_FLEX_Y_FRONT - f.flop_flex.y_front).abs() < 1e-4, "flopFlex.yFront mismatch");
        assert!((FLOP_FLEX_Z_FRONT - f.flop_flex.z_front).abs() < 1e-4, "flopFlex.zFront mismatch");
        assert!((FLOP_FLEX_Z_BACK - f.flop_flex.z_back).abs() < 1e-4, "flopFlex.zBack mismatch");
        check("flopFaceHinge", FLOP_FACE_HINGE, &f.flop_face_hinge);
        check("flopFaceMid", FLOP_FACE_MID, &f.flop_face_mid);
        check("flopFaceFar", FLOP_FACE_FAR, &f.flop_face_far);
        check("flopBackHinge", FLOP_BACK_HINGE, &f.flop_back_hinge);
        check("flopBackFar", FLOP_BACK_FAR, &f.flop_back_far);
        check("flopShadowDark", FLOP_SHADOW_DARK, &f.flop_shadow_dark);
        check("flopShadowEnd", FLOP_SHADOW_END, &f.flop_shadow_end);
        check("flopShadowStrength", FLOP_SHADOW_STRENGTH, &f.flop_shadow_strength);
        check("swooshX", SWOOSH_X_PTS, &f.swoosh_x);
        check("swooshY", SWOOSH_Y_PTS, &f.swoosh_y);
        check("swooshScaleKeynote", SWOOSH_SCALE_PTS, &f.swoosh_scale_keynote);
        check("reflectionWarp", REFLECTION_MOVIE_WARP, &w.reflection);
        check("doorWarp", DOOR_MOVIE_WARP, &w.door);
        check("swooshWarp", SWOOSH_MOVIE_WARP, &w.swoosh);
        check("flopWarp", FLOP_MOVIE_WARP, &w.flop);

        assert_eq!(MOSAIC_COLS, mf.cols);
        assert_eq!(MOSAIC_ROWS, mf.rows);
        assert!((MOSAIC_FOCAL - mf.focal).abs() < 1e-4);
        assert!((MOSAIC_START_OFFSET - mf.start_offset).abs() < 1e-4);
        assert!((MOSAIC_WAVE_SPAN - mf.wave_span).abs() < 1e-4);
        assert!((MOSAIC_JITTER_SPAN - mf.jitter_span).abs() < 1e-4);
        assert!((MOSAIC_TILE_DUR - mf.tile_dur).abs() < 1e-4);
        assert!((MOSAIC_LINEAR_MIX - mf.linear_mix).abs() < 1e-4);
        assert!((MOSAIC_SHADE_AMP - mf.shade_amp).abs() < 1e-4);
        for &(col, row, expected) in &mf.jitter_probes {
            let got = mosaic_tile_jitter(col, row);
            assert!((got - expected).abs() < 1e-6, "mosaic_tile_jitter({col},{row}): got={got}, expected={expected}");
        }

        assert!((COLOR_PLANES_FOCAL - cp.focal).abs() < 1e-4);
        check("colorPlanesAngle", COLOR_PLANES_ANGLE_PTS, &cp.angle);
        check("colorPlanesZ", COLOR_PLANES_Z_PTS, &cp.z);
        check("colorPlanesSep", COLOR_PLANES_SEP_PTS, &cp.sep);

        // Проверяем строгое возрастание и точные концы [0..1] всех 4 калибровок фазы фильма.
        for (name, warp) in [
            ("reflectionWarp", REFLECTION_MOVIE_WARP),
            ("doorWarp", DOOR_MOVIE_WARP),
            ("swooshWarp", SWOOSH_MOVIE_WARP),
            ("flopWarp", FLOP_MOVIE_WARP),
        ] {
            assert!((smooth_curve(warp, 0.0) - 0.0).abs() < 1e-6, "{name}(0) != 0");
            assert!((smooth_curve(warp, 1.0) - 1.0).abs() < 1e-6, "{name}(1) != 1");
            let mut prev = -1.0f32;
            for step in 0..=100 {
                let v = smooth_curve(warp, step as f32 / 100.0);
                assert!(v >= prev - 1e-6 && (0.0..=1.0).contains(&v), "{name} не монотонна на шаге {step}: {prev} -> {v}");
                prev = v;
            }
        }
    }

    #[test]
    fn all_four_k108_transitions_produce_valid_midframes_and_distinct_geometry() {
        let (w, h) = (160usize, 90usize);
        let mut from = vec![0u8; w * h * 4];
        let mut to = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                from[i..i + 4].copy_from_slice(&[220, 40, 40, 255]);
                to[i..i + 4].copy_from_slice(&[30, 120, 235, 255]);
            }
        }
        let mut out = vec![0u8; w * h * 4];

        // 1. Reflection: на t=0.5 видны обе стены (красная и синяя) + чёрный потолок сверху.
        render_reflection(&from, &to, w, h, Direction::Left, 0.5, &mut out);
        assert!(out[4 * (w / 2)] < 20, "Reflection t=0.5: потолок сверху по центру должен быть чёрным");
        let has_red = out.chunks_exact(4).any(|p| p[0] > 100 && p[2] < 60);
        let has_blue = out.chunks_exact(4).any(|p| p[2] > 100 && p[0] < 60);
        assert!(has_red && has_blue, "Reflection t=0.5: должны быть видны обе стены");

        // 2. RevolvingDoor: на t=0.30 створка уже пересекла 0° (без чёрной кромки справа и сверху),
        //    на t=0.46 старая створка ушла влево (полупрозрачная), справа открылась новая.
        render_revolving_door(&from, &to, w, h, Direction::Left, true, 0.30, &mut out);
        let right_mid = &out[4 * ((h / 2) * w + (w - 1))..4 * ((h / 2) * w + (w - 1)) + 4];
        let top_mid = &out[4 * (w / 2)..4 * (w / 2) + 4];
        assert!(right_mid[0] > 100, "RevolvingDoor t=0.30: правый край не должен быть чёрным: {right_mid:?}");
        assert!(top_mid[0] > 100, "RevolvingDoor t=0.30: верхний край не должен быть чёрным: {top_mid:?}");

        render_revolving_door(&from, &to, w, h, Direction::Left, true, 0.46, &mut out);
        assert!(out.chunks_exact(4).any(|p| p[0] > 100), "RevolvingDoor t=0.46: должна быть видна старая створка");
        assert!(out.chunks_exact(4).any(|p| p[2] > 150 && p[0] < 60), "RevolvingDoor t=0.46: должна быть видна новая створка");

        // 3. Swoosh: на t=0.70 фон красный, в правой части летит синяя карточка.
        render_swoosh(&from, &to, w, h, SwooshFrom::Left, 0.70, &mut out);
        assert!(out[0] > 200 && out[2] < 60, "Swoosh t=0.70: верхний левый угол — старый красный слайд");
        assert!(out.chunks_exact(4).any(|p| p[2] > 140 && p[0] < 60), "Swoosh t=0.70: видна синяя летящая карточка");

        // 4. Flop (Down): на t=0.50 верхняя часть открыта новым синим (с поднятой красной створкой),
        //    нижняя — красный с тенью у сгиба; на t=0.85 створка уже перекинута синим вниз.
        render_flop(&from, &to, w, h, Direction::Down, 0.50, &mut out);
        let top_px = &out[4 * (2 * w + w / 2)..4 * (2 * w + w / 2) + 4];
        let bot_px = &out[4 * ((h - 3) * w + w / 2)..4 * ((h - 3) * w + w / 2) + 4];
        assert!(top_px[2] > 180 || top_px[0] > 100, "Flop t=0.50: верхняя половина не чёрная: {top_px:?}");
        assert!(bot_px[0] > 180 && bot_px[2] < 60, "Flop t=0.50: нижний край — красный старый слайд: {bot_px:?}");

        render_flop(&from, &to, w, h, Direction::Down, 0.85, &mut out);
        let top85 = &out[4 * (2 * w + w / 2)..4 * (2 * w + w / 2) + 4];
        assert!(top85[2] > 180 && top85[0] < 60, "Flop t=0.85: верхняя половина полностью синяя: {top85:?}");

        // 5. Mosaic (Left): на t=0.50 видны и красные старые плитки слева, и синие новые справа, и чёрные зазоры.
        render_mosaic(&from, &to, w, h, Direction::Left, 0.50, &mut out);
        assert!(out.chunks_exact(4).any(|p| p[0] > 150 && p[2] < 60), "Mosaic t=0.50: видны старые красные плитки");
        assert!(out.chunks_exact(4).any(|p| p[2] > 150 && p[0] < 60), "Mosaic t=0.50: видны новые синие плитки");
        assert!(out.chunks_exact(4).any(|p| p[0] < 10 && p[1] < 10 && p[2] < 10), "Mosaic t=0.50: видны чёрные зазоры");

        // 6. ColorPlanes (Right): на t=0.50 R-плоскость слева, G ребром, B-плоскость справа (как кадр f=165 Keynote 14.5).
        let mut white_to = vec![240u8; w * h * 4];
        for px in white_to.chunks_exact_mut(4) {
            px[3] = 255;
        }
        render_color_planes(&from, &white_to, w, h, Direction::Right, 0.50, &mut out);
        let left_mid = &out[4 * ((h / 2) * w + 4)..4 * ((h / 2) * w + 4) + 4];
        let center_mid = &out[4 * ((h / 2) * w + w / 2)..4 * ((h / 2) * w + w / 2) + 4];
        let right_mid = &out[4 * ((h / 2) * w + w - 5)..4 * ((h / 2) * w + w - 5) + 4];
        assert!(left_mid[0] > 180 && left_mid[2] < 20, "ColorPlanes t=0.50: слева чистая R-плоскость: {left_mid:?}");
        assert!(center_mid[0] < 20 && center_mid[1] < 20 && center_mid[2] < 20, "ColorPlanes t=0.50: центр чёрный (G ребром): {center_mid:?}");
        assert!(right_mid[2] > 180 && right_mid[0] < 20, "ColorPlanes t=0.50: справа чистая B-плоскость: {right_mid:?}");
        render_color_planes(&from, &white_to, w, h, Direction::Right, 1.0, &mut out);
        let center = &out[4 * ((h / 2) * w + w / 2)..4 * ((h / 2) * w + w / 2) + 4];
        assert_eq!(center, &[240, 240, 240, 255], "ColorPlanes t=1.0: RGB сходятся обратно в исходный цвет");
    }
}
