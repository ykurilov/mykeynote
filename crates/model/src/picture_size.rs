//! Размер картинки и её пиксели — такими, какими их показывает окно (WebKit): JPEG со снимка телефона
//! лежит в файле боком, а EXIF Orientation велит его повернуть. Все, кто мерит или раскодирует картинку
//! документа (вставка, «Уменьшить размер», растр, PDF, PPTX, импорт), берут её отсюда.

/// Размер растровой картинки по заголовку (PNG, JPEG, GIF), каким его показывает окно: JPEG с EXIF-поворотом
/// на 90° — с переставленными сторонами. Без полной распаковки.
pub fn picture_pixel_size(bytes: &[u8], mime: &str) -> Option<(u32, u32)> {
    match mime {
        "image/png" if bytes.len() >= 24 => {
            Some((u32::from_be_bytes(bytes[16..20].try_into().ok()?), u32::from_be_bytes(bytes[20..24].try_into().ok()?)))
        }
        "image/gif" if bytes.len() >= 10 => Some((u16::from_le_bytes([bytes[6], bytes[7]]) as u32, u16::from_le_bytes([bytes[8], bytes[9]]) as u32)),
        "image/jpeg" => jpeg_size(bytes),
        _ => None,
    }
}

/// Размер JPEG, каким его показывает окно: EXIF-поворот на 90° (orientation 5–8) меняет стороны местами.
fn jpeg_size(b: &[u8]) -> Option<(u32, u32)> {
    let quarter_turn = jpeg_orientation(b).is_some_and(|o| (5..=8).contains(&o));
    let mut i = 2;
    while i + 9 < b.len() {
        if b[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = b[i + 1];
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF) {
            let h = u16::from_be_bytes([b[i + 5], b[i + 6]]) as u32;
            let w = u16::from_be_bytes([b[i + 7], b[i + 8]]) as u32;
            return Some(if quarter_turn { (h, w) } else { (w, h) });
        }
        i += 2 + len;
    }
    None
}

/// Значение EXIF Orientation (тег 0x0112 в IFD0) из блока TIFF.
fn exif_orientation(tiff: &[u8]) -> Option<u16> {
    let big = match tiff.get(..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let u16_at = |at: usize| tiff.get(at..at + 2).map(|x| if big { u16::from_be_bytes([x[0], x[1]]) } else { u16::from_le_bytes([x[0], x[1]]) });
    let u32_at = |at: usize| tiff.get(at..at + 4).map(|x| if big { u32::from_be_bytes([x[0], x[1], x[2], x[3]]) } else { u32::from_le_bytes([x[0], x[1], x[2], x[3]]) });
    let ifd = u32_at(4)? as usize;
    let count = u16_at(ifd)? as usize;
    (0..count).map(|n| ifd + 2 + n * 12).find(|&e| u16_at(e) == Some(0x0112)).and_then(|e| u16_at(e + 8))
}

/// EXIF Orientation JPEG (1 — как лежит, 2–8 — отражения и повороты); `None` — не JPEG или записи нет.
pub fn jpeg_orientation(b: &[u8]) -> Option<u16> {
    if !b.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut i = 2;
    while i + 4 <= b.len() && b[i] == 0xFF {
        let marker = b[i + 1];
        if marker == 0xDA || marker == 0xD9 {
            return None;
        }
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if marker == 0xE1 {
            let segment = b.get(i + 4..(i + 2 + len).min(b.len())).unwrap_or_default();
            if let Some(tiff) = segment.strip_prefix(b"Exif\0\0") {
                return exif_orientation(tiff);
            }
        }
        i += 2 + len;
    }
    None
}

/// Снимок, поставленный прямо по EXIF, и его цветовой профиль (у iPhone — Display P3).
pub struct UprightPicture {
    pub image: image::DynamicImage,
    pub icc_profile: Option<Vec<u8>>,
}

/// Пиксели прямо по EXIF, как в окне (WebKit тоже ставит JPEG прямо), вместе с цветовым профилем.
pub fn decode_upright_with_profile(bytes: &[u8]) -> Option<UprightPicture> {
    use image::ImageDecoder;
    let mut decoder = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_decoder().ok()?;
    let icc_profile = decoder.icc_profile().ok().flatten();
    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut image = image::DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(orientation);
    Some(UprightPicture { image, icc_profile })
}

/// Пиксели прямо по EXIF, как в окне.
pub fn decode_upright(bytes: &[u8]) -> Option<image::DynamicImage> {
    decode_upright_with_profile(bytes).map(|p| p.image)
}

/// JPEG без EXIF-поворота, с прежним цветовым профилем: без него яркие цвета Display P3 блекнут.
pub fn encode_jpeg(image: &image::DynamicImage, quality: u8, icc_profile: Option<Vec<u8>>) -> Option<Vec<u8>> {
    use image::ImageEncoder;
    let mut out = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    if let Some(icc) = icc_profile {
        encoder.set_icc_profile(icc).ok()?;
    }
    let rgb = image.to_rgb8();
    encoder.write_image(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8).ok()?;
    Some(out)
}

/// PNG с прежним цветовым профилем.
pub fn encode_png(image: &image::DynamicImage, icc_profile: Option<Vec<u8>>) -> Option<Vec<u8>> {
    use image::ImageEncoder;
    let mut out = Vec::new();
    let mut encoder = image::codecs::png::PngEncoder::new(&mut out);
    if let Some(icc) = icc_profile {
        encoder.set_icc_profile(icc).ok()?;
    }
    encoder.write_image(image.as_bytes(), image.width(), image.height(), image.color().into()).ok()?;
    Some(out)
}

/// Снимок, перекодированный в JPEG прямыми пикселями (без EXIF-поворота) и с прежним цветовым профилем.
pub fn encode_upright_jpeg(bytes: &[u8], quality: u8) -> Option<Vec<u8>> {
    let picture = decode_upright_with_profile(bytes)?;
    encode_jpeg(&picture.image, quality, picture.icc_profile)
}

/// Снимок повёрнут или отражён по EXIF (2–8): его пиксели нельзя отдавать как есть.
pub fn jpeg_needs_turning(bytes: &[u8]) -> bool {
    jpeg_orientation(bytes).is_some_and(|o| (2..=8).contains(&o))
}
