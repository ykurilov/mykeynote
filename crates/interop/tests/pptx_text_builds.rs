//! Появление текста по пунктам в PPTX: «По пункту с группами» и «с N по M» —
//! туда (по абзацам, подпункты вместе с пунктом) и обратно.
mod common;

use std::sync::Arc;

use common::*;
use mk_interop::{export_pptx, import_pptx};
use mk_model::*;

fn doc_with(delivery: BuildDelivery, range: Option<ParagraphRange>) -> Document {
    let mut doc = sample_document();
    let mut slide = (*doc.presentation.slides[0]).clone();
    let mut t = TextContent::new(TextRole::Body, "");
    t.body.paragraphs = [("А", 0), ("а1", 1), ("Б", 0), ("б1", 1), ("б2", 1), ("В", 0)]
        .iter()
        .map(|(s, l)| {
            let mut p = Paragraph::plain(*s);
            p.level = *l;
            p
        })
        .collect();
    let obj = SlideObject::text(Frame::new(100.0, 300.0, 800.0, 500.0), t);
    let id = obj.id.clone();
    slide.objects.push(obj);
    slide.builds = vec![Build {
        id: BuildId::random(),
        object: id.clone(),
        phase: BuildPhase::In,
        effect: BuildEffect::Dissolve,
        trigger: BuildTrigger::OnClick,
        duration_ms: 500,
        delivery,
        range,
        text_animation: None,
    }];
    doc.presentation.slides[0] = Arc::new(slide);
    doc
}

/// Появление шестиабзацного текста после импорта.
fn build_of(doc: &Document) -> Build {
    let s = &doc.presentation.slides[0];
    let o = s.objects.iter().find(|o| o.text_content().is_some_and(|t| t.body.paragraphs.len() == 6)).unwrap_or_else(|| panic!("текст не вернулся"));
    s.builds.iter().find(|b| b.object == o.id).cloned().expect("появление вернулось")
}

#[test]
fn paragraph_groups_survive_pptx() {
    let doc = doc_with(BuildDelivery::ByParagraphGroup, None);
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let b = build_of(&back);
    assert_eq!(b.delivery, BuildDelivery::ByParagraphGroup);
    assert_eq!(b.range, None);
}

#[test]
fn paragraph_range_survives_pptx() {
    let doc = doc_with(BuildDelivery::ByParagraph, Some(ParagraphRange { first: 2, last: 4 }));
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let b = build_of(&back);
    assert_eq!(b.delivery, BuildDelivery::ByParagraph);
    assert_eq!(b.range, Some(ParagraphRange { first: 2, last: 4 }));

    let doc = doc_with(BuildDelivery::ByParagraphGroup, Some(ParagraphRange { first: 2, last: 3 }));
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let b = build_of(&back);
    assert_eq!((b.delivery, b.range), (BuildDelivery::ByParagraphGroup, Some(ParagraphRange { first: 2, last: 3 })));
}

/// Тот же документ, но появление текста по словам или буквам.
fn doc_with_text(delivery: BuildDelivery, text: TextAnimation) -> Document {
    let mut doc = doc_with(delivery, None);
    let mut slide = (*doc.presentation.slides[0]).clone();
    slide.builds[0].text_animation = Some(text);
    doc.presentation.slides[0] = Arc::new(slide);
    doc
}

#[test]
fn text_by_word_and_character_survive_pptx() {
    let cases = [
        (BuildDelivery::AllAtOnce, TextAnimation { unit: TextUnit::Word, delay_ms: Some(120) }),
        (BuildDelivery::ByParagraph, TextAnimation { unit: TextUnit::Character, delay_ms: None }),
    ];
    for (delivery, text) in cases {
        let bytes = export_pptx(&doc_with_text(delivery, text)).unwrap();
        let slide_xml = unzip_entry(&bytes, "ppt/slides/slide1.xml");
        assert!(slide_xml.contains("<p:iterate"), "по словам и буквам — p:iterate");
        let (back, _) = import_pptx(&bytes).unwrap();
        let b = build_of(&back);
        assert_eq!(b.delivery, delivery);
        assert_eq!(b.text_animation, Some(text));
    }
}

fn unzip_entry(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut s = String::new();
    std::io::Read::read_to_string(&mut zip.by_name(name).unwrap(), &mut s).unwrap();
    s
}
