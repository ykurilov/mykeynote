//! Модель сборки «Прорисовка линии» (`BuildEffect::LineDraw`, Keynote 14.5).
use mk_model::{Acceleration, Build, BuildDelivery, BuildEffect, BuildId, BuildPhase, BuildTrigger, LineDrawDirection, ObjectId};

#[test]
fn line_draw_defaults_match_keynote_14_5() {
    let e: BuildEffect = serde_json::from_str(r#"{"type":"lineDraw"}"#).unwrap();
    assert_eq!(
        e,
        BuildEffect::LineDraw {
            direction: LineDrawDirection::StartToEnd,
            include_endpoints: true,
            acceleration: Acceleration::EaseInOut,
        }
    );
    assert_eq!(e.keynote_default_ms(), Some(2000));
    assert!(e.is_line_draw_only());
    assert!(!e.is_action());
    assert!(!e.text_only());
    assert!(!e.has_text_animation_choice());
    assert_eq!(e.text_unit(), None);
}

#[test]
fn line_draw_round_trips_all_directions_and_options() {
    for direction in [
        LineDrawDirection::StartToEnd,
        LineDrawDirection::EndToStart,
        LineDrawDirection::FromCenter,
        LineDrawDirection::Clockwise,
        LineDrawDirection::CounterClockwise,
    ] {
        for include_endpoints in [true, false] {
            for acceleration in [Acceleration::None, Acceleration::EaseIn, Acceleration::EaseOut, Acceleration::EaseInOut] {
                let e = BuildEffect::LineDraw { direction, include_endpoints, acceleration };
                let json = serde_json::to_string(&e).unwrap();
                let back: BuildEffect = serde_json::from_str(&json).unwrap();
                assert_eq!(back, e);
            }
        }
    }
}

#[test]
fn line_draw_suppresses_text_animation_choice() {
    let b: Build = serde_json::from_value(serde_json::json!({
        "id": BuildId::random().0,
        "object": ObjectId::random().0,
        "phase": "in",
        "effect": { "type": "lineDraw", "direction": "clockwise", "includeEndpoints": true, "acceleration": "easeInOut" },
        "trigger": { "type": "onClick" },
        "durationMs": 2000,
        "delivery": "allAtOnce",
        "textAnimation": { "unit": "character" }
    }))
    .unwrap();
    assert_eq!(b.phase, BuildPhase::In);
    assert_eq!(b.trigger, BuildTrigger::OnClick);
    assert_eq!(b.delivery, BuildDelivery::AllAtOnce);
    assert_eq!(b.effective_text_animation(), None);
}
