//! «Оформление» на «Пустом» макете: заголовок и текст включаются, как в Keynote.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::PlaceholderKind;
use mk_render::FontLibrary;

fn run(c: &Console, ops: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new("edit", json!({ "ops": ops })));
    (out.is_error, out.text())
}

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    c
}

fn kinds(c: &Console) -> Vec<PlaceholderKind> {
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[1].clone()).unwrap();
    s.objects.iter().filter_map(|o| o.placeholder).collect()
}

#[test]
fn set_slide_turns_title_and_body_on_and_off_on_blank() {
    let c = console();
    let (err, out) = run(&c, json!([{ "op": "addSlide", "layout": "blank" }, { "op": "setSlide", "slide": 2, "title": true, "body": true }]));
    assert!(!err, "{out}");
    assert_eq!(kinds(&c), vec![PlaceholderKind::Title, PlaceholderKind::Body]);
    let (err, out) = run(&c, json!([{ "op": "setSlide", "slide": 2, "title": false }]));
    assert!(!err, "{out}");
    assert_eq!(kinds(&c), vec![PlaceholderKind::Body]);
}

#[test]
fn title_text_on_blank_shows_the_placeholder() {
    let c = console();
    let (err, out) = run(&c, json!([{ "op": "addSlide", "layout": "blank", "title": "Итоги" }]));
    assert!(!err, "{out}");
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[1].clone()).unwrap();
    let t = s.objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap();
    assert_eq!(t.text_content().unwrap().body.text(), "Итоги");
}
