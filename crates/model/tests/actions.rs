//! Действия (третья фаза сборок): JSON-контракт и старые файлы.
use mk_model::*;
use serde_json::json;

#[test]
fn move_action_json_contract() {
    let b = Build {
        id: BuildId::random(),
        object: "o_1".into(),
        phase: BuildPhase::Action,
        effect: BuildEffect::Move { points: vec![PathPoint { x: 300.0, y: -40.0 }], curved: true, align_to_path: false, acceleration: Acceleration::EaseIn },
        trigger: BuildTrigger::AfterPrevious { delay_ms: 0 },
        duration_ms: 1000,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    };
    let v = serde_json::to_value(&b).unwrap();
    assert_eq!(v["phase"], "action");
    assert_eq!(v["effect"], json!({"type": "move", "points": [{"x": 300.0, "y": -40.0}], "curved": true, "alignToPath": false, "acceleration": "easeIn"}));
    let back: Build = serde_json::from_value(v).unwrap();
    assert_eq!(back, b);
}

#[test]
fn action_fields_default_when_missing() {
    let e: BuildEffect = serde_json::from_value(json!({"type": "move", "points": [{"x": 1.0, "y": 2.0}]})).unwrap();
    assert_eq!(e, BuildEffect::Move { points: vec![PathPoint { x: 1.0, y: 2.0 }], curved: false, align_to_path: false, acceleration: Acceleration::EaseInOut });
    let e: BuildEffect = serde_json::from_value(json!({"type": "rotate", "degrees": -90.0})).unwrap();
    assert_eq!(e, BuildEffect::Rotate { degrees: -90.0, acceleration: Acceleration::EaseInOut });
    let e: BuildEffect = serde_json::from_value(json!({"type": "emphasis", "kind": "pulse"})).unwrap();
    assert_eq!(e, BuildEffect::Emphasis { kind: Emphasis::Pulse });
}

#[test]
fn only_action_effects_are_actions() {
    assert!(BuildEffect::Resize { percent: 150.0, acceleration: Acceleration::None }.is_action());
    assert!(BuildEffect::Opacity { opacity: 0.5, acceleration: Acceleration::None }.is_action());
    assert!(!BuildEffect::Scale.is_action());
    assert!(!BuildEffect::Dissolve.is_action());
}

#[test]
fn old_builds_still_load() {
    let b: Build = serde_json::from_value(json!({
        "id": "b_1", "object": "o_1", "phase": "out", "effect": {"type": "dissolve"},
        "trigger": {"type": "onClick"}, "durationMs": 500
    }))
    .unwrap();
    assert_eq!(b.phase, BuildPhase::Out);
}
