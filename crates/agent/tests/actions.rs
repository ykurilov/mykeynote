//! Действия объекта через edit/setBuilds и их запись в read.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Acceleration, BuildEffect, BuildPhase, Emphasis, PathPoint};
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new(tool, args));
    (out.is_error, out.text())
}

#[test]
fn agent_sets_and_reads_actions() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    let (err, out) = call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 200, 100], "ref": "r" },
            { "op": "setBuilds", "slide": 1, "builds": [
                { "object": "$r", "effect": "dissolve" },
                { "object": "$r", "effect": "move", "path": [[100, -50], [300, 0]], "curved": true, "ease": "in" },
                { "object": "$r", "effect": "rotate", "degrees": -90, "trigger": "afterPrevious" },
                { "object": "$r", "effect": "resize", "percent": 150, "phase": "action" },
                { "object": "$r", "effect": "opacity", "opacity": 0.5 },
                { "object": "$r", "effect": "pulse", "duration": 800 }
            ]}
        ]}),
    );
    assert!(!err, "{out}");
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let builds = c.workspace().read(&doc, |s| s.presentation().slides[0].builds.clone()).unwrap();
    assert_eq!(builds.len(), 6);
    assert_eq!(builds[0].phase, BuildPhase::In);
    assert!(builds[1..].iter().all(|b| b.phase == BuildPhase::Action), "фаза действия выводится из эффекта");
    assert_eq!(
        builds[1].effect,
        BuildEffect::Move { points: vec![PathPoint { x: 100.0, y: -50.0 }, PathPoint { x: 300.0, y: 0.0 }], curved: true, align_to_path: false, acceleration: Acceleration::EaseIn }
    );
    assert_eq!(builds[1].duration_ms, 1000, "у действия по умолчанию 1 с, как в Keynote");
    assert_eq!(builds[2].effect, BuildEffect::Rotate { degrees: -90.0, acceleration: Acceleration::EaseInOut });
    assert_eq!(builds[5].effect, BuildEffect::Emphasis { kind: Emphasis::Pulse });
    assert_eq!(builds[5].duration_ms, 800);

    let (_, read) = call(&c, "read", json!({}));
    for part in ["action move path(100,-50 300,0) curved ease:in", "action rotate -90°", "action resize 150%", "action opacity 50%", "action pulse"] {
        assert!(read.contains(part), "read показывает «{part}»: {read}");
    }

    let (err, msg) = call(&c, "edit", json!({ "ops": [{ "op": "setBuilds", "slide": 1, "builds": [{ "object": "$x", "effect": "move", "phase": "in" }] }] }));
    assert!(err, "перемещение с фазой in — ошибка: {msg}");
    let doc_obj = c.workspace().read(&doc, |s| s.presentation().slides[0].objects.last().unwrap().id.clone()).unwrap();
    let (err, msg) = call(&c, "edit", json!({ "ops": [{ "op": "setBuilds", "slide": 1, "builds": [{ "object": doc_obj.as_str(), "effect": "move" }] }] }));
    assert!(err && msg.contains("path"), "у перемещения нужен путь: {msg}");
}
