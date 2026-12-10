//! Инструменты для внешних агентов, которых не было в первой версии пульта:
//! размер слайда, тени, обрезка, правка таблиц, поля текста, импорт PPTX, шрифты, справка.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{ObjectContent, Slide, TextAlign, VerticalAlign};
use mk_render::FontLibrary;

fn console() -> Console {
    Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()))
}

fn call(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(!out.is_error, "{tool} вернул ошибку: {}", out.text());
    out.text()
}

fn call_err(c: &Console, tool: &str, args: Value) -> String {
    let out = c.call(&ToolCall::new(tool, args));
    assert!(out.is_error, "{tool} должен был вернуть ошибку, а вернул: {}", out.text());
    out.text()
}

fn doc(c: &Console) -> mk_core::DocId {
    c.workspace().documents().last().unwrap().id.clone()
}

fn slide(c: &Console, n: usize) -> Arc<Slide> {
    let d = doc(c);
    c.workspace().read(&d, |s| s.presentation().slides[n].clone()).unwrap()
}

fn edit(c: &Console, ops: Value) -> String {
    call(c, "edit", json!({ "ops": ops }))
}

#[test]
fn set_size_changes_slide_size() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([{ "op": "setSize", "width": 1024, "height": 768 }]));
    let d = doc(&c);
    let size = c.workspace().read(&d, |s| s.presentation().slide_size).unwrap();
    assert_eq!((size.width, size.height), (1024.0, 768.0));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setSize", "width": 5, "height": 768 }] }));
    assert!(err.contains("width"), "{err}");
}

#[test]
fn shadow_crop_and_insets() {
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("a.png");
    image::RgbaImage::from_pixel(40, 20, image::Rgba([10, 200, 10, 255])).save(&png).unwrap();
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addShape", "slide": "$s", "shape": "rectangle", "frame": [0, 0, 100, 100], "ref": "a", "text": "x" },
            { "op": "addShape", "slide": "$s", "shape": "rectangle", "frame": [200, 0, 100, 100], "ref": "b" },
            { "op": "addImage", "slide": "$s", "path": png.to_str().unwrap(), "frame": [0, 300, 200, 100], "ref": "i" },
            { "op": "update", "object": "$a", "shadow": { "color": "#112233", "x": 3, "y": 4, "blur": 5 }, "style": { "insets": [1, 2, 3, 4] } },
            { "op": "update", "object": "$b", "shadow": true },
            { "op": "update", "object": "$i", "crop": { "left": 0.1, "top": 0, "right": 0.2, "bottom": 0 } }
        ]),
    );
    let s = slide(&c, 1);
    let ObjectContent::Shape(a) = &s.objects[0].content else { panic!() };
    let sh = s.objects[0].shadow.as_ref().expect("тень у a");
    assert_eq!((sh.color.to_hex().as_str(), sh.offset_x, sh.offset_y, sh.blur), ("#112233", 3.0, 4.0, 5.0));
    let ins = a.text.as_ref().unwrap().insets;
    assert_eq!((ins.top, ins.right, ins.bottom, ins.left), (1.0, 2.0, 3.0, 4.0));
    assert!(s.objects[1].shadow.is_some(), "shadow:true ставит тень по умолчанию");
    let ObjectContent::Image(i) = &s.objects[2].content else { panic!() };
    assert_eq!(i.crop.unwrap().right, 0.2);

    edit(&c, json!([{ "op": "update", "object": s.objects[0].id.as_str().to_string(), "slide": 2, "shadow": "none" }]));
    assert!(slide(&c, 1).objects[0].shadow.is_none());
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": s.objects[2].id.as_str().to_string(), "slide": 2, "crop": { "left": 0.6, "right": 0.6 } }] }));
    assert!(err.contains("crop"), "{err}");
}

#[test]
fn crop_may_be_negative_when_the_image_is_smaller_than_its_mask() {
    // Ползунок маски Keynote доходит до «картинка вписана»: по одной оси остаются пустые поля.
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("a.png");
    image::RgbaImage::from_pixel(40, 30, image::Rgba([10, 200, 10, 255])).save(&png).unwrap();
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addImage", "slide": "$s", "path": png.to_str().unwrap(), "frame": [0, 0, 100, 100], "ref": "i" },
            { "op": "update", "object": "$i", "crop": { "left": 0, "top": -0.1667, "right": 0, "bottom": -0.1667 } }
        ]),
    );
    let s = slide(&c, 1);
    let ObjectContent::Image(i) = &s.objects[0].content else { panic!() };
    assert_eq!(i.crop.unwrap().top, -0.1667);
    let id = s.objects[0].id.as_str().to_string();
    for (bad, says) in [(json!({ "top": -1.0 }), "'top'"), (json!({ "left": 0.7, "right": 0.5 }), "crop"), (json!({ "top": -0.6, "bottom": -0.6 }), "crop")] {
        let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "slide": 2, "crop": bad }] }));
        assert!(err.contains(says), "{err}");
    }
}

#[test]
fn rows_and_columns_edited_by_the_agent_move_references_from_other_tables() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["=Таблица 2::B2*2", "=СУММ(Таблица 2::A1:B3)"]], "frame": [0, 0, 400, 100] },
            { "op": "addTable", "slide": "$s", "rows": [["a", "b"], ["c", "d"], ["e", "f"]], "frame": [0, 200, 400, 200], "ref": "t" },
            { "op": "update", "object": "$t", "insertRow": 0, "deleteColumn": 0 }
        ]),
    );
    let formula = |col: usize| {
        let s = slide(&c, 1);
        let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
        t.rows[0].cells[col].text.body.text()
    };
    assert_eq!(formula(0), "=Таблица 2::A3*2", "строка выше и столбец левее — ссылка едет");
    assert_eq!(formula(1), "=СУММ(Таблица 2::A2:A4)");
    edit(&c, json!([{ "op": "update", "object": slide(&c, 1).objects[1].id.as_str().to_string(), "slide": 2, "addHeaderRowAbove": 0 }]));
    assert_eq!(formula(0), "=Таблица 2::A4*2", "строка заголовков выше — тоже вставка");
}

#[test]
fn every_row_edit_by_the_agent_moves_references_and_undoes_in_one_step() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["=Таблица 2::A3", "=Таблица 2::A5", "=СУММ(Таблица 2::A2:A4)"]], "frame": [0, 0, 600, 100] },
            { "op": "addTable", "slide": "$s", "rows": [["h"], ["3"], ["1"], ["2"], ["итог"]], "header": 1, "frame": [0, 200, 200, 250], "ref": "t" },
            { "op": "update", "object": "$t", "footer": 1 }
        ]),
    );
    let formulas = || {
        let s = slide(&c, 1);
        let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
        t.rows[0].cells.iter().map(|x| x.text.body.text()).collect::<Vec<_>>()
    };
    let id = slide(&c, 1).objects[1].id.as_str().to_string();
    let step = |op: Value| {
        let mut op = op;
        op["op"] = json!("update");
        op["object"] = json!(id);
        op["slide"] = json!(2);
        edit(&c, json!([op]));
    };

    // Блок вставлен за нижний край: таблица растёт строкой над итогами.
    step(json!({ "copyCells": { "from": [1, 0, 2, 0], "to": [4, 0] } }));
    assert_eq!(formulas(), ["=Таблица 2::A3", "=Таблица 2::A6", "=СУММ(Таблица 2::A2:A4)"]);
    let after_copy = formulas();
    step(json!({ "sortRows": { "column": 0 } }));
    assert_eq!(formulas()[0], "=Таблица 2::A2", "«1» из третьей строки уехала во вторую");
    step(json!({ "deleteRow": 1 }));
    assert_eq!(formulas(), ["=#REF!", "=Таблица 2::A5", "=СУММ(Таблица 2::A2:A3)"]);
    step(json!({ "addHeaderRowBelow": 0 }));
    assert_eq!(formulas(), ["=#REF!", "=Таблица 2::A6", "=СУММ(Таблица 2::A3:A4)"]);

    call(&c, "undo", json!({}));
    assert_eq!(formulas(), ["=#REF!", "=Таблица 2::A5", "=СУММ(Таблица 2::A2:A3)"], "одна отмена — и строка, и ссылки");
    call(&c, "undo", json!({}));
    call(&c, "undo", json!({}));
    assert_eq!(formulas(), after_copy, "сортировка отменяется вместе со ссылками");
    call(&c, "undo", json!({}));
    assert_eq!(formulas(), ["=Таблица 2::A3", "=Таблица 2::A5", "=СУММ(Таблица 2::A2:A4)"]);
    let ObjectContent::Table(t) = &slide(&c, 1).objects[1].content else { panic!() };
    assert_eq!(t.rows.len(), 5, "и таблица прежняя");
}

#[test]
fn table_structure_can_be_edited() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["a", "b"], ["c", "d"]], "frame": [0, 0, 400, 200], "ref": "t" },
            { "op": "update", "object": "$t", "insertRow": 2, "insertColumn": 0 },
            { "op": "update", "object": "$t", "columns": [50, 100, 150], "rowHeights": [40, 50, 60], "header": 1 },
            { "op": "update", "object": "$t", "cells": [{ "row": 0, "col": 1, "colSpan": 2, "style": { "bold": true } }] }
        ]),
    );
    let s = slide(&c, 1);
    let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
    assert_eq!(t.columns, vec![50.0, 100.0, 150.0]);
    assert_eq!(t.rows[1..].iter().map(|r| r.height).collect::<Vec<_>>(), vec![50.0, 60.0]);
    assert!(t.rows[0].height > 40.0, "жирный текст не влез в 40 pt — строка дорастает, как в Keynote: {}", t.rows[0].height);
    assert_eq!(t.header_rows, 1);
    assert_eq!(t.rows[0].cells[1].text.body.text(), "a\tb", "объединение сохраняет текст обеих ячеек: строка — через табуляцию, как в Keynote");
    assert_eq!(t.rows[0].cells[1].col_span, 2);
    for c in t.rows.iter().flat_map(|r| &r.cells) {
        assert_eq!(c.text.paragraph_style.align, Some(TextAlign::Center), "ячейка по центру, как в новой таблице Keynote");
        assert_eq!(c.text.vertical_align, VerticalAlign::Middle, "ячейка посередине, как в Keynote");
    }
    assert_eq!((s.objects[0].frame.width, s.objects[0].frame.height), (300.0, t.rows.iter().map(|r| r.height).sum()), "рамка следует за таблицей");

    let id = s.objects[0].id.as_str().to_string();
    edit(&c, json!([{ "op": "update", "object": id, "slide": 2, "deleteRow": 2, "deleteColumn": 0 }]));
    let ObjectContent::Table(t) = &slide(&c, 1).objects[0].content else { panic!() };
    assert_eq!((t.rows.len(), t.columns.len()), (2, 2));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "slide": 2, "cells": [{ "row": 0, "col": 1, "colSpan": 5 }] }] }));
    assert!(err.contains("colSpan"), "{err}");
}

