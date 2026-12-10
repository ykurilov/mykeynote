//! Вкладка «Изображение» для агента: замена файла, регулировки, «Улучшить», Мгновенная альфа.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{ImageObject, ObjectContent};
use mk_render::FontLibrary;

fn console() -> Console {
    Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()))
}

fn call(c: &Console, tool: &str, args: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new(tool, args));
    (out.is_error, out.text())
}

fn ok(c: &Console, ops: Value) -> String {
    let (err, text) = call(c, "edit", json!({ "ops": ops }));
    assert!(!err, "edit вернул ошибку: {text}");
    text
}

fn image(c: &Console) -> ImageObject {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&d, |s| {
            s.presentation().slides[0].objects.iter().find_map(|o| match &o.content {
                ObjectContent::Image(i) => Some(i.clone()),
                _ => None,
            })
        })
        .unwrap()
        .expect("картинка на слайде")
}

fn setup() -> (Console, tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("Фото.png");
    let mut flat = image::RgbaImage::new(20, 10);
    for (x, _, p) in flat.enumerate_pixels_mut() {
        let v = 100 + x as u8 * 2;
        *p = image::Rgba([v, v, v, 255]);
    }
    flat.save(&a).unwrap();
    let b = dir.path().join("b.png");
    image::RgbaImage::from_pixel(10, 20, image::Rgba([0, 0, 255, 255])).save(&b).unwrap();
    let c = console();
    call(&c, "new_document", json!({}));
    ok(&c, json!([{ "op": "addImage", "slide": 1, "path": a.to_str().unwrap(), "frame": [0, 0, 200, 100], "ref": "i" }]));
    (c, dir, b.to_str().unwrap().to_string())
}

fn img_id(c: &Console) -> String {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&d, |s| s.presentation().slides[0].objects.iter().find(|o| matches!(o.content, ObjectContent::Image(_))).unwrap().id.as_str().to_string())
        .unwrap()
}

#[test]
fn add_image_remembers_the_file_name() {
    let (c, _dir, _) = setup();
    assert_eq!(image(&c).file_name.as_deref(), Some("Фото.png"));
}

#[test]
fn replace_keeps_crop_and_stroke_and_drops_instant_alpha() {
    let (c, _dir, b) = setup();
    let id = img_id(&c);
    ok(&c, json!([{ "op": "update", "object": id, "crop": { "left": 0.1 }, "stroke": "#ff0000", "instantAlpha": [{ "x": 0.5, "y": 0.5 }], "adjustments": { "exposure": 0.3 } }]));
    let before = image(&c);
    assert_eq!(before.alpha_cuts.len(), 1);
    assert_eq!(before.alpha_cuts[0].tolerance, 0.15, "допуск по умолчанию");
    ok(&c, json!([{ "op": "update", "object": id, "image": b }]));
    let after = image(&c);
    assert_ne!(after.media, before.media);
    assert_eq!(after.file_name.as_deref(), Some("b.png"));
    assert_eq!((after.crop, after.stroke), (before.crop, before.stroke), "маска и обводка остались");
    assert_eq!(after.adjustments, before.adjustments);
    assert!(after.alpha_cuts.is_empty(), "альфа относилась к прежним цветам");
}

#[test]
fn adjustments_merge_reset_and_check_ranges() {
    let (c, _dir, _) = setup();
    let id = img_id(&c);
    ok(&c, json!([{ "op": "update", "object": id, "adjustments": { "exposure": 0.2, "saturation": -1 } }]));
    ok(&c, json!([{ "op": "update", "object": id, "adjustments": { "tint": 0.5 } }]));
    let a = image(&c).adjustments.unwrap();
    assert_eq!((a.exposure, a.saturation, a.tint), (0.2, -1.0, 0.5), "не названные остаются");
    let (err, text) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "adjustments": { "sharpness": -0.5 } }] }));
    assert!(err && text.contains("sharpness"), "{text}");
    let (err, text) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "adjustments": { "blackLevel": 0.6, "whiteLevel": 0.5 } }] }));
    assert!(err && text.contains("whiteLevel"), "{text}");
    let read = call(&c, "read", json!({})).1;
    assert!(read.contains("adjusted") && read.contains("saturation -1"), "read показывает регулировки: {read}");
    ok(&c, json!([{ "op": "update", "object": id, "adjustments": "none" }]));
    assert_eq!(image(&c).adjustments, None, "«Сбросить изображение»");
}

