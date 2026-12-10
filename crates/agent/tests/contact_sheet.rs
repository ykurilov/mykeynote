//! `snapshot {contactSheet:true}`: все или выбранные слайды одной картинкой —
//! сетка уменьшенных слайдов с номерами.
use std::sync::Arc;

use base64::Engine;
use serde_json::{json, Value};

use mk_agent::{Console, Content, ToolCall};
use mk_core::Workspace;
use mk_render::FontLibrary;

fn console(slides: usize) -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    assert!(!c.call(&ToolCall::new("new_document", json!({}))).is_error);
    let colors = ["#FF0000", "#00AA00", "#0000FF", "#FFAA00", "#AA00AA", "#00AAAA", "#333333"];
    let mut ops = vec![json!({ "op": "setSlide", "slide": 1, "background": colors[0] })];
    for i in 1..slides {
        ops.push(json!({ "op": "addSlide", "background": colors[i % colors.len()] }));
    }
    let out = c.call(&ToolCall::new("edit", json!({ "ops": ops })));
    assert!(!out.is_error, "{}", out.text());
    c
}

fn images(out: &mk_agent::ToolOutput) -> Vec<image::RgbaImage> {
    assert!(!out.is_error, "{}", out.text());
    out.content
        .iter()
        .filter_map(|c| match c {
            Content::Image { data, .. } => Some(image::load_from_memory(&base64::engine::general_purpose::STANDARD.decode(data).unwrap()).unwrap().to_rgba8()),
            _ => None,
        })
        .collect()
}

fn sheet(c: &Console, args: Value) -> image::RgbaImage {
    let mut list = images(&c.call(&ToolCall::new("snapshot", args)));
    assert_eq!(list.len(), 1, "одна картинка на все слайды");
    list.remove(0)
}

/// Есть ли на листе пиксель, близкий к цвету.
fn has(img: &image::RgbaImage, rgb: [u8; 3]) -> bool {
    img.pixels().any(|p| p.0[..3].iter().zip(rgb).all(|(a, b)| a.abs_diff(b) < 12))
}

#[test]
fn all_slides_on_one_image() {
    let c = console(7);
    let img = sheet(&c, json!({ "contactSheet": true, "width": 1200 }));
    assert_eq!(img.width(), 1200);
    for rgb in [[255, 0, 0], [0, 170, 0], [0, 0, 255], [255, 170, 0], [170, 0, 170], [0, 170, 170]] {
        assert!(has(&img, rgb), "на листе есть слайд цвета {rgb:?}");
    }
    assert!(img.height() < img.width(), "семь слайдов сеткой, а не столбиком: {}x{}", img.width(), img.height());
}

#[test]
fn chosen_slides_and_columns() {
    let c = console(4);
    let img = sheet(&c, json!({ "contactSheet": true, "slides": [2, 3], "columns": 1, "width": 600 }));
    assert!(has(&img, [0, 170, 0]) && has(&img, [0, 0, 255]));
    assert!(!has(&img, [255, 0, 0]), "невыбранного слайда нет");
    assert!(img.height() > img.width(), "один столбец — два слайда друг под другом");
}

#[test]
fn sheet_goes_to_a_file() {
    let c = console(3);
    let dir = tempfile::tempdir().unwrap();
    let out = c.call(&ToolCall::new("snapshot", json!({ "contactSheet": true, "path": "sheet.png" })).with_cwd(dir.path()));
    assert!(!out.is_error, "{}", out.text());
    let img = image::open(dir.path().join("sheet.png")).unwrap();
    assert!(img.width() >= 64);
}

#[test]
fn many_slides_fit_one_reply() {
    let c = console(12);
    let img = sheet(&c, json!({ "contactSheet": true }));
    assert!(img.width() > 0, "лист из 12 слайдов приходит в ответе, без лимита отдельных картинок");
}

#[test]
fn sheet_path_must_be_png() {
    let c = console(2);
    let dir = tempfile::tempdir().unwrap();
    let out = c.call(&ToolCall::new("snapshot", json!({ "contactSheet": true, "path": "sheets" })).with_cwd(dir.path()));
    assert!(out.is_error && out.text().contains(".png"), "{}", out.text());
    assert!(std::fs::read_dir(dir.path()).unwrap().next().is_none(), "ничего не записано");
}

#[test]
fn too_big_sheet_is_refused_before_rendering() {
    let c = console(13);
    let out = c.call(&ToolCall::new("snapshot", json!({ "contactSheet": true, "columns": 1, "width": 3840 })));
    assert!(out.is_error && out.text().contains("megapixels"), "{}", out.text());
}

