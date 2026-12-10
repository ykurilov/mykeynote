//! Агентский пульт: правка макетов слайдов.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{LayoutId, PlaceholderKind, Presentation};
use mk_render::FontLibrary;

fn console() -> Console {
    Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()))
}

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

fn call_err(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(out.is_error, "{tool} должен был вернуть ошибку, а вернул: {}", out.text());
    out.text()
}

fn presentation(c: &Console) -> Presentation {
    call(c, "list_documents", json!({}));
    let doc = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&doc, |s| s.presentation().clone()).unwrap()
}

#[test]
fn object_ops_on_layout_edit_it_and_its_slides_follow() {
    let c = console();
    call(&c, "new_document", json!({}));
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "layout": "title-body", "title": "Цели" }] }));
    call(&c, "edit", json!({ "ops": [
        { "op": "update", "slide": "layout:title-body", "object": "title", "frame": { "y": 40 }, "style": { "size": 80 } },
        { "op": "addShape", "slide": "layout:title-body", "shape": "rectangle", "frame": [0, 1040, 1920, 40], "fill": "accent1", "ref": "band" },
        { "op": "setSlide", "slide": "layout:title-body", "background": "#102030" }
    ]}));
    let p = presentation(&c);
    let l = p.theme.layout(&LayoutId::from("title-body")).unwrap();
    assert_eq!(l.background.as_ref().map(|_| ()), Some(()));
    assert_eq!(l.decorations().filter(|o| o.frame.y == 1040.0).count(), 1);
    let title = p.slides[1].objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap();
    assert_eq!(title.frame.y, 40.0, "слайд следует за макетом");
    assert_eq!(title.text_content().unwrap().body.text(), "Цели");
}

#[test]
fn add_rename_move_and_delete_layout() {
    let c = console();
    call(&c, "new_document", json!({}));
    let out = call(&c, "edit", json!({ "ops": [
        { "op": "addLayout", "name": "Цитата", "from": "title-only", "ref": "q" },
        { "op": "addSlide", "layout": "$q", "title": "Мысль" },
        { "op": "setLayout", "layout": "$q", "name": "Большая цитата", "to": 1 }
    ]}));
    let p = presentation(&c);
    let l = &p.theme.layouts[0];
    assert_eq!(l.name, "Большая цитата");
    assert!(out.contains(&l.id.0), "id нового макета в ответе: {out}");
    assert_eq!(p.slides[1].layout, l.id);

    let read = call(&c, "read", json!({ "slides": [format!("layout:{}", l.id)] }));
    assert!(read.contains("Большая цитата") && read.contains("title"), "{read}");

    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "deleteLayout", "layout": l.id.0 }] }));
    assert!(err.contains("replacement"), "{err}");
    call(&c, "edit", json!({ "ops": [{ "op": "deleteLayout", "layout": l.id.0, "replacement": "blank" }] }));
    let p = presentation(&c);
    assert!(p.theme.layout(&l.id).is_none());
    assert_eq!(p.slides[1].layout.as_str(), "blank");
}

#[test]
fn read_lists_layouts_with_names_and_unknown_layout_is_explained() {
    let c = console();
    call(&c, "new_document", json!({}));
    let read = call(&c, "read", json!({}));
    assert!(read.contains("title-body"), "{read}");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "slide": "layout:nope", "object": "title", "text": "x" }] }));
    assert!(err.contains("title-body"), "подсказка со списком макетов: {err}");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": "layout:title-body", "notes": "x" }] }));
    assert!(err.contains("layout"), "{err}");
}
