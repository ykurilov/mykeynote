//! cellStyle: оформление ячеек таблицы одной правкой — строка, столбец,
//! диапазон или вся таблица (заливка, шрифт, цвет, выравнивание, рамка).
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{Fill, ObjectContent, TableObject, TextAlign};
use mk_render::FontLibrary;

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    call(
        &c,
        "edit",
        json!({ "ops": [
            { "op": "addSlide", "layout": "blank" },
            { "op": "addTable", "slide": 2, "rows": [["Год", "План", "Факт"], ["2025", "10", "12"], ["2026", "15", "14"], ["Итого", "25", "26"]], "header": true }
        ]}),
    );
    c
}

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

fn update(c: &Console, cell_style: Value) -> Result<String, String> {
    let id = c.workspace().read(&doc(c), |s| s.presentation().slides[1].objects[0].id.as_str().to_string()).unwrap();
    let out = c.call(&ToolCall::new("edit", json!({ "ops": [{ "op": "update", "slide": 2, "object": id, "cellStyle": cell_style }] })));
    if out.is_error { Err(out.text()) } else { Ok(out.text()) }
}

fn doc(c: &Console) -> mk_core::DocId {
    c.workspace().documents().last().unwrap().id.clone()
}

fn table(c: &Console) -> TableObject {
    c.workspace()
        .read(&doc(c), |s| match &s.presentation().slides[1].objects[0].content {
            ObjectContent::Table(t) => t.clone(),
            _ => panic!("не таблица"),
        })
        .unwrap()
}

fn fill_hex(f: &Fill) -> String {
    match f {
        Fill::Solid { color } => color.to_hex(),
        other => format!("{other:?}"),
    }
}

#[test]
fn whole_rows_columns_and_ranges_in_one_edit() {
    let c = console();
    update(
        &c,
        json!([
            { "rows": "header", "fill": "#112233", "style": { "color": "#ffffff", "bold": true, "align": "center" } },
            { "rows": "body", "cols": [1, 2], "style": { "align": "right" }, "borders": { "bottom": "#cccccc" } },
            { "rows": 3, "fill": "#eeeeee" }
        ]),
    )
    .unwrap();
    let t = table(&c);
    for col in 0..3 {
        let h = &t.rows[0].cells[col];
        assert_eq!(fill_hex(&h.fill), "#112233", "шапка, столбец {col}");
        assert_eq!(h.text.char_style.color.map(|c| c.to_hex()).as_deref(), Some("#ffffff"));
        assert_eq!(h.text.char_style.bold, Some(true));
        assert_eq!(h.text.paragraph_style.align, Some(TextAlign::Center));
        assert_eq!(fill_hex(&t.rows[3].cells[col].fill), "#eeeeee", "строка 3 целиком");
    }
    for row in 1..4 {
        assert_ne!(t.rows[row].cells[0].text.paragraph_style.align, Some(TextAlign::Right), "столбец 0 не тронут");
        for col in 1..3 {
            let cell = &t.rows[row].cells[col];
            assert_eq!(cell.text.paragraph_style.align, Some(TextAlign::Right), "тело {row}:{col}");
            assert!(cell.borders.as_ref().and_then(|b| b.bottom.as_ref()).is_some(), "рамка снизу {row}:{col}");
        }
    }
    assert_eq!(t.rows[1].cells[0].text.body.paragraphs[0].runs[0].text, "2025", "текст остаётся");
}

#[test]
fn whole_table_by_default_and_clear_errors() {
    let c = console();
    update(&c, json!({ "style": { "font": "Arial", "size": 18 } })).unwrap();
    let t = table(&c);
    assert!(t.rows.iter().flat_map(|r| &r.cells).all(|c| c.text.char_style.font_size == Some(18.0)), "без rows/cols — вся таблица");

    let err = update(&c, json!({ "rows": 9, "fill": "#000000" })).unwrap_err();
    assert!(err.contains("rows") && err.contains("0..3"), "{err}");
    let err = update(&c, json!({ "cols": [2, 1], "fill": "#000000" })).unwrap_err();
    assert!(err.contains("cols"), "{err}");
    let err = update(&c, json!({ "rows": 1, "text": "x" })).unwrap_err();
    assert!(err.contains("text"), "текст в cellStyle не задают: {err}");
}

#[test]
fn columns_are_grid_columns_next_to_merged_cells() {
    // В строке 1 ячейки «2025» и «10» объединены: в массиве строки 2 ячейки, а столбцов 3.
    let c = console();
    let id = c.workspace().read(&doc(&c), |s| s.presentation().slides[1].objects[0].id.as_str().to_string()).unwrap();
    call(&c, "edit", json!({ "ops": [{ "op": "update", "slide": 2, "object": id, "cells": [{ "row": 1, "col": 0, "colSpan": 2 }] }] }));
    update(&c, json!({ "rows": 1, "cols": 2, "fill": "#ff0000" })).unwrap();
    let t = table(&c);
    assert_eq!(t.rows[1].cells.len(), 2);
    assert_eq!(fill_hex(&t.rows[1].cells[1].fill), "#ff0000", "столбец C строки 2 — вторая ячейка массива");
    assert_ne!(fill_hex(&t.rows[1].cells[0].fill), "#ff0000", "объединённая A:B не задета");
    // Столбец B задевает объединённую ячейку — она оформляется целиком, как в Keynote.
    update(&c, json!({ "rows": 1, "cols": 1, "fill": "#00ff00" })).unwrap();
    assert_eq!(fill_hex(&table(&c).rows[1].cells[0].fill), "#00ff00");
}

#[test]
fn bigger_font_grows_rows_like_keynote() {
    let c = console();
    let before = table(&c).rows[1].height;
    update(&c, json!({ "rows": 1, "style": { "size": 120 } })).unwrap();
    let t = table(&c);
    assert!(t.rows[1].height > before + 50.0, "строка дорастает под крупный шрифт: {} → {}", before, t.rows[1].height);
    assert_eq!(t.rows[2].height, before, "другие строки не меняются");
}
