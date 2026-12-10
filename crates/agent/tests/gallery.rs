//! «Галерея изображений» для агента: вставка, кадры, видимый кадр, подписи и описания, как в Keynote 14.5.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{gallery_caption_placeholder, GalleryObject, ObjectContent, SlideObject};
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new(tool, args));
    (out.is_error, out.text())
}

fn ok(c: &Console, ops: Value) -> String {
    let (err, text) = call(c, "edit", json!({ "ops": ops }));
    assert!(!err, "edit вернул ошибку: {text}");
    text
}

fn gallery_object(c: &Console) -> SlideObject {
    let d = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&d, |s| s.presentation().slides[0].objects.iter().find(|o| matches!(o.content, ObjectContent::Gallery(_))).cloned())
        .unwrap()
        .expect("галерея на слайде")
}

/// Id галереи: ref живёт только внутри одного edit.
fn gid(c: &Console) -> String {
    gallery_object(c).id.0
}

fn gallery(c: &Console) -> GalleryObject {
    match gallery_object(c).content {
        ObjectContent::Gallery(g) => g,
        _ => unreachable!(),
    }
}

fn setup() -> (Console, tempfile::TempDir, [String; 3]) {
    let dir = tempfile::tempdir().unwrap();
    let paths = [("Море.png", [0, 0, 255]), ("Лес.png", [0, 255, 0]), ("Закат.png", [255, 0, 0])].map(|(name, rgb)| {
        let p = dir.path().join(name);
        image::RgbImage::from_pixel(40, 20, image::Rgb(rgb)).save(&p).unwrap();
        p.to_str().unwrap().to_string()
    });
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    (c, dir, paths)
}

#[test]
fn пустая_галерея_встаёт_как_у_keynote_с_подписью() {
    let (c, _dir, _) = setup();
    ok(&c, json!([{ "op": "addGallery", "slide": 1, "ref": "g" }]));
    let o = gallery_object(&c);
    // Keynote 14.5 на слайде 1920×1080: рамка 1731×609 по центру по горизонтали, «Подпись» включена.
    assert!((o.frame.width - 1731.0).abs() < 1.0 && (o.frame.height - 609.0).abs() < 1.0, "{:?}", o.frame);
    assert!((o.frame.x + o.frame.width / 2.0 - 960.0).abs() < 1.0, "{:?}", o.frame);
    // Подпись — нетронутая заготовка: «Подпись» видна только в редакторе.
    assert_eq!(o.caption, Some(gallery_caption_placeholder()));
    assert!(o.title.is_none());
    let g = gallery(&c);
    assert!(g.images.is_empty() && g.caption_per_image);
}

#[test]
fn кадры_добавляются_листаются_убираются_и_переставляются() {
    let (c, _dir, [sea, forest, sunset]) = setup();
    ok(
        &c,
        json!([{ "op": "addGallery", "slide": 1, "images": [sea, { "path": forest, "description": "Сосны у реки", "caption": "Лес утром" }], "ref": "g" }]),
    );
    let g = gallery(&c);
    assert_eq!(g.images.len(), 2);
    assert_eq!(g.images[0].file_name.as_deref(), Some("Море.png"));
    assert_eq!(g.images[1].description, "Сосны у реки");
    assert_eq!(g.images[1].caption.as_ref().map(|t| t.body.text()), Some("Лес утром".to_string()), "подпись невидимого кадра ждёт в нём");
    assert_eq!(g.current, 0, "после вставки виден первый кадр");

    // Как вставка в выделенную галерею в Keynote: новый кадр в конец и становится видимым.
    ok(&c, json!([{ "op": "update", "object": gid(&c), "slide": 1, "addImages": [sunset] }]));
    let g = gallery(&c);
    assert_eq!(g.images.len(), 3);
    assert_eq!(g.current, 2);

    ok(&c, json!([{ "op": "update", "object": gid(&c), "slide": 1, "current": 2 }]));
    assert_eq!(gallery(&c).current, 1, "current в агенте считается с 1");

    ok(&c, json!([{ "op": "update", "object": gid(&c), "slide": 1, "moveImage": [3, 1] }]));
    let names: Vec<_> = gallery(&c).images.iter().map(|i| i.file_name.clone().unwrap()).collect();
    assert_eq!(names, ["Закат.png", "Море.png", "Лес.png"]);
    assert_eq!(gallery(&c).current, 2, "видимым остаётся тот же кадр на новом месте");

    ok(&c, json!([{ "op": "update", "object": gid(&c), "slide": 1, "removeImage": 3 }]));
    let g = gallery(&c);
    assert_eq!(g.images.len(), 2);
    assert_eq!(g.current, 1, "убрали видимый последний — виден новый последний");

    let (err, text) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": gid(&c), "slide": 1, "current": 9 }] }));
    assert!(err && text.contains("current"), "{text}");
}