#[test]
fn header_rows_leave_at_least_one_body_row_like_keynote() {
    // Замер Keynote 02.12: в таблице из 5 строк пункт «5» меню строк заголовков серый.
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([{ "op": "addSlide", "layout": "blank", "ref": "s" }, { "op": "addTable", "slide": "$s", "rows": [["a"], ["b"], ["c"], ["d"], ["e"]], "frame": [0, 0, 200, 250], "ref": "t" }, { "op": "update", "object": "$t", "header": 4 }]));
    let id = slide(&c, 1).objects[0].id.as_str().to_string();
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "header": 5 }] }));
    assert!(err.contains("0..4"), "{err}");
    edit(&c, json!([{ "op": "update", "object": id, "header": 0, "footer": 2 }]));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "header": 3 }] }));
    assert!(err.contains("0..2"), "с двумя строками итогов: {err}");
}

#[test]
fn header_and_footer_together_leave_a_body_row_like_keynote() {
    // Замер Keynote 02.12: итогов не больше «строк − заголовки − 1», заголовков — «строк − итоги − 1».
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([{ "op": "addSlide", "layout": "blank", "ref": "s" }, { "op": "addTable", "slide": "$s", "rows": [["a"], ["b"], ["c"], ["d"], ["e"]], "frame": [0, 0, 200, 250], "ref": "t" }]));
    let id = slide(&c, 1).objects[0].id.as_str().to_string();
    let sid = slide(&c, 1).id.as_str().to_string();
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "header": 4, "footer": 1 }] }));
    assert!(err.contains("0..3"), "заголовки и итоги одной правкой: {err}");
    edit(&c, json!([{ "op": "update", "object": id, "header": 3, "footer": 1 }]));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "footer": 2 }] }));
    assert!(err.contains("0..1"), "{err}");
    // Новая таблица: заголовков не больше «строк − 1».
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "addTable", "slide": sid, "rows": [["a"], ["b"]], "header": 2 }] }));
    assert!(err.contains("0..1"), "{err}");
    edit(&c, json!([{ "op": "addTable", "slide": sid, "rows": [["a"]], "header": true, "ref": "one" }]));
    let s = slide(&c, 1);
    let ObjectContent::Table(t) = &s.objects.last().unwrap().content else { panic!() };
    assert_eq!(t.header_rows, 0, "таблица из одной строки — без заголовка");
    // Удалили единственную строку тела — заголовков меньше, как у Keynote (замер 02.12).
    edit(&c, json!([{ "op": "addTable", "slide": sid, "rows": [["h"], ["b"]], "header": 1, "ref": "two" }, { "op": "update", "object": "$two", "deleteRow": 1 }]));
    let s = slide(&c, 1);
    let ObjectContent::Table(t) = &s.objects.last().unwrap().content else { panic!() };
    assert_eq!((t.rows.len(), t.header_rows), (1, 0));
}

#[test]
fn table_cells_merge_unmerge_and_keep_grid_positions() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["a", "b", "c"], ["d", "e", "f"], ["g", "h", "i"]], "ref": "t" },
            { "op": "update", "object": "$t", "cells": [{ "row": 0, "col": 0, "colSpan": 2, "rowSpan": 2 }] },
            { "op": "update", "object": "$t", "insertColumn": 1 },
            { "op": "update", "object": "$t", "cells": [{ "row": 1, "col": 3, "text": "F" }] },
        ]),
    );
    let s = slide(&c, 1);
    let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
    assert_eq!(t.rows[0].cells[0].raw_text(), "a\tb\nd\te", "текст объединённых: строка — через табуляцию, строки — абзацами");
    assert_eq!((t.rows[0].cells[0].col_span, t.rows[0].cells[0].row_span), (3, 2), "новый столбец внутри объединённой расширил её");
    assert_eq!(t.rows.iter().map(|r| r.cells.len()).collect::<Vec<_>>(), vec![2, 1, 4]);
    assert_eq!(t.rows[1].cells[0].raw_text(), "F", "ячейка (1, 3) — по сетке, не по номеру в строке");
    let id = s.objects[0].id.as_str().to_string();
    edit(&c, json!([{ "op": "update", "object": id, "cells": [{ "row": 1, "col": 1, "colSpan": 1, "rowSpan": 1 }] }]));
    let ObjectContent::Table(t) = &slide(&c, 1).objects[0].content else { panic!() };
    assert!(t.rows.iter().all(|r| r.cells.len() == 4), "разъединено");
    assert_eq!(t.rows[0].cells[0].raw_text(), "a\tb\nd\te", "после разъединения текст остаётся в левой верхней");
}

#[test]
fn table_rows_and_columns_distribute_evenly() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["a", "b", "c"], ["1", "2", "3"], ["x", "y", "z"]], "columns": [50, 100, 150], "frame": [0, 0, 300, 150], "ref": "t" },
            { "op": "update", "object": "$t", "rowHeights": [20, 40, 90] },
            { "op": "update", "object": "$t", "distributeRows": [1, 2], "distributeColumns": true },
        ]),
    );
    let s = slide(&c, 1);
    let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
    assert_eq!(t.rows.iter().map(|r| r.height).collect::<Vec<_>>(), vec![20.0, 65.0, 65.0], "строки 1–2 делят свою высоту поровну");
    assert_eq!(t.columns, vec![100.0, 100.0, 100.0], "все столбцы делят ширину таблицы поровну");
    assert_eq!((s.objects[0].frame.width, s.objects[0].frame.height), (300.0, 150.0), "размер таблицы прежний");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": s.objects[0].id.as_str(), "distributeRows": [2, 7] }] }));
    assert!(err.contains("distributeRows"), "{err}");
}

#[test]
fn table_rows_sort_by_column_keeping_header() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["Имя", "Год"], ["груша", "10"], ["", "1"], ["Арбуз", "2"]], "ref": "t" },
            { "op": "update", "object": "$t", "header": 1, "sortRows": { "column": 1 } },
        ]),
    );
    let first_column = |c: &_| {
        let s = slide(c, 1);
        let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
        t.rows.iter().map(|r| r.cells[0].raw_text()).collect::<Vec<_>>()
    };
    assert_eq!(first_column(&c), vec!["Имя", "", "Арбуз", "груша"], "по числам второго столбца, заголовок на месте");
    let id = slide(&c, 1).objects[0].id.clone();
    edit(&c, json!([{ "op": "update", "object": id.as_str(), "sortRows": { "column": 0, "descending": true } }]));
    assert_eq!(first_column(&c), vec!["Имя", "груша", "Арбуз", ""], "по убыванию, пустые в конце");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id.as_str(), "sortRows": { "column": 5 } }] }));
    assert!(err.contains("sortRows"), "{err}");
}

#[test]
fn agent_moves_rows_and_columns_and_references_from_other_tables_follow() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["Имя", "Год"], ["а", "1"], ["б", "2"], ["в", "=B2*10"]], "header": 1, "ref": "t" },
            { "op": "addTable", "slide": "$s", "rows": [["=Таблица 1::B2"]], "frame": [900, 600, 100, 40] },
            { "op": "update", "object": "$t", "moveRows": { "from": 1, "to": 4 }, "moveColumns": { "from": 1, "count": 1, "to": 0 } },
        ]),
    );
    let s = slide(&c, 1);
    let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
    let rows: Vec<Vec<String>> = t.rows.iter().map(|r| r.cells.iter().map(|x| x.raw_text()).collect()).collect();
    assert_eq!(rows, vec![vec!["Год", "Имя"], vec!["2", "б"], vec!["=A4*10", "в"], vec!["1", "а"]], "строка «а» в конце тела, столбцы поменялись, ссылка за ячейкой");
    let ObjectContent::Table(other) = &s.objects[1].content else { panic!() };
    assert_eq!(other.rows[0].cells[0].raw_text(), "=Таблица 1::A4");
    let id = s.objects[0].id.clone();
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id.as_str(), "moveRows": { "from": 1, "to": 0 } }] }));
    assert!(err.contains("moveRows") && err.contains("from") && err.contains("to"), "{err}");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id.as_str(), "moveColumns": { "from": 9, "to": 0 } }] }));
    assert!(err.contains("moveColumns") && err.contains("from") && err.contains("to"), "{err}");
    let help = call(&c, "help", json!({ "topic": "tables" }));
    assert!(help.contains("moveRows / moveColumns: {from, count?: 1, to}"), "оба поля в справке: {help}");
}

#[test]
fn agent_extracts_rows_and_columns_into_a_new_table_like_dragging_them_out_in_keynote() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            // Строки по 50: строка с формулой не дорастает под её результат.
            { "op": "addTable", "slide": "$s", "rows": [["Имя", "Год"], ["а", "1"], ["б", "=B2*10"], ["в", "3"]], "header": 1, "frame": [100, 100, 400, 200], "ref": "t" },
            { "op": "addTable", "slide": "$s", "rows": [["=Таблица 1::B4"]], "frame": [900, 600, 100, 40] },
            { "op": "extractRows", "object": "$t", "from": 2, "count": 2, "at": [120, 700], "ref": "n" },
            { "op": "update", "object": "$n", "name": "вынесено" },
        ]),
    );
    let s = slide(&c, 1);
    let texts = |t: &mk_model::TableObject| -> Vec<Vec<String>> { t.rows.iter().map(|r| r.cells.iter().map(|x| x.raw_text()).collect()).collect() };
    let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
    assert_eq!(texts(t), vec![vec!["Имя", "Год"], vec!["а", "1"]]);
    assert_eq!(s.objects[0].frame.height, 100.0, "рамка следует за таблицей");
    let ObjectContent::Table(other) = &s.objects[1].content else { panic!() };
    assert!(other.rows[0].cells[0].raw_text().contains("#REF!"), "ссылка на вынесенную строку: {}", other.rows[0].cells[0].raw_text());
    let n = &s.objects[2];
    assert_eq!(n.name.as_deref(), Some("вынесено"), "новая таблица — последней, по ref");
    let ObjectContent::Table(piece) = &n.content else { panic!() };
    assert_eq!(texts(piece), vec![vec!["б", "=#REF!*10"], vec!["в", "3"]]);
    assert_eq!(piece.header_rows, 0);
    assert_eq!((n.frame.x, n.frame.y, n.frame.width, n.frame.height, n.frame.rotation), (120.0, 700.0, 400.0, 100.0, 0.0));
    edit(&c, json!([{ "op": "extractColumns", "object": s.objects[0].id.as_str(), "from": 1 }]));
    let s = slide(&c, 1);
    let ObjectContent::Table(cols) = &s.objects[3].content else { panic!() };
    assert_eq!(texts(cols), vec![vec!["Год"], vec!["1"]]);
    assert_eq!((s.objects[3].frame.x, s.objects[3].frame.y), (100.0 + 200.0, 100.0 + 100.0 + 24.0), "без at — под таблицей, напротив своего места");
    let id = s.objects[0].id.clone();
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "extractRows", "object": id.as_str(), "from": 0, "count": 2 }] }));
    assert!(err.contains("extractRows") && err.contains("from") && err.contains("count"), "{err}");
    let help = call(&c, "help", json!({ "topic": "tables" }));
    assert!(help.contains("extractRows / extractColumns: {object, from, count?: 1, at?: [x, y] | into?: table, to?, ref?}"), "{help}");
}

