//! Имена стилей абзаца у чужого PPTX, как у Keynote 14.5: тема из файла получает английские
//! стили, и текст показан под ними (K по h0-dot: txBox и фигура — «Caption*», заголовок —
//! «Title*», основной текст и подзаголовок — «Bullets*»).
mod common;

use mk_interop::{export_pptx, export_pptx_with_report, import_pptx};
use mk_model::*;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/python-pptx.pptx");

#[test]
fn чужой_pptx_называет_стили_как_keynote() {
    let (doc, _) = import_pptx(&std::fs::read(FIXTURE).unwrap()).unwrap();
    let theme = &doc.presentation.theme;
    let names: Vec<&str> = theme.paragraph_styles.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Title", "Body", "Bullets", "Caption", "Label"]);
    let shown = |role| theme.role_style_name(role);
    assert_eq!(
        [TextRole::Title, TextRole::Subtitle, TextRole::Body, TextRole::TextBox, TextRole::Label].map(shown),
        ["Title", "Bullets", "Bullets", "Caption", "Caption"]
    );
    // Блок «Надпись» на слайде 3 — текстовый блок.
    let o = doc.presentation.slides[2].objects.iter().find(|o| o.text_content().is_some_and(|t| t.body.text() == "Надпись")).unwrap();
    let t = o.text_content().unwrap();
    assert_eq!(TextStyleCascade::new(theme, t).style_name(&t.body.paragraphs[0].style), "Caption");

    // Стили выводятся из файла заново: экспорт о потере имён не предупреждает, повторный импорт — те же.
    let (bytes, report) = export_pptx_with_report(&doc).unwrap();
    assert!(!report.warnings.iter().any(|w| w.contains("Стили абзацев")), "{:?}", report.warnings);
    let (again, _) = import_pptx(&bytes).unwrap();
    assert_eq!(again.presentation.theme.paragraph_styles, theme.paragraph_styles);
    assert_eq!(again.presentation.theme.role_style_names, theme.role_style_names);
}

/// Своя тема MyKeynote в своём pptx остаётся со стилями Keynote под русскими именами.
#[test]
fn своя_тема_хранит_русские_имена() {
    let doc = common::sample_document();
    let (back, _) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    let theme = &back.presentation.theme;
    assert!(theme.role_style_names.is_empty());
    assert_eq!(theme.role_style_name(TextRole::TextBox), "Основной текст");
    assert_eq!(theme.paragraph_styles, paragraph_styles_from_roles(&theme.text_styles));
}
