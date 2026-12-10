//! Именованные цвета документа (палитра): setColors задаёт gold=#F5B83D,
//! дальше «gold» принимается в любом поле цвета; read показывает палитру.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Fill, ObjectContent};
use mk_render::FontLibrary;

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    c
}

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

fn doc(c: &Console) -> mk_core::DocId {
    c.workspace().documents().last().unwrap().id.clone()
}

#[test]
fn named_color_works_in_any_color_field_and_read_shows_palette() {
    let c = console();
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "setColors", "colors": { "gold": "#F5B83D", "navy": "#1F3A5F" } },
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 300, 200], "fill": "gold", "stroke": { "color": "navy", "width": 2 } },
            { "op": "addText", "slide": 1, "frame": [100, 400, 600, 100], "text": "Привет", "style": { "color": "Gold" } }
        ]}),
    );
    let s = c.workspace().read(&doc(&c), |s| s.presentation().slides[0].clone()).unwrap();
    let shape = s.objects.iter().find(|o| matches!(o.content, ObjectContent::Shape(_))).unwrap();
    let ObjectContent::Shape(sh) = &shape.content else { unreachable!() };
    assert!(matches!(&sh.fill, Fill::Solid { color } if color.to_hex() == "#f5b83d"), "заливка gold: {:?}", sh.fill);
    assert_eq!(sh.stroke.as_ref().unwrap().color.to_hex(), "#1f3a5f");
    let text = s.objects.iter().find_map(|o| match &o.content { ObjectContent::Text(t) if t.text.body.text() == "Привет" => Some(t), _ => None }).unwrap();
    let run = &text.text.body.paragraphs[0].runs[0];
    let color = run.style.color.or(text.text.char_style.color).expect("цвет задан");
    assert_eq!(color.to_hex(), "#f5b83d", "имя без учёта регистра");

    let out = call(&c, "read", json!({ "slides": [] }));
    assert!(out.contains("colors: gold #f5b83d, navy #1f3a5f"), "read показывает палитру: {out}");

    // Переопределить, удалить, сменить тему — палитра остаётся.
    call(&c, "edit", json!({ "ops": [{ "op": "setColors", "colors": { "gold": "#FFD700", "navy": null } }, { "op": "setTheme", "theme": "black" }] }));
    let out = call(&c, "read", json!({ "slides": [] }));
    assert!(out.contains("colors: gold #ffd700") && !out.contains("navy"), "{out}");
    let err = edit_err(&c, json!([{ "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 100, 100], "fill": "navy" }]));
    assert!(err.contains("gold"), "в ошибке — имена палитры: {err}");
}

#[test]
fn bad_names_and_values_are_refused() {
    let c = console();
    for (name, why) in [("accent1", "занято"), ("text", "занято"), ("#abc", "похоже на цвет"), ("золото", "латиница")] {
        let err = edit_err(&c, json!([{ "op": "setColors", "colors": { name: "#FFFFFF" } }]));
        assert!(err.contains("setColors"), "{name}: {why}: {err}");
    }
    let err = edit_err(&c, json!([{ "op": "setColors", "colors": { "gold": "жёлтый" } }]));
    assert!(err.contains("gold"), "{err}");
}

#[test]
fn palette_survives_save_and_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("p.mykey");
    let c = console();
    call(&c, "edit", json!({ "ops": [{ "op": "setColors", "colors": { "brand": "#123456" } }] }));
    call(&c, "save_document", json!({ "path": path.to_str().unwrap() }));
    let c2 = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c2, "open_document", json!({ "path": path.to_str().unwrap() }));
    let out = call(&c2, "read", json!({ "slides": [] }));
    assert!(out.contains("colors: brand #123456"), "{out}");
}
