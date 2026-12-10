//! Кроссплатформенный композитинг живых видеокадров в сцену слайда:
//! раскладывает готовую векторную сцену `Scene` на статичные слои (под видео и над видео,
//! сохраняя тень под видео, обводку/подписи и перекрывающие объекты поверх видео) и быстро
//! накладывает декодированный RGBA-кадр видео с точной аффинной матрицей (поворот, зеркало,
//! вложенные группы, прозрачность и билинейное сглаживание).
use std::collections::HashMap;

use mk_model::{MediaId, ObjectId};
use mk_render::{GroupNode, Node, PathData, PathEl, Scene, Transform};

/// Декодированный кадр встроенного видеоролика (straight RGBA8, 4 байта на пиксель).
#[derive(Clone, Debug)]
pub struct DecodedVideoFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Абстрактный источник видеокадров (на macOS — системный AVFoundation; в тестах — мок).
pub trait VideoFrameSource {
    /// Реальная длительность видеофайла (мс), если известна декодеру.
    fn duration_ms(&self, media: &MediaId) -> Option<u64>;
    /// Получить кадр видео `media` в момент `source_ms` (мс от начала исходного файла).
    fn frame_at(&mut self, media: &MediaId, source_ms: f64) -> Option<&DecodedVideoFrame>;
    /// Получить кадр видео `media` для конкретного видеообъекта `stream_key` в момент `source_ms`.
    /// Позволяет двум объектам на одном слайде с общим `MediaId` держать независимые
    /// потоковые декодеры без переоткрытия файла на каждом кадре.
    fn frame_at_stream(
        &mut self,
        _stream_key: &ObjectId,
        media: &MediaId,
        source_ms: f64,
    ) -> Option<&DecodedVideoFrame> {
        self.frame_at(media, source_ms)
    }
}

/// Матрица преобразования Y'CbCr → RGB (видеодиапазон 16..235 / 16..240) для компактных NV12-кадров.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YCbCrMatrix {
    Bt601,
    Bt709,
    Bt2020,
}

/// Компактный декодированный видеокадр в формате NV12 (`420v`: плоскость Y `W×H` и
/// чередующаяся плоскость CbCr `W×(H/2)` — 1,5 байта на пиксель против 4 байт у RGBA8).
#[derive(Clone, Debug)]
pub struct Nv12Frame {
    pub width: u32,
    pub height: u32,
    pub y_plane: Vec<u8>,
    pub uv_plane: Vec<u8>,
    pub matrix: YCbCrMatrix,
}

impl Nv12Frame {
    pub fn byte_len(&self) -> usize {
        self.y_plane.len().saturating_add(self.uv_plane.len())
    }

    /// Распаковать NV12 (video range) в `straight RGBA8` с учётом поворота `rotation_deg`,
    /// переиспользуя буфер `out.rgba` без лишних аллокаций.
    pub fn decode_to_rgba(&self, rotation_deg: i32, out: &mut DecodedVideoFrame) {
        let w = self.width as usize;
        let h = self.height as usize;
        if w == 0 || h == 0 {
            out.width = 0;
            out.height = 0;
            out.rgba.clear();
            return;
        }
        let uv_w = w.div_ceil(2);
        let uv_h = h.div_ceil(2);
        if self.y_plane.len() < w * h || self.uv_plane.len() < uv_w * 2 * uv_h {
            return;
        }

        let (out_w, out_h) = match rotation_deg {
            90 | 270 => (h, w),
            _ => (w, h),
        };
        out.width = out_w as u32;
        out.height = out_h as u32;
        out.rgba.resize(out_w * out_h * 4, 0);

        // Коэффициенты Q14 (16384 = 1.0) для видеодиапазона:
        // c = (Y - 16) * (255/219), d = (Cb - 128) * (255/224), e = (Cr - 128) * (255/224).
        // R = c + rv*e, G = c - gu*d - gv*e, B = c + bu*d.
        const Y_MUL: i32 = 19077; // round(16384 * 255 / 219)
        let (rv, gu, gv, bu): (i32, i32, i32, i32) = match self.matrix {
            YCbCrMatrix::Bt601 => (26149, 6419, 13320, 33050),
            YCbCrMatrix::Bt709 => (29370, 3494, 8731, 34607),
            YCbCrMatrix::Bt2020 => (27502, 3069, 10656, 35088),
        };

        let y_plane = &self.y_plane;
        let uv_plane = &self.uv_plane;
        let dst = &mut out.rgba;

        if rotation_deg == 0 {
            for y in 0..h {
                let y_row = &y_plane[y * w..(y + 1) * w];
                let uv_row = &uv_plane[(y >> 1) * (uv_w * 2)..((y >> 1) + 1) * (uv_w * 2)];
                let dst_row = &mut dst[y * out_w * 4..(y + 1) * out_w * 4];
                for x in 0..w {
                    let cy = ((y_row[x] as i32) - 16).max(0) * Y_MUL;
                    let uv_i = (x >> 1) * 2;
                    let cb = uv_row[uv_i] as i32 - 128;
                    let cr = uv_row[uv_i + 1] as i32 - 128;
                    let r = ((cy + rv * cr + 8192) >> 14).clamp(0, 255) as u8;
                    let g = ((cy - gu * cb - gv * cr + 8192) >> 14).clamp(0, 255) as u8;
                    let b = ((cy + bu * cb + 8192) >> 14).clamp(0, 255) as u8;
                    let d = x * 4;
                    dst_row[d] = r;
                    dst_row[d + 1] = g;
                    dst_row[d + 2] = b;
                    dst_row[d + 3] = 255;
                }
            }
        } else {
            for y in 0..h {
                let y_row = &y_plane[y * w..(y + 1) * w];
                let uv_row = &uv_plane[(y >> 1) * (uv_w * 2)..((y >> 1) + 1) * (uv_w * 2)];
                for x in 0..w {
                    let cy = ((y_row[x] as i32) - 16).max(0) * Y_MUL;
                    let uv_i = (x >> 1) * 2;
                    let cb = uv_row[uv_i] as i32 - 128;
                    let cr = uv_row[uv_i + 1] as i32 - 128;
                    let r = ((cy + rv * cr + 8192) >> 14).clamp(0, 255) as u8;
                    let g = ((cy - gu * cb - gv * cr + 8192) >> 14).clamp(0, 255) as u8;
                    let b = ((cy + bu * cb + 8192) >> 14).clamp(0, 255) as u8;
                    let (dx, dy) = match rotation_deg {
                        90 => (h - 1 - y, x),
                        180 => (w - 1 - x, h - 1 - y),
                        270 => (y, w - 1 - x),
                        _ => (x, y),
                    };
                    let d = (dy * out_w + dx) * 4;
                    dst[d] = r;
                    dst[d + 1] = g;
                    dst[d + 2] = b;
                    dst[d + 3] = 255;
                }
            }
        }
    }
}

