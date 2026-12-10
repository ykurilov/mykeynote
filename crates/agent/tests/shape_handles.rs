//! «Сбросить манипуляторы текста и объекта» и «Переключить тип линии» для агента —
//! те же правки, что пункты меню «Формат › Фигуры и линии» (замеры Keynote 14 k11, k12, k15).
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{ObjectContent, ShapeGeometry, SlideObject};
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

fn shapes(c: &Console) -> Vec<SlideObject> {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&d, |s| s.presentation().slides[0].objects.iter().filter(|o| matches!(o.content, ObjectContent::Shape(_))).cloned().collect())
        .unwrap()
}

fn geometry(o: &SlideObject) -> &ShapeGeometry {
    match &o.content {
        ObjectContent::Shape(s) => &s.geometry,
        _ => panic!("не фигура"),
    }
}

#[test]
fn reset_handles_turns_a_shape_into_an_outline_in_the_same_frame() {
    let c = console();
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "roundedRectangle", "frame": [100, 100, 200, 100], "fill": "#2060E0", "ref": "a" }]));
    assert!(!err, "{text}");
    let before = shapes(&c).pop().unwrap();
    let (err, text) = edit(&c, json!([{ "op": "resetHandles", "objects": [before.id.0.clone()] }]));
    assert!(!err, "{text}");
    let after = shapes(&c).pop().unwrap();
    assert_eq!(after.id, before.id);
    assert_eq!(after.frame, before.frame);
    let ShapeGeometry::Path { d, .. } = geometry(&after) else { panic!("не контур: {:?}", geometry(&after)) };
    assert!(d.contains(['z', 'Z']), "контур замкнут: {d}");
    // Keynote (k24): у такого контура остаётся строка «Радиус угла 0 пт».
    assert!(matches!(geometry(&after), ShapeGeometry::Path { from_rounded_rectangle: true, .. }));
    // Скругление сохранилось: в контуре есть кривые, вершины — в долях рамки.
    assert!(d.contains('C'), "углы скруглены: {d}");
    assert!(d.split(|ch: char| !(ch.is_ascii_digit() || ch == '.' || ch == '-')).filter_map(|n| n.parse::<f64>().ok()).all(|v| (-0.001..=1.001).contains(&v)), "доли рамки: {d}");
    let (ObjectContent::Shape(a), ObjectContent::Shape(b)) = (&before.content, &after.content) else { unreachable!() };
    assert_eq!(a.fill, b.fill);
}

#[test]
fn reset_handles_refuses_lines_and_outlines() {
    let c = console();
    edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "line", "frame": [100, 100, 200, 0] }]));
    let line = shapes(&c).pop().unwrap();
    let (err, text) = edit(&c, json!([{ "op": "resetHandles", "objects": [line.id.0.clone()] }]));
    assert!(err, "у линии нет манипуляторов: {text}");
}

fn connected(c: &Console) -> SlideObject {
    let (err, text) = edit(
        c,
        json!([
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [200, 200, 200, 200], "ref": "a" },
            { "op": "addShape", "slide": 1, "shape": "ellipse", "frame": [1100, 600, 200, 200], "ref": "b" },
            { "op": "addShape", "slide": 1, "shape": "line", "connect": ["$a", "$b"] },
        ]),
    );
    assert!(!err, "{text}");
    shapes(c).into_iter().find(|o| matches!(geometry(o), ShapeGeometry::Line { .. })).unwrap()
}

#[test]
fn toggle_line_type_makes_a_straight_connection_elbow_through_its_middle_and_back() {
    let c = console();
    let line = connected(&c);
    let mid = (line.frame.x + line.frame.width / 2.0, line.frame.y + line.frame.height / 2.0);
    let (err, text) = edit(&c, json!([{ "op": "toggleLineType", "objects": [line.id.0.clone()] }]));
    assert!(!err, "{text}");
    let elbow = shapes(&c).into_iter().find(|o| o.id == line.id).unwrap();
    let ShapeGeometry::Line { elbow: Some(e), bend, .. } = geometry(&elbow) else { panic!("не угловая: {:?}", geometry(&elbow)) };
    assert!(bend.is_none());
    let via = e.via.expect("точка прохода");
    assert!((via.0 - mid.0).abs() < 1.0 && (via.1 - mid.1).abs() < 1.0, "через середину {mid:?}: {via:?}");
    let (err, text) = edit(&c, json!([{ "op": "toggleLineType", "objects": [line.id.0.clone()] }]));
    assert!(!err, "{text}");
    let back = shapes(&c).into_iter().find(|o| o.id == line.id).unwrap();
    assert!(matches!(geometry(&back), ShapeGeometry::Line { elbow: None, bend: None, .. }), "снова прямая: {:?}", geometry(&back));
}

#[test]
fn toggle_line_type_needs_a_connection_line() {
    let c = console();
    edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "line", "frame": [100, 100, 200, 0] }]));
    let line = shapes(&c).pop().unwrap();
    let (err, text) = edit(&c, json!([{ "op": "toggleLineType", "objects": [line.id.0.clone()] }]));
    assert!(err, "свободная линия не переключается, как у Keynote: {text}");
}

#[test]
fn reset_star_has_no_corner_radius_row() {
    // Keynote (k27): у звезды после сброса строки «Радиус угла» нет.
    let c = console();
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "star", "frame": [100, 100, 110, 110] }]));
    assert!(!err, "{text}");
    let before = shapes(&c).pop().unwrap();
    let (err, text) = edit(&c, json!([{ "op": "resetHandles", "objects": [before.id.0.clone()] }]));
    assert!(!err, "{text}");
    assert!(matches!(geometry(&shapes(&c).pop().unwrap()), ShapeGeometry::Path { from_rounded_rectangle: false, .. }));
}
