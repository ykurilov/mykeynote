//! «Объединить / Пересечение / Вычесть / Исключить» для агента: одна фигура
//! на месте нижней, с её стилем и id, как у Keynote 14 (замер 30.11).
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Fill, ObjectContent, ShapeGeometry, SlideObject};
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

fn two_shapes(c: &Console) {
    let (err, text) = edit(
        c,
        json!([
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 200, 200], "fill": "#2060E0", "ref": "a" },
            { "op": "addShape", "slide": 1, "shape": "ellipse", "frame": [200, 200, 200, 200], "fill": "#E02020", "ref": "b" },
        ]),
    );
    assert!(!err, "{text}");
}

#[test]
fn subtract_keeps_the_bottom_shape_and_its_style() {
    let c = console();
    two_shapes(&c);
    let before = shapes(&c);
    let bottom = before[before.len() - 2].clone();
    let top = before[before.len() - 1].id.to_string();
    let (err, text) = edit(&c, json!([{ "op": "combineShapes", "objects": [bottom.id.to_string(), top], "combine": "subtract" }]));
    assert!(!err, "{text}");
    let after = shapes(&c);
    assert_eq!(after.len(), before.len() - 1, "верхняя фигура ушла");
    let o = after.iter().find(|o| o.id == bottom.id).expect("нижняя фигура осталась с тем же id");
    let ObjectContent::Shape(s) = &o.content else { unreachable!() };
    assert!(matches!(s.geometry, ShapeGeometry::Path { .. }), "контур: {:?}", s.geometry);
    let ObjectContent::Shape(was) = &bottom.content else { unreachable!() };
    assert_eq!(s.fill, was.fill, "стиль нижней фигуры");
    assert!(!matches!(s.fill, Fill::None));
    // Прямоугольник минус круг в его правом нижнем углу: рамка — прежняя.
    let f = o.frame;
    assert!((f.x - 100.0).abs() < 0.5 && (f.y - 100.0).abs() < 0.5 && (f.width - 200.0).abs() < 0.5 && (f.height - 200.0).abs() < 0.5, "{f:?}");
}

#[test]
fn unite_frames_both_shapes() {
    let c = console();
    two_shapes(&c);
    let n = shapes(&c).len();
    let (err, text) = edit(
        &c,
        json!([
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [500, 100, 100, 100], "ref": "a" },
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [550, 150, 100, 100], "ref": "b" },
            { "op": "combineShapes", "objects": ["$a", "$b"], "combine": "unite" },
        ]),
    );
    assert!(!err, "{text}");
    let after = shapes(&c);
    assert_eq!(after.len(), n + 1);
    let f = after.last().unwrap().frame;
    assert!((f.x - 500.0).abs() < 0.5 && (f.width - 150.0).abs() < 0.5 && (f.height - 150.0).abs() < 0.5, "{f:?}");
}

#[test]
fn errors_explain_what_combines() {
    let c = console();
    two_shapes(&c);
    let ids: Vec<String> = shapes(&c).iter().rev().take(2).map(|o| o.id.to_string()).collect();
    let (err, text) = edit(&c, json!([{ "op": "combineShapes", "objects": ids, "combine": "merge" }]));
    assert!(err && text.contains("unite") && text.contains("exclude"), "{text}");
    let (err, text) = edit(&c, json!([{ "op": "combineShapes", "objects": [ids[0]], "combine": "unite" }]));
    assert!(err && text.contains("two"), "{text}");
    let (err, text) = edit(
        &c,
        json!([
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 10, 10], "ref": "a" },
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [50, 50, 10, 10], "ref": "b" },
            { "op": "combineShapes", "objects": ["$a", "$b"], "combine": "intersect" },
        ]),
    );
    assert!(err && text.contains("overlap"), "{text}");
}

#[test]
fn locked_shapes_do_not_combine() {
    let c = console();
    let (err, text) = edit(
        &c,
        json!([
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 100, 100], "ref": "a" },
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [50, 50, 100, 100], "ref": "b" },
            { "op": "update", "object": "$b", "locked": true },
            { "op": "combineShapes", "objects": ["$a", "$b"], "combine": "unite" },
        ]),
    );
    assert!(err && text.contains("locked"), "{text}");
}