/// Потолок памяти окна обратного хода (`LoopBackAndForth`) для HD/1080p видео (64 МБ).
pub const REVERSE_WINDOW_BUDGET_HD_BYTES: usize = 64 * 1024 * 1024;
/// Потолок памяти окна обратного хода (`LoopBackAndForth`) для 4K-видео (192 МБ → ≈15 кадров NV12 ≈ 0,5 с за один seek).
pub const REVERSE_WINDOW_BUDGET_UHD_BYTES: usize = 192 * 1024 * 1024;
/// Порог компактного размера одного кадра (6 МБ ≈ >1440p в NV12), выше которого включается 4K-бюджет.
const REVERSE_WINDOW_UHD_THRESHOLD_BYTES: usize = 6 * 1024 * 1024;

/// Подобрать потолок памяти для буфера обратного воспроизведения по компактному размеру кадра.
pub fn reverse_window_budget_bytes(compact_frame_bytes: usize) -> usize {
    if compact_frame_bytes > REVERSE_WINDOW_UHD_THRESHOLD_BYTES {
        REVERSE_WINDOW_BUDGET_UHD_BYTES
    } else {
        REVERSE_WINDOW_BUDGET_HD_BYTES
    }
}

/// Длина окна обратного чтения (мс) при `LoopBackAndForth` исходя из компактного размера кадра и fps.
pub fn reverse_window_span_ms(compact_frame_bytes: usize, nominal_fps: f64, max_span_ms: f64) -> f64 {
    let budget = reverse_window_budget_bytes(compact_frame_bytes);
    let max_frames = (budget / compact_frame_bytes.max(1)).max(2);
    let usable = (max_frames as f64 - 1.5).max(1.0);
    let span = usable * 1000.0 / nominal_fps.max(1.0);
    span.clamp(80.0, max_span_ms)
}

/// Подобрать уменьшенный размер декодирования `(width, height)` в исходной ориентации дорожки,
/// если видео всегда рисуется заметно мельче своего исходного разрешения (например, 4K-ролик
/// при экспорте в 1080p или в окне PiP). Возвращает `None`, если нужно декодировать в исходном размере.
pub fn compute_decode_target_size(
    nat_w: u32,
    nat_h: u32,
    rotation_deg: i32,
    max_rendered_w: f32,
    max_rendered_h: f32,
) -> Option<(u32, u32)> {
    if nat_w < 32 || nat_h < 32 || max_rendered_w <= 0.0 || max_rendered_h <= 0.0 {
        return None;
    }
    let (disp_w, disp_h) = match rotation_deg {
        90 | 270 => (nat_h as f32, nat_w as f32),
        _ => (nat_w as f32, nat_h as f32),
    };
    let scale = (max_rendered_w / disp_w).max(max_rendered_h / disp_h);
    // Оставляем запас 5 % на поворот/билинейную фильтрацию и не трогаем видео, близкое к 1:1.
    if !scale.is_finite() || scale * 1.05 >= 0.92 {
        return None;
    }
    let dec_w = (((nat_w as f32 * scale * 1.05).ceil() as u32).saturating_add(1) & !1).clamp(16, nat_w);
    let dec_h = (((nat_h as f32 * scale * 1.05).ceil() as u32).saturating_add(1) & !1).clamp(16, nat_h);
    if dec_w >= nat_w || dec_h >= nat_h {
        return None;
    }
    Some((dec_w, dec_h))
}