#[test]
fn agent_drops_extracted_rows_into_another_table_like_releasing_them_over_it_in_keynote() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["a", "x"], ["b", "=A2"], ["c", "y"]], "header": 0, "frame": [100, 100, 400, 120], "ref": "t" },
            { "op": "addTable", "slide": "$s", "rows": [["p"], ["=A2"]], "header": 0, "frame": [100, 500, 200, 80], "ref": "u" },
            { "op": "extractRows", "object": "$t", "from": 1, "into": "$u", "to": 1, "ref": "got" },
            { "op": "update", "object": "$got", "name": "цель" },
        ]),
    );
    let s = slide(&c, 1);
    assert_eq!(s.objects.len(), 2, "новой таблицы нет");
    let texts = |t: &mk_model::TableObject| -> Vec<Vec<String>> { t.rows.iter().map(|r| r.cells.iter().map(|x| x.raw_text()).collect()).collect() };
    let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
    assert_eq!(texts(t), vec![vec!["a", "x"], vec!["c", "y"]]);
    let u = &s.objects[1];
    assert_eq!(u.name.as_deref(), Some("цель"), "ref — на таблицу, куда встали строки");
    let ObjectContent::Table(ut) = &u.content else { panic!() };
    assert_eq!(texts(ut), vec![vec!["p", ""], vec!["b", "=A2"], vec!["=A3", ""]]);
    assert_eq!(u.frame.height, ut.rows.iter().map(|r| r.height).sum::<f64>(), "рамка следует за таблицей");
    assert_eq!(u.frame.width, ut.columns.iter().sum::<f64>());
    let id = s.objects[0].id.as_str().to_string();
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "extractRows", "object": id, "from": 0, "into": u.id.as_str(), "at": [0, 0] }] }));
    assert!(err.contains("into") && err.contains("at"), "{err}");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "extractRows", "object": id, "from": 0, "into": u.id.as_str(), "to": 9 }] }));
    assert!(err.contains("to"), "{err}");
}

#[test]
fn agent_does_not_extract_from_or_into_a_rotated_table_of_an_older_file() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([{ "op": "addSlide", "layout": "blank", "ref": "s" }, { "op": "addTable", "slide": "$s", "rows": [["a"], ["b"]], "header": 0, "frame": [100, 100, 200, 80] }, { "op": "addTable", "slide": "$s", "rows": [["c"], ["d"]], "header": 0, "frame": [100, 500, 200, 80] }]));
    // Таблица старого файла с углом: агент такую не повернёт, поэтому угол — прямо в документе.
    let s = slide(&c, 1);
    let mut turned = s.objects[0].clone();
    turned.frame.rotation = 30.0;
    let (a, b) = (s.objects[0].id.as_str().to_string(), s.objects[1].id.as_str().to_string());
    c.workspace().execute(&doc(&c), mk_core::Command::UpdateObjects { slide: s.id.clone(), objects: vec![turned] }, &mk_core::ExecOptions::new(mk_core::Origin::User)).unwrap();
    assert_eq!(slide(&c, 1).objects[0].frame.rotation, 30.0);
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "extractRows", "object": a.as_str(), "from": 0 }] }));
    assert!(err.contains("rotated") && err.contains("rotation: 0"), "{err}");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "extractRows", "object": b.as_str(), "from": 0, "into": a.as_str() }] }));
    assert!(err.contains("'into' table is rotated"), "{err}");
}

#[test]
fn agent_does_not_rotate_or_flip_tables_like_keynote_but_straightens_old_ones() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([{ "op": "addSlide", "layout": "blank", "ref": "s" }, { "op": "addTable", "slide": "$s", "rows": [["1"]], "ref": "t" }]));
    let id = slide(&c, 1).objects[0].id.clone();
    for field in ["rotation", "flipH", "flipV"] {
        let v = if field == "rotation" { json!(30) } else { json!(true) };
        let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id.as_str(), field: v }] }));
        assert!(err.contains("table") && err.contains(field), "{err}");
    }
    edit(&c, json!([{ "op": "update", "object": id.as_str(), "rotation": 0, "flipH": false, "flipV": false }]));
    assert_eq!(slide(&c, 1).objects[0].frame.rotation, 0.0);
}

#[test]
fn agent_sorts_formulas_by_results_with_other_tables_of_the_slide() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["Имя", "Итог"], ["а", "=1"], ["б", "=Таблица 2::A1"]], "ref": "t" },
            { "op": "addTable", "slide": "$s", "rows": [["0"]], "frame": [900, 600, 100, 40] },
            { "op": "update", "object": "$t", "header": 1, "sortRows": { "column": 1 } },
        ]),
    );
    let s = slide(&c, 1);
    let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
    let names: Vec<String> = t.rows.iter().map(|r| r.cells[0].raw_text()).collect();
    assert_eq!(names, vec!["Имя", "б", "а"], "по результату: 0 из второй таблицы раньше 1");
}

#[test]
fn table_converts_to_text_in_place() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["a", "", "b"], ["", "d", ""]], "frame": [10, 20, 300, 400], "ref": "t" },
            { "op": "update", "object": "$t", "toText": true },
        ]),
    );
    let s = slide(&c, 1);
    let o = &s.objects[0];
    let ObjectContent::Text(t) = &o.content else { panic!("таблица должна стать текстом") };
    let lines: Vec<String> = t.text.body.paragraphs.iter().map(|p| p.runs.iter().map(|r| r.text.as_str()).collect()).collect();
    assert_eq!(lines, vec!["a\t\tb", "\td\t"]);
    assert_eq!((o.frame.x, o.frame.y, o.frame.width), (10.0, 20.0, 300.0));
    // Высота рамки — по тексту (как после «подогнать по тексту»), а не прежняя высота таблицы.
    let before = o.frame.height;
    edit(&c, json!([{ "op": "fitHeight", "object": o.id.as_str() }]));
    assert!((slide(&c, 1).objects[0].frame.height - before).abs() < 0.5, "рамка {before} не по тексту");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": o.id.as_str(), "toText": true }] }));
    assert!(err.contains("toText"), "{err}");
}

#[test]
fn table_look_formats_borders_and_highlights() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["a", "b", "c"], ["1500", "0,25", "да"], ["3", "x", "y"]], "ref": "t" },
            { "op": "update", "object": "$t", "preset": 2 },
            { "op": "update", "object": "$t", "headerColumns": 1, "footer": true, "gridlines": { "horizontal": false }, "outline": "#ff0000", "titleInOutline": true, "alternatingRows": "none", "look": { "headerText": "#ffffff", "separator": "none" } },
            { "op": "update", "object": "$t", "cells": [
                { "row": 1, "col": 0, "format": { "type": "currency" }, "borders": { "all": "#00ff00", "left": "none" } },
                { "row": 1, "col": 1, "format": { "type": "percent", "decimals": 0 } },
                { "row": 1, "col": 2, "format": "checkbox" },
                { "row": 2, "col": 0, "format": "stars", "highlights": [{ "if": ">", "value": 2, "fill": "#ffff00", "bold": true }] }
            ] }
        ]),
    );
    let s = slide(&c, 1);
    let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
    assert_eq!((t.header_columns, t.footer_rows, t.title_in_outline), (1, 1, true));
    let g = t.gridlines();
    assert!(!g.body_horizontal && g.body_vertical, "меняются только названные линии");
    assert_eq!(t.outline.as_ref().unwrap().color.to_hex(), "#ff0000");
    assert!(t.alternating_rows.is_none());
    let look = t.look.as_ref().expect("стиль таблицы задал оформление");
    assert!(look.separator.is_none() && look.header_text_color.unwrap().to_hex() == "#ffffff");
    let cell = |r: usize, col: usize| &t.rows[r].cells[col];
    assert_eq!(cell(1, 0).display(), mk_model::CellValue::Text("1\u{a0}500,00\u{a0}₽".into()));
    assert_eq!(cell(1, 1).display(), mk_model::CellValue::Text("25\u{a0}%".into()));
    assert_eq!(cell(1, 2).display(), mk_model::CellValue::Checkbox(true));
    assert_eq!(cell(2, 0).display(), mk_model::CellValue::Stars(3));
    let b = cell(1, 0).borders.as_ref().unwrap();
    assert_eq!(b.top.as_ref().unwrap().color.to_hex(), "#00ff00");
    assert_eq!(b.left.as_ref().unwrap().width, 0.0, "none — без линии");
    assert!(cell(2, 0).highlight().unwrap().bold);

    let id = s.objects[0].id.as_str().to_string();
    edit(&c, json!([{ "op": "update", "object": id, "slide": 2, "cells": [{ "row": 1, "col": 0, "format": "auto", "borders": "default" }, { "row": 2, "col": 0, "highlights": "none" }] }]));
    let ObjectContent::Table(t) = &slide(&c, 1).objects[0].content else { panic!() };
    assert!(t.rows[1].cells[0].format.is_none() && t.rows[1].cells[0].borders.is_none() && t.rows[2].cells[0].highlights.is_empty());
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "slide": 2, "cells": [{ "row": 0, "col": 0, "highlights": [{ "if": "around" }] }] }] }));
    assert!(err.contains("condition"), "{err}");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "slide": 2, "headerColumns": 9 }] }));
    assert!(err.contains("headerColumns"), "{err}");
    // Как у Keynote (замер 01.12): хотя бы один столбец остаётся телом — из 3 столбцов заголовками не больше 2.
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "slide": 2, "headerColumns": 3 }] }));
    assert!(err.contains("0..2"), "{err}");
    let out = call(&c, "read", json!({}));
    assert!(out.contains("headerColumns 1") && out.contains("footer 1"), "{out}");
}

