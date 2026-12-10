//! Размер картинки в пунктах выводится из её байт (разрешение файла) и при открытии считается заново,
//! поэтому в манифест не пишется.
use mk_format::*;
use mk_model::*;
use mk_themes::{default_theme, new_presentation};

/// PNG-заголовок 1200×800 с pHYs 144 dpi. CRC разбору размера не нужен.
fn retina_png() -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    b.extend(13u32.to_be_bytes());
    b.extend(b"IHDR");
    b.extend(1200u32.to_be_bytes());
    b.extend(800u32.to_be_bytes());
    b.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b.extend(9u32.to_be_bytes());
    b.extend(b"pHYs");
    b.extend(5669u32.to_be_bytes());
    b.extend(5669u32.to_be_bytes());
    b.extend([1, 0, 0, 0, 0]);
    b.extend(0u32.to_be_bytes());
    b.extend(b"IEND");
    b.extend([0; 4]);
    b
}

#[test]
fn размера_в_пунктах_нет_в_манифесте_а_при_открытии_он_есть() {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let id = media.insert(retina_png(), "image/png", Some((1200, 800)));
    assert_eq!(media.get(&id).unwrap().info.point_size, Some((600.0, 400.0)));
    std::sync::Arc::make_mut(&mut presentation.slides[0]).objects.push(SlideObject::image(Frame::new(0.0, 0.0, 600.0, 400.0), id.clone()));
    let doc = Document { presentation, media };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Retina.mykey");
    save_to_path_as(&doc, &path, None, FileKind::Package).unwrap();
    let manifest = std::fs::read_to_string(path.join("manifest.json")).unwrap();
    assert!(manifest.contains("pixelSize"), "{manifest}");
    assert!(!manifest.contains("pointSize"), "производное поле не пишется: {manifest}");
    let back = load_from_path(&path).unwrap();
    assert_eq!(back.media.get(&id).unwrap().info.point_size, Some((600.0, 400.0)), "при открытии считается заново");
}
