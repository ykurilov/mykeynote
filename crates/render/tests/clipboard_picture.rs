//! Картинка для буфера обмена, как у Keynote: при копировании слайда — слайд целиком,
//! при копировании объектов — только они, обрезанные по своему рисунку.
use std::sync::{Arc, OnceLock};

use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

fn png_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "это PNG");
    let be = |i: usize| u32::from_be_bytes(png[i..i + 4].try_into().unwrap());
    (be(16), be(20))
}

fn slide_with_two_squares() -> (Document, ObjectId) {
    let mut p = new_presentation(default_theme());
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.layout = layout_ids::BLANK.into();
    slide.objects.clear();
    let black = Fill::Solid { color: Color::BLACK };
    let picked = SlideObject::shape(Frame::new(100.0, 100.0, 300.0, 200.0), ShapeGeometry::Rectangle, black.clone());
    let id = picked.id.clone();
    slide.objects.push(picked);
    slide.objects.push(SlideObject::shape(Frame::new(1200.0, 600.0, 400.0, 400.0), ShapeGeometry::Rectangle, black));
    (Document { presentation: p, media: MediaLibrary::default() }, id)
}

#[test]
fn copied_slide_picture_is_the_whole_slide() {
    let (doc, _) = slide_with_two_squares();
    let png = clipboard_picture_png(&doc.presentation, &doc.presentation.slides[0], &[], &doc.media, fonts()).unwrap();
    assert_eq!(png_size(&png), (1920, 1080));
}

#[test]
fn copied_objects_picture_is_cropped_to_them() {
    let (doc, id) = slide_with_two_squares();
    let png = clipboard_picture_png(&doc.presentation, &doc.presentation.slides[0], &[id], &doc.media, fonts()).unwrap();
    let (w, h) = png_size(&png);
    assert!((299..=302).contains(&w) && (199..=202).contains(&h), "только выделенный квадрат 300×200, а не {w}×{h}");
}
