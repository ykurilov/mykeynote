//! Агент ставит динамический фон слайда по образцу Keynote и правит его числа.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{DynamicStyle, Fill};
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new(tool, args));
    (out.is_error, out.text())
}

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    c
}

fn background(c: &Console) -> Option<Fill> {
    let doc = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&doc, |s| s.presentation().slides[0].background.clone()).unwrap()
}

#[test]
fn agent_sets_dynamic_background_by_preset_with_own_numbers() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "background": { "dynamic": "blueMountains", "speed": 10 } }] }));
    assert!(!err, "{out}");
    let Some(Fill::Dynamic { style, speed, stops, .. }) = background(&c) else { panic!("{:?}", background(&c)) };
    assert_eq!(style, DynamicStyle::Mountains);
    assert_eq!(speed, 10.0);
    assert_eq!(stops.len(), 3);
    let (_, outline) = call(&c, "read", json!({}));
    assert!(outline.contains("dynamic(blueMountains)"), "{outline}");
}

#[test]
fn unknown_preset_lists_known_ones() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "background": { "dynamic": "lava" } }] }));
    assert!(err);
    assert!(out.contains("rainbow"), "{out}");
}

#[test]
fn dynamic_fill_is_only_for_backgrounds() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 100, 100], "fill": { "dynamic": "rainbow" } }] }));
    assert!(err, "{out}");
    assert!(out.contains("background"), "{out}");
}

#[test]
fn agent_sets_knobs_of_the_preset_kind() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "background": { "dynamic": "greenWaves", "amplitude": 6, "wavelength": 2.5, "background": "#102030" } }] }));
    assert!(!err, "{out}");
    let Some(Fill::Dynamic { style, amplitude, wavelength, background: bg, .. }) = background(&c) else { panic!() };
    assert_eq!(style, DynamicStyle::Waves);
    assert_eq!((amplitude, wavelength), (Some(6.0), Some(2.5)));
    assert_eq!(bg.map(|c| c.to_hex()), Some("#102030".into()));
    let (_, outline) = call(&c, "read", json!({}));
    assert!(outline.contains("dynamic(greenWaves)"), "образец узнаётся по виду и цветам: {outline}");
}

#[test]
fn knob_of_another_kind_is_an_error_naming_own_knobs() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "background": { "dynamic": "rainbow", "height": 3 } }] }));
    assert!(err, "{out}");
    assert!(out.contains("angle") && out.contains("blur"), "{out}");
}

#[test]
fn mountain_motion_keeps_direction() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "background": { "dynamic": "orangeMountains", "motion": 40 } }] }));
    assert!(!err, "{out}");
    let Some(Fill::Dynamic { motion, speed, .. }) = background(&c) else { panic!() };
    assert_eq!((motion, speed), (Some(40.0), 40.0));
}
