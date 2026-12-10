//! Новые фигуры и линии агента выглядят как новые фигуры окна и Keynote 14.
use std::sync::Arc;

use serde_json::json;

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{ObjectContent, ShapeGeometry, SlideObject};
use mk_render::FontLibrary;

fn added(shape: &str) -> SlideObject {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addShape", "slide": 1, "shape": shape, "frame": [910, 490, 100, 100] }] })));
    assert!(!out.is_error, "{}", out.text());
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().slides[0].objects.last().cloned().unwrap()).unwrap()
}

#[test]
fn rounded_rectangle_has_keynote_corner_radius() {
    let o = added("roundedRectangle");
    let ObjectContent::Shape(s) = &o.content else { panic!("не фигура") };
    // Keynote 14: «Расстановка › Радиус угла» нового скруглённого прямоугольника — 15 пт (замер k16, k17).
    assert_eq!(s.geometry, ShapeGeometry::RoundedRectangle { corner_radius: 15.0 });
}

#[test]
fn new_line_is_two_points_of_the_text_color() {
    let o = added("line");
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let d = c.workspace().documents().last().unwrap().id.clone();
    let text = c.workspace().read(&d, |s| s.presentation().theme.palette.text).unwrap();
    let ObjectContent::Shape(s) = &o.content else { panic!("не фигура") };
    // Keynote 14 (замер k18): новая и соединительная линия — сплошная 2 пт цвета текста темы.
    let stroke = s.stroke.as_ref().expect("обводка");
    assert_eq!((stroke.color, stroke.width), (text, 2.0));
}

#[test]
fn shape_without_frame_is_the_same_as_in_the_editor() {
    // Общие случаи с редактором: crates/agent/tests/fixtures/new_shape_sizes.json.
    let shared: serde_json::Value = serde_json::from_str(include_str!("fixtures/new_shape_sizes.json")).unwrap();
    for case in shared["cases"].as_array().unwrap() {
        let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
        assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
        let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addShape", "slide": 1, "shape": case["shape"] }] })));
        assert!(!out.is_error, "{}: {}", case["shape"], out.text());
        let d = c.workspace().documents().last().unwrap().id.clone();
        let (o, size) = c.workspace().read(&d, |s| (s.presentation().slides[0].objects.last().cloned().unwrap(), s.presentation().slide_size)).unwrap();
        let (w, h) = (case["size"][0].as_f64().unwrap(), case["size"][1].as_f64().unwrap());
        // Как в редакторе: посередине слайда.
        assert_eq!((o.frame.width, o.frame.height), (w, h), "{}", case["shape"]);
        assert_eq!((o.frame.x, o.frame.y), ((size.width - w) / 2.0, (size.height - h) / 2.0), "{}", case["shape"]);
        // Фигура по умолчанию — как у редактора (shapeGeometry): многоугольник 5 сторон, звезда 0.38.
        let ObjectContent::Shape(s) = &o.content else { panic!("не фигура") };
        assert_eq!(s.geometry, serde_json::from_value::<ShapeGeometry>(case["geometry"].clone()).unwrap(), "{}", case["shape"]);
    }
}
