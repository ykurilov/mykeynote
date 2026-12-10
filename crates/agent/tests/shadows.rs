//! Тень для агента: три вида Keynote, угол, сдвиг и непрозрачность.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Shadow, ShadowKind};
use mk_render::FontLibrary;

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    let out = c.call(&ToolCall::new("new_document", json!({})));
    assert!(!out.is_error, "{}", out.text());
    let out = c.call(&ToolCall::new("edit", json!({ "ops": [{"op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 300, 200], "ref": "a"}] })));
    assert!(!out.is_error, "{}", out.text());
    c
}

fn shadow(c: &Console, spec: Value) -> Result<Option<Shadow>, String> {
    let out = c.call(&ToolCall::new("edit", json!({ "ops": [{"op": "update", "object": object(c), "shadow": spec}] })));
    if out.is_error {
        return Err(out.text());
    }
    let d = c.workspace().documents().last().unwrap().id.clone();
    Ok(c.workspace().read(&d, |s| s.presentation().slides[0].objects.last().unwrap().shadow.clone()).unwrap())
}

fn object(c: &Console) -> String {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().slides[0].objects.last().unwrap().id.to_string()).unwrap()
}

#[test]
fn true_gives_keynote_drop_shadow_and_angle_distance_opacity_change_it() {
    let c = console();
    let s = shadow(&c, json!(true)).unwrap().unwrap();
    assert_eq!(s, Shadow::keynote(None));
    let s = shadow(&c, json!({"angle": 0, "distance": 8, "opacity": 0.25})).unwrap().unwrap();
    assert_eq!((s.offset_x, s.offset_y, s.color.a, s.blur), (8.0, 0.0, 64, 5.0));
    let s = shadow(&c, json!({"distance": 4})).unwrap().unwrap();
    assert_eq!((s.offset_x, s.offset_y), (4.0, 0.0), "угол прежний");
}

#[test]
fn contact_and_curved_start_from_keynote_numbers() {
    let c = console();
    let s = shadow(&c, json!({"kind": "contact"})).unwrap().unwrap();
    assert_eq!(s, Shadow::keynote(Some(ShadowKind::Contact { perspective: 10.0 })));
    let s = shadow(&c, json!({"perspective": 20, "blur": 10})).unwrap().unwrap();
    assert_eq!((s.kind, s.blur), (Some(ShadowKind::Contact { perspective: 20.0 }), 10.0));
    let s = shadow(&c, json!({"kind": "curved", "curve": 0.5})).unwrap().unwrap();
    assert_eq!((s.kind, s.distance(), s.color.a), (Some(ShadowKind::Curved { curve: 0.5 }), 1.0, 255));
    assert!(shadow(&c, json!({"perspective": 5})).unwrap_err().contains("contact"));
    assert!(shadow(&c, json!({"kind": "soft"})).unwrap_err().contains("unknown shadow kind"));
    assert_eq!(shadow(&c, json!("none")).unwrap(), None);
}