/// Затухание отражения видео (повторяет `mk_render::Fade` и кривую Keynote 14.5 `(1 - t)^1.75`).
#[derive(Clone, Copy, Debug)]
pub struct VideoReflectionFade {
    /// Координаты затухания в локальном пространстве группы отражения (до `reflected.transform`).
    pub y_from: f32,
    pub y_to: f32,
    /// Прозрачность у линии сгиба (`y_from`), спадающая до 0 к `y_to`.
    pub opacity: f32,
    /// Аффинный перевод локальных координат видео `(lx, ly)` в `ry` пространства группы отражения
    /// (учитывает и `flip_vertical`, и вложенную матрицу горизонтального отражения повёрнутого видео).
    pub fade_y_x: f32,
    pub fade_y_y: f32,
    pub fade_y_offset: f32,
}

impl VideoReflectionFade {
    /// Множитель прозрачности отражения `[0..opacity]` для локальной точки `(lx, ly)` видео.
    #[inline]
    pub fn alpha_at(&self, lx: f32, ly: f32) -> f32 {
        let ry = self.fade_y_x * lx + self.fade_y_y * ly + self.fade_y_offset;
        let lo = self.y_from.min(self.y_to);
        let hi = self.y_from.max(self.y_to);
        if ry < lo || ry > hi {
            return 0.0;
        }
        let span = self.y_to - self.y_from;
        if span.abs() < 1e-6 {
            return 0.0;
        }
        let t = ((ry - self.y_from) / span).clamp(0.0, 1.0);
        self.opacity.clamp(0.0, 1.0) * (1.0 - t).powf(1.75)
    }
}

/// Геометрия видеообъекта (или его отражения) в пиксельных координатах итогового кадра фильма.
#[derive(Clone, Debug)]
pub struct VideoPlacement {
    pub object_id: ObjectId,
    pub media: MediaId,
    pub local_w: f32,
    pub local_h: f32,
    /// Переводит локальные координаты видео `[0..local_w, 0..local_h]` в пиксели кадра фильма.
    pub canvas_transform: Transform,
    pub opacity: f32,
    /// Если `Some`, этот слой — живое отражение видео с вертикальным градиентом затухания.
    pub reflection_fade: Option<VideoReflectionFade>,
}

/// Последовательный слой сцены с живым видео: статичный растр (фон / тень / обводка / объекты)
/// или живой видеокадр в точном Z-порядке слайда.
pub enum SplitSceneLayer {
    Static(Scene),
    Video(VideoPlacement),
}

/// Разложенная сцена с живыми видео в точном Z-порядке.
pub struct SplitVideoScene {
    pub layers: Vec<SplitSceneLayer>,
}

/// Вычислить преобразование координат слайда в пиксели кадра `dst_w × dst_h`
/// (повторяет расчёт `mk_render::rasterize_rgba`).
pub fn slide_to_canvas_transform(slide_w: f64, slide_h: f64, dst_w: u32, dst_h: u32) -> Transform {
    let sx = dst_w as f32 / slide_w.max(1.0) as f32;
    let sy = dst_h as f32 / slide_h.max(1.0) as f32;
    let scale = sx.min(sy);
    let tx = (dst_w as f32 - slide_w as f32 * scale) * 0.5;
    let ty = (dst_h as f32 - slide_h as f32 * scale) * 0.5;
    Transform { a: scale, b: 0.0, c: 0.0, d: scale, e: tx, f: ty }
}

/// Разделить сцену слайда на чередующиеся статичные и видео-слои в точном Z-порядке.
/// Видеообъекты, скрытые стадией сборки (их нет в `scene.nodes`), в результат не попадают.
pub fn split_scene_for_videos(
    scene: &Scene,
    video_info: &HashMap<ObjectId, (MediaId, f32, f32)>,
    dst_w: u32,
    dst_h: u32,
) -> SplitVideoScene {
    let slide_to_canvas = slide_to_canvas_transform(scene.size.width, scene.size.height, dst_w, dst_h);
    let mut layers: Vec<SplitSceneLayer> = Vec::new();
    let mut pending_nodes: Vec<Node> = Vec::new();

    let flush_static = |pending: &mut Vec<Node>, out: &mut Vec<SplitSceneLayer>| {
        if !pending.is_empty() {
            out.push(SplitSceneLayer::Static(Scene {
                size: scene.size,
                fonts: scene.fonts.clone(),
                nodes: std::mem::take(pending),
            }));
        }
    };

    for node in &scene.nodes {
        let mut node_videos = Vec::new();
        collect_node_videos(node, &slide_to_canvas, 1.0, video_info, &mut node_videos);

        if node_videos.is_empty() {
            pending_nodes.push(node.clone());
            continue;
        }

        // Оставляем базовую часть узла видео под живым кадром (сохраняя фон, тень и подложку),
        // но убираем статичный постер отражения (и постер полупрозрачного видео без тени),
        // чтобы они не просвечивали сквозь живой полупрозрачный кадр.
        if let Some(base) = strip_video_base_node(node, 1.0, video_info) {
            pending_nodes.push(base);
        }
        flush_static(&mut pending_nodes, &mut layers);

        for vp in node_videos {
            layers.push(SplitSceneLayer::Video(vp));
        }

        if let Some(ov) = strip_video_fill_keep_overlay(node, video_info) {
            pending_nodes.push(ov);
        }
    }

    flush_static(&mut pending_nodes, &mut layers);
    SplitVideoScene { layers }
}

