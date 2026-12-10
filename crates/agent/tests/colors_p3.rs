//! Цвет от агента — числа Display P3, как у Keynote: после сохранения и открытия те же, и окно рисует их без пересчёта.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Fill, ObjectContent};
use mk_render::{scene_to_svg, slide_scene, FontLibrary, SceneOptions, SvgOptions, SvgColors};

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool}: {}", out.text());
    out.text()
}

#[test]
fn agent_hex_color_survives_save_and_open_and_draws_as_the_same_p3_numbers() {
    let fonts = Arc::new(FontLibrary::bundled_only());
    let c = Console::new(Workspace::new(), fonts.clone());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Цвет.mykey");
    call(&c, "new_document", json!({}));
    call(&c, "edit", json!({ "ops": [{ "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 100, 100], "fill": "#479ff8" }] }));
    call(&c, "save_document", json!({ "path": path.to_str().unwrap() }));
    call(&c, "close_document", json!({}));
    call(&c, "open_document", json!({ "path": path.to_str().unwrap() }));
    let d = c.workspace().documents().last().unwrap().id.clone();
    let (fill, svg) = c
        .workspace()
        .read(&d, |s| {
            let p = s.presentation();
            let fill = p.slides[0].objects.iter().find_map(|o| match &o.content {
                ObjectContent::Shape(sh) => Some(sh.fill.clone()),
                _ => None,
            });
            let scene = slide_scene(p, &p.slides[0], &fonts, &SceneOptions::default());
            (fill, scene_to_svg(&scene, &s.document().media, &fonts, &SvgOptions { colors: SvgColors::DisplayP3, ..Default::default() }))
        })
        .unwrap();
    match fill {
        Some(Fill::Solid { color }) => assert_eq!(color.to_hex(), "#479ff8"),
        other => panic!("заливка фигуры: {other:?}"),
    }
    assert!(svg.contains("color(display-p3 0.2784 0.6235 0.9725)"), "окно рисует те же числа в P3");
}
