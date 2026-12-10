//! Старый документ с вертикальным снимком iPhone, записанным боком: открытие выпрямляет снимок,
//! но документ не становится изменённым, и повторное открытие даёт то же самое.

use std::sync::Arc;

use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, new_presentation};

/// Заголовок JPEG без пикселей: EXIF Orientation 6, в файле 4032×3024 (боком).
fn iphone_portrait() -> Vec<u8> {
    let mut tiff = b"MM".to_vec();
    tiff.extend(42u16.to_be_bytes());
    tiff.extend(8u32.to_be_bytes());
    tiff.extend(1u16.to_be_bytes());
    tiff.extend(0x0112u16.to_be_bytes());
    tiff.extend(3u16.to_be_bytes());
    tiff.extend(1u32.to_be_bytes());
    tiff.extend(6u16.to_be_bytes());
    tiff.extend([0, 0]);
    tiff.extend(0u32.to_be_bytes());
    let mut b = vec![0xFF, 0xD8, 0xFF, 0xE1];
    b.extend(((2 + 6 + tiff.len()) as u16).to_be_bytes());
    b.extend(b"Exif\0\0");
    b.extend(tiff);
    b.extend([0xFF, 0xC0, 0x00, 0x11, 0x08]);
    b.extend(3024u16.to_be_bytes());
    b.extend(4032u16.to_be_bytes());
    b.extend([0x03, 0x01, 0x22, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01, 0xFF, 0xD9]);
    b
}

#[test]
fn открытый_старый_документ_не_помечен_изменённым_и_повторное_открытие_то_же() {
    let mut presentation = new_presentation(default_theme());
    let mut media = MediaLibrary::default();
    let id = media.insert(iphone_portrait(), "image/jpeg", Some((4032, 3024)));
    Arc::make_mut(&mut presentation.slides[0]).objects = vec![SlideObject::image(Frame::new(100.0, 200.0, 400.0, 300.0), id)];
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.mykey");
    mk_format::write_document(&Document { presentation, media }, std::fs::File::create(&path).unwrap()).unwrap();

    let opened = |ws: &Workspace| {
        let doc = ws.open_file(&path, Origin::User).unwrap();
        ws.read(&doc, |s| (s.is_dirty(), s.presentation().clone())).unwrap()
    };
    let (dirty, first) = opened(&Workspace::new());
    assert!(!dirty, "выпрямление при открытии — не правка человека");
    let f = first.slides[0].objects[0].frame;
    assert_eq!((f.x, f.y, f.width, f.height), (150.0, 150.0, 300.0, 400.0));
    let (dirty, second) = opened(&Workspace::new());
    assert!(!dirty);
    assert_eq!(second, first, "повторное открытие даёт то же самое");
}
