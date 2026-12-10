//! Агент делает слайды с нуля: заголовок презентации и поля макетов
//! («Информационное сообщение», «Важный факт», «Цитата») понятны без проб.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::{Origin, Workspace};
use mk_model::PlaceholderKind;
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

fn doc(c: &Console) -> mk_core::DocId {
    c.workspace().documents().last().unwrap().id.clone()
}

/// Текст заполнителя `kind` на слайде `n` (с нуля).
fn placeholder_text(c: &Console, n: usize, kind: PlaceholderKind) -> Option<String> {
    let d = doc(c);
    c.workspace()
        .read(&d, |s| {
            s.presentation().slides[n].objects.iter().find(|o| o.placeholder == Some(kind)).and_then(|o| o.text_content().map(|t| t.body.text()))
        })
        .unwrap()
}

#[test]
fn new_document_title_goes_on_the_title_slide() {
    let c = console();
    call(&c, "new_document", json!({ "title": "Эфир про агентов" }));
    assert_eq!(placeholder_text(&c, 0, PlaceholderKind::Title).as_deref(), Some("Эфир про агентов"));
    let d = doc(&c);
    assert_eq!(c.workspace().summary(&d).unwrap().title, "Эфир про агентов");
    // Один шаг отмены возвращает и название, и пустой заголовок.
    c.workspace().undo(&d, Origin::Agent).unwrap();
    assert_eq!(placeholder_text(&c, 0, PlaceholderKind::Title).as_deref(), Some(""));
}

#[test]
fn read_lists_what_goes_into_each_layout() {
    let c = console();
    call(&c, "new_document", json!({}));
    let text = call(&c, "read", json!({}));
    for want in [
        "statement \"Информационное сообщение\" (0) [body=statement]",
        "big-fact \"Важный факт\" (0) [subtitle=fact-info body=fact]",
        "quote \"Цитата\" (0) [subtitle=attribution body=quote]",
        "title-body \"Заголовок и пункты\" (0) [title subtitle body]",
        "photo-3up \"Фото (3\u{a0}шт.)\" (0) [3 images]",
    ] {
        assert!(text.contains(want), "нет «{want}»:\n{text}");
    }
}

#[test]
fn statement_quote_and_fact_take_their_own_fields() {
    let c = console();
    call(&c, "new_document", json!({}));
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "statement", "body": "Агент делает слайды за минуту" },
        { "op": "addSlide", "layout": "big-fact", "body": "75 %", "subtitle": "слайдов делает агент" },
        { "op": "addSlide", "layout": "quote", "body": "«Лучше меньше, да лучше»", "subtitle": "Ленин" }
    ]}));
    assert_eq!(placeholder_text(&c, 1, PlaceholderKind::Body).as_deref(), Some("Агент делает слайды за минуту"));
    assert_eq!(placeholder_text(&c, 1, PlaceholderKind::Title), None, "заголовка сверху нет");
    assert_eq!(placeholder_text(&c, 2, PlaceholderKind::Subtitle).as_deref(), Some("слайдов делает агент"));
    assert_eq!(placeholder_text(&c, 3, PlaceholderKind::Subtitle).as_deref(), Some("Ленин"));
}

/// Текст мимо полей макета не превращается в чужой заголовок наверху:
/// агент узнаёт, какие поля у макета есть.
#[test]
fn text_for_a_field_the_layout_lacks_is_refused_with_its_fields() {
    let c = console();
    call(&c, "new_document", json!({}));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "addSlide", "layout": "statement", "title": "Главная мысль" }] }));
    assert!(err.contains("statement") && err.contains("no title") && err.contains("body=statement"), "{err}");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "addSlide", "layout": "quote", "title": "Цитата" }] }));
    assert!(err.contains("subtitle=attribution"), "{err}");
    // На «Пустом» заголовок по-прежнему включается, как галочка Keynote.
    call(&c, "edit", json!({ "ops": [{ "op": "addSlide", "layout": "blank", "title": "Сверху" }] }));
    assert_eq!(placeholder_text(&c, 1, PlaceholderKind::Title).as_deref(), Some("Сверху"));
}

/// «Градиент», как у Keynote: на слайдах с пунктами подзаголовок скрыт. Новый слайд
/// без подзаголовка, а подзаголовок агента на половинном макете ложится в левую
/// колонку, а не поверх фото.
#[test]
fn gradient_half_layout_subtitle_is_hidden_and_never_over_the_photo() {
    let c = console();
    call(&c, "new_document", json!({ "theme": "ocean" }));
    call(&c, "edit", json!({ "ops": [
        { "op": "addSlide", "layout": "title-bullets-photo", "title": "Озеро", "body": "Тихо" },
        { "op": "addSlide", "layout": "title-bullets-photo", "title": "Озеро", "subtitle": "Утро", "body": "Тихо" }
    ] }));
    let d = doc(&c);
    let slides = c.workspace().read(&d, |s| s.presentation().slides.iter().map(|s| (**s).clone()).collect::<Vec<_>>()).unwrap();
    let n = slides.len();
    let find = |i: usize, k: PlaceholderKind| slides[i].objects.iter().find(|o| o.placeholder == Some(k)).map(|o| o.frame);
    assert_eq!(find(n - 2, PlaceholderKind::Subtitle), None, "подзаголовок скрыт, как у Keynote");
    let sub = find(n - 1, PlaceholderKind::Subtitle).expect("подзаголовок агента");
    let photo = find(n - 1, PlaceholderKind::Media).expect("фото");
    assert!(sub.x + sub.width <= photo.x, "подзаголовок {sub:?} левее фото {photo:?}");
    assert_eq!(placeholder_text(&c, n - 1, PlaceholderKind::Subtitle).as_deref(), Some("Утро"));
}
