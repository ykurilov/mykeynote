//! «Удалить фон» как у Keynote: предмет остаётся, фон становится прозрачным (Vision на macOS).
#![cfg(target_os = "macos")]

fn avocado() -> Vec<u8> {
    std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/photos/avocado.jpg")).unwrap()
}

#[test]
fn subject_stays_and_background_becomes_transparent() {
    let png = mk_interop::remove_background(&avocado()).unwrap();
    let cut = image::load_from_memory(&png).unwrap().into_rgba8();
    assert_eq!(cut.dimensions(), (1152, 644), "размер исходной картинки");
    assert_eq!(cut.get_pixel(120, 300)[3], 0, "белая стена — фон");
    let fruit = cut.get_pixel(876, 312);
    assert_eq!(fruit[3], 255, "авокадо — предмет");
    assert!(fruit[0].abs_diff(219) <= 3 && fruit[1].abs_diff(195) <= 3 && fruit[2].abs_diff(85) <= 3, "цвета предмета прежние: {fruit:?}");
}

#[test]
fn picture_without_subject_is_refused() {
    let mut flat = Vec::new();
    image::RgbaImage::from_pixel(64, 64, image::Rgba([128, 128, 128, 255])).write_to(&mut std::io::Cursor::new(&mut flat), image::ImageFormat::Png).unwrap();
    let err = mk_interop::remove_background(&flat).unwrap_err().to_string();
    assert!(err.contains("не найден"), "{err}");
}

/// Кромка выреза без светлой бахромы и серых точек (замечание R по k57): полупрозрачный край несёт цвет предмета,
/// а не белой стены, и на стене не остаётся одиночных полупрозрачных пятнышек.
#[test]
fn cut_edge_has_no_light_fringe_and_no_specks() {
    let png = mk_interop::remove_background(&avocado()).unwrap();
    let cut = image::load_from_memory(&png).unwrap().into_rgba8();
    let edge: Vec<_> = cut.pixels().filter(|p| p[3] > 0 && p[3] < 255).collect();
    assert!(!edge.is_empty(), "край мягкий, не ступенькой");
    let whitish = edge.iter().filter(|p| p[0] > 215 && p[1] > 215 && p[2] > 215).count();
    assert!(whitish * 100 < edge.len(), "светлых пикселей на кромке {whitish} из {}", edge.len());
    // Почти невидимые пятнышки (меньше 1/8 непрозрачности) — это фон, не предмет.
    let specks = cut.pixels().filter(|p| p[3] > 0 && p[3] < 32).count();
    assert_eq!(specks, 0, "полупрозрачных пятнышек");
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn png_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let mut body = kind.to_vec();
    body.extend(data);
    out.extend(&body);
    out.extend(crc32(&body).to_be_bytes());
}

/// Огромная картинка (заголовок PNG на 10001×10001) отклоняется понятной ошибкой, не раскодируясь.
#[test]
fn huge_picture_is_refused_before_decoding() {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend(10_001u32.to_be_bytes());
    ihdr.extend(10_001u32.to_be_bytes());
    ihdr.extend([8, 0, 0, 0, 0]);
    png_chunk(&mut png, b"IHDR", &ihdr);
    // Блок данных нужен, чтобы заголовок прочитался; сами строки не раскодируются.
    png_chunk(&mut png, b"IDAT", &[0x78, 0x9c, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01]);
    png_chunk(&mut png, b"IEND", &[]);
    let err = mk_interop::remove_background(&png).unwrap_err().to_string();
    assert!(err.contains("100 мегапикселей"), "{err}");
}

/// Портретный снимок с телефона: пиксели лежат боком, EXIF orientation 6 велит повернуть их на 90° по часовой.
/// Вырез — в повороте экрана, маска ложится ровно на предмет.
#[test]
fn exif_rotated_photo_is_cut_upright() {
    let upright = image::load_from_memory(&avocado()).unwrap().into_rgb8();
    let stored = image::imageops::rotate270(&upright);
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95).encode_image(&stored).unwrap();
    // APP1 Exif сразу за SOI: одна запись Orientation = 6.
    let mut app1 = vec![0xFF, 0xE1, 0x00, 34];
    app1.extend(b"Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0");
    jpeg.splice(2..2, app1);

    let cut = image::load_from_memory(&mk_interop::remove_background(&jpeg).unwrap()).unwrap().into_rgba8();
    assert_eq!(cut.dimensions(), (1152, 644), "вырез в повороте экрана");
    assert_eq!(cut.get_pixel(120, 300)[3], 0, "белая стена — фон");
    assert_eq!(cut.get_pixel(876, 312)[3], 255, "авокадо — предмет");
}

#[test]
fn background_removal_is_available_on_macos_14_and_newer() {
    assert!(mk_interop::background_removal_available(), "Mac — macOS 15");
}