fn collect_node_videos(
    node: &Node,
    parent_tf: &Transform,
    parent_opacity: f32,
    video_info: &HashMap<ObjectId, (MediaId, f32, f32)>,
    out: &mut Vec<VideoPlacement>,
) {
    let Node::Group(g) = node else {
        return;
    };
    let world_tf = g.transform.then(parent_tf);
    let opacity = (parent_opacity * g.opacity).clamp(0.0, 1.0);

    if let Some(obj_id) = &g.object {
        if let Some((media, w, h)) = video_info.get(obj_id) {
            let (local_w, local_h) = infer_video_local_size(&g.children).unwrap_or((*w, *h));

            // Сначала отражение (если оно есть у объекта): в `build.rs` группа отражения
            // с `fade.is_some()` лежит перед основным содержимым (для повёрнутого объекта
            // содержит вложенную группу `inner_refl`, отражённую относительно горизонтального пола).
            for child in &g.children {
                if let Node::Group(refl) = child {
                    if let Some(fade) = refl.fade {
                        let inner_tf = find_video_content_transform(&refl.children);
                        let refl_canvas_tf = inner_tf.then(&refl.transform).then(&world_tf);
                        let refl_opacity = (opacity * refl.opacity).clamp(0.0, 1.0);
                        out.push(VideoPlacement {
                            object_id: obj_id.clone(),
                            media: media.clone(),
                            local_w,
                            local_h,
                            canvas_transform: refl_canvas_tf,
                            opacity: refl_opacity,
                            reflection_fade: Some(VideoReflectionFade {
                                y_from: fade.y_from,
                                y_to: fade.y_to,
                                opacity: fade.opacity,
                                fade_y_x: inner_tf.b,
                                fade_y_y: inner_tf.d,
                                fade_y_offset: inner_tf.f,
                            }),
                        });
                    }
                }
            }

            // Внутри GroupNode видео первым визуальным ребёнком после тени/отражения идёт
            // обёртка `mirror` с `Transform::flip(...)` (см. crates/render/src/build.rs).
            let flip_tf = find_video_content_transform(&g.children);
            let canvas_transform = flip_tf.then(&world_tf);
            out.push(VideoPlacement {
                object_id: obj_id.clone(),
                media: media.clone(),
                local_w,
                local_h,
                canvas_transform,
                opacity,
                reflection_fade: None,
            });
            return;
        }
    }

    for child in &g.children {
        collect_node_videos(child, &world_tf, opacity, video_info, out);
    }
}

/// Вычислить размер ограничивающего прямоугольника пути `PathData`.
fn path_bbox_size(path: &PathData) -> Option<(f32, f32)> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut touch = |x: f32, y: f32| {
        if x < min_x { min_x = x; }
        if x > max_x { max_x = x; }
        if y < min_y { min_y = y; }
        if y > max_y { max_y = y; }
    };
    for el in &path.0 {
        match *el {
            PathEl::MoveTo(x, y) | PathEl::LineTo(x, y) => touch(x, y),
            PathEl::QuadTo(a, b, x, y) => {
                touch(a, b);
                touch(x, y);
            }
            PathEl::CubicTo(a, b, c, d, x, y) => {
                touch(a, b);
                touch(c, d);
                touch(x, y);
            }
            PathEl::Close => {}
        }
    }
    if min_x.is_finite() && max_x > min_x && max_y > min_y {
        Some((max_x - min_x, max_y - min_y))
    } else {
        None
    }
}

/// Определить локальный размер `(w, h)` видео внутри его `GroupNode` по постеру `ImageNode`
/// или прямоугольнику заглушки `PathNode`. Это важно для crossfade в Magic Move, когда
/// два узла с одним `ObjectId` имеют разные размеры на слайдах `from` и `to`.
fn infer_video_local_size(children: &[Node]) -> Option<(f32, f32)> {
    for child in children {
        match child {
            Node::Group(inner) if inner.fade.is_some() || inner.blur > 0.0 => continue,
            Node::Group(inner) => {
                if let Some(sz) = infer_video_local_size(&inner.children) {
                    return Some(sz);
                }
            }
            Node::Image(img) if img.width > 0.0 && img.height > 0.0 => {
                return Some((img.width, img.height));
            }
            Node::Path(p) if p.stroke.is_none() => {
                if let Some(sz) = path_bbox_size(&p.path) {
                    return Some(sz);
                }
            }
            _ => {}
        }
    }
    None
}

