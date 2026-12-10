//! Пиксели картинки после «Настроек изображения» и «Мгновенной альфы».
//!
//! Одна обработка для всех выводов: окно (протокол `mkmedia` по ключу
//! [`ImageEdit::key`]), PNG-снимок, PDF и PPTX. Раскодированные картинки и
//! готовые PNG лежат в небольшом кэше: протяжка ползунка не раскодирует файл
//! заново, а одинаковые регулировки не считаются дважды.
use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};

use image::{ImageEncoder, RgbaImage};
use mk_model::{AlphaCut, ImageAdjustments, ImageObject, MediaEntry, MediaId};
use parking_lot::Mutex;

/// Что сделать с пикселями картинки.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImageEdit {
    pub adjustments: ImageAdjustments,
    pub alpha_cuts: Vec<AlphaCut>,
}

impl ImageEdit {
    /// Обработка картинки-объекта; `None` — пиксели не меняются.
    pub fn of(img: &ImageObject) -> Option<Self> {
        img.is_processed().then(|| Self { adjustments: img.adjustments.clone().unwrap_or_default(), alpha_cuts: img.alpha_cuts.clone() })
    }

    /// Короткий ключ без спецсимволов URL: регулировки, затем щелчки альфы.
    pub fn key(&self) -> String {
        let a = &self.adjustments;
        let nums = [a.exposure, a.contrast, a.saturation, a.highlights, a.shadows, a.sharpness, a.denoise, a.temperature, a.tint, a.black_level, a.white_level];
        let mut s = nums.iter().map(|v| num(*v)).collect::<Vec<_>>().join(",");
        for c in &self.alpha_cuts {
            s.push('_');
            s.push_str(&format!("{},{},{},{}", num(c.x), num(c.y), num(c.tolerance), u8::from(c.everywhere)));
        }
        s
    }

    pub fn from_key(key: &str) -> Option<Self> {
        let mut parts = key.split('_');
        let v: Vec<f64> = parts.next()?.split(',').map(|x| x.parse().ok()).collect::<Option<_>>()?;
        let [exposure, contrast, saturation, highlights, shadows, sharpness, denoise, temperature, tint, black_level, white_level] = v[..] else { return None };
        let adjustments = ImageAdjustments { exposure, contrast, saturation, highlights, shadows, sharpness, denoise, temperature, tint, black_level, white_level };
        let alpha_cuts = parts
            .map(|p| {
                let v: Vec<f64> = p.split(',').map(|x| x.parse().ok()).collect::<Option<_>>()?;
                let [x, y, tolerance, everywhere] = v[..] else { return None };
                Some(AlphaCut { x, y, tolerance, everywhere: everywhere != 0.0 })
            })
            .collect::<Option<_>>()?;
        Some(Self { adjustments, alpha_cuts })
    }
}

fn num(v: f64) -> String {
    let r = (v * 10000.0).round() / 10000.0;
    if r == 0.0 { "0".into() } else { r.to_string() }
}

/// Готовая картинка: PNG и размер в пикселях.
#[derive(Clone, Debug)]
pub struct ProcessedImage {
    pub png: Arc<[u8]>,
    pub width: u32,
    pub height: u32,
}

/// Сколько раскодированных и готовых картинок держать.
const CACHE: usize = 12;

type Decoded = (MediaId, Option<u32>, Arc<RgbaImage>);
type Done = (MediaId, Option<u32>, String, ProcessedImage);

fn decoded_cache() -> &'static Mutex<VecDeque<Decoded>> {
    static C: OnceLock<Mutex<VecDeque<Decoded>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

fn done_cache() -> &'static Mutex<VecDeque<Done>> {
    static C: OnceLock<Mutex<VecDeque<Done>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// Пиксели файла; `max_side` — уменьшить до этой длинной стороны (окну
/// хватает экранного размера, экспорту — `None`, исходный размер).
pub fn decode_media(entry: &MediaEntry, max_side: Option<u32>) -> Option<Arc<RgbaImage>> {
    if let Some((.., img)) = decoded_cache().lock().iter().find(|(id, m, _)| *id == entry.info.id && *m == max_side) {
        return Some(img.clone());
    }
    if entry.info.mime == "image/svg+xml" {
        return None;
    }
    let mut img = mk_model::decode_upright(&entry.bytes)?.into_rgba8();
    if let Some(m) = max_side {
        let (w, h) = img.dimensions();
        if w.max(h) > m {
            let s = m as f64 / w.max(h) as f64;
            img = image::imageops::resize(&img, ((w as f64 * s).round() as u32).max(1), ((h as f64 * s).round() as u32).max(1), image::imageops::FilterType::Triangle);
        }
    }
    let img = Arc::new(img);
    let mut c = decoded_cache().lock();
    c.push_front((entry.info.id.clone(), max_side, img.clone()));
    c.truncate(CACHE);
    Some(img)
}

