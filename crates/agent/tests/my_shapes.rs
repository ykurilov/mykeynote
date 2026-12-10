//! «Мои фигуры» у агента: список — инструментом `shapes` (раздел «Мои фигуры»),
//! `saveMyShape`, `renameMyShape`, `deleteMyShape` меняют библиотеку программы после удачной правки,
//! `addMyShape` вставляет фигуру обычным объектом.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Color, Fill, ObjectContent, SlideObject};
use mk_render::FontLibrary;

fn console(folder: &std::path::Path) -> Console {
    let ws = Workspace::new();
    ws.set_shapes_folder(Some(folder.to_path_buf()));
    let c = Console::new(ws, Arc::new(FontLibrary::bundled_only()));
    let out = c.call(&ToolCall::new("new_document", json!({})));
    assert!(!out.is_error, "{}", out.text());
    c
}

fn edit(c: &Console, ops: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new("edit", json!({ "ops": ops })));
    (out.is_error, out.text())
}

fn shapes(c: &Console, args: Value) -> String {
    c.call(&ToolCall::new("shapes", args)).text()
}

fn objects(c: &Console) -> Vec<SlideObject> {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().slides[0].objects.clone()).unwrap()
}

fn fill(o: &SlideObject) -> Fill {
    let ObjectContent::Shape(s) = &o.content else { panic!("не фигура") };
    s.fill.clone()
}

#[test]
fn saved_shape_is_listed_inserted_renamed_and_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let c = console(dir.path());
    assert!(!shapes(&c, json!({})).contains("Мои фигуры"), "пустой раздел не показывается, как у Keynote");
    let (err, text) = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "star", "frame": [100, 100, 300, 200], "fill": "#c80000", "ref": "s" },
        { "op": "saveMyShape", "object": "$s", "name": "Красная звезда" },
    ]));
    assert!(!err, "{text}");
    assert!(shapes(&c, json!({})).contains("Мои фигуры (1)"));
    assert!(shapes(&c, json!({ "category": "Мои фигуры" })).contains("Красная звезда"));

    // Другая программа с той же библиотекой: фигура вставляется в новый документ.
    let other = console(dir.path());
    let (err, text) = edit(&other, json!([{ "op": "addMyShape", "slide": 1, "shape": "Красная звезда", "ref": "m" }]));
    assert!(!err, "{text}");
    let placed = objects(&other).last().unwrap().clone();
    assert_eq!(fill(&placed), Fill::solid(Color::rgb(200, 0, 0)));
    assert_eq!((placed.frame.width, placed.frame.height), (300.0, 200.0));
    assert_eq!((placed.frame.x, placed.frame.y), ((1920.0 - 300.0) / 2.0, (1080.0 - 200.0) / 2.0), "без рамки — посередине слайда");

    let (err, text) = edit(&other, json!([{ "op": "renameMyShape", "shape": "Красная звезда", "name": "Звезда" }]));
    assert!(!err, "{text}");
    assert!(shapes(&c, json!({ "category": "Мои фигуры" })).contains("Звезда"));
    let (err, text) = edit(&other, json!([{ "op": "deleteMyShape", "shape": "Звезда" }]));
    assert!(!err, "{text}");
    assert!(!shapes(&c, json!({})).contains("Мои фигуры"));
    assert!(objects(&other).iter().any(|o| o.id == placed.id), "вставленная фигура остаётся в документе");
}

#[test]
fn failed_edit_leaves_the_library_alone_and_unknown_names_are_errors() {
    let dir = tempfile::tempdir().unwrap();
    let c = console(dir.path());
    let (err, _) = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "ellipse", "ref": "e" },
        { "op": "saveMyShape", "object": "$e", "name": "Овал" },
        { "op": "update", "object": "нет-такого", "opacity": 0.5 },
    ]));
    assert!(err, "правка с ошибкой не проходит");
    assert!(!shapes(&c, json!({})).contains("Мои фигуры"), "и библиотека не меняется");
    let (err, text) = edit(&c, json!([{ "op": "addMyShape", "slide": 1, "shape": "Нет такой" }]));
    assert!(err && text.contains("Нет такой"), "{text}");
    let (err, _) = edit(&c, json!([{ "op": "deleteMyShape", "shape": "Нет такой" }]));
    assert!(err);
    let (err, text) = edit(&c, json!([{ "op": "addText", "slide": 1, "text": "Текст", "ref": "t" }, { "op": "saveMyShape", "object": "$t" }]));
    assert!(err && text.contains("shape"), "только фигуры: {text}");
}

#[test]
fn library_changes_are_checked_with_the_whole_batch_before_anything_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let c = console(dir.path());
    let (err, text) = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "star", "ref": "a" },
        { "op": "saveMyShape", "object": "$a", "name": "Первая" },
        { "op": "saveMyShape", "object": "$a", "name": "Вторая" },
    ]));
    assert!(!err, "{text}");
    let count = objects(&c).len();

    // Переименовать и удалить одну фигуру в одном пакете — можно.
    let (err, text) = edit(&c, json!([
        { "op": "renameMyShape", "shape": "Первая", "name": "Новое" },
        { "op": "deleteMyShape", "shape": "Новое" },
    ]));
    assert!(!err, "{text}");
    assert!(!shapes(&c, json!({ "category": "Мои фигуры" })).contains("Новое"));

    // Удалить и затем переименовать ту же — ошибка до записи: ни библиотека, ни документ не меняются.
    let (err, text) = edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "ellipse" },
        { "op": "deleteMyShape", "shape": "Вторая" },
        { "op": "renameMyShape", "shape": "Вторая", "name": "Третья" },
    ]));
    assert!(err && text.contains("Вторая"), "{text}");
    assert!(shapes(&c, json!({ "category": "Мои фигуры" })).contains("Вторая"), "удаление не записано");
    assert_eq!(objects(&c).len(), count, "документ не изменился");

    // Слишком длинное имя — тоже на этапе плана.
    let long = "я".repeat(mk_core::user_shapes::MAX_SHAPE_NAME_CHARS + 1);
    let (err, _) = edit(&c, json!([
        { "op": "deleteMyShape", "shape": "Вторая" },
        { "op": "saveMyShape", "object": objects(&c)[0].id.0.clone(), "name": long },
    ]));
    assert!(err);
    assert!(shapes(&c, json!({ "category": "Мои фигуры" })).contains("Вторая"), "удаление из упавшего пакета не записано");
}
