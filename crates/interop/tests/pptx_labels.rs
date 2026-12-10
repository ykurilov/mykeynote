//! PPTX: «Заголовок» и «Подпись» объектов. В файле это обычные текстовые блоки
//! над и под объектом (их видит PowerPoint), при открытии у нас — снова поля объекта.
mod common;

use common::*;
use mk_interop::{export_pptx, import_pptx};
use mk_model::*;
use std::io::Read;

fn slide_xml(bytes: &[u8], n: usize) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name(&format!("ppt/slides/slide{n}.xml")).unwrap().read_to_string(&mut xml).unwrap();
    xml
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> SlideObject {
    SlideObject::shape(Frame::new(x, y, w, h), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(30, 120, 220)))
}

fn with_slide(doc: &mut Document, objects: Vec<SlideObject>) {
    let mut slide = Slide::new("blank".into());
    slide.objects = objects;
    doc.presentation.slides.push(slide.into());
}

fn title_of(o: &SlideObject) -> (String, TitlePosition) {
    let t = o.title.as_ref().expect("заголовок");
    (t.text.body.text(), t.position)
}

#[test]
fn title_and_caption_are_text_boxes_in_pptx_and_fields_again_after_import() {
    let mut doc = sample_document();
    let media = doc.media.insert(png(32, 16, [10, 200, 10]), "image/png", Some((32, 16)));
    let mut shape = rect(100.0, 200.0, 300.0, 150.0);
    shape.title = Some(ObjectTitle::new("Итоги года"));
    shape.caption = Some(object_label_text("Источник: отчёт"));
    let mut picture = SlideObject::image(Frame::new(600.0, 200.0, 320.0, 160.0), media);
    let mut bottom = ObjectTitle::new("Фото");
    bottom.position = TitlePosition::Bottom;
    picture.title = Some(bottom);
    with_slide(&mut doc, vec![shape, picture]);
    let n = doc.presentation.slides.len();

    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, n);
    for text in ["Итоги года", "Источник: отчёт", "Фото"] {
        assert!(xml.contains(text), "текст «{text}» есть в слайде как обычный текст");
    }
    assert_eq!(xml.matches("txBox=\"1\"").count(), 3, "три текстовых блока: заголовок, подпись, заголовок снизу");

    let (back, report) = import_pptx(&bytes).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let objects = &back.presentation.slides[n - 1].objects;
    assert_eq!(objects.len(), 2, "блоки снова стали полями своих объектов");
    assert_eq!(title_of(&objects[0]), ("Итоги года".to_string(), TitlePosition::Top));
    assert_eq!(objects[0].caption.as_ref().unwrap().body.text(), "Источник: отчёт");
    assert_eq!(title_of(&objects[1]), ("Фото".to_string(), TitlePosition::Bottom));
    assert!(objects[1].caption.is_none());
    assert_same_document(&doc, &back);
}

#[test]
fn title_box_sits_above_the_object_and_caption_below() {
    let mut doc = sample_document();
    let mut shape = rect(100.0, 200.0, 300.0, 150.0);
    shape.title = Some(ObjectTitle::new("Сверху"));
    shape.caption = Some(object_label_text("Снизу"));
    with_slide(&mut doc, vec![shape]);
    let n = doc.presentation.slides.len();
    let xml = slide_xml(&export_pptx(&doc).unwrap(), n);
    // Рамки по порядку записи: фигура, затем её заголовок и подпись.
    let num = |el: &str, attr: &str| -> i64 { el.split(&format!("{attr}=\"")).nth(1).unwrap().split('"').next().unwrap().parse().unwrap() };
    let frames: Vec<(i64, i64)> = xml.split("<a:off ").skip(1).map(|rest| (num(rest, "y"), num(rest.split("<a:ext ").nth(1).unwrap(), "cy"))).collect();
    let [shape, title, caption] = frames[frames.len() - 3..] else { panic!("{xml}") };
    assert!(xml.find("Сверху").unwrap() < xml.find("Снизу").unwrap());
    assert!(title.0 + title.1 <= shape.0, "заголовок выше верха объекта: {title:?} / {shape:?}");
    assert!(caption.0 >= shape.0 + shape.1, "подпись ниже низа объекта: {caption:?} / {shape:?}");
}

#[test]
fn labels_of_a_group_member_survive_round_trip() {
    let mut doc = sample_document();
    let mut a = rect(100.0, 100.0, 200.0, 100.0);
    a.caption = Some(object_label_text("Первый"));
    let b = rect(400.0, 100.0, 200.0, 100.0);
    let group = SlideObject::new(Frame::new(100.0, 100.0, 500.0, 100.0), ObjectContent::Group(GroupObject { objects: vec![a, b] }));
    with_slide(&mut doc, vec![group]);
    let n = doc.presentation.slides.len();
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let ObjectContent::Group(g) = &back.presentation.slides[n - 1].objects[0].content else { panic!("группа") };
    assert_eq!(g.objects.len(), 2);
    assert_eq!(g.objects[0].caption.as_ref().unwrap().body.text(), "Первый");
}

#[test]
fn export_report_says_labels_are_loose_text_boxes_in_powerpoint() {
    let mut doc = sample_document();
    let mut shape = rect(100.0, 200.0, 300.0, 150.0);
    shape.caption = Some(object_label_text("Источник"));
    with_slide(&mut doc, vec![shape]);
    let (_, report) = mk_interop::export_pptx_with_report(&doc).unwrap();
    assert!(report.warnings.iter().any(|w| w.contains("Заголовок и подпись")), "{:?}", report.warnings);
    let mut plain = sample_document();
    with_slide(&mut plain, vec![rect(100.0, 200.0, 300.0, 150.0)]);
    let (_, report) = mk_interop::export_pptx_with_report(&plain).unwrap();
    assert!(!report.warnings.iter().any(|w| w.contains("Заголовок и подпись")), "{:?}", report.warnings);
}

#[test]
fn gallery_placeholder_caption_is_not_an_empty_text_box_or_a_report_line_in_pptx() {
    // Нетронутая заготовка «Подпись» видна только в редакторе: в PowerPoint ей не место.
    let export = |caption: TextContent| {
        let mut doc = sample_document();
        let media = doc.media.insert(png(32, 16, [10, 200, 10]), "image/png", Some((32, 16)));
        let mut g = GalleryObject::new();
        g.images = vec![GalleryImage::new(media)];
        let mut o = SlideObject::gallery(Frame::new(100.0, 200.0, 800.0, 400.0), g);
        o.caption = Some(caption);
        with_slide(&mut doc, vec![o]);
        let n = doc.presentation.slides.len();
        let (bytes, report) = mk_interop::export_pptx_with_report(&doc).unwrap();
        let notes = report.warnings.iter().filter(|w| w.starts_with(&format!("Слайд {n}:")) && w.contains("Заголовок и подпись объекта")).count();
        (slide_xml(&bytes, n).matches("txBox=\"1\"").count(), notes)
    };
    assert_eq!(export(gallery_caption_placeholder()), (0, 0), "заготовка: ни надписи, ни строки в отчёте");
    assert_eq!(export(gallery_caption_text("Утро")), (1, 1), "своя подпись: надпись и строка в отчёте");
}
