//! read detail:"style": обзор и стиль основного текста каждого объекта —
//! шрифт, насыщенность и начертание, кегль, цвет, выравнивание.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_render::FontLibrary;

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    c
}

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

fn line_of(out: &str, name: &str) -> String {
    out.lines().find(|l| l.contains(&format!("name \"{name}\""))).unwrap_or_else(|| panic!("{out}")).to_string()
}

#[test]
fn style_detail_shows_main_text_style_of_each_object() {
    let c = console();
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addText", "slide": 1, "name": "Акцент", "text": "Главное", "frame": [100, 100, 800, 100],
              "style": { "font": "Inter", "size": 40, "bold": true, "italic": true, "color": "#C0392B", "align": "center" } },
            { "op": "addShape", "slide": 1, "name": "Плашка", "shape": "rectangle", "frame": [100, 300, 400, 200], "text": "Подпись",
              "style": { "size": 18, "weight": 300, "align": "right" } }
        ]}),
    );
    let out = call(&c, "read", json!({ "slides": [1], "detail": "style" }));
    let accent = line_of(&out, "Акцент");
    assert!(accent.contains("style font \"Inter\" weight 700 italic size 40 color #c0392b align center"), "{accent}");
    let card = line_of(&out, "Плашка");
    assert!(card.contains("weight 300 size 18") && card.contains("align right"), "{card}");
    assert!(!card.contains("italic"), "{card}");
    // Заполнитель темы — тоже с окончательным стилем (из каскада темы).
    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 1, "object": "title", "text": "Заголовок слайда" }] }));
    let out = call(&c, "read", json!({ "slides": [1], "detail": "style" }));
    let title = out.lines().find(|l| l.contains("\"Заголовок слайда\"")).unwrap_or_else(|| panic!("{out}"));
    assert!(title.contains("style font \"") && title.contains(" size ") && title.contains(" align "), "{title}");
    // Обычный обзор стиль не показывает — он остаётся коротким.
    let outline = call(&c, "read", json!({ "slides": [1] }));
    assert!(!outline.contains("style font"), "{outline}");
    assert!(outline.contains("Главное"), "{outline}");
}

#[test]
fn style_detail_names_the_style_of_most_text_and_counts_others() {
    let c = console();
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addText", "slide": 1, "name": "Смесь", "frame": [100, 100, 800, 300],
              "text": [{ "text": "Длинный основной абзац текста", "style": { "size": 30 } }, { "text": "Мелко", "style": { "size": 12 } }] }
        ]}),
    );
    let line = line_of(&call(&c, "read", json!({ "slides": [1], "detail": "style" })), "Смесь");
    assert!(line.contains("size 30") && !line.contains("size 12"), "основной — по большей части текста: {line}");
    assert!(line.contains("+1 other"), "есть ещё один стиль: {line}");
}

#[test]
fn style_tie_takes_the_first_and_alignment_is_not_another_style() {
    let c = console();
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addText", "slide": 1, "name": "Ничья", "frame": [100, 100, 800, 300],
              "text": [{ "text": "Первый", "style": { "size": 20 } }, { "text": "Второй", "style": { "size": 50 } }] },
            { "op": "addText", "slide": 1, "name": "Ровно", "frame": [100, 500, 800, 300],
              "text": [{ "text": "Слева", "style": { "align": "left" } }, { "text": "Справа", "style": { "align": "right" } }] }
        ]}),
    );
    let out = call(&c, "read", json!({ "slides": [1], "detail": "style" }));
    let tie = line_of(&out, "Ничья");
    assert!(tie.contains("size 20") && tie.contains("+1 other"), "при ничьей — первый: {tie}");
    let even = line_of(&out, "Ровно");
    assert!(!even.contains("other"), "выравнивание — не отдельный стиль: {even}");
}
