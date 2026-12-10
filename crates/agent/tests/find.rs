//! find: поиск слайдов по тексту — заголовки, тело, заметки, таблицы, текст
//! фигур, alt-текст картинок. Простой текст (без регистра, ё = е) или regex.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

fn find(c: &Console, args: Value) -> String {
    call(c, "find", args)
}

fn find_err(c: &Console, args: Value) -> String {
    let out = c.call(&ToolCall::new("find", args));
    assert!(out.is_error, "ждали ошибку: {}", out.text());
    out.text()
}

/// Пять слайдов: заголовки, тело, заметки, таблица, фигура, картинка с alt; третий скрыт.
fn deck() -> (Console, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("pic.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([200, 0, 0, 255])).save(&png).unwrap();
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "setSlide", "slide": 1, "title": "Ёлки и палки", "notes": "Сказать про бюджет 2026" },
            { "op": "addSlide", "layout": "title-body", "title": "План работ", "body": "Сначала ёлки\nПотом бюджет" },
            { "op": "addSlide", "layout": "title-only", "title": "Скрытый ЕЛОЧНЫЙ слайд" },
            { "op": "setSlide", "slide": 3, "skipped": true },
            { "op": "addSlide", "layout": "blank" },
            { "op": "addTable", "slide": 4, "rows": [["Статья", "Сумма"], ["Бюджет", "1200"]] },
            { "op": "addShape", "slide": 4, "shape": "rectangle", "frame": [100, 700, 400, 200], "text": "Итог по бюджету" },
            { "op": "addSlide", "layout": "blank" },
            { "op": "addImage", "slide": 5, "path": png.to_str().unwrap(), "description": "Фото ёлки в снегу" }
        ]}),
    );
    (c, dir)
}

#[test]
fn plain_text_ignores_case_and_yo() {
    let (c, _d) = deck();
    let out = find(&c, json!({ "query": "ЕЛК" }));
    for slide in ["#1 ", "#2 ", "#5 "] {
        assert!(out.lines().any(|l| l.starts_with(slide)), "нашлось на {slide}: {out}");
    }
    assert!(out.contains("title") && out.contains("body") && out.contains("alt"), "где нашлось: {out}");
    assert!(out.contains("«Ёлк»") || out.contains("«ёлк»"), "совпадение выделено в куске текста: {out}");
    let first = out.lines().next().unwrap();
    assert!(first.contains("matches") && first.contains("of 5"), "итог: сколько совпадений и слайдов: {first}");
}

#[test]
fn notes_tables_shapes_and_skipped_slides() {
    let (c, _d) = deck();
    let out = find(&c, json!({ "query": "бюджет" }));
    assert!(out.lines().any(|l| l.starts_with("#1 ") && l.contains("notes")), "{out}");
    assert!(out.lines().any(|l| l.starts_with("#4 ") && l.contains("table") && l.contains("r2c1")), "ячейка таблицы: {out}");
    assert!(out.lines().any(|l| l.starts_with("#4 ") && l.contains("shape")), "текст фигуры: {out}");
    let hidden = find(&c, json!({ "query": "елочный" }));
    assert!(hidden.lines().any(|l| l.starts_with("#3 ") && l.contains("skipped")), "скрытый слайд с пометкой: {hidden}");
}

#[test]
fn where_and_slides_filters() {
    let (c, _d) = deck();
    let notes = find(&c, json!({ "query": "бюджет", "where": ["notes"] }));
    assert!(notes.lines().skip(1).all(|l| l.contains("notes")), "{notes}");
    let one = find(&c, json!({ "query": "бюджет", "where": "table" }));
    assert!(one.lines().skip(1).all(|l| l.contains("table")), "{one}");
    let range = find(&c, json!({ "query": "бюджет", "slides": "2-4" }));
    assert!(range.lines().skip(1).all(|l| l.starts_with("#2 ") || l.starts_with("#4 ")), "{range}");
    assert!(find_err(&c, json!({ "query": "x", "where": ["кухня"] })).contains("title"), "ошибка перечисляет места");
}

#[test]
fn several_words_find_any_of_them() {
    let (c, _d) = deck();
    let out = find(&c, json!({ "query": ["палки", "сумма"] }));
    assert!(out.lines().any(|l| l.starts_with("#1 ")) && out.lines().any(|l| l.starts_with("#4 ")), "{out}");
}

#[test]
fn regex_mode_with_flags_position_and_clear_errors() {
    let (c, _d) = deck();
    let out = find(&c, json!({ "query": r"\d{4}", "regex": true }));
    assert!(out.contains("«2026»") && out.contains("«1200»"), "{out}");
    assert!(out.lines().any(|l| l.contains("«2026»") && l.contains("@1:")), "позиция абзац:знак: {out}");
    let strict = find(&c, json!({ "query": "план", "regex": true }));
    assert!(strict.starts_with("no matches"), "regex без флага i различает регистр: {strict}");
    let ci = find(&c, json!({ "query": "план", "regex": true, "flags": "i" }));
    assert!(ci.lines().any(|l| l.starts_with("#2 ")), "{ci}");
    let multi = find(&c, json!({ "query": "^Потом", "regex": true, "flags": "m" }));
    assert!(multi.lines().any(|l| l.starts_with("#2 ")), "{multi}");
    let bad = find_err(&c, json!({ "query": "(не закрыта", "regex": true }));
    assert!(bad.contains("regex"), "понятная ошибка выражения: {bad}");
}

#[test]
fn limit_says_how_many_more() {
    let (c, _d) = deck();
    let out = find(&c, json!({ "query": "е", "limit": 3 }));
    assert_eq!(out.lines().filter(|l| l.starts_with('#')).count(), 3, "{out}");
    assert!(out.lines().last().unwrap().contains("more"), "подсказка «ещё N»: {out}");
}

#[test]
fn long_match_is_cut_to_about_80_chars() {
    let (c, _d) = deck();
    let long = "Очень длинная заметка докладчика. ".repeat(20);
    call(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 2, "notes": long }] }));
    let out = find(&c, json!({ "query": ".+", "regex": true, "flags": "s", "where": "notes", "slides": [2] }));
    let line = out.lines().find(|l| l.starts_with("#2 ")).expect(&out);
    let matched = &line[line.find('«').unwrap() + '«'.len_utf8()..line.find('»').unwrap()];
    assert!(matched.chars().count() <= 81 && matched.ends_with('…'), "совпадение урезано с «…»: {line}");
}

#[test]
fn position_counts_chars_after_yo_and_capitals() {
    let (c, _d) = deck();
    let out = find(&c, json!({ "query": "палки", "where": "title" }));
    assert!(out.contains("@1:8 "), "«Ёлки и палки»: «палки» с 8-го знака: {out}");
    let out = find(&c, json!({ "query": "ЕЛОЧНЫЙ", "where": "title" }));
    assert!(out.contains("@1:9 "), "«Скрытый ЕЛОЧНЫЙ…»: с 9-го знака: {out}");
}
