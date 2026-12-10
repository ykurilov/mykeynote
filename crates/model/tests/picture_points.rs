//! Размер картинки в пунктах, как его берёт Keynote при вставке: пиксели делятся на разрешение файла.
//! Замер Keynote 14.5: PNG и JPEG 1200×800 с 144 dpi (как снимок экрана Retina) встают 600×400,
//! с 72 dpi — 1200×800.

use mk_model::*;

/// PNG-заголовок 1200×800; `ppm` — точек на метр в pHYs (`None` — без pHYs). CRC не нужен разбору.
fn png(ppm: Option<u32>) -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    b.extend(13u32.to_be_bytes());
    b.extend(b"IHDR");
    b.extend(1200u32.to_be_bytes());
    b.extend(800u32.to_be_bytes());
    b.extend([8, 6, 0, 0, 0]);
    b.extend([0; 4]);
    if let Some(p) = ppm {
        b.extend(9u32.to_be_bytes());
        b.extend(b"pHYs");
        b.extend(p.to_be_bytes());
        b.extend(p.to_be_bytes());
        b.push(1);
        b.extend([0; 4]);
    }
    b.extend(0u32.to_be_bytes());
    b.extend(b"IEND");
    b.extend([0; 4]);
    b
}

/// JPEG-заголовок 1200×800 с JFIF: `units` 1 — точки на дюйм, 2 — на сантиметр.
fn jpeg(units: u8, density: u16) -> Vec<u8> {
    let mut b = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
    b.extend(b"JFIF\0");
    b.extend([1, 1, units]);
    b.extend(density.to_be_bytes());
    b.extend(density.to_be_bytes());
    b.extend([0, 0]);
    b.extend([0xFF, 0xC0, 0x00, 0x11, 0x08]);
    b.extend(800u16.to_be_bytes());
    b.extend(1200u16.to_be_bytes());
    b.extend([0x03, 0x01, 0x22, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01, 0xFF, 0xD9]);
    b
}

#[test]
fn png_со_144_dpi_как_снимок_экрана_retina_вдвое_меньше_в_пунктах() {
    assert_eq!(picture_point_size(&png(Some(5669)), "image/png"), Some((600.0, 400.0)));
}

#[test]
fn jpeg_со_144_dpi_вдвое_меньше_в_пунктах() {
    assert_eq!(picture_point_size(&jpeg(1, 144), "image/jpeg"), Some((600.0, 400.0)));
}

#[test]
fn картинка_на_72_dpi_или_без_разрешения_в_пунктах_как_в_пикселях() {
    assert_eq!(picture_point_size(&png(Some(2835)), "image/png"), None, "72 dpi");
    assert_eq!(picture_point_size(&png(None), "image/png"), None, "без pHYs");
    assert_eq!(picture_point_size(&jpeg(1, 72), "image/jpeg"), None);
    assert_eq!(picture_point_size(&jpeg(0, 1), "image/jpeg"), None, "JFIF без единиц — только пропорция точки");
}

#[test]
fn медиатека_помнит_размер_в_пунктах() {
    let mut media = MediaLibrary::default();
    let id = media.insert(png(Some(5669)), "image/png", Some((1200, 800)));
    assert_eq!(media.get(&id).unwrap().info.point_size, Some((600.0, 400.0)));
    let plain = media.insert(png(None), "image/png", Some((1200, 800)));
    assert_eq!(media.get(&plain).unwrap().info.point_size, None);
}

/// Замер Keynote 14.5 (PNG и JPEG 1200×800): 216 dpi — втрое меньше, 400×267; 96, 180, 288 и 300 dpi —
/// 1200×800, как в пикселях. Keynote делит только на кратность экрана Retina: 2 или 3.
#[test]
fn keynote_уменьшает_только_снимки_на_144_и_216_dpi_остальные_в_пикселях() {
    let png_at = |dpi: f64| png(Some((dpi / 0.0254).round() as u32));
    assert_eq!(picture_point_size(&png_at(216.0), "image/png"), Some((400.0, 800.0 / 3.0)));
    assert_eq!(picture_point_size(&jpeg(1, 216), "image/jpeg"), Some((400.0, 800.0 / 3.0)));
    for dpi in [96u16, 180, 288, 300] {
        assert_eq!(picture_point_size(&png_at(dpi as f64), "image/png"), None, "PNG {dpi} dpi");
        assert_eq!(picture_point_size(&jpeg(1, dpi), "image/jpeg"), None, "JPEG {dpi} dpi");
    }
}
