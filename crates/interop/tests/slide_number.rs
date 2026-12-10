//! Номер слайда и настройки показа в PPTX.
mod common;

use std::io::Read;
use std::sync::Arc;

use mk_interop::{export_pptx, import_pptx};
use mk_model::*;

fn doc_with_slide_number() -> Document {
    let theme = mk_themes::default_theme();
    let layout = theme.layout(&"title-body".into()).unwrap();
    let mut slide = Slide::from_layout(layout);
    let mut number = layout.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::SlideNumber)).unwrap().clone();
    number.id = ObjectId::random();
    slide.objects.push(number);
    let mut p = mk_themes::new_presentation(theme);
    p.slides = vec![Arc::new(slide)];
    Document { presentation: p, media: MediaLibrary::default() }
}

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    zip.by_name(name).unwrap().read_to_string(&mut s).unwrap();
    s
}

#[test]
fn slide_number_is_exported_as_slidenum_field() {
    let bytes = export_pptx(&doc_with_slide_number()).unwrap();
    let xml = part(&bytes, "ppt/slides/slide1.xml");
    assert!(xml.contains("type=\"sldNum\""), "заполнитель номера слайда: {xml}");
    assert!(xml.contains("<a:fld") && xml.contains("type=\"slidenum\""), "поле номера слайда: {xml}");
}

#[test]
fn slide_number_survives_round_trip_as_placeholder_with_hash() {
    let bytes = export_pptx(&doc_with_slide_number()).unwrap();
    let (back, _) = import_pptx(&bytes).unwrap();
    let number = back.presentation.slides[0].objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::SlideNumber)).expect("номер слайда остался заполнителем");
    assert_eq!(number.text_content().unwrap().body.text(), "#");
}

#[test]
fn show_loop_is_exported_and_imported() {
    let mut doc = doc_with_slide_number();
    doc.presentation.show.loop_show = true;
    let bytes = export_pptx(&doc).unwrap();
    assert!(part(&bytes, "ppt/presProps.xml").contains("loop=\"1\""));
    let (back, _) = import_pptx(&bytes).unwrap();
    assert!(back.presentation.show.loop_show);
    let (plain, _) = import_pptx(&export_pptx(&doc_with_slide_number()).unwrap()).unwrap();
    assert!(!plain.presentation.show.loop_show);
}