#[test]
fn skipped_slides_are_marked() {
    let c = console(3);
    assert!(!c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "setSlide", "slide": 2, "skipped": true }] }))).is_error);
    let out = c.call(&ToolCall::new("snapshot", json!({ "contactSheet": true, "width": 900 })));
    assert!(out.text().contains("skipped") && out.text().contains(": 2"), "{}", out.text());
    let img = images(&out).remove(0);
    assert!(has(&img, [220, 0, 0]), "красная черта по номеру пропущенного");
    assert!(!has(&img, [0, 170, 0]), "пропущенный слайд бледный");
    assert!(has(&img, [255, 0, 0]) && has(&img, [0, 0, 255]), "остальные — в своём цвете");
}

#[test]
fn big_sheet_in_a_reply_needs_a_path() {
    // 6 слайдов столбцом шириной 3840: ~3840x13000 — больше 16 Мпикс, меньше 100.
    let c = console(6);
    let out = c.call(&ToolCall::new("snapshot", json!({ "contactSheet": true, "columns": 1, "width": 3840 })));
    assert!(out.is_error && out.text().contains("path"), "{}", out.text());
    let dir = tempfile::tempdir().unwrap();
    let out = c.call(&ToolCall::new("snapshot", json!({ "contactSheet": true, "columns": 1, "width": 3840, "path": "big.png" })).with_cwd(dir.path()));
    assert!(!out.is_error, "в файл — можно: {}", out.text());
    assert!(image::open(dir.path().join("big.png")).unwrap().height() > 10_000);
}

fn sheet_text(c: &Console, args: Value) -> String {
    let out = c.call(&ToolCall::new("snapshot", args));
    assert!(!out.is_error, "{}", out.text());
    assert_eq!(images(&out).len(), 1);
    out.text()
}

#[test]
fn long_deck_comes_in_sheets_of_twenty_with_the_next_range() {
    let c = console(45);
    let first = sheet_text(&c, json!({ "contactSheet": true }));
    assert!(first.contains("slides 1-20 of 45"), "{first}");
    assert!(first.contains("next: slides:\"21-40\""), "{first}");
    let second = sheet_text(&c, json!({ "contactSheet": true, "slides": "21-40" }));
    assert!(second.contains("slides 21-40 of 45") && !second.contains("next"), "{second}");
    let tail = sheet_text(&c, json!({ "contactSheet": true, "from": 41 }));
    assert!(tail.contains("slides 41-45 of 45") && !tail.contains("next"), "{tail}");
    let open = sheet_text(&c, json!({ "contactSheet": true, "slides": "11-" }));
    assert!(open.contains("slides 11-30 of 45") && open.contains("next: slides:\"31-45\""), "{open}");
    let both = sheet_text(&c, json!({ "contactSheet": true, "from": 5, "to": 7 }));
    assert!(both.contains("slides 5-7 of 45"), "{both}");
}

#[test]
fn more_than_twenty_asked_is_an_error_with_a_hint() {
    let c = console(45);
    for args in [json!({ "contactSheet": true, "slides": "1-30" }), json!({ "contactSheet": true, "from": 3, "to": 40 })] {
        let out = c.call(&ToolCall::new("snapshot", args));
        assert!(out.is_error && out.text().contains("up to 20"), "{}", out.text());
        assert!(out.text().contains("slides:\""), "подсказка, какой диапазон спросить: {}", out.text());
    }
    for bad in [json!("30-10"), json!("50-60"), json!("abc")] {
        let out = c.call(&ToolCall::new("snapshot", json!({ "contactSheet": true, "slides": bad })));
        assert!(out.is_error, "{bad}: {}", out.text());
    }
}

#[test]
fn ranges_work_for_plain_snapshots_too() {
    let c = console(5);
    let out = c.call(&ToolCall::new("snapshot", json!({ "slides": "2-3", "width": 200 })));
    assert_eq!(images(&out).len(), 2);
}

#[test]
fn backwards_range_says_so() {
    let c = console(45);
    for args in [json!({ "contactSheet": true, "slides": "24-10" }), json!({ "contactSheet": true, "from": 24, "to": 10 })] {
        let out = c.call(&ToolCall::new("snapshot", args));
        assert!(out.is_error && out.text().contains("backwards") && out.text().contains("10-24"), "{}", out.text());
    }
}

#[test]
fn mixed_slide_choices_are_an_error() {
    let c = console(10);
    for args in [
        json!({ "slides": "2-3", "from": 1 }),
        json!({ "slides": [1, 2], "to": 5 }),
        json!({ "slide": 1, "from": 2, "to": 3 }),
        json!({ "slide": 1, "slides": [2] }),
    ] {
        let out = c.call(&ToolCall::new("snapshot", args.clone()));
        assert!(out.is_error && out.text().contains("not both"), "{args}: {}", out.text());
    }
}