#[test]
fn подпись_своя_у_кадра_или_общая_и_описание_кадра() {
    let (c, _dir, [sea, forest, _]) = setup();
    ok(&c, json!([{ "op": "addGallery", "slide": 1, "images": [sea, forest], "ref": "g" }]));
    // Виден кадр 1: его подпись — подпись объекта; у кадра 2 своя ждёт в нём.
    ok(
        &c,
        json!([{ "op": "update", "object": gid(&c), "slide": 1, "imageCaption": { "image": 2, "text": "Лес" }, "imageDescription": { "image": 1, "text": "Синее море" } }]),
    );
    ok(&c, json!([{ "op": "update", "object": gid(&c), "slide": 1, "imageCaption": { "image": 1, "text": "Море" } }]));
    let o = gallery_object(&c);
    assert_eq!(o.caption.as_ref().map(|t| t.body.text()), Some("Море".to_string()));
    assert_eq!(gallery(&c).images[0].description, "Синее море");

    ok(&c, json!([{ "op": "update", "object": gid(&c), "slide": 1, "current": 2 }]));
    assert_eq!(gallery_object(&c).caption.as_ref().map(|t| t.body.text()), Some("Лес".to_string()), "видна подпись кадра 2");

    ok(&c, json!([{ "op": "update", "object": gid(&c), "slide": 1, "captionPerImage": false, "caption": "Отпуск" }]));
    assert!(!gallery(&c).caption_per_image);
    ok(&c, json!([{ "op": "update", "object": gid(&c), "slide": 1, "current": 1 }]));
    assert_eq!(gallery_object(&c).caption.as_ref().map(|t| t.body.text()), Some("Отпуск".to_string()), "единая подпись не меняется");

    // Сводка и поиск видят кадры, подписи и описания.
    let (_, summary) = call(&c, "read", json!({ "slides": [1] }));
    assert!(summary.contains("gallery") && summary.contains("2 images") && summary.contains("Синее море") && summary.contains("Лес"), "{summary}");
    let (err, found) = call(&c, "find", json!({ "query": "Синее море", "where": "alt" }));
    assert!(!err && found.contains("Синее море"), "{found}");
}

#[test]
fn эффект_смены_кадра_задаётся_и_читается_через_агента() {
    use mk_model::{GalleryDirection, GalleryTransition};
    let (c, _dir, [sea, forest, _]) = setup();
    ok(&c, json!([{ "op": "addGallery", "slide": 1, "images": [sea, forest], "transition": { "type": "fadeAndMove", "durationMs": 750, "direction": "right", "travelDistance": 60 } }]));
    assert_eq!(
        gallery(&c).transition,
        GalleryTransition::FadeAndMove { duration_ms: 750, direction: GalleryDirection::Right, travel_distance: 60.0 }
    );
    let (_, summary) = call(&c, "read", json!({ "slides": [1] }));
    assert!(summary.contains("transition fadeAndMove 750ms right 60%"), "{summary}");

    ok(&c, json!([{ "op": "update", "object": gid(&c), "slide": 1, "transition": { "type": "moveIn", "durationMs": 600, "direction": "left" } }]));
    assert_eq!(gallery(&c).transition, GalleryTransition::MoveIn { duration_ms: 600, direction: GalleryDirection::Left });
    let (_, summary) = call(&c, "read", json!({ "slides": [1] }));
    assert!(summary.contains("transition moveIn 600ms left"), "{summary}");

    ok(&c, json!([{ "op": "update", "object": gid(&c), "slide": 1, "transition": "dissolve" }]));
    assert_eq!(gallery(&c).transition, GalleryTransition::Dissolve { duration_ms: 500 });

    ok(&c, json!([{ "op": "update", "object": gid(&c), "slide": 1, "transition": "none" }]));
    assert_eq!(gallery(&c).transition, GalleryTransition::None);
    let (_, summary) = call(&c, "read", json!({ "slides": [1] }));
    assert!(summary.contains("transition none"), "{summary}");

    ok(&c, json!([{ "op": "update", "object": gid(&c), "slide": 1, "transition": null }]));
    assert_eq!(gallery(&c).transition, GalleryTransition::Appear, "null сбрасывает эффект смены к умолчательному Появлению");
    let (_, summary) = call(&c, "read", json!({ "slides": [1] }));
    assert!(!summary.contains("transition "), "по умолчанию Появление не шумит в read: {summary}");

    // Некорректные значения отклоняются с понятной ошибкой.
    let (err, msg) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": gid(&c), "slide": 1, "transition": { "type": "fadeAndMove", "travelDistance": 150 } }] }));
    assert!(err && msg.contains("travelDistance"), "{msg}");
    let (err, msg) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": gid(&c), "slide": 1, "transition": { "type": "moveIn", "direction": "up" } }] }));
    assert!(err && msg.contains("direction"), "{msg}");
    let (err, msg) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": gid(&c), "slide": 1, "transition": { "type": "dissolve", "durationMs": 50 } }] }));
    assert!(err && msg.contains("durationMs"), "{msg}");
}

#[test]
fn агент_синхронизирует_отдельные_сборки_кадров_галереи() {
    use mk_model::BuildPhase;
    let (c, _dir, [sea, forest, sky]) = setup();
    ok(&c, json!([{ "op": "addGallery", "slide": 1, "images": [sea, forest, sky], "transition": "dissolve" }]));
    let gal_id = gallery_object(&c).id;
    let builds = || {
        let d = c.workspace().documents().last().unwrap().id.clone();
        c.workspace()
            .read(&d, |s| {
                s.presentation()
                    .slides[0]
                    .builds
                    .iter()
                    .filter(|b| b.object == gal_id && b.phase == BuildPhase::Action)
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap()
    };
    assert_eq!(builds().len(), 2, "3 кадра -> 2 отдельные Action-сборки");

    // Удаление одного кадра уменьшает число сборок до 1.
    ok(&c, json!([{ "op": "update", "object": gal_id.0, "slide": 1, "removeImage": 3 }]));
    assert_eq!(builds().len(), 1);

    // Эффект «none» очищает сборки галереи.
    ok(&c, json!([{ "op": "update", "object": gal_id.0, "slide": 1, "transition": "none" }]));
    assert_eq!(builds().len(), 0);
}