/// PNG картинки после обработки (из кэша, если уже считали). `None` —
/// файл не растровый (SVG) или не читается: тогда выводится исходный.
pub fn processed_image(entry: &MediaEntry, edit: &ImageEdit, max_side: Option<u32>) -> Option<ProcessedImage> {
    let key = edit.key();
    if let Some((.., p)) = done_cache().lock().iter().find(|(id, m, k, _)| *id == entry.info.id && *m == max_side && *k == key) {
        return Some(p.clone());
    }
    let mut img = (*decode_media(entry, max_side)?).clone();
    apply_edit(&mut img, edit);
    let (width, height) = img.dimensions();
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new_with_quality(&mut png, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Sub)
        .write_image(img.as_raw(), width, height, image::ExtendedColorType::Rgba8)
        .ok()?;
    let p = ProcessedImage { png: png.into(), width, height };
    let mut c = done_cache().lock();
    c.push_front((entry.info.id.clone(), max_side, key, p.clone()));
    c.truncate(CACHE);
    Some(p)
}

/// Обработать пиксели на месте: сначала Мгновенная альфа (по исходным
/// цветам, как щёлкнул человек), затем регулировки.
pub fn apply_edit(img: &mut RgbaImage, edit: &ImageEdit) {
    let original = img.clone();
    for cut in &edit.alpha_cuts {
        alpha_cut(img, &original, cut);
    }
    if !edit.adjustments.is_neutral() {
        adjust(img, &edit.adjustments);
    }
}

// ---------------------------------------------------------------- альфа

fn color_distance(a: &image::Rgba<u8>, b: &image::Rgba<u8>) -> f32 {
    let d = |i: usize| (a[i] as f32 - b[i] as f32) / 255.0;
    ((d(0) * d(0) + d(1) * d(1) + d(2) * d(2)) / 3.0).sqrt()
}

/// Сделать прозрачными пиксели цвета точки и похожие (в пределах `tolerance`):
/// связную область от точки или этот цвет по всей картинке.
fn alpha_cut(img: &mut RgbaImage, original: &RgbaImage, cut: &AlphaCut) {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return;
    }
    let px = ((cut.x.clamp(0.0, 1.0) * w as f64) as u32).min(w - 1);
    let py = ((cut.y.clamp(0.0, 1.0) * h as f64) as u32).min(h - 1);
    let seed = *original.get_pixel(px, py);
    let tol = cut.tolerance.clamp(0.0, 1.0) as f32;
    let near = |x: u32, y: u32| color_distance(original.get_pixel(x, y), &seed) <= tol;
    if cut.everywhere {
        for y in 0..h {
            for x in 0..w {
                if near(x, y) {
                    img.get_pixel_mut(x, y)[3] = 0;
                }
            }
        }
        return;
    }
    let mut seen = vec![false; (w * h) as usize];
    let mut stack = vec![(px, py)];
    seen[(py * w + px) as usize] = true;
    while let Some((x, y)) = stack.pop() {
        img.get_pixel_mut(x, y)[3] = 0;
        let mut visit = |nx: u32, ny: u32| {
            let i = (ny * w + nx) as usize;
            if !seen[i] && near(nx, ny) {
                seen[i] = true;
                stack.push((nx, ny));
            }
        };
        if x > 0 {
            visit(x - 1, y);
        }
        if x + 1 < w {
            visit(x + 1, y);
        }
        if y > 0 {
            visit(x, y - 1);
        }
        if y + 1 < h {
            visit(x, y + 1);
        }
    }
}

// ---------------------------------------------------------------- регулировки

fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn linear_to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

