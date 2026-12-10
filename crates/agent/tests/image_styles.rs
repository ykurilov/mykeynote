//! Свои «Стили изображений» у агента: сохранить стиль картинки, применить, удалить.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Color, ObjectContent, SlideObject};
use mk_render::FontLibrary;

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    let out = c.call(&ToolCall::new("new_document", json!({})));
    assert!(!out.is_error, "{}", out.text());
    c
}

fn edit(c: &Console, ops: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new("edit", json!({ "ops": ops })));
    (out.is_error, out.text())
}

fn read(c: &Console) -> String {
    c.call(&ToolCall::new("read", json!({ "slides": [1] }))).text()
}

fn objects(c: &Console) -> Vec<SlideObject> {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().slides[0].objects.clone()).unwrap()
}

#[test]
fn own_image_style_is_saved_from_a_picture_applied_and_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("a.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 200, 10, 255])).save(&png).unwrap();
    let path = png.to_str().unwrap();
    let c = console();
    let (err, text) = edit(&c, json!([
        { "op": "addImage", "slide": 1, "path": path, "frame": [0, 0, 200, 100], "ref": "a" },
        { "op": "addImage", "slide": 1, "path": path, "frame": [300, 0, 200, 100], "ref": "b" },
        { "op": "update", "object": "$a", "stroke": { "color": "#ff0000", "width": 7 }, "shadow": { "color": "#00000080", "x": 0, "y": 5, "blur": 9 } },
        { "op": "addImageStyle", "object": "$a" },
    ]));
    assert!(!err, "{text}");
    assert!(read(&c).contains("images 6 Keynote + 1 own"), "{}", read(&c));

    let b = objects(&c).last().unwrap().id.to_string();
    let (err, text) = edit(&c, json!([{ "op": "update", "object": b, "preset": 7 }]));
    assert!(!err, "{text}");
    let o = objects(&c).last().unwrap().clone();
    let ObjectContent::Image(img) = &o.content else { panic!("картинка") };
    assert_eq!(img.stroke.as_ref().map(|s| (s.color, s.width)), Some((Color::rgb(255, 0, 0), 7.0)));
    assert_eq!(o.shadow.as_ref().map(|s| s.blur), Some(9.0));

    let (err, text) = edit(&c, json!([{ "op": "update", "object": b, "preset": 6 }]));
    assert!(!err, "стили Keynote тоже применяются к картинке: {text}");
    let o = objects(&c).last().unwrap().clone();
    let ObjectContent::Image(img) = &o.content else { panic!() };
    assert_eq!(img.stroke.as_ref().map(|s| s.width), Some(12.0), "«Современная рамка»");

    let (err, text) = edit(&c, json!([{ "op": "deleteImageStyle", "preset": 3 }]));
    assert!(err && text.contains("7"), "стили Keynote не удаляются: {text}");
    let (err, text) = edit(&c, json!([{ "op": "deleteImageStyle", "preset": 7 }]));
    assert!(!err, "{text}");
    assert!(read(&c).contains("images 6 Keynote\n"), "{}", read(&c));

    let (err, text) = edit(&c, json!([{ "op": "addImageStyle", "object": b, "slide": 1 }, { "op": "addImageStyle", "object": "missing" }]));
    assert!(err, "чужой объект — ошибка: {text}");
}

fn own_image_styles(c: &Console) -> Vec<mk_model::ObjectStyle> {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&d, |s| s.presentation().theme.image_styles.clone()).unwrap()
}

#[test]
fn own_image_style_is_redefined_in_place_from_a_picture() {
    // Keynote «Вновь определить стиль из выбранного»: стиль на месте берёт вид картинки, номера не съезжают.
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("a.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 200, 10, 255])).save(&png).unwrap();
    let path = png.to_str().unwrap();
    let c = console();
    let (err, text) = edit(&c, json!([
        { "op": "addImage", "slide": 1, "path": path, "frame": [0, 0, 200, 100], "ref": "a" },
        { "op": "addImage", "slide": 1, "path": path, "frame": [300, 0, 200, 100], "ref": "b" },
        { "op": "update", "object": "$a", "stroke": { "color": "#ff0000", "width": 7 } },
        { "op": "addImageStyle", "object": "$a" },
        { "op": "addImageStyle", "object": "$b" },
        { "op": "update", "object": "$b", "stroke": { "color": "#0000ff", "width": 3 } },
        { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 300, 50, 50], "ref": "r" },
    ]));
    assert!(!err, "{text}");
    let before = own_image_styles(&c);
    let b = objects(&c).into_iter().filter(|o| matches!(o.content, ObjectContent::Image(_))).nth(1).unwrap();
    let (err, text) = edit(&c, json!([{ "op": "updateImageStyle", "preset": 7, "object": b.id.to_string() }]));
    assert!(!err, "{text}");
    let after = own_image_styles(&c);
    assert_eq!(after, vec![b.image_style().unwrap(), before[1].clone()], "седьмой — вид картинки b, восьмой на месте");

    c.call(&ToolCall::new("undo", json!({})));
    assert_eq!(own_image_styles(&c), before, "один шаг отмены");

    let (err, text) = edit(&c, json!([{ "op": "updateImageStyle", "preset": 3, "object": b.id.to_string() }]));
    assert!(err && text.contains("7"), "стили Keynote не переопределяются: {text}");
    let r = objects(&c).last().unwrap().id.to_string();
    let (err, text) = edit(&c, json!([{ "op": "updateImageStyle", "preset": 7, "object": r }]));
    assert!(err && text.contains("image"), "у фигуры стиля картинки нет: {text}");
}