#[test]
fn copy_style_between_cells_and_objects_like_keynote() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["Apple", "12"], ["x", "y"]], "ref": "t" },
            { "op": "update", "object": "$t", "cells": [{ "row": 0, "col": 0, "fill": "#ff0000", "style": { "bold": true, "italic": true, "align": "right" } }] },
            { "op": "copyStyle", "from": { "object": "$t", "cell": [0, 0] }, "to": { "object": "$t", "cells": [[0, 1]] } },
            { "op": "addShape", "slide": "$s", "shape": "rectangle", "frame": [0, 0, 100, 100], "fill": "#00ff00", "ref": "a" },
            { "op": "addShape", "slide": "$s", "shape": "rectangle", "frame": [200, 0, 100, 100], "ref": "b" },
            { "op": "copyStyle", "from": "$a", "to": ["$b"] }
        ]),
    );
    let s = slide(&c, 1);
    let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
    let pasted = &t.rows[0].cells[1];
    assert_eq!(pasted.raw_text(), "12", "текст свой");
    assert_eq!(pasted.fill, t.rows[0].cells[0].fill);
    let style = pasted.text.char_style.merged(&pasted.text.body.paragraphs[0].runs[0].style);
    assert_eq!((style.bold, style.italic), (Some(true), Some(true)));
    assert_eq!(pasted.text.paragraph_style.merged(&pasted.text.body.paragraphs[0].style).align, Some(TextAlign::Right));
    assert_ne!(t.rows[1].cells[0].fill, t.rows[0].cells[0].fill, "остальные ячейки не тронуты");
    let fill = |i: usize| match &s.objects[i].content { ObjectContent::Shape(sh) => sh.fill.clone(), _ => panic!() };
    assert_eq!(fill(2), fill(1));

    let id = s.objects[0].id.as_str().to_string();
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "copyStyle", "slide": 2, "from": id, "to": [id] }] }));
    assert!(err.contains("cell"), "{err}");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "copyStyle", "slide": 2, "from": { "object": id, "cell": [5, 5] }, "to": { "object": id } }] }));
    assert!(err.contains("no cell"), "{err}");
}

#[test]
fn copy_text_style_while_typing_like_keynote() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addText", "slide": "$s", "text": [{ "runs": [{ "text": "ab" }, { "text": "CD", "style": { "bold": true, "color": "#ff0000" } }], "style": { "align": "right" } }, { "text": "plain text" }], "ref": "a" },
            { "op": "copyStyle", "from": { "object": "$a", "text": [0, 3] }, "to": { "object": "$a", "text": [1, 0, 5] } },
            { "op": "copyStyle", "from": { "object": "$a", "text": [0, 0] }, "to": { "object": "$a", "paragraphs": [1] } }
        ]),
    );
    let s = slide(&c, 1);
    let t = s.objects[0].text_content().unwrap();
    let p = &t.body.paragraphs[1];
    assert_eq!(p.runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["plain", " text"], "отрезок отделён");
    assert_eq!((p.runs[0].style.bold, p.runs[1].style.bold.unwrap_or(false)), (Some(true), false));
    assert_eq!(p.runs[0].style.color, t.body.paragraphs[0].runs[1].style.color);
    assert_eq!(p.style.align, Some(TextAlign::Right), "стиль абзаца вставлен");

    let id = s.objects[0].id.as_str().to_string();
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "copyStyle", "slide": 2, "from": { "object": id, "text": [5, 0] }, "to": { "object": id, "paragraphs": [0] } }] }));
    assert!(err.contains("no paragraph"), "{err}");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "copyStyle", "slide": 2, "from": { "object": id, "text": [0, 0] }, "to": { "object": id } }] }));
    assert!(err.contains("one of them"), "{err}");
}

#[test]
fn reapply_layout_to_chosen_objects() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([{ "op": "update", "object": "title", "slide": 1, "frame": { "x": 5 } }]));
    assert!(slide(&c, 0).objects.iter().any(|o| o.frame.x == 5.0));
    edit(&c, json!([{ "op": "setSlide", "slide": 1, "reapplyLayout": ["title"] }]));
    assert!(!slide(&c, 0).objects.iter().any(|o| o.frame.x == 5.0), "заголовок вернулся на место макета");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 1, "reapplyLayout": "yes" }] }));
    assert!(err.contains("reapplyLayout"), "{err}");
}

#[test]
fn import_pptx_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([{ "op": "addSlide", "title": "Импорт" }]));
    call(&c, "export", json!({ "path": dir.path().join("d.pptx").to_str().unwrap() }));

    let c2 = console();
    let err = call_err(&c2, "import", json!({ "path": dir.path().join("d.pdf").to_str().unwrap() }));
    assert!(err.contains("pptx"), "{err}");
    let saved = dir.path().join("d.mykey");
    let out = call(&c2, "import", json!({ "path": dir.path().join("d.pptx").to_str().unwrap(), "saveAs": saved.to_str().unwrap() }));
    assert!(out.starts_with("imported"), "{out}");
    assert!(saved.exists());
    assert!(call(&c2, "read", json!({})).contains("Импорт"));
    // Как «Файл › Открыть…»: .pptx открывается и через open_document.
    let c3 = console();
    let out = call(&c3, "open_document", json!({ "path": dir.path().join("d.pptx").to_str().unwrap() }));
    assert!(out.starts_with("imported"), "{out}");
    assert!(call(&c3, "read", json!({})).contains("Импорт"));
}

#[test]
fn read_names_the_custom_theme_of_a_foreign_pptx() {
    use std::io::{Read, Write};
    let dir = tempfile::tempdir().unwrap();
    let c = console();
    call(&c, "new_document", json!({}));
    let ours = dir.path().join("ours.pptx");
    call(&c, "export", json!({ "path": ours.to_str().unwrap() }));
    // Тот же файл «из PowerPoint»: без нашей метки единиц и с чужим приложением в app.xml.
    let mut src = zip::ZipArchive::new(std::fs::File::open(&ours).unwrap()).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..src.len() {
        let mut f = src.by_index(i).unwrap();
        let name = f.name().unwrap_or_default().to_string();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).unwrap();
        if name == "docProps/app.xml" || name == "ppt/presentation.xml" {
            let mut x = String::from_utf8(buf).unwrap().replace("<Application>MyKeynote</Application>", "<Application>Microsoft Office PowerPoint</Application>");
            if let Some(start) = x.find("<p:ext uri=\"{3B7E2C51") {
                let end = start + x[start..].find("</p:ext>").unwrap() + "</p:ext>".len();
                x.replace_range(start..end, "");
            }
            buf = x.into_bytes();
        }
        out.start_file(&name, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(&buf).unwrap();
    }
    let foreign = dir.path().join("foreign.pptx");
    std::fs::write(&foreign, out.finish().unwrap().into_inner()).unwrap();

    let own = console();
    call(&own, "import", json!({ "path": ours.to_str().unwrap() }));
    let head = call(&own, "read", json!({}));
    assert!(!head.lines().next().unwrap().contains("Пользовательская"), "{head}");
    let other = console();
    call(&other, "import", json!({ "path": foreign.to_str().unwrap() }));
    let head = call(&other, "read", json!({}));
    assert!(head.lines().next().unwrap().contains("\"Пользовательская тема\""), "{head}");
}

#[test]
fn open_document_and_import_keynote_with_report() {
    fn varint(out: &mut Vec<u8>, mut v: u64) {
        loop {
            let mut b = (v & 0x7f) as u8;
            v >>= 7;
            if v != 0 {
                b |= 0x80;
            }
            out.push(b);
            if v == 0 {
                break;
            }
        }
    }
    fn pb_bytes(out: &mut Vec<u8>, f: u32, d: &[u8]) {
        varint(out, ((f as u64) << 3) | 2);
        varint(out, d.len() as u64);
        out.extend_from_slice(d);
    }
    fn pb_u64(out: &mut Vec<u8>, f: u32, v: u64) {
        varint(out, (f as u64) << 3);
        varint(out, v);
    }
    fn pb_ref(out: &mut Vec<u8>, f: u32, id: u64) {
        let mut r = Vec::new();
        pb_u64(&mut r, 1, id);
        pb_bytes(out, f, &r);
    }
    fn iwa_obj(id: u64, ty: u32, payload: &[u8]) -> Vec<u8> {
        let mut mi = Vec::new();
        pb_u64(&mut mi, 1, ty as u64);
        pb_u64(&mut mi, 3, payload.len() as u64);
        let mut ai = Vec::new();
        pb_u64(&mut ai, 1, id);
        pb_bytes(&mut ai, 2, &mi);
        let mut seg = Vec::new();
        varint(&mut seg, ai.len() as u64);
        seg.extend_from_slice(&ai);
        seg.extend_from_slice(payload);
        seg
    }
    // Собрать минимальный несжатый Snappy-кадр (literal chunk) в IWA.
    fn wrap_iwa_uncompressed(raw: &[u8]) -> Vec<u8> {
        let mut snappy = Vec::new();
        varint(&mut snappy, raw.len() as u64);
        for chunk in raw.chunks(60) {
            snappy.push(((chunk.len() - 1) as u8) << 2);
            snappy.extend_from_slice(chunk);
        }
        let len = snappy.len();
        let mut out = vec![0x00, (len & 0xff) as u8, ((len >> 8) & 0xff) as u8, ((len >> 16) & 0xff) as u8];
        out.extend_from_slice(&snappy);
        out
    }

    let mut doc_p = Vec::new();
    pb_ref(&mut doc_p, 2, 2);
    let mut tree = Vec::new();
    pb_ref(&mut tree, 2, 10);
    let mut show_p = Vec::new();
    pb_bytes(&mut show_p, 3, &tree);
    let mut node_p = Vec::new();
    pb_ref(&mut node_p, 2, 100);
    pb_u64(&mut node_p, 4, 1); // skipped = true
    let mut slide_p = Vec::new();
    pb_ref(&mut slide_p, 27, 200);
    pb_ref(&mut slide_p, 7, 300); // movie -> попадёт в отчёт потерь
    let mut note_p = Vec::new();
    pb_ref(&mut note_p, 1, 201);
    let mut storage_p = Vec::new();
    pb_bytes(&mut storage_p, 3, "Заметка Keynote".as_bytes());

    let mut raw = Vec::new();
    raw.extend_from_slice(&iwa_obj(1, 1, &doc_p));
    raw.extend_from_slice(&iwa_obj(2, 2, &show_p));
    raw.extend_from_slice(&iwa_obj(10, 4, &node_p));
    raw.extend_from_slice(&iwa_obj(100, 5, &slide_p));
    raw.extend_from_slice(&iwa_obj(200, 15, &note_p));
    raw.extend_from_slice(&iwa_obj(201, 2001, &storage_p));
    raw.extend_from_slice(&iwa_obj(300, 3007, &[])); // TSD.MovieArchive

    let iwa = wrap_iwa_uncompressed(&raw);
    let dir = tempfile::tempdir().unwrap();
    let key_path = dir.path().join("demo.key");
    std::fs::create_dir_all(key_path.join("Index")).unwrap();
    std::fs::write(key_path.join("Index/Document.iwa"), &iwa).unwrap();

    let c = console();
    let out = call(&c, "open_document", json!({ "path": key_path.to_str().unwrap() }));
    assert!(out.starts_with("imported"), "{out}");
    assert!(out.contains("not carried over:"), "{out}");
    assert!(out.contains("видео"), "{out}");
    let read = call(&c, "read", json!({ "detail": "text" }));
    assert!(read.contains("Заметка Keynote"), "{read}");

    let c2 = console();
    let saved = dir.path().join("demo.mykey");
    let out2 = call(&c2, "import", json!({ "path": key_path.to_str().unwrap(), "saveAs": saved.to_str().unwrap() }));
    assert!(out2.starts_with("imported"), "{out2}");
    assert!(saved.exists());
}

