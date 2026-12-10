//! Форматы картинок при вставке, как в Keynote: TIFF, HEIC и PDF становятся
//! картинкой документа; размер PDF — в его пунктах, а пиксели — с запасом для резкости.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, new_presentation};

fn session() -> Session {
    Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() })
}

fn red(w: u32, h: u32) -> image::RgbaImage {
    image::RgbaImage::from_pixel(w, h, image::Rgba([220, 20, 20, 255]))
}

fn encoded(img: &image::RgbaImage, format: image::ImageFormat) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, format).unwrap();
    buf.into_inner()
}

fn stored(s: &Session, info: &MediaInfo) -> image::RgbaImage {
    image::load_from_memory(&s.document().media.get(&info.id).unwrap().bytes).unwrap().to_rgba8()
}

#[test]
fn tiff_becomes_png_of_the_same_size() {
    let mut s = session();
    let info = s.add_media(encoded(&red(40, 20), image::ImageFormat::Tiff)).unwrap();
    assert_eq!(info.mime, "image/png");
    assert_eq!(info.pixel_size, Some((40, 20)));
    assert_eq!(stored(&s, &info).get_pixel(5, 5).0, [220, 20, 20, 255]);
}

#[test]
fn unknown_bytes_are_refused_with_the_list_of_formats() {
    let err = session().add_media(b"not a picture".to_vec()).unwrap_err().to_string();
    assert!(err.contains("TIFF") && err.contains("HEIC") && err.contains("PDF"), "{err}");
}

#[test]
fn prepared_picture_can_be_added_again_without_conversion() {
    // Агент сначала пробует пакет на черновике, затем переносит в документ ту же запись.
    let mut draft = session();
    let info = draft.add_media(encoded(&red(40, 20), image::ImageFormat::Tiff)).unwrap();
    let entry = draft.document().media.get(&info.id).unwrap().clone();
    let mut real = session();
    let again = real.add_prepared_media(entry);
    assert_eq!(again, info);
}

#[cfg(target_os = "macos")]
fn via_sips(img: &image::RgbaImage, format: &str) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("a.png");
    img.save(&png).unwrap();
    let out = dir.path().join(format!("a.{format}"));
    let ok = std::process::Command::new("/usr/bin/sips").args(["-s", "format", format]).arg(&png).arg("--out").arg(&out).output().unwrap();
    assert!(ok.status.success());
    std::fs::read(out).unwrap()
}

#[cfg(target_os = "macos")]
#[test]
fn heic_becomes_a_picture_of_the_same_size() {
    let mut s = session();
    let info = s.add_media(via_sips(&red(40, 20), "heic")).unwrap();
    assert!(info.mime == "image/jpeg" || info.mime == "image/png", "{}", info.mime);
    assert_eq!(info.pixel_size, Some((40, 20)));
    let p = stored(&s, &info).get_pixel(20, 10).0;
    assert!(p[0] > 180 && p[1] < 70 && p[2] < 70, "{p:?}");
}

#[cfg(target_os = "macos")]
#[test]
fn pdf_keeps_its_point_size_and_gets_sharper_pixels() {
    let mut s = session();
    let info = s.add_media(via_sips(&red(40, 20), "pdf")).unwrap();
    assert_eq!(info.mime, "image/png");
    assert_eq!(info.pixel_size, Some((40, 20)), "«Исходный размер» PDF — в его пунктах");
    let px = stored(&s, &info);
    assert!(px.width() >= 120 && px.width() == px.height() * 2, "пиксели с запасом: {}×{}", px.width(), px.height());
}

/// JPEG c APP1 Exif сразу за SOI: одна запись Orientation. `big_endian` — порядок байтов TIFF («MM» или «II»).
fn jpeg_with_orientation(w: u32, h: u32, orientation: u16, big_endian: bool) -> Vec<u8> {
    let rgb = image::DynamicImage::ImageRgba8(red(w, h)).to_rgb8();
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 90).encode_image(&rgb).unwrap();
    let u16b = |v: u16| if big_endian { v.to_be_bytes() } else { v.to_le_bytes() };
    let u32b = |v: u32| if big_endian { v.to_be_bytes() } else { v.to_le_bytes() };
    let mut tiff = if big_endian { b"MM".to_vec() } else { b"II".to_vec() };
    tiff.extend(u16b(42));
    tiff.extend(u32b(8));
    tiff.extend(u16b(1));
    tiff.extend(u16b(0x0112));
    tiff.extend(u16b(3));
    tiff.extend(u32b(1));
    tiff.extend(u16b(orientation));
    tiff.extend([0, 0]);
    tiff.extend(u32b(0));
    let mut app1 = vec![0xFF, 0xE1];
    app1.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
    app1.extend(b"Exif\0\0");
    app1.extend(tiff);
    jpeg.splice(2..2, app1);
    jpeg
}

/// Снимок с телефона лежит в файле боком, EXIF велит его повернуть. Окно (WebKit) показывает его прямо,
/// поэтому и размер картинки — прямой: рамка при вставке не растягивает снимок.
#[test]
fn jpeg_size_follows_exif_orientation_like_the_window() {
    let mut s = session();
    assert_eq!(s.add_media(jpeg_with_orientation(30, 50, 6, true)).unwrap().pixel_size, Some((50, 30)), "поворот на 90° — стороны меняются");
    assert_eq!(s.add_media(jpeg_with_orientation(31, 50, 8, false)).unwrap().pixel_size, Some((50, 31)), "порядок байтов Intel тоже читается");
    assert_eq!(s.add_media(jpeg_with_orientation(32, 50, 3, false)).unwrap().pixel_size, Some((32, 50)), "поворот на 180° — стороны те же");
    assert_eq!(s.add_media(jpeg_with_orientation(33, 50, 1, true)).unwrap().pixel_size, Some((33, 50)));
}

/// Вертикальный снимок iPhone в HEIC: пиксели лежат боком, а EXIF велит повернуть. После перевода
/// macOS картинка стоит прямо: размер — вертикальный, раскодированные пиксели тоже.
#[cfg(target_os = "macos")]
#[test]
fn portrait_heic_from_iphone_stays_upright_after_conversion() {
    let dir = tempfile::tempdir().unwrap();
    let jpg = dir.path().join("a.jpg");
    std::fs::write(&jpg, jpeg_with_orientation(40, 20, 6, true)).unwrap();
    let out = dir.path().join("a.heic");
    let ok = std::process::Command::new("/usr/bin/sips").args(["-s", "format", "heic"]).arg(&jpg).arg("--out").arg(&out).output().unwrap();
    assert!(ok.status.success());
    let mut s = session();
    let info = s.add_media(std::fs::read(out).unwrap()).unwrap();
    assert_eq!(info.pixel_size, Some((20, 40)), "размер — прямой, как в окне");
    let bytes = &s.document().media.get(&info.id).unwrap().bytes;
    let upright = mk_model::decode_upright(bytes).unwrap();
    assert_eq!((upright.width(), upright.height()), (20, 40), "пиксели — прямые");
}
