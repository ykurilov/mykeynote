//! Правка точек фигуры для агента: путь по точкам, округлая вершина — по правилу Keynote.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{ObjectContent, ShapeGeometry};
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

fn path_d(c: &Console) -> String {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&d, |s| {
            s.presentation().slides[0].objects.iter().rev().find_map(|o| match &o.content {
                ObjectContent::Shape(sh) => match &sh.geometry {
                    ShapeGeometry::Path { d, .. } => Some(d.clone()),
                    _ => None,
                },
                _ => None,
            })
        })
        .unwrap()
        .expect("путь на слайде")
}

fn shape_id(c: &Console) -> String {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().slides[0].objects.last().map(|o| o.id.to_string())).unwrap().expect("фигура")
}

/// Прямоугольник 300×200 со скруглённым нижним правым углом, как «Сделать округлой вершиной» в Keynote:
/// ручка к короткой (верхней) стороне круче и длиной 0,625·200, к длинной (левой) — 1,3·300²/500;
/// при 1,5:1 хвоста у соседа нет. Те же числа — в penPath.test.ts.
#[test]
fn round_node_follows_keynote_rule_in_frame_points() {
    let c = console();
    let nodes = json!([[0, 0], [1, 0], [1, 1, "round"], [0, 1]]);
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": { "type": "path", "nodes": nodes, "closed": true }, "frame": [800, 150, 300, 200], "ref": "p" }]));
    assert!(!err, "{text}");
    let d = path_d(&c);
    assert!(d.contains("1.2311 0.48 1 1C0.4712 1.8601 0 1 0 1L"), "ручки округлой вершины по правилу Keynote: {d}");
    assert!(d.ends_with('Z'), "замкнутый контур: {d}");

    // Та же фигура через update берёт размеры её рамки.
    let (err, text) = edit(&c, json!([{ "op": "update", "object": shape_id(&c), "shape": { "type": "path", "nodes": [[0, 0], [1, 0, "round"], [1, 1], [0, 1]], "closed": true } }]));
    assert!(!err, "{text}");
    assert!(path_d(&c).starts_with("M0 0C0 0 0.4712 -0.8601 1 0C1.2311 0.52 1 1 1 1"), "{}", path_d(&c));
}

#[test]
fn path_takes_d_or_nodes_not_both() {
    let c = console();
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": { "type": "path", "d": "M0 0L1 1", "nodes": [[0, 0], [1, 1]] }, "frame": [0, 0, 100, 100] }]));
    assert!(err && text.contains("nodes"), "{text}");
}

#[test]
fn bad_nodes_are_explained() {
    let c = console();
    let add = |nodes: Value| edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": { "type": "path", "nodes": nodes }, "frame": [0, 0, 100, 100] }]));
    for (nodes, want) in [
        (json!([[0, 0]]), "at least two"),
        (json!([[0, "a"], [1, 1]]), "0..1 units"),
        (json!([[0, 0], [1, 1, "soft"]]), "round"),
        (json!([[0, 0], [11, 1]]), "-10..10"),
    ] {
        let (err, text) = add(nodes.clone());
        assert!(err && text.contains(want), "{nodes}: {text}");
    }
}