#[test]
fn fonts_lists_families_and_faces() {
    let c = console();
    let families = call(&c, "fonts", json!({}));
    let first = families.split(", ").next().unwrap().to_string();
    assert!(!first.is_empty());
    let faces = call(&c, "fonts", json!({ "family": first }));
    assert!(faces.contains("weight"), "{faces}");
    let err = call_err(&c, "fonts", json!({ "family": "Нет Такого" }));
    assert!(err.contains("fonts"), "{err}");
}

#[test]
fn help_has_every_topic_and_names_the_list_on_error() {
    let c = console();
    for topic in ["slides", "text", "shapes", "fill", "builds", "transitions", "tables", "images", "layouts", "show", "view"] {
        let t = call(&c, "help", json!({ "topic": topic }));
        assert!(t.len() > 200 && !t.contains("TODO"), "справка {topic}: {t}");
    }
    let err = call_err(&c, "help", json!({ "topic": "нет" }));
    assert!(err.contains("tables"), "{err}");
    let shapes = call(&c, "help", json!({ "topic": "shapes" }));
    assert!(shapes.contains("align {objects") && shapes.contains("distribute {objects"), "выравнивание и распределение в справке: {shapes}");
}

#[test]
fn pdf_with_notes_and_pptx_refuses_it() {
    let dir = tempfile::tempdir().unwrap();
    let c = console();
    call(&c, "new_document", json!({ "theme": "black" }));
    edit(&c, json!([{ "op": "addSlide", "title": "З", "notes": "заметка" }]));
    let plain = dir.path().join("a.pdf");
    let notes = dir.path().join("b.pdf");
    call(&c, "export", json!({ "path": plain.to_str().unwrap() }));
    call(&c, "export", json!({ "path": notes.to_str().unwrap(), "withNotes": true }));
    assert_ne!(std::fs::read(&plain).unwrap(), std::fs::read(&notes).unwrap());
    let err = call_err(&c, "export", json!({ "path": dir.path().join("c.pptx").to_str().unwrap(), "withNotes": true }));
    assert!(err.contains("withNotes"), "{err}");
    let white = dir.path().join("d.pdf");
    call(&c, "export", json!({ "path": white.to_str().unwrap(), "withoutBackground": true }));
    assert_ne!(std::fs::read(&plain).unwrap(), std::fs::read(&white).unwrap(), "без фона — другой PDF");
    let err = call_err(&c, "export", json!({ "path": dir.path().join("e.pptx").to_str().unwrap(), "withoutBackground": true }));
    assert!(err.contains("withoutBackground"), "{err}");
    // Галочки печати: лист A4 альбомом под широкий слайд, номера, имя и дата, комментарии.
    let sheet = dir.path().join("f.pdf");
    call(&c, "export", json!({ "path": sheet.to_str().unwrap(), "pageMargins": true, "slideNumbers": true, "nameAndDate": true, "withComments": true }));
    let raw = String::from_utf8_lossy(&std::fs::read(&sheet).unwrap()).into_owned();
    assert!(raw.contains("842") && raw.contains("595"), "страница — лист A4");
    let err = call_err(&c, "export", json!({ "path": sheet.to_str().unwrap(), "slideNumbers": true, "paper": "a3" }));
    assert!(err.contains("a4 or letter"), "{err}");
    let err = call_err(&c, "export", json!({ "path": sheet.to_str().unwrap(), "paper": "letter" }));
    assert!(err.contains("paper needs"), "{err}");
    let err = call_err(&c, "export", json!({ "path": dir.path().join("g.pptx").to_str().unwrap(), "slideNumbers": true }));
    assert!(err.contains("pdf only"), "{err}");
    // Как «Страницы: Выбранное» окна печати: только эти слайды.
    let picked = dir.path().join("h.pdf");
    let out = call(&c, "export", json!({ "path": picked.to_str().unwrap(), "slides": [2] }));
    assert!(out.contains("(1 slides"), "{out}");
    let err = call_err(&c, "export", json!({ "path": picked.to_str().unwrap(), "slides": [9] }));
    assert!(err.contains("not found"), "{err}");
    let err = call_err(&c, "export", json!({ "path": dir.path().join("i.pptx").to_str().unwrap(), "slides": [1] }));
    assert!(err.contains("pdf only"), "{err}");
}

#[test]
fn read_names_char_styles_and_presets() {
    let c = console();
    call(&c, "new_document", json!({}));
    let out = call(&c, "read", json!({}));
    assert!(out.contains("char styles:") && out.contains("style presets:"), "{out}");
}

#[test]
fn layout_ref_works_with_layout_prefix() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addLayout", "name": "Мой", "ref": "l" },
            { "op": "addText", "slide": "layout:$l", "text": "на макете" },
            { "op": "setSlide", "slide": "$l", "background": "#abcdef" },
            { "op": "addSlide", "layout": "$l" }
        ]),
    );
    let s = slide(&c, 1);
    let d = doc(&c);
    let objects = c.workspace().read(&d, |p| p.presentation().theme.layout(&s.layout).unwrap().objects.len()).unwrap();
    assert_eq!(objects, 1);
}

#[test]
fn objects_inside_a_group_can_be_updated() {
    let c = console();
    call(&c, "new_document", json!({}));
    let out = edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addShape", "slide": "$s", "shape": "rectangle", "frame": [0, 0, 100, 100], "ref": "a" },
            { "op": "addShape", "slide": "$s", "shape": "ellipse", "frame": [200, 0, 100, 100], "ref": "b" },
            { "op": "group", "objects": ["$a", "$b"] },
            { "op": "update", "object": "$a", "fill": "#123456" }
        ]),
    );
    let a = out.split_whitespace().find_map(|w| w.strip_prefix("$a=")).unwrap().to_string();
    edit(&c, json!([{ "op": "update", "object": a.clone(), "opacity": 0.5 }]));
    let s = slide(&c, 1);
    let ObjectContent::Group(g) = &s.objects[0].content else { panic!("{:?}", s.objects[0].content) };
    let m = g.objects.iter().find(|o| o.id.as_str() == a).unwrap();
    assert_eq!(m.opacity, 0.5);
    let ObjectContent::Shape(sh) = &m.content else { panic!() };
    assert!(matches!(sh.fill, mk_model::Fill::Solid { color } if color.to_hex() == "#123456"));
}

/// Объекты, которые ядро создаёт само (копия слайда, заполнители нового макета),
/// получают одни и те же id в пробной и настоящей правке: на них можно ссылаться
/// дальше в том же вызове.
#[test]
fn objects_created_by_the_core_can_be_used_in_the_same_edit() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "setSlide", "slide": "$s", "layout": "title-body" },
            { "op": "update", "object": "title", "slide": "$s", "text": "Новый заголовок" },
            { "op": "setSlide", "slide": 1, "title": false },
            { "op": "setSlide", "slide": 1, "title": true },
            { "op": "update", "object": "title", "slide": 1, "text": "Вернулся" },
            { "op": "duplicateSlide", "slide": "$s", "ref": "copy" },
            { "op": "update", "object": "title", "slide": "$copy", "text": "Копия" },
            { "op": "moveSlide", "slide": "$copy", "to": 1 }
        ]),
    );
    let text = call(&c, "read", json!({ "detail": "text" }));
    for t in ["Новый заголовок", "Вернулся", "Копия"] {
        assert!(text.contains(t), "{t}: {text}");
    }
}

#[test]
fn layout_placeholders_toggle_like_in_layout_mode() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([
        { "op": "addLayout", "name": "Пустой", "ref": "l" },
        { "op": "setSlide", "slide": "$l", "title": true, "slideNumber": true }
    ]));
    let read = call(&c, "read", json!({}));
    let id = read.split(|ch: char| ch.is_whitespace() || ch == ',').find(|w| w.starts_with("l_")).unwrap().to_string();
    let kinds = |c: &Console| {
        let d = doc(c);
        c.workspace()
            .read(&d, |p| p.presentation().theme.layout(&mk_model::LayoutId::from(id.as_str())).unwrap().objects.iter().filter_map(|o| o.placeholder).collect::<Vec<_>>())
            .unwrap()
    };
    assert_eq!(kinds(&c), vec![mk_model::PlaceholderKind::Title, mk_model::PlaceholderKind::SlideNumber]);
    edit(&c, json!([{ "op": "setSlide", "slide": format!("layout:{id}"), "title": false }]));
    assert_eq!(kinds(&c), vec![mk_model::PlaceholderKind::SlideNumber]);
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": format!("layout:{id}"), "notes": "x" }] }));
    assert!(err.contains("layout"), "{err}");
}

// ------------------------------------------------------------ показ

/// Окна показа понарошку: запоминает просьбы и ведёт себя как приложение.
#[derive(Default)]
struct FakePlayer {
    log: std::sync::Mutex<Vec<mk_agent::play::PlayRequest>>,
    status: std::sync::Mutex<mk_agent::play::PlayStatus>,
}

impl mk_agent::play::Player for FakePlayer {
    fn play(&self, r: mk_agent::play::PlayRequest) -> Result<mk_agent::play::PlayStatus, String> {
        use mk_agent::play::{PlayMove, PlayRequest};
        let mut st = self.status.lock().unwrap();
        match &r {
            PlayRequest::Start { windowed, .. } => {
                st.running = true;
                st.presenter = true;
                st.slide = Some(1);
                st.slides = Some(3);
                if let Some(w) = windowed {
                    st.windowed = *w;
                }
            }
            PlayRequest::Stop => *st = mk_agent::play::PlayStatus { windowed: st.windowed, ..Default::default() },
            PlayRequest::Go(PlayMove::Slide(n)) => st.slide = Some(*n),
            _ => {}
        }
        if !matches!(r, PlayRequest::Status) {
            self.log.lock().unwrap().push(r);
        }
        Ok(st.clone())
    }
}

