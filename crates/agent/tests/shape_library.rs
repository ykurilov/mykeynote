//! Окно «Фигура» для агента: разделы, поиск, вставка по названию и четыре фигуры «Основных».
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

fn shapes(c: &Console, args: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new("shapes", args));
    (out.is_error, out.text())
}

fn last_geometry(c: &Console) -> ShapeGeometry {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&d, |s| {
            s.presentation().slides[0].objects.iter().rev().find_map(|o| match &o.content {
                ObjectContent::Shape(sh) => Some(sh.geometry.clone()),
                _ => None,
            })
        })
        .unwrap()
        .expect("фигура на слайде")
}

fn add(c: &Console, shape: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addShape", "slide": 1, "shape": shape, "frame": [100, 100, 200, 120] }] })));
    (out.is_error, out.text())
}

#[test]
fn shapes_lists_categories_in_keynote_order() {
    let c = console();
    let (err, text) = shapes(&c, json!({}));
    assert!(!err, "{text}");
    let names: Vec<&str> = text.lines().map(|l| l.split(" (").next().unwrap()).collect();
    assert_eq!(&names[..3], ["Основные", "Геометрия", "Предметы"], "{text}");
    assert_eq!(names.len(), 16, "{text}");
    assert!(text.starts_with("Основные (15)"), "{text}");
}

#[test]
fn shapes_category_and_search() {
    let c = console();
    let (err, text) = shapes(&c, json!({ "category": "Геометрия" }));
    assert!(!err && text.contains("Куб aspect"), "{text}");
    let (err, text) = shapes(&c, json!({ "query": "цилиндр" }));
    assert!(!err && text.contains("Геометрия: Цилиндр"), "{text}");
    // Как окно Keynote: «Основные» тоже, одна фигура из двух разделов — один раз, по алфавиту подписей.
    let (_, text) = shapes(&c, json!({ "query": "кот" }));
    assert_eq!(text.lines().count(), 3, "{text}");
    assert!(text.lines().last().unwrap().contains(": Кастрюля"), "{text}");
    let (_, text) = shapes(&c, json!({ "query": "квадрат" }));
    assert!(text.contains("Основные: "), "{text}");
    let (_, text) = shapes(&c, json!({ "query": "ццццц" }));
    assert_eq!(text, "no shapes found");
    let (err, _) = shapes(&c, json!({ "category": "нет такого" }));
    assert!(err);
    let (err, _) = shapes(&c, json!({ "category": "Геометрия", "query": "куб" }));
    assert!(err);
}

#[test]
fn add_library_shape_by_name() {
    let c = console();
    let (err, text) = add(&c, json!("Куб"));
    assert!(!err, "{text}");
    assert!(matches!(last_geometry(&c), ShapeGeometry::Path { .. }));
    let (err, text) = add(&c, json!({ "type": "library", "name": "Конус 1", "category": "geometry" }));
    assert!(!err, "{text}");
    // Значок раздела «Животные» — обычный контур, который рисует и отрисовщик.
    let (err, text) = add(&c, json!({ "type": "library", "name": "Кошка", "category": "animals" }));
    assert!(!err, "{text}");
    let ShapeGeometry::Path { d, .. } = last_geometry(&c) else { panic!("контур") };
    assert!(d.starts_with('M') && d.ends_with('Z'), "{d}");
    let out = c.call(&ToolCall::new("snapshot", json!({ "slide": 1, "width": 320 })));
    assert!(!out.is_error, "{}", out.text());
    let (err, text) = add(&c, json!({ "type": "library", "name": "Нечто" }));
    assert!(err && text.contains("shapes"), "{text}");
}

#[test]
fn four_basic_shapes_round_trip_by_kind() {
    let c = console();
    for (kind, want) in [
        ("rightTriangle", ShapeGeometry::RightTriangle),
        ("doubleArrow", ShapeGeometry::DoubleArrow),
        ("quoteBubble", ShapeGeometry::QuoteBubble),
        ("callout", ShapeGeometry::Callout),
    ] {
        let (err, text) = add(&c, json!(kind));
        assert!(!err, "{kind}: {text}");
        assert_eq!(last_geometry(&c), want);
        let out = c.call(&ToolCall::new("read", json!({})));
        assert!(out.text().contains(kind), "{kind}: {}", out.text());
    }
}

#[test]
fn preset_outlines_follow_keynote() {
    // Хвостики облачка и комментария выходят за рамку, как у Keynote.
    assert!(ShapeGeometry::QuoteBubble.preset_outline(140.0, 70.0).unwrap().contains("1.2"));
    assert!(ShapeGeometry::Callout.preset_outline(110.0, 110.0).unwrap().contains("-0.2"));
    // Наконечник двойной стрелки — 0,4 ширины при рамке 121×110.
    assert!(ShapeGeometry::DoubleArrow.preset_outline(121.0, 110.0).unwrap().starts_with("M0 0.5L0.4 0"));
    assert_eq!(ShapeGeometry::Rectangle.preset_outline(1.0, 1.0), None);
}
