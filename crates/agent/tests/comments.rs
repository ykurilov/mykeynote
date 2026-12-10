//! Агент оставляет, правит и удаляет комментарии к слайду, видит их в read и прячет через setView.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::SlideComment;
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

fn comments(c: &Console) -> Vec<SlideComment> {
    let doc = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&doc, |s| s.presentation().slides[0].comments.clone()).unwrap()
}

fn edit(c: &Console, ops: Value) -> (bool, String) {
    call(c, "edit", json!({ "ops": ops }))
}

#[test]
fn agent_adds_edits_and_deletes_a_comment() {
    let c = console();
    let (err, out) = edit(&c, json!([{ "op": "addComment", "slide": 1, "text": "Проверить цифры", "object": "title" }]));
    assert!(!err, "{out}");
    let list = comments(&c);
    assert_eq!(list.len(), 1);
    let first = list[0].clone();
    assert_eq!(first.text, "Проверить цифры");
    assert!(first.object.is_some(), "комментарий привязан к заголовку");
    assert_eq!(first.author, "Агент");
    assert!(first.created.ends_with('Z'), "время в UTC: {}", first.created);

    let (_, outline) = call(&c, "read", json!({ "slides": [1] }));
    assert!(outline.contains(first.id.as_str()) && outline.contains("Проверить цифры"), "{outline}");

    let (err, out) = edit(&c, json!([{ "op": "updateComment", "comment": first.id.as_str(), "text": "Цифры верны" }]));
    assert!(!err, "{out}");
    assert_eq!(comments(&c)[0].text, "Цифры верны");

    let (err, out) = edit(&c, json!([{ "op": "deleteComment", "comment": first.id.as_str() }]));
    assert!(!err, "{out}");
    assert!(comments(&c).is_empty());
}

#[test]
fn comment_on_slide_point_and_errors() {
    let c = console();
    let (err, out) = edit(&c, json!([{ "op": "addComment", "slide": 1, "text": "Здесь", "at": [300, 400] }]));
    assert!(!err, "{out}");
    let k = &comments(&c)[0];
    assert_eq!((k.x, k.y, k.object.is_none()), (300.0, 400.0, true));
    let (err, out) = edit(&c, json!([{ "op": "addComment", "slide": 1, "text": "Посередине" }]));
    assert!(!err, "{out}");
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let size = c.workspace().read(&doc, |s| s.presentation().slide_size).unwrap();
    let k = &comments(&c)[1];
    assert_eq!((k.x, k.y), (size.width / 2.0, size.height / 2.0), "без точки — середина слайда, как у Keynote");

    assert!(edit(&c, json!([{ "op": "addComment", "slide": 1, "text": "" }])).0, "пустой текст — ошибка");
    assert!(edit(&c, json!([{ "op": "updateComment", "comment": "c_none", "text": "x" }])).0);
    assert!(edit(&c, json!([{ "op": "deleteComment", "comment": "c_none" }])).0);
}

#[test]
fn set_view_hides_comments() {
    let c = console();
    let (err, out) = edit(&c, json!([{ "op": "setView", "commentsHidden": true }]));
    assert!(!err, "{out}");
    let doc = c.workspace().documents().last().unwrap().id.clone();
    assert!(c.workspace().read(&doc, |s| s.presentation().view.comments_hidden).unwrap());
}

#[test]
fn set_author_color_paints_the_authors_stickies_and_undoes_in_one_step() {
    let c = console();
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let colors = |c: &Console| c.workspace().read(&doc, |s| s.presentation().comment_colors.clone()).unwrap();
    let (err, out) = edit(&c, json!([{ "op": "setAuthorColor", "color": "blueGray", "author": "Анна" }, { "op": "setAuthorColor", "color": "green" }]));
    assert!(!err, "{out}");
    let of = |c: &Console, a: &str| colors(c).iter().find(|k| k.author == a).map(|k| k.color);
    assert_eq!(of(&c, "Анна"), Some(mk_model::CommentColor::BlueGray));
    assert_eq!(of(&c, "Агент"), Some(mk_model::CommentColor::Green), "без author — цвет агента");
    let (_, read) = call(&c, "read", json!({}));
    assert!(read.contains("comment colors:") && read.contains("blueGray"), "{read}");
    edit(&c, json!([{ "op": "setAuthorColor", "color": "yellow", "author": "Анна" }]));
    assert_eq!(of(&c, "Анна"), None, "жёлтый — исходный, в документ не пишется");
    assert!(edit(&c, json!([{ "op": "setAuthorColor", "color": "golden" }])).0, "неизвестный цвет — ошибка");
}
