//! PPTX: направление письма абзаца. PowerPoint сам направление по тексту не берёт — у абзаца
//! справа налево (своего или по первой букве) в файле `rtl="1"`. При открытии, как у Keynote,
//! `rtl` не читается: направление снова по тексту.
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

#[test]
fn right_to_left_paragraphs_are_marked_in_pptx_and_read_by_text_again() {
    let mut doc = sample_document();
    let mut c = TextContent::new(TextRole::Body, "");
    let para = |text: &str, d: Option<TextDirection>| {
        let mut p = Paragraph::plain(text);
        p.style.direction = d;
        p
    };
    c.body.paragraphs = vec![
        para("abc", None),
        para("שלום", None),
        para("abc", Some(TextDirection::RightToLeft)),
        para("שלום", Some(TextDirection::LeftToRight)),
    ];
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![SlideObject::text(Frame::new(100.0, 100.0, 500.0, 300.0), c)];
    doc.presentation.slides.push(slide.into());
    let n = doc.presentation.slides.len();

    let bytes = export_pptx(&doc).unwrap();
    let xml = slide_xml(&bytes, n);
    let marks: Vec<bool> = xml.split("<a:p>").skip(1).map(|p| p.contains("rtl=\"1\"")).collect();
    assert_eq!(marks, [false, true, true, false], "{xml}");

    let (back, _) = import_pptx(&bytes).unwrap();
    let t = back.presentation.slides[n - 1].objects[0].text_content().expect("текст");
    assert!(t.body.paragraphs.iter().all(|p| p.style.direction.is_none()), "rtl из файла не берётся");
}
