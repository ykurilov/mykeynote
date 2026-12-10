//! «Стили абзацев» и «Стили символов» Keynote у агента: применить, «+», «Обновить», переименовать, удалить с заменой.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Presentation, TextStyleCascade, TextRun};
use mk_render::FontLibrary;

fn edit(c: &Console, ops: Value) -> mk_agent::ToolOutput {
    c.call(&ToolCall::new("edit", json!({ "ops": ops })))
}

fn doc<T>(c: &Console, f: impl FnOnce(&Presentation) -> T) -> T {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| f(s.presentation())).unwrap()
}

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let out = edit(&c, json!([{ "op": "addText", "slide": 1, "text": "Текст", "ref": "t" }]));
    assert!(!out.is_error, "{}", out.text());
    c
}

/// Ссылки `$t` живут в одном вызове edit: дальше — по id добавленного текста.
fn edit_t(c: &Console, ops: Value) -> mk_agent::ToolOutput {
    let id = doc(c, |p| p.slides[0].objects.last().unwrap().id.0.clone());
    edit(c, serde_json::from_str(&ops.to_string().replace("\"$t\"", &format!("\"{id}\""))).unwrap())
}

fn read(c: &Console) -> String {
    c.call(&ToolCall::new("read", json!({ "detail": "style" }))).text()
}

#[test]
fn paragraph_style_applies_marks_overrides_and_redefines() {
    let c = console();
    let out = read(&c);
    assert!(out.contains("paragraph styles: 13 Keynote"), "{out}");
    assert!(out.contains(r#"paragraphStyle "Основной текст""#), "{out}");

    let out = edit_t(&c, json!([{ "op": "update", "object": "$t", "style": { "size": 30 } }]));
    assert!(!out.is_error, "{}", out.text());
    assert!(read(&c).contains(r#"paragraphStyle "Основной текст"*"#), "свой размер — «*»");

    assert!(!edit_t(&c, json!([{ "op": "update", "object": "$t", "style": { "paragraphStyle": "Факт" } }])).is_error);
    let out = read(&c);
    assert!(out.contains(r#"paragraphStyle "Факт""#) && !out.contains(r#""Факт"*"#), "стиль снял свой размер: {out}");

    // «+»: новый стиль после текущего, «<стиль> 1».
    assert!(!edit_t(&c, json!([{ "op": "update", "object": "$t", "style": { "size": 77 } }, { "op": "addParagraphStyle", "object": "$t" }])).is_error);
    let names: Vec<String> = doc(&c, |p| p.theme.paragraph_styles.iter().map(|s| s.name.clone()).collect());
    let i = names.iter().position(|n| n == "Факт").unwrap();
    assert_eq!(names[i + 1], "Факт 1", "{names:?}");
    assert!(read(&c).contains(r#"paragraphStyle "Факт 1""#));

    // «Заново определить» стиля заголовка меняет и заполнители заголовка.
    assert!(!edit_t(&c, json!([{ "op": "update", "object": "$t", "style": { "paragraphStyle": "Заголовок", "italic": true } }, { "op": "updateParagraphStyle", "object": "$t" }])).is_error);
    let italic = doc(&c, |p| TextStyleCascade::new(&p.theme, &mk_model::TextContent::new(mk_model::TextRole::Title, "x")).text_run(&TextRun::default()).italic);
    assert!(italic, "заполнитель заголовка тоже курсивом");

    // Удалить используемый — только с заменой.
    let out = edit_t(&c, json!([{ "op": "deleteParagraphStyle", "name": "Заголовок" }]));
    assert!(out.is_error && out.text().contains("replaceWith"), "{}", out.text());
    assert!(!edit_t(&c, json!([{ "op": "renameParagraphStyle", "name": "Заголовок", "to": "Шапка" }])).is_error);
    assert!(read(&c).contains(r#"paragraphStyle "Шапка""#));
    assert!(!edit_t(&c, json!([{ "op": "deleteParagraphStyle", "name": "Шапка", "replaceWith": "Цитата" }])).is_error);
    assert!(read(&c).contains(r#"paragraphStyle "Цитата""#));
    let out = edit_t(&c, json!([{ "op": "update", "object": "$t", "style": { "paragraphStyle": "Нет такого" } }]));
    assert!(out.is_error && out.text().contains("Цитата"), "{}", out.text());
}

#[test]
fn char_style_from_text_rename_and_delete() {
    let c = console();
    let out = edit_t(&c, json!([{ "op": "update", "object": "$t", "style": { "color": "#ff0000", "bold": true } }, { "op": "addCharStyle", "object": "$t", "name": "Красный" }]));
    assert!(!out.is_error, "{}", out.text());
    let style = doc(&c, |p| p.theme.char_style("Красный").cloned()).unwrap();
    assert_eq!((style.bold, style.color.map(|c| c.to_hex())), (Some(true), Some("#ff0000".into())));
    assert!(!edit_t(&c, json!([{ "op": "renameCharStyle", "name": "Красный", "to": "Алый" }])).is_error);
    let run_style = |c: &Console| doc(c, |p| p.slides[0].objects.iter().rev().find_map(|o| o.text_content()).unwrap().body.paragraphs[0].runs[0].char_style_name.clone());
    assert_eq!(run_style(&c).as_deref(), Some("Алый"));
    assert!(!edit_t(&c, json!([{ "op": "deleteCharStyle", "name": "Алый" }])).is_error);
    assert_eq!(run_style(&c), None, "без замены стиль снят с текста");
}
