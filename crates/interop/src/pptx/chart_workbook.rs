//! Встроенная книга xlsx с данными диаграммы. Keynote без неё диаграмму из PPTX не берёт:
//! кэша в chartN.xml ему мало. Ячейки те же, что в формулах серий `chart_xml`:
//! в строке 1 имена серий (B, C, …), в столбце A категории (у точечной и пузырьковой — X первой серии),
//! под именами значения; X остальных серий и размеры пузырьков — в своих столбцах за ними
//! (`x_column`, `size_column`). Нечисловые значения (NaN, бесконечность) — пустые ячейки.

use super::chart::{column, size_column, x_column};
use super::xml::escape;
use mk_model::ChartObject;
use std::collections::BTreeMap;
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

pub(crate) const WORKBOOK_CT: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
pub(crate) const PACKAGE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/package";

enum Cell {
    Text(String),
    Number(f64),
}

fn number(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 { format!("{}", v as i64) } else { v.to_string() }
}

fn sheet_xml(c: &ChartObject) -> String {
    // строка → столбец → ячейка
    let mut rows: BTreeMap<usize, Vec<(usize, Cell)>> = BTreeMap::new();
    let mut put = |row: usize, col: usize, cell: Option<Cell>| {
        if let Some(cell) = cell {
            rows.entry(row).or_default().push((col, cell));
        }
    };
    let finite = |v: Option<f64>| v.filter(|v| v.is_finite()).map(Cell::Number);
    if !c.kind.xy() {
        for (i, name) in c.categories.iter().enumerate() {
            put(i + 2, 0, Some(Cell::Text(name.clone())));
        }
    }
    for (s, series) in c.series.iter().enumerate() {
        put(1, s + 1, Some(Cell::Text(series.name.clone())));
        for (i, v) in series.values.iter().enumerate() {
            put(i + 2, s + 1, finite(*v));
            if c.kind.xy() {
                put(i + 2, x_column(c, s), finite(series.x_at(i)));
            }
            if c.kind.bubbles() {
                put(i + 2, size_column(c, s), finite(series.size_at(i)));
            }
        }
    }
    let mut s = String::from(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>"#);
    for (row, mut cells) in rows {
        cells.sort_by_key(|(col, _)| *col);
        s.push_str(&format!(r#"<row r="{row}">"#));
        for (col, cell) in cells {
            let r = format!("{}{row}", column(col));
            match cell {
                Cell::Text(t) => s.push_str(&format!(r#"<c r="{r}" t="inlineStr"><is><t>{}</t></is></c>"#, escape(&t))),
                Cell::Number(v) => s.push_str(&format!(r#"<c r="{r}"><v>{}</v></c>"#, number(v))),
            }
        }
        s.push_str("</row>");
    }
    s.push_str("</sheetData></worksheet>");
    s
}

/// Книга xlsx с одним листом Sheet1 — данными диаграммы.
pub(crate) fn chart_workbook(c: &ChartObject) -> Vec<u8> {
    const DECL: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
    let parts: [(&str, String); 5] = [
        ("[Content_Types].xml", format!(r#"{DECL}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#)),
        ("_rels/.rels", format!(r#"{DECL}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#)),
        ("xl/workbook.xml", format!(r#"{DECL}<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#)),
        ("xl/_rels/workbook.xml.rels", format!(r#"{DECL}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#)),
        ("xl/worksheets/sheet1.xml", sheet_xml(c)),
    ];
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, xml) in parts {
        // Запись в память не падает.
        zip.start_file(name, deflated).expect("zip в памяти");
        zip.write_all(xml.as_bytes()).expect("zip в памяти");
    }
    zip.finish().expect("zip в памяти").into_inner()
}
