//! «Сочетание клавиш» стилей Keynote у агента: F1–F8 на стиль любого вида, чужая клавиша — ошибка.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{StyleKind, StyleShortcut};
use mk_render::FontLibrary;

fn edit(c: &Console, ops: Value) -> mk_agent::ToolOutput {
    c.call(&ToolCall::new("edit", json!({ "ops": ops })))
}

fn shortcuts(c: &Console) -> Vec<StyleShortcut> {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().theme.style_shortcuts.clone()).unwrap()
}

#[test]
fn keys_for_all_three_kinds_one_key_one_style() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let out = edit(&c, json!([
        { "op": "setStyleShortcut", "kind": "paragraph", "style": "Заголовок", "key": "F1" },
        { "op": "setStyleShortcut", "kind": "list", "style": "Пункт", "key": "F3" }
    ]));
    assert!(!out.is_error, "{}", out.text());
    let sc = |key, kind, style: &str| StyleShortcut { key, kind, style: style.into() };
    assert_eq!(shortcuts(&c), vec![sc(1, StyleKind::Paragraph, "Заголовок"), sc(3, StyleKind::List, "Пункт")]);

    let read = c.call(&ToolCall::new("read", json!({}))).text();
    assert!(read.contains(r#"style shortcuts: F1 paragraph "Заголовок", F3 list "Пункт""#), "{read}");

    // Как у Keynote: клавиша другого стиля (даже другого вида) серая — не отнимается.
    let out = edit(&c, json!([{ "op": "setStyleShortcut", "kind": "paragraph", "style": "Основной текст", "key": "F3" }]));
    assert!(out.is_error && out.text().contains("Пункт"), "{}", out.text());
    // Своя клавиша меняется, «none» снимает.
    assert!(!edit(&c, json!([{ "op": "setStyleShortcut", "kind": "paragraph", "style": "Заголовок", "key": "F8" }])).is_error);
    assert!(!edit(&c, json!([{ "op": "setStyleShortcut", "kind": "list", "style": "Пункт", "key": "none" }])).is_error);
    assert_eq!(shortcuts(&c), vec![sc(8, StyleKind::Paragraph, "Заголовок")]);

    // Переименование стиля списка уносит клавишу.
    assert!(!edit(&c, json!([{ "op": "setStyleShortcut", "kind": "list", "style": "С числами", "key": "F2" }])).is_error);
    assert!(!edit(&c, json!([{ "op": "renameListStyle", "name": "С числами", "to": "Шаги" }])).is_error);
    assert!(shortcuts(&c).contains(&sc(2, StyleKind::List, "Шаги")), "{:?}", shortcuts(&c));

    for (bad, word) in [
        (json!({ "op": "setStyleShortcut", "kind": "list", "style": "Пункт", "key": "F9" }), "F1..F8"),
        (json!({ "op": "setStyleShortcut", "kind": "char", "style": "Нет такого", "key": "F4" }), "Нет такого"),
        (json!({ "op": "setStyleShortcut", "kind": "table", "style": "x", "key": "F4" }), "paragraph, char or list"),
    ] {
        let out = edit(&c, json!([bad]));
        assert!(out.is_error && out.text().contains(word), "{}", out.text());
    }
}

#[test]
fn paragraph_and_char_keys_follow_rename_and_go_with_delete() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let sc = |key, kind, style: &str| StyleShortcut { key, kind, style: style.into() };
    let out = edit(&c, json!([
        { "op": "setStyleShortcut", "kind": "paragraph", "style": "Цитата", "key": "F4" },
        { "op": "setStyleShortcut", "kind": "char", "style": "Курсив", "key": "F5" },
        { "op": "renameParagraphStyle", "name": "Цитата", "to": "Выдержка" },
        { "op": "renameCharStyle", "name": "Курсив", "to": "Алый" }
    ]));
    assert!(!out.is_error, "{}", out.text());
    assert_eq!(shortcuts(&c), vec![sc(4, StyleKind::Paragraph, "Выдержка"), sc(5, StyleKind::Character, "Алый")]);
    // Роль текста под ключом «title» стилем абзаца не считается: клавиша — по имени стиля.
    let out = edit(&c, json!([{ "op": "setStyleShortcut", "kind": "paragraph", "style": "title", "key": "F1" }]));
    assert!(out.is_error, "{}", out.text());

    let out = edit(&c, json!([
        { "op": "deleteParagraphStyle", "name": "Выдержка" },
        { "op": "deleteCharStyle", "name": "Алый" }
    ]));
    assert!(!out.is_error, "{}", out.text());
    assert_eq!(shortcuts(&c), vec![], "клавиши удалённых стилей сняты");
}
