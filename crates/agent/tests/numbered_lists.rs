//! Нумерованные списки «Цифры» Keynote: вид номера, «Начать с»,
//! «Многоуровневая нумерация» и «Начать с:» / «Продолжать с предыдущей».
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Bullet, ListNumberFormat, NumberKind, NumberWrap, ObjectContent, TextContent};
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

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    c
}

#[test]
fn number_keys_set_format_start_and_tiers_and_keep_the_rest() {
    let c = console();
    call(
        &c,
        "edit",
        json!({ "ops": [{ "op": "addText", "slide": 1, "name": "Список", "frame": [100, 100, 800, 300], "text": "Один\nДва",
            "style": { "numberFormat": "(A)", "startAt": 3, "tieredNumbers": true } }] }),
    );
    let (id, list) = text(&c, "Список");
    let upper_parens = ListNumberFormat { kind: NumberKind::UpperAlpha, wrap: NumberWrap::Parens };
    assert_eq!(list.paragraph_style.bullet, Some(Bullet::Numbered { start: 3, format: upper_parens, tiered: true, restart: false }), "ключ номера сам делает список нумерованным");

    let out = call(&c, "read", json!({ "detail": "style" }));
    assert!(out.contains("numbers (A) startAt 3 tiered"), "{out}");

    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": id, "style": { "numberFormat": "i)" } }] }));
    let (_, list) = text(&c, "Список");
    let lower_roman = ListNumberFormat { kind: NumberKind::LowerRoman, wrap: NumberWrap::Paren };
    assert_eq!(list.paragraph_style.bullet, Some(Bullet::Numbered { start: 3, format: lower_roman, tiered: true, restart: false }), "непомянутое остаётся как было");
}

#[test]
fn paragraph_can_restart_numbering() {
    let c = console();
    call(
        &c,
        "edit",
        json!({ "ops": [{ "op": "addText", "slide": 1, "name": "Список", "frame": [100, 100, 800, 300],
            "text": [{ "text": "Один", "style": { "bullet": "numbered" } }, { "text": "Снова", "style": { "restartNumbering": true, "startAt": 10 } }] }] }),
    );
    let (_, list) = text(&c, "Список");
    assert_eq!(list.body.paragraphs[1].style.bullet, Some(Bullet::Numbered { start: 10, format: ListNumberFormat::default(), tiered: false, restart: true }));
}

#[test]
fn unknown_number_format_lists_the_keynote_ones() {
    let c = console();
    let out = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [{ "op": "addText", "slide": 1, "frame": [100, 100, 800, 300], "text": "Один", "style": { "numberFormat": "1-" } }] }),
    ));
    assert!(out.is_error, "{}", out.text());
    assert!(out.text().contains("1. (1) 1) I. (I) I) i. (i) i) A. (A) A) a. (a) a)"), "{}", out.text());
}

#[test]
fn roman_numbers_move_the_number_indent_to_36_like_keynote() {
    let c = console();
    call(&c, "edit", json!({ "ops": [{ "op": "addText", "slide": 1, "name": "Список", "frame": [100, 100, 800, 300], "text": "Один", "style": { "numberFormat": "I." } }] }));
    let (id, t) = text(&c, "Список");
    assert_eq!(t.paragraph_style.bullet_indent, Some(36.0), "римские — «Число» 36 пт");
    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": id, "style": { "numberFormat": "1." } }] }));
    assert_eq!(text(&c, "Список").1.paragraph_style.bullet_indent, Some(0.0), "обратно к цифрам — 0");
    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": id, "style": { "bulletIndent": 10 } }] }));
    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": id, "style": { "numberFormat": "i)" } }] }));
    assert_eq!(text(&c, "Список").1.paragraph_style.bullet_indent, Some(10.0), "свой отступ остаётся");
}
