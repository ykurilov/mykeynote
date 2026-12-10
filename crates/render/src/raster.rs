//! Сцена → PNG (снимок для агента, миниатюры при экспорте).
use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};

use mk_model::{MediaEntry, MediaId, MediaLibrary};
use parking_lot::Mutex;
use resvg::{tiny_skia, usvg};

use crate::fonts::FontLibrary;
use crate::icc::IccToP3;
use crate::image_edit::{apply_edit, ImageEdit};
use crate::scene::Scene;
use crate::svg::{scene_to_svg_p3_images, SvgOptions};

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("не удалось разобрать SVG: {0}")]
    Svg(String),
    #[error("недопустимый размер картинки {0}×{1}")]
    Size(u32, u32),
    #[error("не удалось закодировать PNG: {0}")]
    Png(String),
}

/// Растрировать сцену в буфер premultiplied RGBA заданного размера `width × height`.
/// Если пропорции кадра отличаются от слайда, слайд вписывается по центру без искажений;
/// при `opaque_background = true` поля и фон заливаются чёрным, при `false` — прозрачные (alpha = 0).
pub fn rasterize_rgba(
    scene: &Scene,
    media: &MediaLibrary,
    fonts: &FontLibrary,
    width: u32,
    height: u32,
    opaque_background: bool,
) -> Result<Vec<u8>, RenderError> {
    if width == 0 || height == 0 || scene.size.width <= 0.0 || scene.size.height <= 0.0 {
        return Err(RenderError::Size(width, height));
    }
    let sx = width as f32 / scene.size.width as f32;
    let sy = height as f32 / scene.size.height as f32;
    let scale = sx.min(sy);
    let tx = (width as f32 - scene.size.width as f32 * scale) * 0.5;
    let ty = (height as f32 - scene.size.height as f32 * scale) * 0.5;

    let (svg, p3_images) = scene_to_svg_p3_images(scene, media, fonts, &SvgOptions::default(), scale);
    let mut opts = usvg::Options::default();
    if !p3_images.is_empty() {
        let default_resolver = usvg::ImageHrefResolver::default_string_resolver();
        opts.image_href_resolver.resolve_string = Box::new(move |href, o| {
            if let Some(idx) = href.strip_prefix("mkp3://").and_then(|s| s.parse::<usize>().ok()) {
                if let Some(bytes) = p3_images.get(idx) {
                    return Some(usvg::ImageKind::PNG(bytes.clone()));
                }
            }
            default_resolver(href, o)
        });
    }
    let tree = usvg::Tree::from_str(&svg, &opts).map_err(|e| RenderError::Svg(e.to_string()))?;
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or(RenderError::Size(width, height))?;
    if opaque_background {
        pixmap.fill(tiny_skia::Color::BLACK);
    }
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Ok(pixmap.take())
}

/// PNG шириной `width` пикселей (высота — по пропорциям слайда).
pub fn rasterize_png(scene: &Scene, media: &MediaLibrary, fonts: &FontLibrary, width: u32) -> Result<Vec<u8>, RenderError> {
    let scale = width as f32 / scene.size.width as f32;
    let height = (scene.size.height as f32 * scale).round() as u32;
    // resvg игнорирует ICC-профиль встроенных картинок, а итоговый PNG мы помечаем Display P3;
    // поэтому растровые картинки не-P3 (sRGB, Adobe RGB, Rec.2020 и др.) переводим в Display P3
    // с предварительным уменьшением до размера вывода и кэшем между вызовами.
    let (svg, p3_images) = scene_to_svg_p3_images(scene, media, fonts, &SvgOptions::default(), scale);
    let mut opts = usvg::Options::default();
    if !p3_images.is_empty() {
        let default_resolver = usvg::ImageHrefResolver::default_string_resolver();
        opts.image_href_resolver.resolve_string = Box::new(move |href, o| {
            if let Some(idx) = href.strip_prefix("mkp3://").and_then(|s| s.parse::<usize>().ok()) {
                if let Some(bytes) = p3_images.get(idx) {
                    return Some(usvg::ImageKind::PNG(bytes.clone()));
                }
            }
            default_resolver(href, o)
        });
    }
    let tree = usvg::Tree::from_str(&svg, &opts).map_err(|e| RenderError::Svg(e.to_string()))?;
    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or(RenderError::Size(width, height))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    encode_display_p3_png(&pixmap)
}

const P3_CACHE_MAX_ENTRIES: usize = 32;
const P3_CACHE_MAX_BYTES: usize = 64 * 1024 * 1024;

