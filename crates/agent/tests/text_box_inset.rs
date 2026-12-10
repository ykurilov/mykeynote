//! Текстовый блок агента — как новый блок Keynote: «Текстовая вставка» 4 пт
//! (вкладка «Текст › Макет», замер Keynote 14.5), «Отступ: Текст» 0 пт.
use std::sync::Arc;

use serde_json::json;

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Insets, ObjectContent};
use mk_render::FontLibrary;

#[test]
fn add_text_box_has_keynote_inset_of_4_pt_and_text_indent_of_0_pt() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    for (tool, args) in [
        ("new_document", json!({})),
        ("edit", json!({ "ops": [{ "op": "addText", "slide": 1, "name": "Блок", "text": "Текст", "frame": [100, 100, 600, 80] }] })),
    ] {
        let out = c.call(&ToolCall::new(tool, args));
        assert!(!out.is_error, "{tool}: {}", out.text());
    }
    let d = c.workspace().documents().last().unwrap().id.clone();
    let (insets, indent) = c
        .workspace()
        .read(&d, |s| {
            let o = s.presentation().slides[0].objects.iter().find(|o| o.name.as_deref() == Some("Блок")).unwrap().clone();
            match o.content {
                ObjectContent::Text(t) => (t.text.insets, t.text.paragraph_style.text_indent),
                other => panic!("не текст: {other:?}"),
            }
        })
        .unwrap();
    assert_eq!(insets, Insets::uniform(4.0));
    assert_eq!(indent, Some(0.0), "отступ текста от маркера, как у нового блока Keynote: «Отступ: Текст» 0 пт (замер knQ14-box)");
}
