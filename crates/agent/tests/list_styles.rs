//! «Стили списков» Keynote через агента: ключ listStyle, «+», «Обновить», переименование и удаление с заменой.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Bullet, ObjectContent, TextContent, Theme};
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

fn edit_err(c: &Console, ops: Value) -> String {
    let out = c.call(&ToolCall::new("edit", json!({ "ops": ops })));
    assert!(out.is_error, "ждали ошибку: {}", out.text());
    out.text()
}

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    c
}

fn doc(c: &Console) -> (Theme, TextContent) {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&d, |s| {
            let p = s.presentation();
            let o = p.slides[0].objects.iter().find(|o| o.name.as_deref() == Some("Список")).unwrap();
            let ObjectContent::Text(t) = &o.content else { panic!() };
            ((*p.theme).clone(), t.text.clone())
        })
        .unwrap()
}

fn add_list(c: &Console, style: Value) {
    call(c, "edit", json!({ "ops": [{ "op": "addText", "slide": 1, "name": "Список", "frame": [100, 100, 800, 300], "text": "Один\nДва", "style": style }] }));
}

#[test]
fn list_style_key_takes_the_style_and_keys_beside_it_override() {
    let c = console();
    add_list(&c, json!({ "listStyle": "С числами" }));
    let (_, t) = doc(&c);
    assert_eq!(t.paragraph_style.list_style.as_deref(), Some("С числами"));
    assert_eq!((t.paragraph_style.bullet.clone(), t.paragraph_style.text_indent), (None, None), "свои поля нового блока сняты, всё из стиля");
    let out = call(&c, "read", json!({ "detail": "style" }));
    assert!(out.contains("list \"С числами\" "), "{out}");
    assert!(out.contains("list styles: 5 Keynote;"), "{out}");

    let d = c.workspace().documents().last().unwrap().id.clone();
    let id = c.workspace().read(&d, |s| s.presentation().slides[0].objects.iter().find(|o| o.name.as_deref() == Some("Список")).unwrap().id.to_string()).unwrap();
    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": id, "style": { "textIndent": 30 } }] }));
    let out = call(&c, "read", json!({ "detail": "style" }));
    assert!(out.contains("list \"С числами\"* "), "своё поле поверх стиля — «*»: {out}");

    let err = edit_err(&c, json!([{ "op": "update", "slide": 1, "object": id, "style": { "listStyle": "Звёздочки" } }]));
    assert!(err.contains("no list style 'Звёздочки': Нет, Пункт, Изображение, С буквами, С числами"), "{err}");
}

#[test]
fn add_update_rename_and_delete_with_replacement() {
    let c = console();
    add_list(&c, json!({ "listStyle": "Пункт", "bullet": "→", "textIndent": 60 }));
    let id = {
        let d = c.workspace().documents().last().unwrap().id.clone();
        c.workspace().read(&d, |s| s.presentation().slides[0].objects.iter().find(|o| o.name.as_deref() == Some("Список")).unwrap().id.to_string()).unwrap()
    };
    call(&c, "edit", json!({ "ops": [{ "op": "addListStyle", "name": "Стрелки", "slide": 1, "object": id }] }));
    let (theme, t) = doc(&c);
    let arrows = theme.list_style("Стрелки").expect("новый стиль в теме");
    assert_eq!((arrows.style.bullet.clone(), arrows.style.text_indent), (Some(Bullet::Char { char: "→".into() }), Some(60.0)));
    assert_eq!((t.paragraph_style.list_style.as_deref(), t.paragraph_style.bullet.clone()), (Some("Стрелки"), None), "объект на новом стиле без своих полей");
    assert!(edit_err(&c, json!([{ "op": "addListStyle", "name": "Стрелки", "object": id }])).contains("already exists"));
    // Одна отмена возвращает и стили темы, и ссылку объекта; повтор — снова оба.
    call(&c, "undo", json!({}));
    let (theme, t) = doc(&c);
    assert!(theme.list_style("Стрелки").is_none(), "стиль ушёл");
    assert_eq!((t.paragraph_style.list_style.as_deref(), t.paragraph_style.bullet.clone()), (Some("Пункт"), Some(Bullet::Char { char: "→".into() })), "той же отменой");
    call(&c, "redo", json!({}));
    assert_eq!(doc(&c).1.paragraph_style.list_style.as_deref(), Some("Стрелки"));

    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": id, "style": { "bulletSize": 150 } }] }));
    call(&c, "edit", json!({ "ops": [{ "op": "updateListStyle", "slide": 1, "object": id }] }));
    let (theme, t) = doc(&c);
    assert_eq!(theme.list_style("Стрелки").unwrap().style.bullet_size, Some(1.5), "«Обновить» берёт своё поле в стиль");
    assert_eq!(t.paragraph_style.bullet_size, None);
    call(&c, "undo", json!({}));
    let (theme, t) = doc(&c);
    assert_eq!((theme.list_style("Стрелки").unwrap().style.bullet_size, t.paragraph_style.bullet_size), (Some(1.23), Some(1.5)), "одна отмена «Обновить» — стиль и своё поле");
    call(&c, "redo", json!({}));

    call(&c, "edit", json!({ "ops": [{ "op": "renameListStyle", "name": "Стрелки", "to": "Указатели" }] }));
    let (theme, t) = doc(&c);
    assert!(theme.list_style("Стрелки").is_none());
    assert_eq!(t.paragraph_style.list_style.as_deref(), Some("Указатели"), "ссылка переехала на новое имя");

    assert!(edit_err(&c, json!([{ "op": "deleteListStyle", "name": "Указатели" }])).contains("'replaceWith' is required"));
    call(&c, "edit", json!({ "ops": [{ "op": "deleteListStyle", "name": "Указатели", "replaceWith": "С буквами" }] }));
    let (theme, t) = doc(&c);
    assert!(theme.list_style("Указатели").is_none());
    assert_eq!(t.paragraph_style.list_style.as_deref(), Some("С буквами"));
    call(&c, "undo", json!({}));
    let (theme, t) = doc(&c);
    assert!(theme.list_style("Указатели").is_some(), "удаление отменяется");
    assert_eq!(t.paragraph_style.list_style.as_deref(), Some("Указатели"));
}

#[test]
fn list_edit_on_text_without_its_own_style_keeps_the_shown_style_like_keynote() {
    // Keynote: из «Нет» в римские — на кнопке «Нет*», а не похожий по виду «С буквами*».
    let c = console();
    add_list(&c, json!({ "numberFormat": "I." }));
    let (_, t) = doc(&c);
    assert_eq!(t.paragraph_style.list_style.as_deref(), Some("Нет"));
    let out = call(&c, "read", json!({ "detail": "style" }));
    assert!(out.contains("list \"Нет\"* "), "{out}");
}

#[test]
fn none_style_cant_be_renamed_or_deleted_like_keynote() {
    let c = console();
    let e = edit_err(&c, json!([{ "op": "renameListStyle", "name": "Нет", "to": "Пусто" }]));
    assert!(e.contains("can't be renamed or deleted"), "{e}");
    let e = edit_err(&c, json!([{ "op": "deleteListStyle", "name": "Нет", "replaceWith": "Пункт" }]));
    assert!(e.contains("can't be renamed or deleted"), "{e}");
}
