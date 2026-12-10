//! Направление письма абзаца у агента: ключ стиля `direction` (ltr, rtl, auto — по тексту).
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{ObjectContent, TextContent, TextDirection};
use mk_render::FontLibrary;

fn edit(c: &Console, ops: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new("edit", json!({ "ops": ops })));
    (out.is_error, out.text())
}

fn text(c: &Console) -> (String, TextContent) {
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[0].clone()).unwrap();
    let o = s.objects.iter().find(|o| o.name.as_deref() == Some("Иврит")).unwrap();
    let ObjectContent::Text(t) = &o.content else { panic!() };
    (o.id.to_string(), t.text.clone())
}

#[test]
fn agent_sets_and_clears_paragraph_direction() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let (err, out) = edit(&c, json!([{ "op": "addText", "slide": 1, "name": "Иврит", "frame": [100, 100, 600, 200],
        "text": [{ "text": "abc", "style": { "direction": "rtl" } }, { "text": "שלום" }] }]));
    assert!(!err, "{out}");
    let (id, t) = text(&c);
    assert_eq!(t.body.paragraphs[0].style.direction, Some(TextDirection::RightToLeft));
    assert_eq!(t.body.paragraphs[1].style.direction, None, "без ключа — по тексту");

    let (err, out) = edit(&c, json!([{ "op": "update", "slide": 1, "object": id, "style": { "direction": "ltr" } }]));
    assert!(!err, "{out}");
    let (_, t) = text(&c);
    assert_eq!(t.paragraph_style.direction, Some(TextDirection::LeftToRight));
    assert!(t.body.paragraphs.iter().all(|p| p.style.direction.is_none()), "стиль на весь объект снимает своё у абзацев");

    let (err, out) = edit(&c, json!([{ "op": "update", "slide": 1, "object": id, "style": { "direction": "auto" } }]));
    assert!(!err, "{out}");
    assert_eq!(text(&c).1.paragraph_style.direction, None);

    let (err, out) = edit(&c, json!([{ "op": "update", "slide": 1, "object": id, "style": { "direction": "up" } }]));
    assert!(err && out.contains("ltr, rtl or auto"), "{out}");
}