/// Ключ кэша: (MediaId, хэш байт исходника, ключ правки, целевая сторона).
/// Хэш байт защищает от коллизий, если MediaId задан вручную (`insert_prehashed` / `insert_entry`).
type P3CacheKey = (MediaId, u64, Option<String>, u32);

struct P3Cache {
    entries: VecDeque<(P3CacheKey, Arc<Vec<u8>>)>,
    total_bytes: usize,
}

impl P3Cache {
    fn get(&self, key: &P3CacheKey) -> Option<Arc<Vec<u8>>> {
        self.entries.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
    }

    fn insert(&mut self, key: P3CacheKey, png: Arc<Vec<u8>>) {
        if png.len() > P3_CACHE_MAX_BYTES {
            return;
        }
        if let Some(pos) = self.entries.iter().position(|(k, _)| *k == key) {
            if let Some((_, old)) = self.entries.remove(pos) {
                self.total_bytes = self.total_bytes.saturating_sub(old.len());
            }
        }
        self.total_bytes += png.len();
        self.entries.push_front((key, png));
        while self.entries.len() > P3_CACHE_MAX_ENTRIES || self.total_bytes > P3_CACHE_MAX_BYTES {
            if let Some((_, old)) = self.entries.pop_back() {
                self.total_bytes = self.total_bytes.saturating_sub(old.len());
            } else {
                break;
            }
        }
    }
}

fn p3_png_cache() -> &'static Mutex<P3Cache> {
    static C: OnceLock<Mutex<P3Cache>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(P3Cache { entries: VecDeque::new(), total_bytes: 0 }))
}

fn image_dimensions(entry: &MediaEntry) -> Option<(u32, u32)> {
    entry.info.pixel_size.or_else(|| {
        image::ImageReader::new(std::io::Cursor::new(&entry.bytes))
            .with_guessed_format()
            .ok()
            .and_then(|r| r.into_dimensions().ok())
    })
}

/// Быстрое уменьшение перед переводом в Display P3: серия проходов 2×2 в целых числах,
/// затем финальная билинейная интерполяция до точного размера.
/// При наличии прозрачности выполняется в премультиплицированной альфе, чтобы на краях
/// вырезанных картинок не появлялась тёмная кайма.
fn downscale_fast(mut img: image::RgbaImage, max_side: u32) -> image::RgbaImage {
    let (ow, oh) = img.dimensions();
    let max_orig = ow.max(oh);
    if max_orig <= max_side || max_side == 0 {
        return img;
    }
    let scale = max_side as f64 / max_orig as f64;
    let dst_w = ((ow as f64 * scale).round() as u32).max(1);
    let dst_h = ((oh as f64 * scale).round() as u32).max(1);

    // Премультипликация выполняется в u8: при альфе меньше примерно 10 из 255
    // шаг квантования теряет точность цвета (на снимке почти незаметно из-за < 4 % непрозрачности).
    let has_alpha = img.as_raw().chunks_exact(4).any(|p| p[3] < 255);
    if has_alpha {
        for p in img.as_mut().chunks_exact_mut(4) {
            let a = p[3] as u32;
            p[0] = ((p[0] as u32 * a + 127) / 255) as u8;
            p[1] = ((p[1] as u32 * a + 127) / 255) as u8;
            p[2] = ((p[2] as u32 * a + 127) / 255) as u8;
        }
    }

    while img.width() >= dst_w * 2 && img.height() >= dst_h * 2 {
        let (w, h) = img.dimensions();
        let (nw, nh) = (w / 2, h / 2);
        let src = img.as_raw();
        let stride = (w * 4) as usize;
        let mut out = vec![0u8; (nw * nh * 4) as usize];
        for y in 0..nh as usize {
            let r0 = &src[(y * 2) * stride..];
            let r1 = &src[(y * 2 + 1) * stride..];
            let dst_row = &mut out[y * (nw as usize) * 4..(y + 1) * (nw as usize) * 4];
            for x in 0..nw as usize {
                let s = x * 8;
                let d = x * 4;
                for c in 0..4 {
                    dst_row[d + c] = ((r0[s + c] as u32 + r0[s + 4 + c] as u32 + r1[s + c] as u32 + r1[s + 4 + c] as u32 + 2) >> 2) as u8;
                }
            }
        }
        img = image::RgbaImage::from_raw(nw, nh, out).expect("размер 2×2");
    }

    if img.width() != dst_w || img.height() != dst_h {
        let (sw, sh) = img.dimensions();
        let src = img.as_raw();
        let s_stride = (sw * 4) as usize;
        let mut out = vec![0u8; (dst_w * dst_h * 4) as usize];
        let x_map: Vec<(usize, usize, u32)> = (0..dst_w)
            .map(|x| {
                let fx = ((x as f64 + 0.5) * sw as f64 / dst_w as f64 - 0.5).clamp(0.0, (sw - 1) as f64);
                let x0 = fx.floor() as usize;
                let x1 = (x0 + 1).min(sw as usize - 1);
                let wx = ((fx - x0 as f64) * 256.0 + 0.5) as u32;
                (x0 * 4, x1 * 4, wx)
            })
            .collect();
        for y in 0..dst_h {
            let fy = ((y as f64 + 0.5) * sh as f64 / dst_h as f64 - 0.5).clamp(0.0, (sh - 1) as f64);
            let y0 = fy.floor() as usize;
            let y1 = (y0 + 1).min(sh as usize - 1);
            let wy = ((fy - y0 as f64) * 256.0 + 0.5) as u32;
            let iwy = 256 - wy;
            let r0 = &src[y0 * s_stride..];
            let r1 = &src[y1 * s_stride..];
            let dst_row = &mut out[y as usize * (dst_w as usize) * 4..(y as usize + 1) * (dst_w as usize) * 4];
            for (x, &(o0, o1, wx)) in x_map.iter().enumerate() {
                let iwx = 256 - wx;
                let d = x * 4;
                for c in 0..4 {
                    let top = r0[o0 + c] as u32 * iwx + r0[o1 + c] as u32 * wx;
                    let bot = r1[o0 + c] as u32 * iwx + r1[o1 + c] as u32 * wx;
                    dst_row[d + c] = ((top * iwy + bot * wy + 32768) >> 16) as u8;
                }
            }
        }
        img = image::RgbaImage::from_raw(dst_w, dst_h, out).expect("размер билинейного уменьшения");
    }

    if has_alpha {
        for p in img.as_mut().chunks_exact_mut(4) {
            let a = p[3] as u32;
            if a == 0 {
                p[0] = 0;
                p[1] = 0;
                p[2] = 0;
            } else if a < 255 {
                let half = a / 2;
                p[0] = ((p[0] as u32 * 255 + half) / a).min(255) as u8;
                p[1] = ((p[1] as u32 * 255 + half) / a).min(255) as u8;
                p[2] = ((p[2] as u32 * 255 + half) / a).min(255) as u8;
            }
        }
    }
    img
}

