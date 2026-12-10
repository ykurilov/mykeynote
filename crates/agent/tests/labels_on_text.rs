//! «Заголовок» и «Подпись» у заголовка и основного текста слайда: в Keynote 14 подписи
//! у текста стоят по центру, у фигуры — по левому краю (замеры k10, k11, s55).
use std::sync::Arc;

use serde_json::json;

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{PlaceholderKind, SlideObject, TextAlign};
use mk_render::FontLibrary;

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    let out = c.call(&ToolCall::new("new_document", json!({})));
    assert!(!out.is_error, "{}", out.text());
    c
}

fn objects(c: &Console) -> Vec<SlideObject> {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().slides[0].objects.clone()).unwrap()
}

#[test]
fn labels_of_slide_title_are_centred_and_of_shape_left() {
    let c = console();
    let out = c.call(&ToolCall::new(
        "edit",
        json!({ "ops": [
            { "op": "update", "slide": 1, "object": "title", "title": true, "caption": true },
            { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 200, 200], "ref": "r" },
            { "op": "update", "object": "$r", "caption": true },
        ] }),
    ));
    assert!(!out.is_error, "{}", out.text());
    let all = objects(&c);
    let title = all.iter().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap();
    assert_eq!(title.title.as_ref().unwrap().text.paragraph_style.align, Some(TextAlign::Center));
    assert_eq!(title.caption.as_ref().unwrap().paragraph_style.align, Some(TextAlign::Center));
    let shape = all.iter().find(|o| o.placeholder.is_none() && o.caption.is_some()).unwrap();
    assert_eq!(shape.caption.as_ref().unwrap().paragraph_style.align, Some(TextAlign::Left));
}
