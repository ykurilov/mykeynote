//! `update {cellStyle}`: оформление многих ячеек таблицы одной правкой, как выделить
//! в Keynote строку, столбец, диапазон или всю таблицу и задать заливку, шрифт,
//! цвет, выравнивание и рамку. Текст ячеек не меняется.
use serde_json::Value;

use mk_model::*;

use super::table;
use crate::output::{AResult, AgentError};
use crate::values::{apply_text_style, parse_fill, Fields, MediaSink, OwnParagraphValues};

/// `v` — одно оформление или список; каждое: `rows?`, `cols?` (по умолчанию все),
/// `fill?`, `style?` и поля ячейки (`borders`, `format`, `highlights`, `wrap`).
/// Строки и столбцы — клетки сетки: объединённая ячейка, задетая хоть одной клеткой,
/// оформляется целиком. Возвращает начала ячеек с новым шрифтом — их строки дорастают под текст.
pub(super) fn apply_cell_style(t: &mut TableObject, v: &Value, theme: &Theme, media: &mut dyn MediaSink) -> AResult<Vec<(usize, usize)>> {
    let mut restyled = Vec::new();
    let list: Vec<&Value> = match v {
        Value::Array(a) => a.iter().collect(),
        v => vec![v],
    };
    for (i, item) in list.into_iter().enumerate() {
        let ctx = |e: AgentError| e.context(format!("cellStyle[{i}]"));
        let f = Fields::of(item, "cellStyle")?;
        f.allow(&[&["rows", "cols", "fill", "style"][..], table::CELL_FIELDS].concat()).map_err(ctx)?;
        let rows = span(f.get("rows"), "rows", t.rows.len(), t.header_rows as usize, t.footer_rows as usize).map_err(ctx)?;
        let cols = span(f.get("cols"), "cols", t.columns.len(), t.header_columns as usize, 0).map_err(ctx)?;
        let fill = match f.get("fill") {
            Some(v) => Some(parse_fill(v, theme, media).map_err(ctx)?),
            None => None,
        };
        let mut owners: Vec<(usize, usize)> = rows.flat_map(|r| cols.clone().map(move |c| (r, c))).filter_map(|(r, c)| t.cell_owner(r, c)).collect();
        owners.sort_unstable();
        owners.dedup();
        for (r, c) in owners {
            let Some(cell) = t.cell_at_mut(r, c) else { continue };
            if let Some(fill) = &fill {
                cell.fill = fill.clone();
            }
            if let Some(s) = f.get("style") {
                apply_text_style(&mut cell.text, s, theme, OwnParagraphValues::Clear).map_err(ctx)?;
                restyled.push((r, c));
            }
            table::apply_cell_fields(cell, &f, theme).map_err(ctx)?;
        }
    }
    Ok(restyled)
}

/// Строки или столбцы: номер, `[first, last]` (с 0, включительно), `"all"` (по умолчанию),
/// `"header"`, `"body"`, `"footer"` (у столбцов `"header"` — столбцы-заголовки).
fn span(v: Option<&Value>, key: &str, count: usize, header: usize, footer: usize) -> AResult<std::ops::Range<usize>> {
    if count == 0 {
        return Err(AgentError::new(format!("{key}: the table is empty")));
    }
    let last = count - 1;
    let usage = || AgentError::new(format!("{key}: index 0..{last}, [first, last], or \"all\", \"header\", \"body\"{}", if key == "rows" { ", \"footer\"" } else { "" }));
    let range = match v {
        None => 0..count,
        Some(Value::String(s)) => match s.as_str() {
            "all" => 0..count,
            "header" => 0..header.min(count),
            "body" => header.min(count)..count.saturating_sub(footer).max(header.min(count)),
            "footer" if key == "rows" => count.saturating_sub(footer)..count,
            _ => return Err(usage()),
        },
        Some(Value::Number(n)) => match n.as_u64() {
            Some(i) if (i as usize) < count => i as usize..i as usize + 1,
            _ => return Err(usage()),
        },
        Some(Value::Array(a)) => match (a.first().and_then(Value::as_u64), a.get(1).and_then(Value::as_u64), a.len()) {
            (Some(x), Some(y), 2) if x <= y && (y as usize) < count => x as usize..y as usize + 1,
            _ => return Err(usage()),
        },
        Some(_) => return Err(usage()),
    };
    if range.is_empty() {
        return Err(AgentError::new(format!("{key}: the table has no such {key} ({key} {})", v.map(|v| v.to_string()).unwrap_or_default())));
    }
    Ok(range)
}
