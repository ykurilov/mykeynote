//! «title» как объект на слайде без заполнителя заголовка (пустой макет):
//! находится единственный текст с ролью заголовка или объект с именем title.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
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

fn height_of(c: &Console, name: &str) -> f64 {
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[1].clone()).unwrap();
    s.objects.iter().find(|o| o.name.as_deref() == Some(name)).unwrap().frame.height
}

#[test]
fn fit_height_finds_title_role_text_on_blank_layout() {
    let c = console();
    let (err, out) = run(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank" },
            { "op": "addText", "slide": 2, "role": "title", "name": "Заголовок", "frame": [100, 100, 1200, 900], "text": "Короткий" }
        ]),
    );
    assert!(!err, "{out}");
    let (err, out) = run(&c, json!([{ "op": "fitHeight", "object": "title", "slide": 2 }]));
    assert!(!err, "title на пустом макете — текст с ролью заголовка: {out}");
    assert!(height_of(&c, "Заголовок") < 900.0, "высота подогнана по тексту");
}

#[test]
fn two_title_texts_are_ambiguous() {
    let c = console();
    run(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank" },
            { "op": "addText", "slide": 2, "role": "title", "text": "Один" },
            { "op": "addText", "slide": 2, "role": "title", "text": "Два" }
        ]),
    );
    let (err, out) = run(&c, json!([{ "op": "fitHeight", "object": "title", "slide": 2 }]));
    assert!(err && out.contains("several"), "{out}");
}

#[test]
fn body_is_not_found_by_role_only_by_name() {
    let c = console();
    run(&c, json!([{ "op": "addSlide", "layout": "blank" }, { "op": "addText", "slide": 2, "text": "Простая надпись" }]));
    let (err, out) = run(&c, json!([{ "op": "deleteObjects", "objects": ["body"], "slide": 2 }]));
    assert!(err && out.contains("no body placeholder"), "обычная надпись не становится «body»: {out}");
    run(&c, json!([{ "op": "addText", "slide": 2, "name": "body", "frame": [100, 100, 800, 900], "text": "Тело" }]));
    let (err, out) = run(&c, json!([{ "op": "fitHeight", "object": "body", "slide": 2 }]));
    assert!(!err, "по имени body находится: {out}");
    assert!(height_of(&c, "body") < 900.0);
}

#[test]
fn placeholder_wins_over_title_role_text() {
    let c = console();
    run(&c, json!([{ "op": "addText", "slide": 1, "role": "title", "name": "Второй заголовок", "text": "Рядом" }]));
    let (err, out) = run(&c, json!([{ "op": "update", "object": "title", "slide": 1, "text": "Заполнитель" }]));
    assert!(!err, "{out}");
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[0].clone()).unwrap();
    let ph = s.objects.iter().find(|o| o.placeholder == Some(mk_model::PlaceholderKind::Title)).unwrap();
    assert_eq!(ph.text_content().unwrap().body.text(), "Заполнитель");
    let other = s.objects.iter().find(|o| o.name.as_deref() == Some("Второй заголовок")).unwrap();
    assert_eq!(other.text_content().unwrap().body.text(), "Рядом");
}

#[test]
fn nothing_found_names_what_was_looked_for() {
    let c = console();
    run(&c, json!([{ "op": "addSlide", "layout": "blank" }]));
    let (err, out) = run(&c, json!([{ "op": "fitHeight", "object": "title", "slide": 2 }]));
    assert!(err && out.contains("no title placeholder") && out.contains("title text"), "{out}");
}
