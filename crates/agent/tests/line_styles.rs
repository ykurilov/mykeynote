//! «Стили линии» у агента: `preset` на линии берёт сетку линий (цвета акцента, затем свои),
//! `addLineStyle` сохраняет обводку, тень и концы линии, `deleteLineStyle` убирает свой стиль.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Color, DashStyle, ObjectContent, SlideObject};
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

fn last(c: &Console) -> SlideObject {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().slides[0].objects.last().unwrap().clone()).unwrap()
}

fn stroke(o: &SlideObject) -> (Color, f64, DashStyle) {
    let ObjectContent::Shape(s) = &o.content else { panic!("линия") };
    let st = s.stroke.as_ref().expect("обводка");
    (st.color, st.width, st.dash)
}

#[test]
fn own_line_style_is_saved_applied_and_deleted() {
    let c = console();
    let (err, text) = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": { "type": "line", "endHead": "arrow" }, "frame": [0, 100, 400, 0], "stroke": { "color": "#c80000", "width": 3, "dash": "dash" }, "ref": "a" },
        { "op": "update", "object": "$a", "shadow": true },
        { "op": "addShape", "slide": 1, "shape": "line", "frame": [0, 300, 400, 0], "ref": "b" },
        { "op": "addLineStyle", "object": "$a" },
    ]));
    assert!(!err, "{text}");
    assert!(read(&c).contains("lines 6 Keynote + 1 own"), "{}", read(&c));

    let b = last(&c).id.to_string();
    let (err, text) = edit(&c, json!([{ "op": "update", "object": b, "preset": 3 }]));
    assert!(!err, "{text}");
    assert_eq!(stroke(&last(&c)), (Color::rgb(0xec, 0x15, 0x00), 6.0, DashStyle::Chalk), "третий стиль белой темы — мел 6 пт, как у Keynote");

    let (err, text) = edit(&c, json!([{ "op": "update", "object": b, "preset": 7 }]));
    assert!(!err, "{text}");
    let o = last(&c);
    assert_eq!(stroke(&o), (Color::rgb(0xc8, 0, 0), 3.0, DashStyle::Dash));
    assert!(o.shadow.is_some(), "тень — часть стиля линии");
    let ObjectContent::Shape(s) = &o.content else { panic!() };
    assert_eq!(s.geometry.line_ends().map(|e| e.1), Some(mk_model::LineEnd::Arrow), "концы — часть стиля линии, как у Keynote");

    let (err, text) = edit(&c, json!([{ "op": "deleteLineStyle", "preset": 2 }]));
    assert!(err && text.contains("7"), "стили Keynote не удаляются: {text}");
    let (err, text) = edit(&c, json!([{ "op": "deleteLineStyle", "preset": 7 }]));
    assert!(!err, "{text}");
    assert!(read(&c).contains("lines 6 Keynote, "), "{}", read(&c));

    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 50, 50], "ref": "r" }, { "op": "addLineStyle", "object": "$r" }]));
    assert!(err && text.contains("line"), "у фигуры стиля линии нет: {text}");
}

fn own_line_styles(c: &Console) -> Vec<mk_model::ObjectStyle> {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().theme.line_styles.clone()).unwrap()
}

#[test]
fn own_line_style_is_redefined_in_place_from_a_line() {
    // Keynote «Вновь определить стиль из выбранного»: стиль на месте берёт вид линии, номера не съезжают.
    let c = console();
    let (err, text) = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "line", "frame": [0, 100, 400, 0], "stroke": { "color": "#c80000", "width": 3 }, "ref": "a" },
        { "op": "addShape", "slide": 1, "shape": "line", "frame": [0, 200, 400, 0], "stroke": { "color": "#00c800", "width": 2 }, "ref": "b" },
        { "op": "addShape", "slide": 1, "shape": "line", "frame": [0, 300, 400, 0], "stroke": { "color": "#0000c8", "width": 5, "dash": "dot" }, "ref": "c" },
        { "op": "addLineStyle", "object": "$a" },
        { "op": "addLineStyle", "object": "$b" },
    ]));
    assert!(!err, "{text}");
    let before = own_line_styles(&c);
    let c_id = last(&c).id.to_string();
    let (err, text) = edit(&c, json!([{ "op": "updateLineStyle", "preset": 7, "object": c_id }]));
    assert!(!err, "{text}");
    let after = own_line_styles(&c);
    assert_eq!(after.len(), 2);
    assert_eq!(after[0], last(&c).line_style().unwrap(), "седьмой стиль — вид линии c");
    assert_eq!(after[1], before[1], "восьмой не съехал");

    c.call(&ToolCall::new("undo", json!({})));
    assert_eq!(own_line_styles(&c), before, "один шаг отмены");

    let (err, text) = edit(&c, json!([{ "op": "updateLineStyle", "preset": 2, "object": c_id }]));
    assert!(err && text.contains("7"), "стили Keynote не переопределяются: {text}");
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 50, 50], "ref": "r" }, { "op": "updateLineStyle", "preset": 7, "object": "$r" }]));
    assert!(err && text.contains("line"), "у фигуры стиля линии нет: {text}");
}
