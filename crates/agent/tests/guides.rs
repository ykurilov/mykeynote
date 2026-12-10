//! Агент ставит, двигает и убирает свои направляющие слайда и макета, как человек
//! в Keynote, и видит их в read. Вся правка — один шаг отмены.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{GuideAxis, SlideGuide};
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

fn edit(c: &Console, ops: Value) -> (bool, String) {
    call(c, "edit", json!({ "ops": ops }))
}

fn guides(c: &Console) -> Vec<SlideGuide> {
    let doc = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&doc, |s| s.presentation().slides[0].guides.clone()).unwrap()
}

fn h(position: f64) -> SlideGuide {
    SlideGuide { axis: GuideAxis::Horizontal, position }
}

fn v(position: f64) -> SlideGuide {
    SlideGuide { axis: GuideAxis::Vertical, position }
}

#[test]
fn agent_adds_moves_removes_and_clears_guides() {
    let c = console();
    let (err, out) = edit(&c, json!([
        { "op": "addGuide", "slide": 1, "axis": "horizontal", "position": 281 },
        { "op": "addGuide", "slide": 1, "axis": "vertical", "position": 483.5 }
    ]));
    assert!(!err, "{out}");
    assert_eq!(guides(&c), vec![h(281.0), v(483.5)]);

    let (_, outline) = call(&c, "read", json!({ "slides": [1] }));
    assert!(outline.contains("guides: h281 v483.5"), "{outline}");

    let (err, out) = edit(&c, json!([{ "op": "moveGuide", "slide": 1, "guide": 2, "position": 960 }]));
    assert!(!err, "{out}");
    assert_eq!(guides(&c), vec![h(281.0), v(960.0)]);

    let (err, out) = edit(&c, json!([{ "op": "removeGuide", "slide": 1, "guide": 1 }]));
    assert!(!err, "{out}");
    assert_eq!(guides(&c), vec![v(960.0)]);

    let (err, out) = edit(&c, json!([{ "op": "clearGuides", "slide": 1 }]));
    assert!(!err, "{out}");
    assert!(guides(&c).is_empty());
}

#[test]
fn guide_edit_is_one_undo_step() {
    let c = console();
    edit(&c, json!([{ "op": "addGuide", "slide": 1, "axis": "vertical", "position": 100 }, { "op": "addGuide", "slide": 1, "axis": "vertical", "position": 200 }]));
    assert_eq!(guides(&c).len(), 2);
    let (err, out) = call(&c, "undo", json!({}));
    assert!(!err, "{out}");
    assert!(guides(&c).is_empty());
}

#[test]
fn guide_errors_say_what_is_wrong() {
    let c = console();
    let (err, out) = edit(&c, json!([{ "op": "addGuide", "slide": 1, "axis": "diagonal", "position": 10 }]));
    assert!(err && out.contains("horizontal"), "{out}");
    let (err, out) = edit(&c, json!([{ "op": "addGuide", "slide": 1, "axis": "vertical" }]));
    assert!(err && out.contains("position"), "{out}");
    let (err, out) = edit(&c, json!([{ "op": "moveGuide", "slide": 1, "guide": 1, "position": 10 }]));
    assert!(err && out.contains("guide"), "на слайде нет направляющих: {out}");
    let (err, out) = edit(&c, json!([{ "op": "removeGuide", "slide": 1, "guide": 0 }]));
    assert!(err, "{out}");
}

#[test]
fn layout_guides_through_layout_surface() {
    let c = console();
    let (err, out) = edit(&c, json!([{ "op": "addGuide", "slide": "layout:blank", "axis": "vertical", "position": 960 }]));
    assert!(!err, "{out}");
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let layout = c.workspace().read(&doc, |s| s.presentation().theme.layout(&"blank".into()).unwrap().guides.clone()).unwrap();
    assert_eq!(layout, vec![v(960.0)]);
    assert!(guides(&c).is_empty());
}

#[test]
fn set_view_hides_guides_and_shows_layout_guides_as_in_the_view_menu() {
    // «Вид › Направляющие › Скрыть направляющие» и «Показать направляющие на макете слайда» (Keynote 14.5, k100).
    let c = console();
    let (err, out) = edit(&c, json!([{ "op": "setView", "guidesHidden": true, "layoutGuidesShown": true }]));
    assert!(!err, "{out}");
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let view = c.workspace().read(&doc, |s| s.presentation().view.clone()).unwrap();
    assert!(view.guides_hidden && view.layout_guides_shown);
    let (_, read) = call(&c, "read", json!({}));
    assert!(read.contains("guides hidden") && read.contains("layout guides shown"), "{read}");
    let (err, out) = edit(&c, json!([{ "op": "setView", "guidesHidden": false }]));
    assert!(!err, "{out}");
    let view = c.workspace().read(&doc, |s| s.presentation().view.clone()).unwrap();
    assert!(!view.guides_hidden && view.layout_guides_shown);
}
