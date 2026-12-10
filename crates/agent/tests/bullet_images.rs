//! «Пункты‑картинки» Keynote у агента: картинка галереи, своя картинка из файла, 80 % по умолчанию, чтение.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Bullet, BulletPicture, ObjectContent, TextContent};
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

fn text(c: &Console, name: &str) -> TextContent {
    let d = c.workspace().documents().last().unwrap().id.clone();
    let s = c.workspace().read(&d, |s| s.presentation().slides[0].clone()).unwrap();
    let o = s.objects.iter().find(|o| o.name.as_deref() == Some(name)).unwrap();
    let ObjectContent::Text(t) = &o.content else { panic!() };
    t.text.clone()
}

#[test]
fn gallery_and_custom_image_bullets() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Значок.png");
    image::RgbaImage::from_pixel(12, 12, image::Rgba([0, 128, 255, 255])).save(&file).unwrap();
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addText", "slide": 1, "name": "Галерея", "frame": [100, 100, 800, 200], "text": "Один", "style": { "bullet": "image" } },
            { "op": "addText", "slide": 1, "name": "Кольцо", "frame": [100, 300, 800, 200], "text": "Два", "style": { "bullet": "image:ring", "bulletSize": 40 } },
            { "op": "addText", "slide": 1, "name": "Своя", "frame": [100, 500, 800, 200],
              "text": [{ "text": "Три", "style": { "bulletImage": file.to_str().unwrap() } }] }
        ]}),
    );
    let g = text(&c, "Галерея").paragraph_style;
    assert_eq!(g.bullet, Some(Bullet::Image { picture: BulletPicture::Square }), "первая картинка галереи");
    assert_eq!(g.bullet_size, Some(0.8), "как у Keynote: 80 %");
    let r = text(&c, "Кольцо").paragraph_style;
    assert_eq!((r.bullet, r.bullet_size), (Some(Bullet::Image { picture: BulletPicture::Ring }), Some(0.4)));
    let own = text(&c, "Своя").body.paragraphs[0].style.clone();
    let Some(Bullet::Image { picture: BulletPicture::Custom { media } }) = own.bullet else { panic!("{:?}", own.bullet) };
    let d = c.workspace().documents().last().unwrap().id.clone();
    assert!(c.workspace().read(&d, |s| s.document().media.get(&media).is_some()).unwrap(), "картинка в документе");

    let out = call(&c, "read", json!({ "detail": "style" }));
    assert!(out.contains("image:ring") && out.contains(&format!("image media:{}", media.0)), "{out}");

    // Картинка из медиатеки по id — та же; несуществующий id — ошибка, а не пустой пункт.
    let by_id = format!("image:media:{}", media.0);
    call(&c, "edit", json!({ "ops": [{ "op": "addText", "slide": 1, "name": "По id", "frame": [100, 700, 800, 200], "text": "Четыре", "style": { "bullet": by_id } }] }));
    assert_eq!(text(&c, "По id").paragraph_style.bullet, Some(Bullet::Image { picture: BulletPicture::Custom { media: media.clone() } }));
    let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addText", "slide": 1, "frame": [0, 0, 100, 100], "text": "x", "style": { "bullet": "image:media:нет-такой" } }] })));
    assert!(out.is_error && out.text().contains("нет-такой"), "{}", out.text());
}

#[test]
fn bad_gallery_name_is_an_error_with_the_choices() {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addText", "slide": 1, "frame": [0, 0, 100, 100], "text": "x", "style": { "bullet": "image:star" } }] })));
    assert!(out.is_error && out.text().contains("image:ring"), "{}", out.text());
    let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "addText", "slide": 1, "frame": [0, 0, 100, 100], "text": "x", "style": { "bullet": "•", "bulletImage": "/нет.png" } }] })));
    assert!(out.is_error, "bullet и bulletImage вместе — ошибка");
}
