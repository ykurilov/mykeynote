//! «Отскок» и направление вращения — только у эффектов, где они есть (R2 по anim-k).
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_render::FontLibrary;

fn set_build(build: Value) -> (bool, String) {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    c.call(&ToolCall::new("new_document", json!({})));
    let mut b = build;
    b["object"] = json!("$r");
    let out = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 200, 100], "ref": "r" },
            { "op": "setBuilds", "slide": 1, "builds": [b] }
        ]}),
    ));
    (out.is_error, out.text())
}

#[test]
fn bounce_and_clockwise_only_where_the_effect_has_them() {
    for ok in [json!({ "effect": "moveIn", "bounce": false }), json!({ "effect": "mirror", "bounce": false }), json!({ "effect": "cube", "bounce": false }), json!({ "effect": "spinAndScale", "clockwise": false })] {
        let (err, out) = set_build(ok.clone());
        assert!(!err, "{ok}: {out}");
    }
    for bad in [json!({ "effect": "dissolve", "bounce": false }), json!({ "effect": "blinds", "bounce": true }), json!({ "effect": "mirror", "clockwise": true }), json!({ "effect": "spin", "clockwise": false })] {
        let (err, out) = set_build(bad.clone());
        assert!(err, "{bad} должен дать ошибку: {out}");
        assert!(out.contains("bounce") || out.contains("clockwise"), "{out}");
    }
}