#[test]
fn enhance_sets_levels_from_the_picture() {
    let (c, _dir, _) = setup();
    let id = img_id(&c);
    ok(&c, json!([{ "op": "update", "object": id, "enhance": true }]));
    let a = image(&c).adjustments.expect("«Улучшить» что-то меняет у блёклой картинки");
    assert!(a.black_level > 0.3 && a.white_level < 0.6, "{a:?}");
}

#[test]
fn image_fields_are_refused_for_other_objects() {
    let (c, _dir, _) = setup();
    ok(&c, json!([{ "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [300, 300, 50, 50], "ref": "r" }]));
    let d = c.workspace().documents().last().unwrap().id.clone();
    let shape = c.workspace().read(&d, |s| s.presentation().slides[0].objects.iter().find(|o| matches!(o.content, ObjectContent::Shape(_))).unwrap().id.as_str().to_string()).unwrap();
    let (err, text) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": shape, "adjustments": { "exposure": 0.1 } }] }));
    assert!(err && text.contains("image"), "{text}");
}

#[test]
fn mask_shape_is_set_and_removed() {
    let (c, _dir, _) = setup();
    let id = img_id(&c);
    ok(&c, json!([{ "op": "update", "object": id, "maskShape": "ellipse" }]));
    assert_eq!(image(&c).mask_shape, Some(mk_model::ShapeGeometry::Ellipse));
    ok(&c, json!([{ "op": "update", "object": id, "maskShape": { "type": "star", "points": 5 } }]));
    assert!(matches!(image(&c).mask_shape, Some(mk_model::ShapeGeometry::Star { points: 5, .. })));
    ok(&c, json!([{ "op": "update", "object": id, "maskShape": "none" }]));
    assert_eq!(image(&c).mask_shape, None);
    let (err, _) = call(&c, "edit", json!({ "ops": [{ "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 10, 10], "ref": "s" }, { "op": "update", "object": "s", "maskShape": "ellipse" }] }));
    assert!(err, "маска по фигуре — только у картинки");
}

#[cfg(target_os = "macos")]
#[test]
fn remove_background_keeps_the_original_for_reset() {
    let avocado = concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/photos/avocado.jpg");
    let c = console();
    call(&c, "new_document", json!({}));
    ok(&c, json!([{ "op": "addImage", "slide": 1, "path": avocado, "frame": [0, 0, 960, 536] }]));
    let id = img_id(&c);
    let before = image(&c).media;

    ok(&c, json!([{ "op": "update", "object": id, "removeBackground": true }]));
    let cut = image(&c);
    assert_ne!(cut.media, before, "вырез — новый файл");
    assert_eq!(cut.original_media.as_ref(), Some(&before), "исходный помнится для «Сбросить фон»");
    let read = call(&c, "read", json!({})).1;
    assert!(read.contains("backgroundRemoved"), "{read}");

    ok(&c, json!([{ "op": "update", "object": id, "removeBackground": false }]));
    let back = image(&c);
    assert_eq!(back.media, before);
    assert_eq!(back.original_media, None);
}

#[test]
fn remove_background_false_without_removed_background_is_harmless_and_replace_forgets_original() {
    let (c, _dir, b) = setup();
    let id = img_id(&c);
    let before = image(&c).media;
    ok(&c, json!([{ "op": "update", "object": id, "removeBackground": false }]));
    assert_eq!(image(&c).media, before);
    let (err, text) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "removeBackground": "yes" }] }));
    assert!(err && text.contains("removeBackground"), "{text}");
    ok(&c, json!([{ "op": "update", "object": id, "image": b }]));
    assert_eq!(image(&c).original_media, None);
}