#[test]
fn play_runs_the_slideshow_like_the_window() {
    use mk_agent::play::{PauseScreen, PlayMove, PlayRequest};
    let player = Arc::new(FakePlayer::default());
    let c = console().with_player(player.clone());
    call(&c, "new_document", json!({}));
    edit(&c, json!([{ "op": "addSlide" }, { "op": "addSlide" }]));
    let id = slide(&c, 1).id.clone();

    let err = call_err(&c, "play", json!({ "action": "next" }));
    assert!(err.contains("start"), "{err}");

    let out = call(&c, "play", json!({ "action": "start", "slide": 2, "mode": "window" }));
    assert!(out.contains("running") && out.contains("mode: window") && out.contains("slide 1 of 3"), "{out}");
    let out = call(&c, "play", json!({ "action": "goto", "slide": 3 }));
    assert!(out.contains("slide 3 of 3"), "{out}");
    for a in ["next", "prev", "nextSlide", "prevSlide", "skipNext", "first", "last", "back", "resume", "presenter", "swapDisplays"] {
        call(&c, "play", json!({ "action": a }));
    }
    call(&c, "play", json!({ "action": "pause", "screen": "white" }));
    call(&c, "play", json!({ "action": "start", "mode": "fullscreen", "presenter": false, "doc": doc(&c).0 }));
    let out = call(&c, "play", json!({ "action": "stop", "doc": doc(&c).0 }));
    assert!(out.contains("not running") && out.contains("fullscreen"), "{out}");

    let log = player.log.lock().unwrap().clone();
    assert_eq!(log[0], PlayRequest::Start { doc: doc(&c), slide: Some(id), windowed: Some(true), presenter: None });
    assert_eq!(log[1], PlayRequest::Go(PlayMove::Slide(3)));
    assert_eq!(&log[2..13], &[
        PlayRequest::Go(PlayMove::Next), PlayRequest::Go(PlayMove::Prev), PlayRequest::Go(PlayMove::NextSlide),
        PlayRequest::Go(PlayMove::PrevSlide), PlayRequest::Go(PlayMove::SkipNext), PlayRequest::Go(PlayMove::First),
        PlayRequest::Go(PlayMove::Last), PlayRequest::Go(PlayMove::Back), PlayRequest::Resume, PlayRequest::Presenter, PlayRequest::SwapDisplays,
    ]);
    assert_eq!(log[13], PlayRequest::Pause(PauseScreen::White));
    assert_eq!(log[14], PlayRequest::Start { doc: doc(&c), slide: None, windowed: Some(false), presenter: Some(false) });
    assert_eq!(log[15], PlayRequest::Stop);

    for (args, want) in [
        (json!({ "action": "goto", "slide": 9 }), "1..3"),
        (json!({ "action": "start", "mode": "tv" }), "window or fullscreen"),
        (json!({ "action": "dance" }), "goto"),
        (json!({ "action": "stop", "slide": 1 }), "does not take slide"),
    ] {
        call(&c, "play", json!({ "action": "start" }));
        let err = call_err(&c, "play", args);
        assert!(err.contains(want), "{err}");
    }
}

#[test]
fn play_without_the_app_says_to_open_it() {
    let c = console();
    call(&c, "new_document", json!({}));
    let err = call_err(&c, "play", json!({ "action": "start" }));
    assert!(err.contains("Open MyKeynote"), "{err}");
}

// ------------------------------------------------ по следам внешнего агента

#[test]
fn set_slide_takes_placeholder_text_like_add_slide() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([{ "op": "addSlide", "layout": "title-only", "title": "Было" }]));
    edit(&c, json!([
        { "op": "setSlide", "slide": 1, "title": "Совы", "subtitle": "Ночные охотники" },
        { "op": "setSlide", "slide": 2, "layout": "title-body", "title": "Стало", "body": "Пункт" }
    ]));
    // Подзаголовка у «Пунктов» нет и в Keynote — понятный отказ с подсказкой
    // (заголовок и тело, как в Keynote, включаются на любом макете).
    edit(&c, json!([{ "op": "addSlide", "layout": "bullets" }]));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "setSlide", "slide": 3, "subtitle": "Нельзя" }] }));
    assert!(err.contains("layout") && err.contains("addText"), "{err}");
    let text = call(&c, "read", json!({ "detail": "text" }));
    for want in ["Совы", "Ночные охотники", "Стало", "Пункт"] {
        assert!(text.contains(want), "нет «{want}»:\n{text}");
    }
    assert!(!text.contains("Было"), "{text}");
    // Флажок по-прежнему прячет заполнитель.
    edit(&c, json!([{ "op": "setSlide", "slide": 2, "body": false }]));
    assert!(slide(&c, 1).objects.iter().all(|o| o.placeholder != Some(mk_model::PlaceholderKind::Body)));
}

#[test]
fn objects_can_be_found_by_their_name() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "star", "frame": [100, 100, 200, 200], "name": "Звезда" },
        { "op": "setBuilds", "slide": 1, "builds": [{ "object": "Звезда", "effect": "appear" }] },
        { "op": "update", "object": "Звезда", "opacity": 0.5 }
    ]));
    let s = slide(&c, 0);
    let star = s.objects.iter().find(|o| o.name.as_deref() == Some("Звезда")).unwrap();
    assert_eq!(star.opacity, 0.5);
    assert_eq!(s.builds.len(), 1);
    edit(&c, json!([{ "op": "addShape", "slide": 1, "shape": "ellipse", "frame": [400, 100, 200, 200], "name": "Звезда" }]));
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": "Звезда", "opacity": 1 }] }));
    assert!(err.contains("several objects"), "{err}");
}

#[test]
fn a_line_may_have_zero_height() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "arrowLine", "frame": [100, 500, 600, 0] },
        { "op": "addShape", "slide": 1, "shape": "line", "frame": [100, 700, 600] }
    ]));
    let s = slide(&c, 0);
    let lines: Vec<_> = s.objects.iter().filter(|o| matches!(&o.content, ObjectContent::Shape(sh) if matches!(sh.geometry, mk_model::ShapeGeometry::Line { .. }))).collect();
    assert_eq!(lines.len(), 2);
    // Линия идёт по середине рамки: середина — там, где просили.
    assert_eq!(lines[0].frame.y + lines[0].frame.height / 2.0, 500.0);
    assert_eq!(lines[1].frame.y + lines[1].frame.height / 2.0, 700.0);
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [0, 0, 100, 0] }] }));
    assert!(err.contains("> 0"), "{err}");
}

#[test]
fn outline_shows_list_levels_and_short_image_id() {
    let dir = tempfile::tempdir().unwrap();
    let png = dir.path().join("a.png");
    image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 200, 10, 255])).save(&png).unwrap();
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([
        { "op": "addSlide", "layout": "title-body", "title": "Т", "body": "Верх\n\tНиз\n\t\tСовсем низ" },
        { "op": "addImage", "slide": 2, "path": png.to_str().unwrap(), "frame": [0, 0, 100, 100] }
    ]));
    let text = call(&c, "read", json!({ "slides": [2] }));
    assert!(text.contains(r#""Верх\n\tНиз\n\t\tСовсем низ""#), "{text}");
    let line = text.lines().find(|l| l.contains(" image ")).unwrap();
    let s = slide(&c, 1);
    let ObjectContent::Image(img) = &s.objects.last().unwrap().content else { panic!() };
    assert!(!line.contains(&img.media.to_string()), "полный хеш картинки только шумит: {line}");
    assert!(line.contains("media "), "{line}");
}

#[test]
fn new_document_lists_every_theme() {
    let spec = mk_agent::tool_specs().into_iter().find(|s| s.name == "new_document").unwrap();
    let desc = spec.input_schema["properties"]["theme"]["description"].as_str().unwrap().to_string();
    for t in mk_themes::builtin_themes() {
        assert!(desc.contains(&t.id.0), "в описании нет темы {}: {desc}", t.id.0);
    }
}

#[test]
fn new_document_theme_list_follows_theme_chooser_sections() {
    let spec = mk_agent::tool_specs().into_iter().find(|s| s.name == "new_document").unwrap();
    let desc = spec.input_schema["properties"]["theme"]["description"].as_str().unwrap().to_string();
    let mut at = 0;
    for (section, _) in mk_themes::theme_catalog().into_iter().filter(|(_, ids)| !ids.is_empty()) {
        let found = desc[at..].find(section).unwrap_or_else(|| panic!("раздел {section} не по порядку окна «Выбрать тему»: {desc}"));
        at += found + section.len();
    }
}

/// Как «Выбрать тему» › «Создать»: тема, размер слайда и язык сразу, отменять нечего.
#[test]
fn new_document_takes_theme_size_and_language() {
    let c = console();
    call(&c, "new_document", json!({ "theme": "black", "size": "standard", "language": "en", "region": "US" }));
    let d = doc(&c);
    let (theme, size, locale) = c.workspace().read(&d, |s| (s.presentation().theme.id.0.clone(), s.presentation().slide_size, s.presentation().locale.clone())).unwrap();
    assert_eq!(theme, "black");
    assert_eq!((size.width, size.height), (1024.0, 768.0));
    assert_eq!((locale.language.as_deref(), locale.region.as_deref()), (Some("en"), Some("US")));
    assert!(c.workspace().undo(&d, mk_core::Origin::Agent).unwrap().is_none(), "отменять нечего");
    call(&c, "new_document", json!({ "size": "wide" }));
    let size = c.workspace().read(&doc(&c), |s| s.presentation().slide_size).unwrap();
    assert_eq!((size.width, size.height), (1920.0, 1080.0));
    let err = call_err(&c, "new_document", json!({ "size": "huge" }));
    assert!(err.contains("size"), "{err}");
    let err = call_err(&c, "new_document", json!({ "region": "US" }));
    assert!(err.contains("language"), "регион без языка — ошибка: {err}");
    for empty in [json!({ "language": "" }), json!({ "language": " ", "region": "US" }), json!({ "language": "en", "region": "" })] {
        let err = call_err(&c, "new_document", empty.clone());
        assert!(err.contains("empty"), "пустой язык или регион — ошибка: {empty} → {err}");
    }
}

#[test]
fn export_says_what_went_into_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([{ "op": "addSlide" }, { "op": "setSlide", "slide": 2, "notes": "Скажи привет" }]));
    let pdf = dir.path().join("a.pdf");
    let out = call(&c, "export", json!({ "path": pdf.to_str().unwrap() }));
    assert!(out.contains("2 slides") && out.contains("without speaker notes"), "{out}");
    let out = call(&c, "export", json!({ "path": pdf.to_str().unwrap(), "withNotes": true }));
    assert!(out.contains("with speaker notes"), "{out}");
    let out = call(&c, "export", json!({ "path": dir.path().join("a.pptx").to_str().unwrap() }));
    assert!(out.contains("2 slides") && out.contains("notes, transitions and builds"), "{out}");
}