/// Готовит PNG-буфер растровой картинки для `rasterize_png`: уменьшает до размера вывода,
/// переводит цвета из её ICC-профиля (или sRGB по умолчанию) в Display P3 и кэширует
/// по `(media, хэш байт, правка, ширина)` между вызовами. `None` — исходные байты менять не нужно.
pub(crate) fn raster_image_to_display_p3_png(
    entry: &MediaEntry,
    edit: Option<&ImageEdit>,
    out_w: u32,
    out_h: u32,
    contain: bool,
) -> Option<Arc<Vec<u8>>> {
    use image::{ImageDecoder, ImageEncoder};
    if entry.info.mime == "image/svg+xml" {
        return None;
    }
    let orig_dims = image_dimensions(entry);
    let target_max_side = match orig_dims {
        Some((ow, oh)) if ow > 0 && oh > 0 => {
            let s = if contain {
                (out_w as f64 / ow as f64).min(out_h as f64 / oh as f64)
            } else {
                (out_w as f64 / ow as f64).max(out_h as f64 / oh as f64)
            };
            if s < 1.0 {
                ((ow.max(oh) as f64) * s).ceil().max(1.0) as u32
            } else {
                ow.max(oh)
            }
        }
        _ => out_w.max(out_h).max(1),
    };
    let edit_key = edit.map(ImageEdit::key);
    let cache_key: P3CacheKey = (entry.info.id.clone(), entry.content_hash(), edit_key, target_max_side);

    if let Some(hit) = p3_png_cache().lock().get(&cache_key) {
        return Some(hit);
    }

    let icc = image::ImageReader::new(std::io::Cursor::new(&entry.bytes))
        .with_guessed_format()
        .ok()
        .and_then(|r| r.into_decoder().ok())
        .and_then(|mut d| d.icc_profile().ok().flatten());
    let transform = icc.as_deref().and_then(crate::icc::rgb_to_p3_from_icc);

    let needs_downscale = orig_dims.is_some_and(|(ow, oh)| ow.max(oh) > target_max_side);
    if matches!(transform, Some(IccToP3::Identity)) && edit.is_none() && !needs_downscale {
        return None;
    }

    let mut rgba = mk_model::decode_upright(&entry.bytes)?.into_rgba8();
    // Пространственные правки («Мгновенная альфа», резкость, шумоподавление) зависят от соседей
    // пикселей и считаются до финального уменьшения, как на холсте; для огромных фото рабочий
    // размер ограничиваем до 2× вывода (в пределах 256..=2048 пкс), чтобы холодный кадр был < 500 мс.
    let spatial_edit = edit.is_some_and(|e| {
        !e.alpha_cuts.is_empty() || e.adjustments.sharpness > 0.0 || e.adjustments.denoise > 0.0
    });
    if spatial_edit {
        let work_side = target_max_side.saturating_mul(2).clamp(256, 2048);
        if rgba.width().max(rgba.height()) > work_side {
            rgba = downscale_fast(rgba, work_side);
        }
        if let Some(edit) = edit {
            apply_edit(&mut rgba, edit);
        }
        if rgba.width().max(rgba.height()) > target_max_side {
            rgba = downscale_fast(rgba, target_max_side);
        }
    } else {
        if needs_downscale {
            rgba = downscale_fast(rgba, target_max_side);
        }
        if let Some(edit) = edit {
            apply_edit(&mut rgba, edit);
        }
    }
    match transform {
        Some(IccToP3::Identity) => {}
        Some(IccToP3::MatrixTrc { matrix, trc, skip_gray }) => {
            crate::color::rgba_to_p3(rgba.as_mut(), &matrix, &trc, skip_gray);
        }
        None => {
            crate::color::srgb_rgba_to_p3(rgba.as_mut());
        }
    }

    let (w, h) = rgba.dimensions();
    let opaque = rgba.as_raw().chunks_exact(4).all(|p| p[3] == 255);
    let mut png = Vec::new();
    let enc = image::codecs::png::PngEncoder::new_with_quality(
        &mut png,
        image::codecs::png::CompressionType::Uncompressed,
        image::codecs::png::FilterType::NoFilter,
    );
    if opaque {
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        for p in rgba.as_raw().chunks_exact(4) {
            rgb.extend_from_slice(&p[..3]);
        }
        enc.write_image(&rgb, w, h, image::ExtendedColorType::Rgb8).ok()?;
    } else {
        enc.write_image(rgba.as_raw(), w, h, image::ExtendedColorType::Rgba8).ok()?;
    }
    let png = Arc::new(png);

    p3_png_cache().lock().insert(cache_key, png.clone());
    Some(png)
}