fn luma(r: f32, g: f32, b: f32) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Регулировки по каждому пикселю, затем удаление шума и резкость.
fn adjust(img: &mut RgbaImage, a: &ImageAdjustments) {
    let to_lin: Vec<f32> = (0..256).map(|i| srgb_to_linear(i as f32 / 255.0)).collect();
    let (black, white) = (a.black_level.clamp(0.0, 1.0) as f32, a.white_level.clamp(0.0, 1.0) as f32);
    let range = (white - black).max(1.0 / 255.0);
    let levels = a.black_level != 0.0 || a.white_level != 1.0;
    // Экспозиция: ±1 ступень в линейном свете (как в Keynote 14.5: замер −80 %, −40 %, +47 %, +80 %,
    // MAE < 1.1 / 255 по всему тоновому диапазону, светлые тона сохраняют фактуру).
    let gain = 2f32.powf(a.exposure as f32);
    // Температура и оттенок — множители каналов в линейном свете по замеру Keynote 14.5:
    // +temperature холоднее (синее, выше Кельвины), −temperature теплее;
    // +tint зеленее, −tint пурпурнее (MAE ≈ 1.6 / 255 по обеим осям).
    let (t, tint) = (a.temperature as f32, a.tint as f32);
    let wb = [
        (-0.10 * t - 0.39 * tint).exp(),
        (0.16 * tint).exp(),
        (0.22 * t - 0.16 * tint).exp(),
    ];
    // Контраст в линейном свете вокруг 0.5 с крутизной 4^c (Keynote 14.5: MAE 1.2 / 255 при −60 % и 2.8 / 255 при +54 %).
    let contrast = 4f32.powf(a.contrast as f32);
    let sat = (1.0 + a.saturation as f32).max(0.0);
    let (hl, sh) = (a.highlights as f32, a.shadows as f32);

    for p in img.pixels_mut() {
        if p[3] == 0 {
            continue;
        }
        let mut v = [0f32; 3];
        for i in 0..3 {
            // Уровни — в привычной яркости (sRGB), как ползунки над гистограммой.
            let lin = if levels { srgb_to_linear(((p[i] as f32 / 255.0 - black) / range).clamp(0.0, 1.0)) } else { to_lin[p[i] as usize] };
            v[i] = lin * gain;
        }
        // Контраст, светлые участки, тени, баланс белого и насыщенность — в линейном свете,
        // как в Core Image / Keynote 14.5 (баланс белого после контраста, чтобы контраст не
        // усиливал цветовой сдвиг оттенка на нейтральном фоне).
        if contrast != 1.0 {
            let mut vc = v.map(|x| ((x - 0.5) * contrast + 0.5).max(0.0));
            // При положительном контрасте на тёмных цветных участках (ниже 0.58 в линейном свете)
            // плавно подмешиваем яркостной контраст: нейтральные тона и яркие цвета не меняются,
            // а тёмные ткани/тени уходят в приглушённый тёмный вместо перенасыщенного одного канала.
            if a.contrast > 0.0 {
                let mx = v[0].max(v[1]).max(v[2]);
                if mx < 0.58 {
                    let mix = ((0.58 - mx) / 0.28).clamp(0.0, 1.0) * 0.65;
                    let l = luma(v[0], v[1], v[2]);
                    let l_new = ((l - 0.5) * contrast + 0.5).max(0.0);
                    let sc = if l > 1e-5 { l_new / l } else { 0.0 };
                    for i in 0..3 {
                        vc[i] = vc[i] * (1.0 - mix) + (v[i] * sc) * mix;
                    }
                }
            }
            v = vc;
        }
        if hl > 0.0 {
            // Светлые участки по максимальному каналу с аддитивным снижением (как в CIHighlightShadowAdjust):
            // серый стол сжимается точно, цветные светлые тона сохраняют насыщенность, а сверхбелый запас
            // (m > 1.0 после контраста/экспозиции) приглушается мягче, чтобы блики оставались белыми.
            let m = v[0].max(v[1]).max(v[2]);
            if m > 0.05 {
                let m_eff = m.min(1.0);
                let mut w = ((m_eff - 0.05) / 0.95).clamp(0.0, 1.0).powf(0.90);
                if m > 1.0 {
                    w /= 1.0 + (m - 1.0) * 12.0;
                }
                let sc = 2f32.powf(-hl * w);
                let delta = m_eff * (1.0 - sc);
                v = v.map(|x| 0.80 * (x - delta).max(0.0) + 0.20 * (x * sc));
            }
        }
        if sh > 0.0 {
            let l = luma(v[0], v[1], v[2]);
            if l < 0.65 {
                let w = (1.0 - l / 0.65).powi(3);
                let sc = 2f32.powf(sh * 1.15 * w);
                v = v.map(|x| x * sc);
            }
        }
        for i in 0..3 {
            v[i] *= wb[i];
        }
        if sat != 1.0 {
            let l = luma(v[0], v[1], v[2]);
            v = v.map(|x| (l + (x - l) * sat).max(0.0));
        }
        let s = v.map(linear_to_srgb);
        for i in 0..3 {
            p[i] = (s[i].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    if a.denoise > 0.0 {
        denoise(img, a.denoise as f32);
    }
    if a.sharpness > 0.0 {
        sharpen(img, a.sharpness as f32);
    }
}

/// Среднее 3×3 вокруг пикселя (края — по ближним пикселям).
fn blur3(src: &RgbaImage, x: u32, y: u32) -> [f32; 3] {
    let (w, h) = src.dimensions();
    let mut acc = [0f32; 3];
    for dy in -1i32..=1 {
        for dx in -1i32..=1 {
            let q = src.get_pixel((x as i32 + dx).clamp(0, w as i32 - 1) as u32, (y as i32 + dy).clamp(0, h as i32 - 1) as u32);
            for i in 0..3 {
                acc[i] += q[i] as f32;
            }
        }
    }
    acc.map(|v| v / 9.0)
}

/// Удаление шума: соседи 5×5, похожие по цвету, усредняются (края предметов
/// не размываются — далёкие цвета почти не участвуют).
fn denoise(img: &mut RgbaImage, amount: f32) {
    let src = img.clone();
    let (w, h) = src.dimensions();
    let sigma = 4.0 + 14.0 * amount;
    for y in 0..h {
        for x in 0..w {
            let c = src.get_pixel(x, y);
            let mut acc = [0f32; 3];
            let mut wsum = 0.0;
            for dy in -2i32..=2 {
                for dx in -2i32..=2 {
                    let q = src.get_pixel((x as i32 + dx).clamp(0, w as i32 - 1) as u32, (y as i32 + dy).clamp(0, h as i32 - 1) as u32);
                    let d = (0..3).map(|i| (q[i] as f32 - c[i] as f32).powi(2)).sum::<f32>() / 3.0;
                    let wt = (-d / (2.0 * sigma * sigma)).exp();
                    for i in 0..3 {
                        acc[i] += q[i] as f32 * wt;
                    }
                    wsum += wt;
                }
            }
            let p = img.get_pixel_mut(x, y);
            for i in 0..3 {
                let smooth = acc[i] / wsum;
                p[i] = (c[i] as f32 + (smooth - c[i] as f32) * amount.min(1.0)).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// Резкость: нерезкое маскирование по среднему 3×3.
fn sharpen(img: &mut RgbaImage, amount: f32) {
    let src = img.clone();
    let k = amount * 1.25;
    for (x, y, p) in img.enumerate_pixels_mut() {
        let b = blur3(&src, x, y);
        let c = src.get_pixel(x, y);
        for i in 0..3 {
            p[i] = (c[i] as f32 + (c[i] as f32 - b[i]) * k).round().clamp(0.0, 255.0) as u8;
        }
    }
}

// ---------------------------------------------------------------- анализ

/// Гистограмма яркости (256 полос) исходной картинки — под ползунками «Уровней».
pub fn luminance_histogram(entry: &MediaEntry) -> Option<Vec<u32>> {
    let img = decode_media(entry, Some(1024))?;
    let mut hist = vec![0u32; 256];
    for p in img.pixels().filter(|p| p[3] > 0) {
        let l = luma(p[0] as f32, p[1] as f32, p[2] as f32).round().clamp(0.0, 255.0) as usize;
        hist[l] += 1;
    }
    Some(hist)
}

/// «Улучшить»: уровни по краям гистограммы (0,5 % самых тёмных и светлых
/// точек), немного теней для тёмных снимков и насыщенности для блёклых.
pub fn auto_enhance(entry: &MediaEntry) -> Option<ImageAdjustments> {
    let hist = luminance_histogram(entry)?;
    let total: u64 = hist.iter().map(|&v| v as u64).sum();
    if total == 0 {
        return Some(ImageAdjustments::default());
    }
    let clip = (total as f64 * 0.005) as u64;
    let level = |iter: &mut dyn Iterator<Item = (usize, &u32)>| {
        let mut acc = 0u64;
        for (i, &v) in iter {
            acc += v as u64;
            if acc > clip {
                return i;
            }
        }
        0
    };
    let black = level(&mut hist.iter().enumerate()) as f64 / 255.0;
    let white = level(&mut hist.iter().enumerate().rev()) as f64 / 255.0;
    // Почти одноцветная картинка: растягивать нечего, уровни не трогаем.
    let (black, white) = if white - black < 0.05 { (0.0, 1.0) } else { (black, white) };
    let mean = hist.iter().enumerate().map(|(i, &v)| i as f64 * v as f64).sum::<f64>() / total as f64 / 255.0;
    let round = |v: f64| (v * 100.0).round() / 100.0;
    Some(ImageAdjustments {
        black_level: round(black),
        white_level: round(white),
        shadows: round(((0.45 - mean) * 1.5).clamp(0.0, 0.4)),
        saturation: 0.1,
        ..Default::default()
    })
}