/// Подготовить базовый (нижний) статичный слой узла видео:
/// - всегда убирает статичное отражение (`fade.is_some()`), чтобы постер не просвечивал сквозь живое отражение;
/// - при `opacity < 1.0` и отсутствии SVG-тени (`shadow.is_none()`) также убирает постер/заглушку,
///   чтобы они не просвечивали сквозь полупрозрачный живой кадр (например, при crossfade в Magic Move).
fn strip_video_base_node(
    node: &Node,
    parent_opacity: f32,
    video_info: &HashMap<ObjectId, (MediaId, f32, f32)>,
) -> Option<Node> {
    let Node::Group(g) = node else {
        return Some(node.clone());
    };
    let opacity = (parent_opacity * g.opacity).clamp(0.0, 1.0);
    if let Some(obj_id) = &g.object {
        if video_info.contains_key(obj_id) {
            let strip_fill = opacity < 0.999 && g.shadow.is_none();
            let mut kept = Vec::with_capacity(g.children.len());
            for child in &g.children {
                match child {
                    // Статичное отражение заменяется живым видео-слоем (обводка отражения идёт в overlay).
                    Node::Group(inner) if inner.fade.is_some() => {}
                    // Контактная/искривлённая тень всегда остаётся в нижнем слое.
                    Node::Group(inner) if inner.blur > 0.0 => kept.push(child.clone()),
                    // При полупрозрачности без SVG-тени не кладём статичный постер/заглушку под живой кадр.
                    Node::Group(inner) if strip_fill && (inner.clip.is_some() || inner.object.is_none()) => {}
                    Node::Path(_) if strip_fill => {}
                    Node::Image(_) if strip_fill => {}
                    _ => kept.push(child.clone()),
                }
            }
            if kept.is_empty() {
                return None;
            }
            let mut copy = g.clone();
            copy.children = kept;
            return Some(Node::Group(copy));
        }
    }

    let mut kept_children = Vec::with_capacity(g.children.len());
    for child in &g.children {
        if let Some(c) = strip_video_base_node(child, opacity, video_info) {
            kept_children.push(c);
        }
    }
    if kept_children.is_empty() {
        return None;
    }
    let mut copy = g.clone();
    copy.children = kept_children;
    Some(Node::Group(copy))
}

/// Рекурсивно найти преобразование обёрток содержимого видео (обёртка `inner_refl` у
/// горизонтального отражения повёрнутого объекта и/или `mirror` при `flip_horizontal || flip_vertical`).
fn find_video_content_transform(children: &[Node]) -> Transform {
    for child in children {
        if let Node::Group(inner) = child {
            if inner.fade.is_none()
                && inner.blur == 0.0
                && inner.object.is_none()
                && inner.clip.is_none()
                && !inner.children.is_empty()
                && !contains_glyphs(child)
            {
                return find_video_content_transform(&inner.children).then(&inner.transform);
            }
        }
    }
    Transform::IDENTITY
}

fn contains_glyphs(node: &Node) -> bool {
    match node {
        Node::Glyphs(_) => true,
        Node::Group(g) => g.children.iter().any(contains_glyphs),
        _ => false,
    }
}

/// Выбрать из списка детей видеообъекта только накладные элементы (обводки и подписи).
fn collect_video_overlay_children(children: &[Node]) -> Vec<Node> {
    let mut kept = Vec::new();
    for child in children {
        match child {
            Node::Group(inner) if inner.fade.is_some() => {
                // Внутри отражения оставляем только отражённую обводку/подписи с тем же `fade` и `transform`.
                let refl_kept = collect_video_overlay_children(&inner.children);
                if !refl_kept.is_empty() {
                    kept.push(Node::Group(GroupNode {
                        transform: inner.transform,
                        opacity: inner.opacity,
                        fade: inner.fade,
                        children: refl_kept,
                        ..Default::default()
                    }));
                }
            }
            Node::Group(inner) if inner.blur > 0.0 || inner.clip.is_some() => {}
            Node::Path(p) if p.stroke.is_some() => kept.push(child.clone()),
            Node::Path(_) => {}
            Node::Glyphs(_) => kept.push(child.clone()),
            Node::Group(_) if contains_glyphs(child) => kept.push(child.clone()),
            Node::Group(inner) if inner.object.is_none() => {
                // Обёртка `mirror` или `inner_refl`: рекурсивно оставляем только обводки/подписи.
                let nested = collect_video_overlay_children(&inner.children);
                if !nested.is_empty() {
                    kept.push(Node::Group(GroupNode {
                        transform: inner.transform,
                        opacity: inner.opacity,
                        children: nested,
                        ..Default::default()
                    }));
                }
            }
            _ => {}
        }
    }
    kept
}

