//! Размер и смещение маркера («Пункт › Размер» и «Пункт › Выровнять» в Keynote).
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{ObjectContent, TextContent};
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

fn text(c: &Console, name: &str) -> (String, TextContent) {
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[0].clone()).unwrap();
    let o = s.objects.iter().find(|o| o.name.as_deref() == Some(name)).unwrap();
    let ObjectContent::Text(t) = &o.content else { panic!() };
    (o.id.to_string(), t.text.clone())
}

#[test]
fn bullet_size_and_shift_are_set_and_listed() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addText", "slide": 1, "name": "Список", "frame": [100, 100, 800, 300], "text": "Один\nДва",
              "style": { "bullet": "•", "bulletSize": 150, "bulletShift": -4 } },
            { "op": "addText", "slide": 1, "name": "Второй", "frame": [100, 500, 800, 300],
              "text": [{ "text": "Три", "style": { "bullet": "•", "bulletSize": 50 } }, { "text": "Четыре" }] }
        ]}),
    );
    let (id, list) = text(&c, "Список");
    assert_eq!(list.paragraph_style.bullet_size, Some(1.5), "проценты → доля кегля");
    assert_eq!(list.paragraph_style.bullet_shift, Some(-4.0));
    let (_, second) = text(&c, "Второй");
    assert_eq!(second.body.paragraphs[0].style.bullet_size, Some(0.5), "у абзаца");
    assert!(second.body.paragraphs[1].style.bullet_size.is_none());

    let out = call(&c, "read", json!({ "detail": "style" }));
    assert!(out.contains("bullet size 150% shift -4"), "{out}");

    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": id, "style": { "bulletSize": 100, "bulletShift": 0 } }] }));
    let (_, list) = text(&c, "Список");
    assert_eq!(list.paragraph_style.bullet_size, Some(1.0));
    assert_eq!(list.paragraph_style.bullet_shift, Some(0.0));
    let out = call(&c, "read", json!({ "detail": "style" }));
    assert!(!out.contains("size 150%") && !out.contains("shift -4"), "по умолчанию не пишется: {out}");
}

#[test]
fn bullet_size_out_of_range_is_an_error() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    let out = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [{ "op": "addText", "slide": 1, "frame": [100, 100, 800, 300], "text": "Один", "style": { "bullet": "•", "bulletSize": 1000 } }] }),
    ));
    assert!(out.is_error, "{}", out.text());
    assert!(out.text().contains("bulletSize"), "{}", out.text());
}
