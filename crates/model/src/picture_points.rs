//! Размер картинки в пунктах, как его берёт Keynote при вставке. Keynote делит пиксели только на
//! кратность экрана Retina: 144 dpi — вдвое, 216 dpi — втрое. Любое другое разрешение (96, 180, 288,
//! 300 dpi) — пиксель равен пункту (замер Keynote 14.5).

use crate::{jpeg_orientation, picture_pixel_size};

/// Размер в пунктах, если разрешение в файле 144 или 216 dpi: pHYs у PNG, JFIF или EXIF у JPEG.
/// `None` — пункты равны пикселям.
pub fn picture_point_size(bytes: &[u8], mime: &str) -> Option<(f64, f64)> {
    let (w, h) = picture_pixel_size(bytes, mime)?;
    let (dx, dy) = match mime {
        "image/png" => png_dpi(bytes)?,
        "image/jpeg" => {
            let (dx, dy) = jpeg_dpi(bytes)?;
            if jpeg_orientation(bytes).is_some_and(|o| (5..=8).contains(&o)) { (dy, dx) } else { (dx, dy) }
        }
        _ => return None,
    };
    // Как Keynote: разрешение — целое число точек на дюйм (2835 точек на метр — это 72 dpi).
    let (dx, dy) = (dx.round(), dy.round());
    let retina = |d: f64| (d == 144.0 || d == 216.0).then_some(d / 72.0);
    let (kx, ky) = (retina(dx)?, retina(dy)?);
    Some((w as f64 / kx, h as f64 / ky))
}

/// pHYs: точки на метр по x и y, единица 1 — метр (0 — только пропорция точки).
fn png_dpi(b: &[u8]) -> Option<(f64, f64)> {
    let mut i = 8;
    while i + 8 <= b.len() {
        let len = u32::from_be_bytes(b[i..i + 4].try_into().ok()?) as usize;
        let kind = &b[i + 4..i + 8];
        if kind == b"pHYs" {
            let d = b.get(i + 8..i + 17)?;
            if d[8] != 1 {
                return None;
            }
            let ppm = |at: usize| u32::from_be_bytes(d[at..at + 4].try_into().unwrap()) as f64 * 0.0254;
            return Some((ppm(0), ppm(4)));
        }
        if kind == b"IDAT" || kind == b"IEND" {
            return None;
        }
        i += 12 + len;
    }
    None
}

/// JFIF (APP0) с единицами, иначе EXIF (APP1): XResolution, YResolution, ResolutionUnit.
fn jpeg_dpi(b: &[u8]) -> Option<(f64, f64)> {
    if !b.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let (mut jfif, mut exif) = (None, None);
    let mut i = 2;
    while i + 4 <= b.len() && b[i] == 0xFF {
        let marker = b[i + 1];
        if marker == 0xDA || marker == 0xD9 || ((0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC)) {
            break;
        }
        let len = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        let segment = b.get(i + 4..(i + 2 + len).min(b.len())).unwrap_or_default();
        if marker == 0xE0 && jfif.is_none() {
            jfif = segment.strip_prefix(b"JFIF\0").and_then(jfif_dpi);
        } else if marker == 0xE1 && exif.is_none() {
            exif = segment.strip_prefix(b"Exif\0\0").and_then(exif_dpi);
        }
        i += 2 + len;
    }
    jfif.or(exif)
}

fn jfif_dpi(d: &[u8]) -> Option<(f64, f64)> {
    let units = *d.get(2)?;
    let x = u16::from_be_bytes([*d.get(3)?, *d.get(4)?]) as f64;
    let y = u16::from_be_bytes([*d.get(5)?, *d.get(6)?]) as f64;
    match units {
        1 => Some((x, y)),
        2 => Some((x * 2.54, y * 2.54)),
        _ => None,
    }
}

fn exif_dpi(tiff: &[u8]) -> Option<(f64, f64)> {
    let big = match tiff.get(..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let u16_at = |at: usize| tiff.get(at..at + 2).map(|x| if big { u16::from_be_bytes([x[0], x[1]]) } else { u16::from_le_bytes([x[0], x[1]]) });
    let u32_at = |at: usize| tiff.get(at..at + 4).map(|x| if big { u32::from_be_bytes([x[0], x[1], x[2], x[3]]) } else { u32::from_le_bytes([x[0], x[1], x[2], x[3]]) });
    let ifd = u32_at(4)? as usize;
    let count = u16_at(ifd)? as usize;
    let entry = |tag: u16| (0..count).map(|n| ifd + 2 + n * 12).find(|&e| u16_at(e) == Some(tag));
    let rational = |tag: u16| {
        let at = u32_at(entry(tag)? + 8)? as usize;
        let (num, den) = (u32_at(at)? as f64, u32_at(at + 4)? as f64);
        (den > 0.0).then(|| num / den)
    };
    let (x, y) = (rational(0x011A)?, rational(0x011B)?);
    match entry(0x0128).and_then(|e| u16_at(e + 8)).unwrap_or(2) {
        2 => Some((x, y)),
        3 => Some((x * 2.54, y * 2.54)),
        _ => None,
    }
}
