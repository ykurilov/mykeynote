//! Фигура сразу с радиальной заливкой: addShape {fill:{gradient, radial:true}}.
use std::sync::Arc;

use serde_json::json;

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Color, Fill, ObjectContent};
use mk_render::FontLibrary;

#[test]
fn add_shape_takes_radial_fill() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let out = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [{ "op": "addShape", "slide": 1, "name": "Пятно", "shape": "ellipse", "frame": [100, 100, 400, 400],
                          "fill": { "gradient": ["#FFFFFF", "#1F3A5F"], "radial": true } }] }),
    ));
    assert!(!out.is_error, "{}", out.text());
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[0].clone()).unwrap();
    let o = s.objects.iter().find(|o| o.name.as_deref() == Some("Пятно")).unwrap();
    let ObjectContent::Shape(sh) = &o.content else { panic!("не фигура") };
    let Fill::RadialGradient { stops } = &sh.fill else { panic!("заливка не радиальная: {:?}", sh.fill) };
    assert_eq!(stops.iter().map(|s| s.color).collect::<Vec<_>>(), vec![Color::parse("#FFFFFF").unwrap(), Color::parse("#1F3A5F").unwrap()]);
}

/// Маркер середины между точками: {color, offset, midpoint} у точки — до следующей.
#[test]
fn gradient_stop_takes_midpoint() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let out = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [{ "op": "addShape", "slide": 1, "name": "Середина", "shape": "rectangle", "frame": [100, 100, 400, 200],
                          "fill": { "gradient": [{ "color": "#FF0000", "midpoint": 0.3 }, "#0000FF"], "angle": 0 } }] }),
    ));
    assert!(!out.is_error, "{}", out.text());
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[0].clone()).unwrap();
    let o = s.objects.iter().find(|o| o.name.as_deref() == Some("Середина")).unwrap();
    let ObjectContent::Shape(sh) = &o.content else { panic!("не фигура") };
    let Fill::LinearGradient { stops, .. } = &sh.fill else { panic!("не градиент: {:?}", sh.fill) };
    assert_eq!(stops.iter().map(|s| s.midpoint).collect::<Vec<_>>(), vec![Some(0.3), None]);
    let bad = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [{ "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 10, 10], "fill": { "gradient": [{ "color": "#FF0000", "midpoint": 1.5 }, "#0000FF"] } }] }),
    ));
    assert!(bad.is_error, "середина вне 0..1 — ошибка");
}