#[test]
fn shapes_with_text_do_not_combine() {
    // Как Keynote 14: фигуру с текстом внутри объединить нельзя.
    let c = console();
    let (err, text) = edit(
        &c,
        json!([
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 100, 100], "text": "Нижняя", "ref": "a" },
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [50, 50, 100, 100], "ref": "b" },
            { "op": "combineShapes", "objects": ["$a", "$b"], "combine": "unite" },
        ]),
    );
    assert!(err && text.contains("text"), "{text}");
}

// «Разъединить» (Keynote «Формат › Фигуры и линии › Разъединить»): части фигуры — отдельными фигурами.
#[test]
fn break_apart_splits_a_shape_of_two_parts() {
    let c = console();
    two_shapes_apart(&c);
    let ids: Vec<String> = shapes(&c).iter().map(|o| o.id.0.clone()).collect();
    let (err, text) = edit(&c, json!([{ "op": "combineShapes", "objects": ids, "combine": "unite" }]));
    assert!(!err, "{text}");
    let one = shapes(&c);
    assert_eq!(one.len(), 1);
    let (err, text) = edit(&c, json!([{ "op": "breakApart", "object": one[0].id.0.clone() }]));
    assert!(!err, "{text}");
    let parts = shapes(&c);
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].id, one[0].id, "первая часть сохраняет id");
    assert!(parts.iter().all(|o| matches!(&o.content, ObjectContent::Shape(s) if matches!(s.geometry, ShapeGeometry::Path { .. }))));
    let fill = |o: &SlideObject| match &o.content { ObjectContent::Shape(s) => s.fill.clone(), _ => unreachable!() };
    assert_eq!(fill(&parts[0]), fill(&parts[1]), "стиль у частей общий");
    let (err, text) = edit(&c, json!([{ "op": "breakApart", "object": parts[0].id.0.clone() }]));
    assert!(err, "одна часть не разъединяется: {text}");
}

// Как Keynote 14 (замер k16): у частей нет заголовка и подписи исходной фигуры; имя остаётся у первой.
#[test]
fn break_apart_parts_drop_title_and_caption() {
    let c = console();
    two_shapes_apart(&c);
    let ids: Vec<String> = shapes(&c).iter().map(|o| o.id.0.clone()).collect();
    let (err, text) = edit(&c, json!([{ "op": "combineShapes", "objects": ids, "combine": "unite" }]));
    assert!(!err, "{text}");
    let one = shapes(&c)[0].id.0.clone();
    let (err, text) = edit(&c, json!([{ "op": "update", "object": one.clone(), "title": true, "caption": true, "name": "Логотип" }]));
    assert!(!err, "{text}");
    assert!(shapes(&c)[0].title.is_some() && shapes(&c)[0].caption.is_some());
    let (err, text) = edit(&c, json!([{ "op": "breakApart", "object": one }]));
    assert!(!err, "{text}");
    let parts = shapes(&c);
    assert!(parts.iter().all(|o| o.title.is_none() && o.caption.is_none()), "{parts:?}");
    assert_eq!(parts.iter().map(|o| o.name.clone()).collect::<Vec<_>>(), vec![Some("Логотип".to_string()), None]);
}

fn two_shapes_apart(c: &Console) {
    let (err, text) = edit(
        c,
        json!([
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 200, 200], "fill": "#2060E0", "ref": "a" },
            { "op": "addShape", "slide": 1, "shape": "ellipse", "frame": [600, 100, 200, 200], "fill": "#E02020", "ref": "b" },
        ]),
    );
    assert!(!err, "{text}");
}

// Keynote 14 (k22, 01.12): кольцо — одна часть с дырой — не разъединяется.
#[test]
fn break_apart_refuses_a_ring() {
    let c = console();
    let (err, text) = edit(
        &c,
        json!([
            { "op": "addShape", "slide": 1, "shape": "ellipse", "frame": [860, 440, 200, 200], "ref": "p" },
            { "op": "addShape", "slide": 1, "shape": "ellipse", "frame": [910, 490, 100, 100], "ref": "q" },
            { "op": "combineShapes", "objects": ["$p", "$q"], "combine": "subtract" }
        ]),
    );
    assert!(!err, "{text}");
    let ring = shapes(&c).pop().unwrap();
    let (err, text) = edit(&c, json!([{ "op": "breakApart", "object": ring.id.0.clone() }]));
    assert!(err && text.contains("separate parts"), "{text}");
    assert_eq!(shapes(&c).len(), 1);
}