/// Выделить из узла видеообъекта только то, что должно рисоваться ПОВЕРХ живого кадра:
/// обводку (`PathNode` с `stroke.is_some()`), отражённую обводку и подписи/заголовки (`Glyphs`).
/// Тень (`shadow`, `blur > 0`), постер (`clip.is_some()`) и заглушка видео (`PathNode` без `stroke`) удаляются.
fn strip_video_fill_keep_overlay(
    node: &Node,
    video_info: &HashMap<ObjectId, (MediaId, f32, f32)>,
) -> Option<Node> {
    let Node::Group(g) = node else {
        return None;
    };
    if let Some(obj_id) = &g.object {
        if video_info.contains_key(obj_id) {
            let kept = collect_video_overlay_children(&g.children);
            if kept.is_empty() {
                return None;
            }
            return Some(Node::Group(GroupNode {
                object: g.object.clone(),
                transform: g.transform,
                opacity: g.opacity,
                children: kept,
                ..Default::default()
            }));
        }
    }

    // Рекурсия для вложенных групп, содержащих видео.
    let mut kept_children = Vec::new();
    for child in &g.children {
        if let Some(ov) = strip_video_fill_keep_overlay(child, video_info) {
            kept_children.push(ov);
        }
    }
    if kept_children.is_empty() {
        return None;
    }
    Some(Node::Group(GroupNode {
        object: g.object.clone(),
        transform: g.transform,
        opacity: g.opacity,
        children: kept_children,
        ..Default::default()
    }))
}

fn invert_transform(t: &Transform) -> Option<Transform> {
    let det = t.a * t.d - t.b * t.c;
    if !det.is_finite() || det.abs() < 1e-8 {
        return None;
    }
    let inv = 1.0 / det;
    Some(Transform {
        a: t.d * inv,
        b: -t.b * inv,
        c: -t.c * inv,
        d: t.a * inv,
        e: (t.c * t.f - t.d * t.e) * inv,
        f: (t.b * t.e - t.a * t.f) * inv,
    })
}

