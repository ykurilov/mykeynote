//! Кисти обводки для агента: те же имена, что в файле, и ошибка со списком.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{DashStyle, ObjectContent};
use mk_render::FontLibrary;

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    c
}

fn edit(c: &Console, ops: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new("edit", json!({ "ops": ops })));
    (out.is_error, out.text())
}

fn last_dash(c: &Console) -> Option<DashStyle> {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&d, |s| s.presentation().slides[0].objects.last().and_then(|o| match &o.content {
            ObjectContent::Shape(sh) => sh.stroke.as_ref().map(|s| s.dash),
            _ => None,
        }))
        .unwrap()
}

#[test]
fn agent_sets_every_keynote_brush() {
    let c = console();
    for (name, dash) in [("chalk", DashStyle::Chalk), ("brush", DashStyle::Brush), ("calligraphy", DashStyle::Calligraphy), ("dryBrush", DashStyle::DryBrush), ("pen", DashStyle::Pen)] {
        let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": { "type": "line" }, "frame": [100, 100, 400, 0], "stroke": { "color": "#000000", "width": 8, "dash": name } }]));
        assert!(!err, "{text}");
        assert_eq!(last_dash(&c), Some(dash), "{name}");
    }
    let (err, text) = edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": { "type": "line" }, "frame": [100, 100, 400, 0], "stroke": { "dash": "crayon" } }]));
    assert!(err && text.contains("dryBrush") && text.contains("calligraphy"), "{text}");
}