#[test]
fn pptx_export_lists_what_powerpoint_shows_simplified() {
    // Те же предупреждения, что окно «Предупреждения» в приложении.
    let dir = tempfile::tempdir().unwrap();
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([{ "op": "setSlide", "slide": 1, "transition": "swing" }]));
    let out = call(&c, "export", json!({ "path": dir.path().join("w.pptx").to_str().unwrap() }));
    assert!(out.contains("warnings:") && out.contains("Слайд 1:") && out.contains("Качели"), "{out}");
    let out = call(&c, "export", json!({ "path": dir.path().join("w.pdf").to_str().unwrap() }));
    assert!(!out.contains("warnings:"), "{out}");
}

#[test]
fn update_takes_a_frame_without_height_like_add() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([
        { "op": "addShape", "slide": 1, "shape": "rectangle", "frame": [100, 100, 200, 150], "name": "Б" },
        { "op": "addShape", "slide": 1, "shape": "arrowLine", "frame": [100, 500, 600], "name": "Л" },
        { "op": "update", "object": "Б", "frame": [300, 300, 400] },
        { "op": "update", "object": "Л", "frame": [200, 800, 900, 0] }
    ]));
    let s = slide(&c, 0);
    let b = s.objects.iter().find(|o| o.name.as_deref() == Some("Б")).unwrap();
    assert_eq!((b.frame.x, b.frame.y, b.frame.width, b.frame.height), (300.0, 300.0, 400.0, 150.0));
    let l = s.objects.iter().find(|o| o.name.as_deref() == Some("Л")).unwrap();
    assert_eq!((l.frame.x, l.frame.width, l.frame.y + l.frame.height / 2.0), (200.0, 900.0, 800.0));
}

#[test]
fn replace_text_like_find_and_replace_all() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([
        { "op": "addText", "slide": 1, "text": "Кот и кот", "ref": "t" },
        { "op": "setSlide", "slide": 1, "notes": "про кота" }
    ]));
    edit(&c, json!([{ "op": "replaceText", "find": "кот", "with": "пёс", "wholeWords": true }]));
    let s = slide(&c, 0);
    let texts: Vec<String> = s.objects.iter().filter_map(|o| o.text_content().map(|t| t.body.text())).collect();
    assert!(texts.contains(&"пёс и пёс".to_string()), "{texts:?}");
    assert_eq!(s.notes, "про кота", "целые слова: «кота» не трогаем");
    edit(&c, json!([{ "op": "replaceText", "find": "КОТ", "with": "пса" }]));
    assert_eq!(slide(&c, 0).notes, "про псаа");
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "replaceText", "find": "мышь", "with": "" }] }));
    assert!(err.contains("not found"), "{err}");
}

#[test]
fn table_row_grows_to_fit_cell_text() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["a", "b"], ["c", "d"]], "frame": [10, 20, 400, 80], "ref": "t" },
        ]),
    );
    let before = slide(&c, 1).objects[0].clone();
    let ObjectContent::Table(t0) = &before.content else { panic!() };
    let h0: Vec<f64> = t0.rows.iter().map(|r| r.height).collect();
    edit(&c, json!([{ "op": "update", "object": before.id.as_str(), "cells": [{ "row": 0, "col": 1, "text": "1\n2\n3\n4\n5\n6" }] }]));
    let after = slide(&c, 1).objects[0].clone();
    let ObjectContent::Table(t) = &after.content else { panic!() };
    assert!(t.rows[0].height > h0[0] * 2.0, "строка не выросла: {} → {}", h0[0], t.rows[0].height);
    assert_eq!(t.rows[1].height, h0[1]);
    assert!((after.frame.height - t.rows.iter().map(|r| r.height).sum::<f64>()).abs() < 1e-6);
}

/// Строка формулы дорастает под её результат — и когда правят ячейку, от которой
/// формула зависит, даже в другой таблице слайда.
#[test]
fn formula_row_grows_to_its_result_after_the_source_is_edited() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["=Таблица 2::A1", "b"]], "frame": [10, 20, 400, 40], "ref": "t" },
            { "op": "addTable", "slide": "$s", "rows": [["коротко"]], "frame": [10, 300, 800, 40], "ref": "u" },
        ]),
    );
    let objects = slide(&c, 1).objects.clone();
    let ObjectContent::Table(t0) = &objects[0].content else { panic!() };
    let h0 = t0.rows[0].height;
    let long = "очень длинный текст, который в узком столбце первой таблицы переносится на много строк";
    edit(&c, json!([{ "op": "update", "object": objects[1].id.as_str(), "cells": [{ "row": 0, "col": 0, "text": long }] }]));
    let after = slide(&c, 1).objects[0].clone();
    let ObjectContent::Table(t) = &after.content else { panic!() };
    assert!(t.rows[0].height > h0 * 2.0, "строка формулы не выросла: {h0} → {}", t.rows[0].height);
    assert!((after.frame.height - t.rows.iter().map(|r| r.height).sum::<f64>()).abs() < 1e-6);
}

#[test]
fn formula_row_grows_when_its_table_is_added_after_the_long_source() {
    let c = console();
    call(&c, "new_document", json!({}));
    let long = "очень длинный текст, который в узком столбце первой таблицы переносится на много строк";
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [[long]], "frame": [10, 300, 800, 40], "ref": "u" },
            { "op": "addTable", "slide": "$s", "rows": [["=Таблица 1::A1", "b"]], "frame": [10, 20, 400, 40], "ref": "t" },
        ]),
    );
    let t = slide(&c, 1).objects[1].clone();
    let ObjectContent::Table(table) = &t.content else { panic!() };
    assert!(table.rows[0].height > 80.0, "строка формулы не выросла после addTable: {}", table.rows[0].height);
    assert!((t.frame.height - table.rows.iter().map(|r| r.height).sum::<f64>()).abs() < 1e-6);
}

#[test]
fn row_height_set_by_hand_survives_an_unrelated_edit_of_the_slide() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["=Таблица 2::A1"]], "frame": [10, 20, 200, 40], "ref": "t" },
            { "op": "addTable", "slide": "$s", "rows": [["длинный текст источника, который в узком столбце формулы переносится"]], "frame": [10, 300, 800, 40], "ref": "u" },
            { "op": "addShape", "slide": "$s", "shape": "rectangle", "frame": [500, 20, 50, 50], "ref": "r" },
        ]),
    );
    let ids: Vec<String> = slide(&c, 1).objects.iter().map(|o| o.id.as_str().to_string()).collect();
    let height = |c: &Console| {
        let ObjectContent::Table(t) = &slide(c, 1).objects[0].content else { panic!() };
        t.rows[0].height
    };
    assert!(height(&c) > 60.0, "строка формулы выросла при addTable: {}", height(&c));
    // Высоту задали вручную ниже текста — Keynote обрезает, а не растит.
    edit(&c, json!([{ "op": "update", "object": ids[0], "rowHeights": [30] }]));
    assert_eq!(height(&c), 30.0, "ручная высота сразу");
    edit(&c, json!([{ "op": "update", "object": ids[2], "fill": "#ff0000" }]));
    assert_eq!(height(&c), 30.0, "перекраска фигуры строку не растит");
    // Результат формулы поменялся — строка дорастает.
    edit(&c, json!([{ "op": "update", "object": ids[1], "cells": [{ "row": 0, "col": 0, "text": "другой длинный текст источника, тоже в несколько строк в узком столбце" }] }]));
    assert!(height(&c) > 60.0, "новый результат формулы растит строку: {}", height(&c));
}

#[test]
fn formula_row_in_a_group_grows_and_the_group_frame_follows() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            // Группа встанет после «u», и «u» станет «Таблица 1».
            { "op": "addTable", "slide": "$s", "rows": [["=Таблица 1::A1", "b"]], "frame": [10, 20, 400, 40], "ref": "t" },
            { "op": "addTable", "slide": "$s", "rows": [["коротко"]], "frame": [10, 300, 800, 40], "ref": "u" },
            { "op": "addShape", "slide": "$s", "shape": "rectangle", "frame": [500, 20, 50, 50], "ref": "r" },
            { "op": "group", "objects": ["$t", "$r"], "ref": "g" },
        ]),
    );
    let objects = slide(&c, 1).objects.clone();
    let group = objects.iter().find(|o| matches!(o.content, ObjectContent::Group(_))).unwrap().clone();
    let source = objects.iter().find(|o| matches!(o.content, ObjectContent::Table(_))).unwrap().id.clone();
    let long = "очень длинный текст, который в узком столбце первой таблицы переносится на много строк";
    edit(&c, json!([{ "op": "update", "object": source.as_str(), "cells": [{ "row": 0, "col": 0, "text": long }] }]));
    let after = slide(&c, 1).objects.iter().find(|o| o.id == group.id).unwrap().clone();
    let ObjectContent::Group(g) = &after.content else { panic!() };
    let t = g.objects.iter().find(|o| matches!(o.content, ObjectContent::Table(_))).unwrap();
    let ObjectContent::Table(table) = &t.content else { panic!() };
    assert!(table.rows[0].height > 80.0, "строка формулы в группе не выросла: {}", table.rows[0].height);
    assert!(after.frame.height > group.frame.height + 40.0, "рамка группы не пересчитана: {} → {}", group.frame.height, after.frame.height);
    assert!((after.frame.y + after.frame.height - (t.frame.y + t.frame.height)).abs() < 1e-6);
}

#[test]
fn widened_merge_is_reported_and_unmerge_keeps_controls_out_of_empty_cells() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["a", "b", "c"], ["d", "e", "f"], ["g", "h", "i"]], "ref": "t" },
            { "op": "update", "object": "$t", "cells": [{ "row": 0, "col": 1, "rowSpan": 2 }] },
        ]),
    );
    let id = slide(&c, 1).objects[0].id.as_str().to_string();
    // A1:B1 задевает слитую B1:B2 — область расширяется до A1:B2, и ответ об этом говорит.
    let out = edit(&c, json!([{ "op": "update", "object": id, "slide": 2, "cells": [{ "row": 0, "col": 0, "colSpan": 2 }] }]));
    assert!(out.contains("widened") && out.contains("rowSpan 2"), "ответ сообщает о расширении: {out}");
    let ObjectContent::Table(t) = &slide(&c, 1).objects[0].content else { panic!() };
    assert_eq!((t.rows[0].cells[0].col_span, t.rows[0].cells[0].row_span), (2, 2));
    // Флажок слитой ячейки не размножается при разъединении, оформление — да.
    edit(&c, json!([{ "op": "update", "object": id, "slide": 2, "cells": [{ "row": 0, "col": 0, "format": "checkbox", "fill": "#ff0000" }] }]));
    edit(&c, json!([{ "op": "update", "object": id, "slide": 2, "cells": [{ "row": 0, "col": 0, "colSpan": 1, "rowSpan": 1 }] }]));
    let ObjectContent::Table(t) = &slide(&c, 1).objects[0].content else { panic!() };
    assert!(t.rows[0].cells[0].format.is_some(), "у левой верхней флажок остаётся");
    assert!(t.rows[0].cells[1].format.is_none() && t.rows[1].cells[0].format.is_none(), "пустые ячейки без флажка");
    assert!(matches!(&t.rows[0].cells[1].fill, mk_model::Fill::Solid { .. }), "заливка переходит в пустые ячейки");
}

