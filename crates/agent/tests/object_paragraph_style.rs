//! Стиль абзаца на весь объект, как у Keynote: действует на все абзацы, в том числе на те,
//! у которых своё значение (например, интервал из PPTX у каждого абзаца).
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{LineSpacingRule, ObjectContent, TextAlign, TextContent};
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

fn text(c: &Console) -> (String, TextContent) {
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[0].clone()).unwrap();
    let o = s.objects.iter().find(|o| o.name.as_deref() == Some("Абзацы")).unwrap();
    let ObjectContent::Text(t) = &o.content else { panic!() };
    (o.id.to_string(), t.text.clone())
}

#[test]
fn object_paragraph_style_overrides_paragraph_values_from_pptx() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("abzacy.pptx");
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    call(
        &c,
        "edit",
        json!({ "ops": [{ "op": "addText", "slide": 1, "name": "Абзацы", "frame": [100, 100, 800, 300],
            "text": [{ "text": "Раз", "style": { "lineRule": "exactly", "lineSpacing": 40, "align": "right" } }, { "text": "Два", "style": { "lineRule": "exactly", "lineSpacing": 40, "align": "right" } }] }] }),
    );
    call(&c, "export", json!({ "path": path.to_str().unwrap(), "format": "pptx" }));
    call(&c, "open_document", json!({ "path": path.to_str().unwrap() }));
    let (id, before) = text(&c);
    assert!(before.body.paragraphs.iter().all(|p| p.style.line_spacing_rule == Some(LineSpacingRule::Exactly)), "в PPTX интервал у каждого абзаца: {:?}", before.body.paragraphs);

    call(&c, "edit", json!({ "doc": "d2", "ops": [{ "op": "update", "slide": 1, "object": id, "style": { "lineRule": "atLeast", "lineSpacing": 40 } }] }));
    let (_, after) = text(&c);
    assert_eq!((after.paragraph_style.line_spacing_rule, after.paragraph_style.line_spacing), (Some(LineSpacingRule::AtLeast), Some(40.0)));
    for p in &after.body.paragraphs {
        assert_eq!((p.style.line_spacing_rule, p.style.line_spacing), (None, None), "своё значение абзаца снято: {:?}", p.style);
        // Поля, которых в стиле не было, у абзаца остаются.
        assert_eq!(p.style.align, Some(TextAlign::Right));
    }
}

#[test]
fn paragraph_values_given_in_the_same_call_as_the_object_style_stay() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    call(
        &c,
        "edit",
        json!({ "ops": [{ "op": "addText", "slide": 1, "name": "Абзацы", "frame": [100, 100, 800, 300],
            "text": [{ "text": "Раз", "style": { "align": "right" } }, { "text": "Два" }], "style": { "align": "left" } }] }),
    );
    let (id, added) = text(&c);
    assert_eq!(added.paragraph_style.align, Some(TextAlign::Left));
    assert_eq!(added.body.paragraphs[0].style.align, Some(TextAlign::Right), "значение абзаца из того же вызова осталось");

    // update с новым текстом и стилем — так же: абзацы из этого вызова сохраняют своё.
    call(
        &c,
        "edit",
        json!({ "ops": [{ "op": "update", "slide": 1, "object": id, "text": [{ "text": "Три", "style": { "align": "center" } }], "style": { "align": "right" } }] }),
    );
    let (_, updated) = text(&c);
    assert_eq!(updated.paragraph_style.align, Some(TextAlign::Right));
    assert_eq!(updated.body.paragraphs[0].style.align, Some(TextAlign::Center));

    // update только стиля — прежнее значение абзаца снимается.
    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": id, "style": { "align": "left" } }] }));
    let (_, restyled) = text(&c);
    assert_eq!(restyled.paragraph_style.align, Some(TextAlign::Left));
    assert_eq!(restyled.body.paragraphs[0].style.align, None);
}
