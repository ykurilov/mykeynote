//! Сетки стилей у агента, как меню плитки Keynote: свой стиль фигуры или текстового блока
//! (`addStyle`), «Вновь определить стиль из выбранного» (`redefineStyle`) и «Удалить стиль»
//! (`deleteStyle`) — у своих стилей и у стилей темы.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Color, Fill, ObjectContent, SlideObject, Theme};
use mk_render::FontLibrary;

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    let out = c.call(&ToolCall::new("new_document", json!({})));
    assert!(!out.is_error, "{}", out.text());
    c
}

fn edit(c: &Console, ops: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new("edit", json!({ "ops": ops })));
    (out.is_error, out.text())
}

fn read(c: &Console) -> String {
    c.call(&ToolCall::new("read", json!({ "slides": [1] }))).text()
}

fn theme(c: &Console) -> Theme {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| (*s.presentation().theme).clone()).unwrap()
}

fn last(c: &Console) -> SlideObject {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().slides[0].objects.last().unwrap().clone()).unwrap()
}

fn fill(o: &SlideObject) -> Fill {
    let ObjectContent::Shape(s) = &o.content else { panic!("фигура") };
    s.fill.clone()
}

#[test]
fn own_shape_style_comes_after_the_themes_and_is_applied() {
    let c = console();
    let theirs = theme(&c).shape_styles.len();
    let (err, text) = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 200, 200], "fill": "#123456", "ref": "a" },
        { "op": "addStyle", "object": "$a" },
        { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [300, 0, 200, 200] },
    ]));
    assert!(!err, "{text}");
    assert_eq!(theme(&c).own_shape_styles.len(), 1);
    assert!(read(&c).contains(&format!("{theirs} + 1 own shape")), "{}", read(&c));

    let b = last(&c).id.to_string();
    let (err, text) = edit(&c, json!([{ "op": "update", "object": b, "preset": theirs + 1 }]));
    assert!(!err, "{text}");
    assert_eq!(fill(&last(&c)), Fill::Solid { color: Color::rgb(0x12, 0x34, 0x56) });
}

#[test]
fn theme_styles_are_redefined_and_deleted() {
    let c = console();
    let theirs = theme(&c).shape_styles.len();
    let (err, text) = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 200, 200], "fill": "#654321", "ref": "a" },
        { "op": "redefineStyle", "object": "$a", "preset": 2 },
        { "op": "deleteStyle", "object": "$a", "preset": 1 },
    ]));
    assert!(!err, "{text}");
    let t = theme(&c);
    assert_eq!(t.shape_styles.len(), theirs - 1, "первый стиль темы удалён");
    assert_eq!(t.shape_styles[0].fill, Fill::Solid { color: Color::rgb(0x65, 0x43, 0x21) }, "второй стал первым и взял вид фигуры");
    assert!(t.own_shape_styles.is_empty());
}

#[test]
fn keynote_line_styles_are_redefined_and_preset_out_of_range_is_explained() {
    let c = console();
    let (err, text) = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "line", "frame": [0, 100, 400, 0], "stroke": { "color": "#c80000", "width": 3 }, "ref": "l" },
        { "op": "deleteStyle", "object": "$l", "preset": 6 },
    ]));
    assert!(!err, "{text}");
    assert_eq!(theme(&c).keynote_line_styles.as_ref().map(Vec::len), Some(5));
    assert!(read(&c).contains("lines 5 theme"), "{}", read(&c));

    let (err, text) = edit(&c, json!([{ "op": "deleteStyle", "object": last(&c).id.to_string(), "preset": 9 }]));
    assert!(err && text.contains("1..5"), "{text}");
}