#[test]
fn table_formulas_show_their_results_to_the_agent() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["Цена", "Кол-во", "Сумма"], ["10", "3", "=A2*B2"], ["2,5", "4", "=A3*B3"], ["", "Итого", "=SUM(C2:C3)"]], "ref": "t" }
        ]),
    );
    let s = slide(&c, 1);
    let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
    assert_eq!(t.rows[3].cells[2].raw_text(), "=SUM(C2:C3)", "в ячейке остаётся формула");
    assert_eq!(t.value_text(3, 2), "40");
    let read = call(&c, "read", json!({}));
    assert!(read.contains("=A2*B2 → 30") && read.contains("=SUM(C2:C3) → 40"), "{read}");
}

#[test]
fn formula_reads_another_table_of_the_slide_by_name() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["Цена", "7"]], "ref": "a" },
            { "op": "addTable", "slide": "$s", "rows": [["=Таблица 1::B1*2"]], "ref": "b" }
        ]),
    );
    let read = call(&c, "read", json!({}));
    assert!(read.contains("table \"Таблица 1\"") && read.contains("table \"Таблица 2\""), "агент видит имена таблиц: {read}");
    assert!(read.contains("=Таблица 1::B1*2 → 14"), "{read}");
}

#[test]
fn formula_error_reads_with_its_reason() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(&c, json!([{ "op": "addSlide", "layout": "blank", "ref": "s" }, { "op": "addTable", "slide": "$s", "rows": [["5", "=A1/0"]], "ref": "t" }]));
    let read = call(&c, "read", json!({}));
    assert!(read.contains("=A1/0 → Ошибка (Невозможно делить числа на ноль.)"), "{read}");
}

#[test]
fn agent_runs_every_item_of_the_column_and_row_menus() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["a", "b"], ["длинный текст в ячейке", "2"]], "columns": [100, 100], "ref": "t" },
        ]),
    );
    let table = |c: &_| {
        let s = slide(c, 1);
        let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
        (t.clone(), s.objects[0].frame)
    };
    let id = slide(&c, 1).objects[0].id.clone();
    let id = id.as_str();
    // «Скопировать» + «Вставить», «Вставить в текущем стиле», «Вырезать».
    edit(&c, json!([{ "op": "update", "object": id, "copyCells": { "from": [0, 0, 1, 0], "to": [0, 2] } }]));
    let (t, frame) = table(&c);
    assert_eq!(t.rows.iter().map(|r| r.cells[2].raw_text()).collect::<Vec<_>>(), vec!["a", "длинный текст в ячейке"]);
    assert_eq!(frame.width, t.columns.iter().sum::<f64>(), "рамка — по таблице");
    edit(&c, json!([{ "op": "update", "object": id, "copyCells": { "from": [0, 1, 0, 1], "to": [1, 1], "cut": true, "matchStyle": true } }]));
    let (t, _) = table(&c);
    assert_eq!((t.rows[0].cells[1].raw_text(), t.rows[1].cells[1].raw_text()), (String::new(), "b".to_string()));
    // «Переносить по словам» и «Очистить все».
    edit(&c, json!([{ "op": "update", "object": id, "wrapCells": { "cells": [0, 0, 1, 0], "wrap": false } }]));
    assert!(table(&c).0.rows.iter().all(|r| r.cells[0].no_wrap));
    edit(&c, json!([{ "op": "update", "object": id, "clearCells": [0, 2, 1, 2] }]));
    assert!(table(&c).0.rows.iter().all(|r| r.cells[2].raw_text().is_empty()));
    // Автозаполнение жёлтой точкой.
    edit(&c, json!([{ "op": "update", "object": id, "cells": [{ "row": 0, "col": 2, "text": "Пункт 1" }] }]));
    edit(&c, json!([{ "op": "update", "object": id, "autofill": { "cells": [0, 2, 0, 2], "down": 1 } }]));
    assert_eq!(table(&c).0.rows[1].cells[2].raw_text(), "Пункт 2");
    // Длинный текст: строка дорастает, как в редакторе.
    let long = "очень длинный текст, который никак не помещается в одну строку узкой ячейки, шаг 1";
    edit(&c, json!([{ "op": "update", "object": id, "rowHeights": [40, 40], "cells": [{ "row": 0, "col": 2, "text": long }] }]));
    let before = table(&c).0.rows[1].height;
    edit(&c, json!([{ "op": "update", "object": id, "autofill": { "cells": [0, 2, 0, 2], "down": 1 } }]));
    let (t, frame) = table(&c);
    assert!(t.rows[1].height > before, "строка дорастает под текст: {} → {}", before, t.rows[1].height);
    assert_eq!(frame.height, t.rows.iter().map(|r| r.height).sum::<f64>());
    edit(&c, json!([{ "op": "update", "object": id, "clearCells": [0, 2, 1, 2] }]));
    // «Подогнать ширину / высоту под размер содержимого».
    edit(&c, json!([{ "op": "update", "object": id, "rowHeights": [200, 200], "fitColumns": [0, 0] }]));
    let (t, _) = table(&c);
    assert!(t.columns[0] > 100.0, "столбец раздвинулся под длинный текст: {:?}", t.columns);
    edit(&c, json!([{ "op": "update", "object": id, "fitRows": true }]));
    let (t, frame) = table(&c);
    assert!(t.rows.iter().all(|r| r.height < 200.0), "строки сжались до текста: {:?}", t.rows.iter().map(|r| r.height).collect::<Vec<_>>());
    assert_eq!(frame.height, t.rows.iter().map(|r| r.height).sum::<f64>());
    // «Добавить строку заголовков выше» и «Преобразовать в строку заголовков».
    edit(&c, json!([{ "op": "update", "object": id, "rowHeights": [150, 150] }]));
    edit(&c, json!([{ "op": "update", "object": id, "header": 1, "addHeaderRowAbove": 1 }]));
    let (t, frame) = table(&c);
    assert_eq!((t.header_rows, t.rows.len(), t.rows[1].cells[0].raw_text()), (2, 3, String::new()));
    assert_eq!(frame.height, t.rows.iter().map(|r| r.height).sum::<f64>());
    assert!((frame.height - 300.0).abs() < 0.01, "как в Keynote, общая высота таблицы та же: {:?}", t.rows.iter().map(|r| r.height).collect::<Vec<_>>());
    assert!(t.rows[1].height < t.rows[0].height, "новая строка — по одной строке текста");
    // Строка 2 — последняя строка тела: в заголовок её не превратить, тело не пустеет (как у Keynote).
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "convertToHeaderRow": 2 }] }));
    assert!(err.contains("convertToHeaderRow"), "{err}");
    edit(&c, json!([{ "op": "update", "object": id, "insertRow": 3 }]));
    edit(&c, json!([{ "op": "update", "object": id, "convertToHeaderRow": 2 }]));
    let (t, _) = table(&c);
    assert_eq!((t.header_rows, t.rows.len()), (3, 4));
    edit(&c, json!([{ "op": "update", "object": id, "addHeaderRowBelow": 0 }]));
    let (t, _) = table(&c);
    assert_eq!((t.header_rows, t.rows.len(), t.rows[1].cells[0].raw_text()), (4, 5, String::new()));
    for key in ["convertToHeaderRow", "addHeaderRowAbove"] {
        let mut op = json!({ "op": "update", "object": id });
        op[key] = json!(0);
        let err = call_err(&c, "edit", json!({ "ops": [op] }));
        assert!(err.contains(key), "{err}");
    }
    for (op, key) in [(json!({ "clearCells": [0, 0, 5, 0] }), "clearCells"), (json!({ "copyCells": { "from": [0, 0] } }), "copyCells"), (json!({ "wrapCells": { "cells": [0, 0, 0, 0] } }), "wrapCells"), (json!({ "autofill": { "cells": [0, 0, 0, 0] } }), "autofill")] {
        let mut op = op;
        op["op"] = json!("update");
        op["object"] = json!(id);
        let err = call_err(&c, "edit", json!({ "ops": [op] }));
        assert!(err.contains(key), "{err}");
    }
}

#[test]
fn read_shows_typed_money_and_money_totals() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "setLocale", "language": "ru", "region": "RU" },
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["$5", "$7", "=СУММ(A1:B1)"]], "ref": "t" },
        ]),
    );
    let out = call(&c, "read", json!({})).replace('\u{a0}', " ");
    assert!(out.contains("$5 → 5 $") && out.contains("$7 → 7 $"), "{out}");
    assert!(out.contains("=СУММ(A1:B1) → 12 $"), "{out}");
}

#[test]
fn custom_cell_format_from_tokens() {
    let c = console();
    call(&c, "new_document", json!({}));
    edit(
        &c,
        json!([
            { "op": "addSlide", "layout": "blank", "ref": "s" },
            { "op": "addTable", "slide": "$s", "rows": [["15000", "готово"]], "ref": "t" },
            { "op": "update", "object": "$t", "cells": [
                { "row": 0, "col": 0, "format": { "type": "custom", "name": "Тысячи", "tokens": ["integer", "space", { "type": "scale", "unit": "thousands" }] } },
                { "row": 0, "col": 1, "format": { "type": "custom", "kind": "text", "tokens": [{ "type": "literal", "text": "Итог: " }, "cellText"] } }
            ] }
        ]),
    );
    let s = slide(&c, 1);
    let ObjectContent::Table(t) = &s.objects[0].content else { panic!() };
    assert_eq!(t.rows[0].cells[0].display(), mk_model::CellValue::Text("15\u{a0}K".into()));
    assert_eq!(t.rows[0].cells[1].display(), mk_model::CellValue::Text("Итог: готово".into()));
    let Some(mk_model::CellFormat::Custom { name, .. }) = &t.rows[0].cells[1].format else { panic!() };
    assert_eq!(name, "Пользовательский формат", "имя по умолчанию — как у Keynote");
    let id = s.objects[0].id.as_str().to_string();
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "slide": 2, "cells": [{ "row": 0, "col": 0, "format": { "type": "custom", "tokens": ["year"] } }] }] }));
    assert!(err.contains("tokens"), "{err}");
    // Знаков после запятой — не больше 10, как в окне.
    let err = call_err(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "slide": 2, "cells": [{ "row": 0, "col": 0, "format": { "type": "custom", "tokens": ["integer", { "type": "decimals", "places": 255 }] } }] }] }));
    assert!(err.contains("1..=10"), "{err}");
}
