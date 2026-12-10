//! Цвет маркера списка отдельно от цвета текста («Маркеры › цвет» в Keynote).
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::ObjectContent;
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

#[test]
fn bullet_color_is_set_apart_from_text_color() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "setColors", "colors": { "gold": "#F5B83D" } },
            { "op": "addText", "slide": 1, "name": "Список", "frame": [100, 100, 800, 300], "text": "Один\nДва",
              "style": { "bullet": "•", "bulletColor": "gold", "color": "#222222" } },
            { "op": "addText", "slide": 1, "name": "Второй", "frame": [100, 500, 800, 300],
              "text": [{ "text": "Три", "style": { "bullet": "1.", "bulletColor": "#FF0000" } }, { "text": "Четыре" }] }
        ]}),
    );
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[0].clone()).unwrap();
    let text = |name: &str| match &s.objects.iter().find(|o| o.name.as_deref() == Some(name)).unwrap().content {
        ObjectContent::Text(t) => t.text.clone(),
        _ => panic!(),
    };
    let list = text("Список");
    assert_eq!(list.paragraph_style.bullet_color.map(|c| c.to_hex()).as_deref(), Some("#f5b83d"));
    assert_eq!(list.char_style.color.map(|c| c.to_hex()).as_deref(), Some("#222222"), "цвет текста отдельно");
    let second = text("Второй");
    assert_eq!(second.body.paragraphs[0].style.bullet_color.map(|c| c.to_hex()).as_deref(), Some("#ff0000"), "у абзаца");
    assert!(second.body.paragraphs[1].style.bullet_color.is_none());

    let out = call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": s.objects.iter().find(|o| o.name.as_deref() == Some("Список")).unwrap().id.as_str(), "style": { "bulletColor": "none" } }] }));
    assert!(!out.is_empty());
    let s = c.workspace().read(&d, |s| s.presentation().slides[0].clone()).unwrap();
    let ObjectContent::Text(t) = &s.objects.iter().find(|o| o.name.as_deref() == Some("Список")).unwrap().content else { panic!() };
    assert!(t.text.paragraph_style.bullet_color.is_none(), "none — снова как текст");
}

fn second_paragraph_colors(c: &Console) -> (Option<String>, Option<String>) {
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[0].clone()).unwrap();
    let ObjectContent::Text(t) = &s.objects.iter().find(|o| o.name.as_deref() == Some("Второй")).unwrap().content else { panic!() };
    (t.text.paragraph_style.bullet_color.map(|c| c.to_hex()), t.text.body.paragraphs[0].style.bullet_color.map(|c| c.to_hex()))
}

fn with_paragraph_bullet() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addText", "slide": 1, "name": "Второй", "frame": [100, 500, 800, 300],
              "text": [{ "text": "Три", "style": { "bullet": "1.", "bulletColor": "#FF0000" } }, { "text": "Четыре" }] }
        ]}),
    );
    c
}

#[test]
fn object_bullet_color_clears_paragraph_ones() {
    let c = with_paragraph_bullet();
    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": "Второй", "style": { "bulletColor": "none" } }] }));
    assert_eq!(second_paragraph_colors(&c), (None, None), "none на объекте снимает цвет маркера и у абзацев");
    let c = with_paragraph_bullet();
    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": "Второй", "style": { "bulletColor": "#00FF00" } }] }));
    assert_eq!(second_paragraph_colors(&c), (Some("#00ff00".into()), None), "цвет на объект красит все маркеры");
}

#[test]
fn replace_color_changes_bullet_color() {
    let c = with_paragraph_bullet();
    call(&c, "edit", json!({ "ops": [{ "op": "replaceColor", "from": "#FF0000", "to": "#0000FF" }] }));
    assert_eq!(second_paragraph_colors(&c).1.as_deref(), Some("#0000ff"));
}

#[test]
fn read_style_shows_bullet_color() {
    let c = with_paragraph_bullet();
    let out = call(&c, "read", json!({ "detail": "style" }));
    assert!(out.contains("bullet color #ff0000"), "{out}");
}