/// Наложить живой декодированный кадр видео (`straight RGBA8`) в буфер кадра фильма
/// (`premultiplied RGBA8`, размер `dst_w × dst_h`) с учётом точной аффинной матрицы и прозрачности.
pub fn composite_video_frame(
    dst: &mut [u8],
    dst_w: u32,
    dst_h: u32,
    frame: &DecodedVideoFrame,
    placement: &VideoPlacement,
) {
    if frame.width == 0
        || frame.height == 0
        || placement.local_w <= 0.0
        || placement.local_h <= 0.0
        || placement.opacity <= 0.0
    {
        return;
    }
    let expected_src = (frame.width as usize).saturating_mul(frame.height as usize).saturating_mul(4);
    let expected_dst = (dst_w as usize).saturating_mul(dst_h as usize).saturating_mul(4);
    if frame.rgba.len() < expected_src || dst.len() < expected_dst {
        return;
    }

    let Some(inv) = invert_transform(&placement.canvas_transform) else {
        return;
    };

    // Ограничивающий прямоугольник 4 углов видео в пикселях кадра фильма.
    let corners = [
        placement.canvas_transform.apply(0.0, 0.0),
        placement.canvas_transform.apply(placement.local_w, 0.0),
        placement.canvas_transform.apply(0.0, placement.local_h),
        placement.canvas_transform.apply(placement.local_w, placement.local_h),
    ];
    let min_x = corners.iter().map(|c| c.0).fold(f32::INFINITY, f32::min).floor().max(0.0) as i32;
    let max_x = corners.iter().map(|c| c.0).fold(f32::NEG_INFINITY, f32::max).ceil().min(dst_w as f32) as i32;
    let min_y = corners.iter().map(|c| c.1).fold(f32::INFINITY, f32::min).floor().max(0.0) as i32;
    let max_y = corners.iter().map(|c| c.1).fold(f32::NEG_INFINITY, f32::max).ceil().min(dst_h as f32) as i32;
    if min_x >= max_x || min_y >= max_y {
        return;
    }

    let sw = frame.width as usize;
    let sh = frame.height as usize;
    let sw_f = frame.width as f32;
    let sh_f = frame.height as f32;
    let scale_u = sw_f / placement.local_w;
    let scale_v = sh_f / placement.local_h;
    let obj_alpha = placement.opacity.clamp(0.0, 1.0);
    let src = &frame.rgba;
    let dw = dst_w as usize;

    // Быстрый путь для неповёрнутого видео (b == 0, c == 0, fade не зависит от lx):
    // предвычисляем X-выборку один раз и выполняем целочисленную билинейную интерполяцию.
    let fade_axis_aligned = placement
        .reflection_fade
        .is_none_or(|rf| rf.fade_y_x.abs() < 1e-6);
    if inv.b.abs() < 1e-6 && inv.c.abs() < 1e-6 && fade_axis_aligned {
        let mut x_map: Vec<(usize, usize, usize, u32)> = Vec::with_capacity((max_x - min_x) as usize);
        for x in min_x..max_x {
            let lx = inv.a * (x as f32 + 0.5) + inv.e;
            if lx < 0.0 || lx > placement.local_w {
                continue;
            }
            let fx = (lx * scale_u - 0.5).clamp(0.0, sw_f - 1.0);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let wx = ((fx - x0 as f32) * 256.0 + 0.5) as u32;
            x_map.push((x as usize * 4, x0 * 4, x1 * 4, wx));
        }
        for y in min_y..max_y {
            let ly = inv.d * (y as f32 + 0.5) + inv.f;
            if ly < 0.0 || ly > placement.local_h {
                continue;
            }
            let row_alpha = match placement.reflection_fade {
                Some(rf) => obj_alpha * rf.alpha_at(0.0, ly),
                None => obj_alpha,
            };
            if row_alpha <= 1e-4 {
                continue;
            }
            let opaque_row = row_alpha >= 0.999;
            let fy = (ly * scale_v - 0.5).clamp(0.0, sh_f - 1.0);
            let y0 = fy.floor() as usize;
            let y1 = (y0 + 1).min(sh - 1);
            let wy = ((fy - y0 as f32) * 256.0 + 0.5) as u32;
            let iwy = 256 - wy;
            let r0 = &src[y0 * sw * 4..(y0 + 1) * sw * 4];
            let r1 = &src[y1 * sw * 4..(y1 + 1) * sw * 4];
            let dst_row = &mut dst[y as usize * dw * 4..(y as usize + 1) * dw * 4];

            for &(dx_off, o0, o1, wx) in &x_map {
                let iwx = 256 - wx;
                let r = ((r0[o0] as u32 * iwx + r0[o1] as u32 * wx) * iwy
                    + (r1[o0] as u32 * iwx + r1[o1] as u32 * wx) * wy
                    + 32768)
                    >> 16;
                let g = ((r0[o0 + 1] as u32 * iwx + r0[o1 + 1] as u32 * wx) * iwy
                    + (r1[o0 + 1] as u32 * iwx + r1[o1 + 1] as u32 * wx) * wy
                    + 32768)
                    >> 16;
                let b = ((r0[o0 + 2] as u32 * iwx + r0[o1 + 2] as u32 * wx) * iwy
                    + (r1[o0 + 2] as u32 * iwx + r1[o1 + 2] as u32 * wx) * wy
                    + 32768)
                    >> 16;
                let a = ((r0[o0 + 3] as u32 * iwx + r0[o1 + 3] as u32 * wx) * iwy
                    + (r1[o0 + 3] as u32 * iwx + r1[o1 + 3] as u32 * wx) * wy
                    + 32768)
                    >> 16;

                if opaque_row && a >= 255 {
                    dst_row[dx_off] = r as u8;
                    dst_row[dx_off + 1] = g as u8;
                    dst_row[dx_off + 2] = b as u8;
                    dst_row[dx_off + 3] = 255;
                } else {
                    let sa = (a as f32 / 255.0) * row_alpha;
                    if sa > 0.0 {
                        let inv_a = 1.0 - sa;
                        dst_row[dx_off] = (r as f32 * sa + dst_row[dx_off] as f32 * inv_a).round().clamp(0.0, 255.0) as u8;
                        dst_row[dx_off + 1] = (g as f32 * sa + dst_row[dx_off + 1] as f32 * inv_a).round().clamp(0.0, 255.0) as u8;
                        dst_row[dx_off + 2] = (b as f32 * sa + dst_row[dx_off + 2] as f32 * inv_a).round().clamp(0.0, 255.0) as u8;
                        dst_row[dx_off + 3] = (255.0 * sa + dst_row[dx_off + 3] as f32 * inv_a).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
        return;
    }

    for y in min_y..max_y {
        let py = y as f32 + 0.5;
        let row_off = (y as usize) * dw * 4;
        for x in min_x..max_x {
            let px = x as f32 + 0.5;
            let (lx, ly) = inv.apply(px, py);
            if lx < 0.0 || ly < 0.0 || lx > placement.local_w || ly > placement.local_h {
                continue;
            }
            let pix_alpha = match placement.reflection_fade {
                Some(rf) => obj_alpha * rf.alpha_at(lx, ly),
                None => obj_alpha,
            };
            if pix_alpha <= 1e-4 {
                continue;
            }
            // Билинейная выборка в пикселях исходного видеокадра.
            let fx = (lx * scale_u - 0.5).clamp(0.0, sw_f - 1.0);
            let fy = (ly * scale_v - 0.5).clamp(0.0, sh_f - 1.0);
            let x0 = fx.floor() as usize;
            let y0 = fy.floor() as usize;
            let x1 = (x0 + 1).min(sw - 1);
            let y1 = (y0 + 1).min(sh - 1);
            let wx = fx - x0 as f32;
            let wy = fy - y0 as f32;
            let iwx = 1.0 - wx;
            let iwy = 1.0 - wy;

            let o00 = (y0 * sw + x0) * 4;
            let o10 = (y0 * sw + x1) * 4;
            let o01 = (y1 * sw + x0) * 4;
            let o11 = (y1 * sw + x1) * 4;

            let sample_ch = |c: usize| -> f32 {
                let top = src[o00 + c] as f32 * iwx + src[o10 + c] as f32 * wx;
                let bot = src[o01 + c] as f32 * iwx + src[o11 + c] as f32 * wx;
                top * iwy + bot * wy
            };

            let sr = sample_ch(0);
            let sg = sample_ch(1);
            let sb = sample_ch(2);
            let sa = (sample_ch(3) / 255.0) * pix_alpha;

            let di = row_off + (x as usize) * 4;
            if sa >= 0.999 {
                dst[di] = sr.round().clamp(0.0, 255.0) as u8;
                dst[di + 1] = sg.round().clamp(0.0, 255.0) as u8;
                dst[di + 2] = sb.round().clamp(0.0, 255.0) as u8;
                dst[di + 3] = 255;
            } else if sa > 0.0 {
                let inv_a = 1.0 - sa;
                // dst в premultiplied RGBA; src переводим в premultiplied (sr * sa) и делаем src_over.
                dst[di] = (sr * sa + dst[di] as f32 * inv_a).round().clamp(0.0, 255.0) as u8;
                dst[di + 1] = (sg * sa + dst[di + 1] as f32 * inv_a).round().clamp(0.0, 255.0) as u8;
                dst[di + 2] = (sb * sa + dst[di + 2] as f32 * inv_a).round().clamp(0.0, 255.0) as u8;
                dst[di + 3] = (255.0 * sa + dst[di + 3] as f32 * inv_a).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Наложить прозрачный верхний слой (`premultiplied RGBA8`) поверх кадра (`premultiplied RGBA8`).
pub fn alpha_over_rgba(dst: &mut [u8], overlay: &[u8]) {
    let n = dst.len().min(overlay.len());
    for (d, s) in dst[..n].chunks_exact_mut(4).zip(overlay[..n].chunks_exact(4)) {
        let sa = s[3] as u32;
        if sa == 0 {
            continue;
        }
        if sa == 255 {
            d.copy_from_slice(s);
            continue;
        }
        let inv = 255 - sa;
        d[0] = (s[0] as u32 + ((d[0] as u32 * inv + 127) / 255)).min(255) as u8;
        d[1] = (s[1] as u32 + ((d[1] as u32 * inv + 127) / 255)).min(255) as u8;
        d[2] = (s[2] as u32 + ((d[2] as u32 * inv + 127) / 255)).min(255) as u8;
        d[3] = (sa + ((d[3] as u32 * inv + 127) / 255)).min(255) as u8;
    }
}

/// Обрезанный по непрозрачному содержимому фрагмент верхнего слоя (`premultiplied RGBA8`).
/// Экономит память кэша и ускоряет композитинг на слайдах с несколькими видео и статичными слоями.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CroppedRgba {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Найти минимальный непрозрачный прямоугольник буфера `width × height` (`premultiplied RGBA8`)
/// и вырезать его в компактный `CroppedRgba`. Возвращает `None`, если весь слой прозрачен.
pub fn crop_transparent_rgba(rgba: &[u8], width: u32, height: u32) -> Option<CroppedRgba> {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgba.len() < w.checked_mul(h)?.checked_mul(4)? {
        return None;
    }
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0usize;
    let mut max_y = 0usize;
    let row_bytes = w * 4;

    for y in 0..h {
        let row = &rgba[y * row_bytes..(y + 1) * row_bytes];
        let mut row_first: Option<usize> = None;
        let mut row_last = 0usize;
        for (x, px) in row.chunks_exact(4).enumerate() {
            if px[3] != 0 {
                if row_first.is_none() {
                    row_first = Some(x);
                }
                row_last = x;
            }
        }
        if let Some(fx) = row_first {
            if fx < min_x {
                min_x = fx;
            }
            if row_last > max_x {
                max_x = row_last;
            }
            if y < min_y {
                min_y = y;
            }
            max_y = y;
        }
    }

    if min_x > max_x || min_y > max_y {
        return None;
    }
    let cw = max_x - min_x + 1;
    let ch = max_y - min_y + 1;
    let mut out = vec![0u8; cw * ch * 4];
    for dy in 0..ch {
        let src_start = ((min_y + dy) * w + min_x) * 4;
        let dst_start = dy * cw * 4;
        out[dst_start..dst_start + cw * 4].copy_from_slice(&rgba[src_start..src_start + cw * 4]);
    }
    Some(CroppedRgba {
        x: min_x as u32,
        y: min_y as u32,
        width: cw as u32,
        height: ch as u32,
        rgba: out,
    })
}

/// Наложить обрезанный прозрачный слой (`premultiplied RGBA8`) в прямоугольник `(x, y, width, height)`
/// буфера кадра `dst` (`dst_w × dst_h`). Математически тождественно `alpha_over_rgba` по всему кадру.
pub fn alpha_over_rgba_rect(dst: &mut [u8], dst_w: u32, dst_h: u32, overlay: &CroppedRgba) {
    let dw = dst_w as usize;
    let dh = dst_h as usize;
    let ox = overlay.x as usize;
    let oy = overlay.y as usize;
    let cw = overlay.width as usize;
    let ch = overlay.height as usize;
    if cw == 0 || ch == 0 || ox >= dw || oy >= dh {
        return;
    }
    let copy_w = cw.min(dw - ox);
    let copy_h = ch.min(dh - oy);
    if dst.len() < dw.saturating_mul(dh).saturating_mul(4)
        || overlay.rgba.len() < cw.saturating_mul(ch).saturating_mul(4)
    {
        return;
    }
    for row in 0..copy_h {
        let d_off = ((oy + row) * dw + ox) * 4;
        let s_off = row * cw * 4;
        alpha_over_rgba(
            &mut dst[d_off..d_off + copy_w * 4],
            &overlay.rgba[s_off..s_off + copy_w * 4],
        );
    }
}