/// PNG с теми же числами и профилем Display P3 — как Keynote выгружает картинки.
fn encode_display_p3_png(pixmap: &tiny_skia::Pixmap) -> Result<Vec<u8>, RenderError> {
    use image::ImageEncoder;
    let rgba: Vec<u8> = pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }).collect();
    let mut out = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut out);
    encoder.set_icc_profile(crate::icc::display_p3_icc()).map_err(|e| RenderError::Png(e.to_string()))?;
    encoder.write_image(&rgba, pixmap.width(), pixmap.height(), image::ExtendedColorType::Rgba8).map_err(|e| RenderError::Png(e.to_string()))?;
    Ok(out)
}

/// Картинка для буфера обмена, как у Keynote: без `objects` — слайд целиком, с ними — только
/// эти объекты на прозрачном фоне, обрезанные по своему рисунку. Масштаб — один пиксель на пункт.
pub fn clipboard_picture_png(
    presentation: &mk_model::Presentation,
    slide: &mk_model::Slide,
    objects: &[mk_model::ObjectId],
    media: &MediaLibrary,
    fonts: &FontLibrary,
) -> Result<Vec<u8>, RenderError> {
    let mut scene = crate::slide_scene(presentation, slide, fonts, &crate::SceneOptions::default());
    let (width, height) = (scene.size.width.round() as u32, scene.size.height.round() as u32);
    if objects.is_empty() {
        return rasterize_png(&scene, media, fonts, width);
    }
    scene.nodes.retain(|n| matches!(n, crate::Node::Group(g) if g.object.as_ref().is_some_and(|id| objects.contains(id))));
    let rgba = rasterize_rgba(&scene, media, fonts, width, height, false)?;
    let size = tiny_skia::IntSize::from_wh(width, height).ok_or(RenderError::Size(width, height))?;
    let pixmap = tiny_skia::Pixmap::from_vec(rgba, size).ok_or(RenderError::Size(width, height))?;
    let (mut x0, mut y0, mut x1, mut y1) = (width, height, 0, 0);
    for (i, p) in pixmap.pixels().iter().enumerate() {
        if p.alpha() > 0 {
            let (x, y) = (i as u32 % width, i as u32 / width);
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
        }
    }
    let rect = tiny_skia::IntRect::from_ltrb(x0 as i32, y0 as i32, x1 as i32, y1 as i32).ok_or(RenderError::Size(0, 0))?;
    encode_display_p3_png(&pixmap.clone_rect(rect).ok_or(RenderError::Size(0, 0))?)
}

