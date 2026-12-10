//! «Удалить фон», как у Keynote: предмет картинки находит системное распознавание
//! (Vision на macOS 14 и новее), всё остальное становится прозрачным.
//! Ответ — PNG того же размера, что картинка на экране (поворот из EXIF уже применён),
//! цвета предмета не меняются.
use image::{ImageDecoder, ImageEncoder};

use crate::InteropError;

/// Больше этого картинку не раскодируем: 100 мегапикселей — около 400 МБ памяти на кадр.
pub const MAX_BACKGROUND_PIXELS: u64 = 100_000_000;

/// Можно ли удалять фон на этом компьютере: нужна macOS 14 или новее.
pub fn background_removal_available() -> bool {
    #[cfg(feature = "test-support")]
    if stand_in_finder().is_some() {
        return true;
    }
    #[cfg(target_os = "macos")]
    {
        vision_linked();
        objc2::runtime::AnyClass::get(c"VNGenerateForegroundInstanceMaskRequest").is_some()
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

/// Поиск предмета: маска 0–255 на каждый пиксель картинки `width×height`.
pub type SubjectFinder = fn(bytes: &[u8], width: u32, height: u32) -> Vec<u8>;

#[cfg(feature = "test-support")]
static STAND_IN_FINDER: std::sync::RwLock<Option<SubjectFinder>> = std::sync::RwLock::new(None);

#[cfg(feature = "test-support")]
fn stand_in_finder() -> Option<SubjectFinder> {
    *STAND_IN_FINDER.read().unwrap_or_else(|e| e.into_inner())
}

/// Только для тестов (`test-support`): поиск предмета вместо системного Vision, на всех ОС.
#[cfg(feature = "test-support")]
pub fn use_stand_in_subject_finder(finder: SubjectFinder) {
    *STAND_IN_FINDER.write().unwrap_or_else(|e| e.into_inner()) = Some(finder);
}

/// Маска предмета: системный Vision, а в тестах с `test-support` — подменный поиск, если он задан.
fn find_subject(bytes: &[u8], width: u32, height: u32) -> Result<Vec<u8>, InteropError> {
    #[cfg(feature = "test-support")]
    if let Some(finder) = stand_in_finder() {
        return Ok(finder(bytes, width, height));
    }
    subject_mask(bytes, width, height)
}

#[cfg(target_os = "macos")]
fn vision_linked() {
    #[link(name = "Vision", kind = "framework")]
    extern "C" {}
}

/// Вырез предмета из картинки (PNG, JPEG и другие растровые форматы): PNG с прозрачным фоном.
pub fn remove_background(bytes: &[u8]) -> Result<Vec<u8>, InteropError> {
    let bad = |e: image::ImageError| InteropError::BadFile(e.to_string());
    let reader = || image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().map_err(|e| InteropError::BadFile(e.to_string()));
    let (w, h) = match mk_model::sniff_mime(bytes).and_then(|mime| mk_model::picture_pixel_size(bytes, mime)) {
        Some(size) => size,
        None => reader()?.into_dimensions().map_err(bad)?,
    };
    if w as u64 * h as u64 > MAX_BACKGROUND_PIXELS {
        return Err(InteropError::Refused(format!("Нельзя удалить фон: картинка {w}×{h} больше 100 мегапикселей.")));
    }
    let mut decoder = reader()?.into_decoder().map_err(bad)?;
    let orientation = decoder.orientation().map_err(bad)?;
    let mut picture = image::DynamicImage::from_decoder(decoder).map_err(bad)?;
    let upright = orientation == image::metadata::Orientation::NoTransforms;
    picture.apply_orientation(orientation);
    let img = picture.into_rgba8();
    let (width, height) = img.dimensions();
    // Повёрнутую по EXIF картинку Vision получает уже повёрнутой: маска ложится на те же пиксели.
    let mask = if upright { find_subject(bytes, width, height)? } else { find_subject(&png_of(&img)?, width, height)? };
    png_of(&cut_out(img, &mask))
}

fn png_of(img: &image::RgbaImage) -> Result<Vec<u8>, InteropError> {
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(img.as_raw(), img.width(), img.height(), image::ExtendedColorType::Rgba8)
        .map_err(|e| InteropError::Write(e.to_string()))?;
    Ok(png)
}

/// Вырез по маске, край чёткий, как у Keynote: размытый переход маски Vision сжат в узкую полосу,
/// почти невидимые пятнышки уходят в фон, а полупрозрачная кромка берёт цвет ближайшего предмета,
/// а не смешанный со стеной, — без светлой и серой бахромы.
fn cut_out(mut img: image::RgbaImage, mask: &[u8]) -> image::RgbaImage {
    /// Узкий переход: ниже `EDGE_FROM` — фон, выше `EDGE_TO` — предмет.
    const EDGE_FROM: i32 = 96;
    const EDGE_TO: i32 = 160;
    /// Слабее этого (1/8) пиксель не виден, остаётся лишь серой точкой.
    const FAINTEST: i32 = 32;
    /// Пиксели предмета без примеси фона — источник цвета для кромки.
    const PURE: u8 = 230;

    let (w, h) = (img.width() as usize, img.height() as usize);
    let alpha: Vec<u8> = mask
        .iter()
        .map(|&m| {
            let a = ((m as i32 - EDGE_FROM) * 255 + (EDGE_TO - EDGE_FROM) / 2) / (EDGE_TO - EDGE_FROM);
            if a < FAINTEST { 0 } else { a.min(255) as u8 }
        })
        .collect();

    // Кромка красится слоями от чистого предмета наружу: каждый пиксель — среднее уже окрашенных соседей.
    let mut known: Vec<bool> = mask.iter().map(|&m| m >= PURE).collect();
    let needs = |i: usize, known: &[bool]| !known[i] && alpha[i] > 0;
    let neighbours = |i: usize| {
        let (x, y) = ((i % w) as isize, (i / w) as isize);
        (-1isize..=1).flat_map(move |dy| (-1isize..=1).map(move |dx| (x + dx, y + dy))).filter_map(move |(nx, ny)| {
            (nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h && (nx, ny) != (x, y)).then(|| ny as usize * w + nx as usize)
        })
    };
    let mut queued = vec![false; w * h];
    let mut layer: Vec<usize> = (0..w * h).filter(|&i| needs(i, &known) && neighbours(i).any(|n| known[n])).collect();
    for &i in &layer {
        queued[i] = true;
    }
    while !layer.is_empty() {
        let colours: Vec<[u8; 3]> = layer
            .iter()
            .map(|&i| {
                let (mut sum, mut count) = ([0u32; 3], 0u32);
                for n in neighbours(i).filter(|&n| known[n]) {
                    let p = img.as_raw();
                    for c in 0..3 {
                        sum[c] += p[n * 4 + c] as u32;
                    }
                    count += 1;
                }
                sum.map(|v| ((v + count / 2) / count) as u8)
            })
            .collect();
        let mut next = Vec::new();
        for (&i, colour) in layer.iter().zip(colours) {
            let p = &mut img.as_mut()[i * 4..i * 4 + 3];
            p.copy_from_slice(&colour);
            known[i] = true;
        }
        for &i in &layer {
            for n in neighbours(i) {
                if !queued[n] && needs(n, &known) {
                    queued[n] = true;
                    next.push(n);
                }
            }
        }
        layer = next;
    }

    for (px, a) in img.pixels_mut().zip(alpha) {
        px[3] = ((px[3] as u16 * a as u16 + 127) / 255) as u8;
    }
    img
}

/// Доля предмета в каждом пикселе (0 — фон, 255 — предмет), по строкам, размером с картинку.
#[cfg(target_os = "macos")]
fn subject_mask(bytes: &[u8], width: u32, height: u32) -> Result<Vec<u8>, InteropError> {
    use std::ptr::{null_mut, NonNull};

    use objc2::rc::{autoreleasepool, Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2::{class, msg_send};
    use objc2_foundation::{NSArray, NSData, NSDictionary, NSError, NSString};
    use objc2_core_video::{
        kCVPixelFormatType_OneComponent32Float, kCVPixelFormatType_OneComponent8, CVPixelBuffer, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
        CVPixelBufferGetHeight, CVPixelBufferGetPixelFormatType, CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
        CVPixelBufferUnlockBaseAddress,
    };

    vision_linked();
    let fail = |m: String| InteropError::Write(format!("удалить фон: {m}"));
    let described = |e: *mut NSError| if e.is_null() { "Vision не ответил".to_string() } else { unsafe { (*e).localizedDescription() }.to_string() };
    let not_found = || InteropError::Refused("Нельзя удалить фон: на картинке не найден предмет.".into());

    autoreleasepool(|_| unsafe {
        let request_class = AnyClass::get(c"VNGenerateForegroundInstanceMaskRequest").ok_or_else(|| InteropError::Refused("Удалить фон можно только на macOS 14 или новее.".into()))?;
        let data = NSData::with_bytes(bytes);
        let options = NSDictionary::<NSString, AnyObject>::new();
        let handler: Allocated<AnyObject> = msg_send![class!(VNImageRequestHandler), alloc];
        // Ориентация «как записано»: маска ложится на пиксели так же, как их раскодировал `image`.
        let handler: Retained<AnyObject> = msg_send![handler, initWithData: &*data, orientation: 1u32, options: &*options];
        let request: Allocated<AnyObject> = msg_send![request_class, alloc];
        let request: Retained<AnyObject> = msg_send![request, init];
        let requests = NSArray::from_retained_slice(&[request.clone()]);
        let mut error: *mut NSError = null_mut();
        let done: bool = msg_send![&*handler, performRequests: &*requests, error: &mut error];
        if !done {
            return Err(fail(described(error)));
        }
        let results: Option<Retained<NSArray<AnyObject>>> = msg_send![&*request, results];
        let observation = results.and_then(|r| r.firstObject()).ok_or_else(not_found)?;
        let instances: Retained<AnyObject> = msg_send![&*observation, allInstances];
        let count: usize = msg_send![&*instances, count];
        if count == 0 {
            return Err(not_found());
        }
        let buffer: *mut CVPixelBuffer = msg_send![&*observation, generateScaledMaskForImageForInstances: &*instances, fromRequestHandler: &*handler, error: &mut error];
        let buffer = NonNull::new(buffer).ok_or_else(|| fail(described(error)))?;
        let buffer: &CVPixelBuffer = buffer.as_ref();

        if CVPixelBufferLockBaseAddress(buffer, CVPixelBufferLockFlags::ReadOnly) != 0 {
            return Err(fail("маска не читается".into()));
        }
        let (w, h) = (CVPixelBufferGetWidth(buffer), CVPixelBufferGetHeight(buffer));
        let stride = CVPixelBufferGetBytesPerRow(buffer);
        let base = CVPixelBufferGetBaseAddress(buffer) as *const u8;
        let format = CVPixelBufferGetPixelFormatType(buffer);
        let mut mask = image::GrayImage::new(w as u32, h as u32);
        let read = if base.is_null() {
            Err(fail("маска пустая".into()))
        } else if format == kCVPixelFormatType_OneComponent32Float {
            for y in 0..h {
                let row = std::slice::from_raw_parts(base.add(y * stride) as *const f32, w);
                for (x, v) in row.iter().enumerate() {
                    mask.put_pixel(x as u32, y as u32, image::Luma([(v.clamp(0.0, 1.0) * 255.0).round() as u8]));
                }
            }
            Ok(())
        } else if format == kCVPixelFormatType_OneComponent8 {
            for y in 0..h {
                let row = std::slice::from_raw_parts(base.add(y * stride), w);
                for (x, v) in row.iter().enumerate() {
                    mask.put_pixel(x as u32, y as u32, image::Luma([*v]));
                }
            }
            Ok(())
        } else {
            Err(fail(format!("маска неизвестного вида {format:#x}")))
        };
        CVPixelBufferUnlockBaseAddress(buffer, CVPixelBufferLockFlags::ReadOnly);
        read?;
        if mask.dimensions() != (width, height) {
            mask = image::imageops::resize(&mask, width, height, image::imageops::FilterType::Triangle);
        }
        Ok(mask.into_raw())
    })
}

#[cfg(not(target_os = "macos"))]
fn subject_mask(_bytes: &[u8], _width: u32, _height: u32) -> Result<Vec<u8>, InteropError> {
    Err(InteropError::Refused("Удалить фон можно только на macOS 14 или новее.".into()))
}

#[cfg(test)]
mod tests {
    use super::cut_out;

    /// Красный круг на белом с мягкой маской-рампой в 8 пикселей и одиночными слабыми пятнышками.
    fn scene() -> (image::RgbaImage, Vec<u8>) {
        let (w, h) = (64u32, 64u32);
        let mut img = image::RgbaImage::new(w, h);
        let mut mask = vec![0u8; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let d = (((x as f32 - 32.0).powi(2) + (y as f32 - 32.0).powi(2)).sqrt() - 16.0).clamp(-4.0, 4.0);
                let m = (0.5 - d / 8.0).clamp(0.0, 1.0);
                // Края картинки смешаны с белым фоном так же, как маска.
                let mix = |c: f32| (c * m + 255.0 * (1.0 - m)).round() as u8;
                img.put_pixel(x, y, image::Rgba([mix(220.0), mix(30.0), mix(30.0), 255]));
                mask[(y * w + x) as usize] = (m * 255.0).round() as u8;
            }
        }
        mask[(2 * w + 2) as usize] = 20;
        mask[(60 * w + 5) as usize] = 30;
        (img, mask)
    }

    #[test]
    fn edge_keeps_subject_colour_and_specks_vanish() {
        let (img, mask) = scene();
        let cut = cut_out(img, &mask);
        assert_eq!(cut.get_pixel(32, 32).0, [220, 30, 30, 255], "середина предмета не меняется");
        assert_eq!(cut.get_pixel(1, 1)[3], 0, "фон прозрачный");
        assert_eq!(cut.get_pixel(2, 2)[3], 0, "слабое пятнышко на фоне убрано");
        assert_eq!(cut.get_pixel(5, 60)[3], 0, "слабое пятнышко на фоне убрано");
        let mut edge = 0;
        for p in cut.pixels().filter(|p| p[3] > 0 && p[3] < 255) {
            edge += 1;
            assert!(p[0] >= 200 && p[1] <= 60 && p[2] <= 60, "кромка красная, без белой примеси: {p:?}");
        }
        assert!(edge > 20, "кромка осталась мягкой: {edge}");
    }
}