/// Заливка рамки `width`×`height` пт картинкой PNG шириной `px` пикселей —
/// например, первый кадр динамического фона для форматов без движения.
pub fn fill_png(fill: &mk_model::Fill, width: f64, height: f64, px: u32) -> Result<Vec<u8>, RenderError> {
    static FONTS: std::sync::OnceLock<FontLibrary> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(FontLibrary::bundled_only);
    rasterize_png(&crate::fill_scene(fill, width, height), &MediaLibrary::default(), fonts, px)
}

/// Встроенная картинка «Пунктов‑картинок» квадратом `px`×`px` с прозрачным фоном — для выгрузки в PowerPoint.
pub fn bullet_picture_png(picture: &mk_model::BulletPicture, px: u32) -> Result<Vec<u8>, RenderError> {
    static FONTS: std::sync::OnceLock<FontLibrary> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(FontLibrary::bundled_only);
    let side = px as f32;
    let scene = crate::Scene { size: mk_model::Size { width: side as f64, height: side as f64 }, fonts: Vec::new(), nodes: crate::text::bullet_picture_nodes(picture, 0.0, 0.0, side) };
    rasterize_png(&scene, &MediaLibrary::default(), fonts, px)
}

/// Значок аудио-объекта квадратом `px`×`px` с прозрачным фоном — для выгрузки в PowerPoint.
pub fn audio_badge_png(px: u32) -> Result<Vec<u8>, RenderError> {
    static FONTS: std::sync::OnceLock<FontLibrary> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(FontLibrary::bundled_only);
    let side = px as f32;
    let scene = crate::Scene { size: mk_model::Size { width: side as f64, height: side as f64 }, fonts: Vec::new(), nodes: crate::build::audio_badge_nodes(side, side) };
    rasterize_png(&scene, &MediaLibrary::default(), fonts, px)
}

/// Заглушка видео без постера рамкой `width`×`height` пт шириной `px` пикселей — для выгрузки в PowerPoint.
pub fn video_placeholder_png(width: f64, height: f64, px: u32) -> Result<Vec<u8>, RenderError> {
    static FONTS: std::sync::OnceLock<FontLibrary> = std::sync::OnceLock::new();
    let fonts = FONTS.get_or_init(FontLibrary::bundled_only);
    let (w, h) = (width.max(1.0), height.max(1.0));
    let scene = crate::Scene { size: mk_model::Size { width: w, height: h }, fonts: Vec::new(), nodes: crate::build::video_placeholder_nodes(w as f32, h as f32) };
    rasterize_png(&scene, &MediaLibrary::default(), fonts, px)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mk_model::MediaInfo;

    #[test]
    fn p3_cache_reinsert_does_not_inflate_total_bytes() {
        let mut c = P3Cache { entries: VecDeque::new(), total_bytes: 0 };
        let key: P3CacheKey = (MediaId("k1".into()), 42, None, 240);
        c.insert(key.clone(), Arc::new(vec![1u8; 100]));
        c.insert(key.clone(), Arc::new(vec![2u8; 120]));
        assert_eq!(c.entries.len(), 1);
        assert_eq!(c.total_bytes, 120);
        assert_eq!(c.get(&key).unwrap().as_slice(), &[2u8; 120]);
    }

    #[test]
    fn p3_cache_distinguishes_same_media_id_with_different_bytes() {
        let make_entry = |rgba: [u8; 4]| {
            let mut png = Vec::new();
            image::RgbaImage::from_pixel(4, 4, image::Rgba(rgba))
                .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
                .unwrap();
            let len = png.len() as u64;
            MediaEntry::new(
                MediaInfo { id: MediaId("same-manual-id".into()), mime: "image/png".into(), pixel_size: Some((4, 4)), duration_ms: None, byte_len: len, point_size: None, },
                png.into(),
            )
        };
        let red = make_entry([255, 0, 0, 255]);
        let blue = make_entry([0, 0, 255, 255]);
        let out_red = raster_image_to_display_p3_png(&red, None, 4, 4, false).unwrap();
        let out_blue = raster_image_to_display_p3_png(&blue, None, 4, 4, false).unwrap();
        assert_ne!(out_red.as_slice(), out_blue.as_slice(), "одинаковый MediaId с разными байтами не должен брать старую запись из кэша");
    }
}
