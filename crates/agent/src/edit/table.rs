//! Поля таблицы операции `update`, как вкладки «Таблица» и «Ячейка» в Keynote:
//! заголовки и итоги, линии сетки, контур, чередование строк, оформление частей;
//! у ячеек — формат данных, рамка, выделение по условию и перенос текста.
use serde_json::Value;

use mk_model::*;

use crate::output::{AResult, AgentError};
use crate::values::{parse_color, parse_stroke, Fields};

/// Поля таблицы в `update` (кроме структуры и ячеек).
pub(super) const TABLE_FIELDS: &[&str] = &["headerColumns", "footer", "gridlines", "outline", "titleInOutline", "alternatingRows", "look"];

/// Поля ячейки в `cells:[…]` сверх текста, заливки, стиля и объединения.
pub(super) const CELL_FIELDS: &[&str] = &["format", "borders", "highlights", "wrap"];

/// Число строк, которое правка просит у поля `key` («header», «footer»): true — 1, false — 0.
pub(super) fn requested_rows(f: &Fields, key: &str) -> Option<u32> {
    match f.get(key)? {
        Value::Bool(b) => Some(*b as u32),
        v => v.as_u64().map(|n| n.min(u32::MAX as u64) as u32),
    }
}

pub(super) fn apply_table_fields(t: &mut TableObject, f: &Fields, theme: &Theme) -> AResult<()> {
    let count = |key: &str, max: usize| -> AResult<Option<u32>> {
        match f.get(key) {
            None => Ok(None),
            Some(Value::Bool(b)) => Ok(Some(*b as u32)),
            Some(v) => v
                .as_u64()
                .filter(|n| *n as usize <= max)
                .map(|n| Some(n as u32))
                .ok_or_else(|| AgentError::new(format!("{key} must be true/false or a count 0..{max}"))),
        }
    };
    // Как у Keynote (замер 01.12) и в окне: до 5 и хотя бы один столбец остаётся телом.
    if let Some(n) = count("headerColumns", t.columns.len().saturating_sub(1).min(5))? {
        t.header_columns = n;
    }
    // Итоги — как у Keynote (замер 02.12): до 5 и хотя бы одна строка остаётся телом.
    if let Some(n) = count("footer", t.max_footer_rows() as usize)? {
        t.footer_rows = n;
    }
    if let Some(v) = f.get("gridlines") {
        let mut g = t.gridlines();
        match v {
            Value::Bool(b) => g = TableGridlines { body_horizontal: *b, body_vertical: *b, header_rows: *b, header_columns: *b, footer_rows: *b },
            _ => {
                let gf = Fields::of(v, "gridlines")?;
                gf.allow(&["horizontal", "vertical", "headerRows", "headerColumns", "footer"])?;
                for (key, slot) in [
                    ("horizontal", &mut g.body_horizontal),
                    ("vertical", &mut g.body_vertical),
                    ("headerRows", &mut g.header_rows),
                    ("headerColumns", &mut g.header_columns),
                    ("footer", &mut g.footer_rows),
                ] {
                    if let Some(b) = gf.bool(key)? {
                        *slot = b;
                    }
                }
            }
        }
        t.gridlines = Some(g);
    }
    if let Some(v) = f.get("outline") {
        t.outline = parse_stroke(v, theme).map_err(|e| e.context("outline"))?;
    }
    if let Some(b) = f.bool("titleInOutline")? {
        t.title_in_outline = b;
    }
    if let Some(v) = f.get("alternatingRows") {
        t.alternating_rows = optional_color(v, theme).map_err(|e| e.context("alternatingRows"))?;
    }
    if let Some(v) = f.get("look") {
        let lf = Fields::of(v, "look")?;
        lf.allow(&["bodyFill", "headerFill", "headerColumnFill", "footerFill", "headerText", "bodyText", "separator"])?;
        let mut look = t.look.clone().unwrap_or_default();
        for (key, slot) in [
            ("bodyFill", &mut look.body_fill),
            ("headerFill", &mut look.header_row_fill),
            ("headerColumnFill", &mut look.header_column_fill),
            ("footerFill", &mut look.footer_fill),
        ] {
            if let Some(c) = lf.get(key) {
                *slot = optional_color(c, theme).map_err(|e| e.context(format!("look.{key}")))?.map(Fill::solid).unwrap_or(Fill::None);
            }
        }
        for (key, slot) in [("headerText", &mut look.header_text_color), ("bodyText", &mut look.body_text_color)] {
            if let Some(c) = lf.get(key) {
                *slot = optional_color(c, theme).map_err(|e| e.context(format!("look.{key}")))?;
            }
        }
        if let Some(s) = lf.get("separator") {
            look.separator = parse_stroke(s, theme).map_err(|e| e.context("look.separator"))?;
        }
        t.look = Some(look);
    }
    Ok(())
}

/// Цвет или "none"/null — без цвета.
fn optional_color(v: &Value, theme: &Theme) -> AResult<Option<Color>> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) if s == "none" => Ok(None),
        v => parse_color(v, theme).map(Some),
    }
}

pub(super) fn apply_cell_fields(cell: &mut TableCell, f: &Fields, theme: &Theme) -> AResult<()> {
    if let Some(v) = f.get("format") {
        cell.format = parse_format(v)?;
    }
    if let Some(v) = f.get("borders") {
        cell.borders = parse_borders(v, theme)?;
    }
    if let Some(wrap) = f.bool("wrap")? {
        cell.no_wrap = !wrap;
    }
    if let Some(v) = f.get("highlights") {
        cell.highlights = match v {
            Value::Null => Vec::new(),
            Value::String(s) if s == "none" => Vec::new(),
            Value::Array(list) => list.iter().enumerate().map(|(i, r)| parse_rule(r, theme).map_err(|e| e.context(format!("highlights[{i}]")))).collect::<AResult<_>>()?,
            _ => return Err(AgentError::new("highlights must be a list of rules or \"none\"")),
        };
    }
    Ok(())
}

fn parse_format(v: &Value) -> AResult<Option<CellFormat>> {
    let (kind, ff) = match v {
        Value::Null => return Ok(None),
        Value::String(s) => (s.as_str(), None),
        Value::Object(_) => {
            let ff = Fields::of(v, "format")?;
            (ff.req_str("type")?, Some(ff))
        }
        _ => return Err(AgentError::new("format must be a name or {type,…}")),
    };
    let num = |key: &str| -> AResult<Option<u8>> {
        match &ff {
            Some(ff) => Ok(ff.num_in(key, 0.0, 10.0)?.map(|n| n as u8)),
            None => Ok(None),
        }
    };
    let flag = |key: &str| -> AResult<Option<bool>> {
        match &ff {
            Some(ff) => ff.bool(key),
            None => Ok(None),
        }
    };
    if let Some(ff) = &ff {
        ff.allow(&["type", "decimals", "thousands", "symbol", "denominator", "min", "max", "step", "items", "startBlank", "date", "time", "style", "largest", "smallest", "name", "kind", "tokens"])?;
    }
    Ok(Some(match kind {
        "auto" => return Ok(None),
        "text" => CellFormat::Text,
        "checkbox" => CellFormat::Checkbox,
        "stars" => CellFormat::StarRating,
        "number" => CellFormat::Number { decimals: num("decimals")?, thousands: flag("thousands")?.unwrap_or(false) },
        // Без знака и знаков — валюта региона документа, как у Keynote (правка идёт под его языком).
        "currency" => CellFormat::Currency {
            symbol: ff.as_ref().map(|ff| ff.str("symbol")).transpose()?.flatten().unwrap_or(mk_model::current_currency().symbol).to_string(),
            decimals: num("decimals")?.unwrap_or(mk_model::current_currency().digits),
            thousands: flag("thousands")?.unwrap_or(true),
        },
        "percent" => CellFormat::Percent { decimals: num("decimals")? },
        "fraction" => CellFormat::Fraction {
            denominator: ff.as_ref().map(|ff| ff.uint("denominator")).transpose()?.flatten().filter(|d| *d >= 2).unwrap_or(9),
        },
        "scientific" => CellFormat::Scientific { decimals: num("decimals")?.unwrap_or(2) },
        "slider" | "stepper" => {
            let real = |key: &str, default: f64| -> AResult<f64> { Ok(ff.as_ref().map(|ff| ff.num(key)).transpose()?.flatten().unwrap_or(default)) };
            let (min, max, step, decimals) = (real("min", 0.0)?, real("max", 100.0)?, real("step", 1.0)?, num("decimals")?);
            if max <= min || step <= 0.0 {
                return Err(AgentError::new("slider/stepper need min < max and step > 0"));
            }
            if kind == "slider" {
                CellFormat::Slider { min, max, step, decimals }
            } else {
                CellFormat::Stepper { min, max, step, decimals }
            }
        }
        "popupMenu" => {
            let items = match ff.as_ref().map(|ff| ff.array("items")).transpose()?.flatten() {
                Some(list) => list
                    .iter()
                    .map(|v| v.as_str().map(str::to_string).ok_or_else(|| AgentError::new("popupMenu items must be strings")))
                    .collect::<AResult<Vec<_>>>()?,
                None => return Err(AgentError::new("popupMenu needs items: [\"…\"]")),
            };
            CellFormat::PopupMenu { items, start_blank: flag("startBlank")?.unwrap_or(false) }
        }
        "dateTime" => CellFormat::DateTime {
            date: lit(&ff, "date", "none, short, numeric, medium, long, full")?.unwrap_or(DateStyle::Long),
            time: lit(&ff, "time", "none, short, medium")?.unwrap_or(TimeStyle::None),
        },
        "duration" => CellFormat::Duration {
            style: lit(&ff, "style", "compact, short, full")?.unwrap_or_default(),
            largest: lit(&ff, "largest", "weeks, days, hours, minutes, seconds")?,
            smallest: lit(&ff, "smallest", "weeks, days, hours, minutes, seconds")?,
        },
        "custom" => {
            let cf = ff.as_ref().ok_or_else(|| AgentError::new("custom format needs tokens: [...]"))?;
            let tokens = cf
                .array("tokens")?
                .ok_or_else(|| AgentError::new("custom format needs tokens: [...]"))?
                .iter()
                .map(|t| {
                    // Плашка без настроек — просто имя: "integer", "space", "cellText".
                    let t = match t {
                        Value::String(s) => serde_json::json!({ "type": s }),
                        o => o.clone(),
                    };
                    serde_json::from_value::<CustomToken>(t).map_err(|e| {
                        AgentError::new(format!("bad custom format tokens: {e}; tokens are integer, decimals, scale, currency, space, cellText, literal"))
                    })
                })
                .collect::<AResult<Vec<_>>>()?;
            for t in &tokens {
                match t {
                    CustomToken::Decimals { places, .. } if !(1..=CUSTOM_MAX_PLACES).contains(places) => {
                        return Err(AgentError::new(format!("bad custom format tokens: decimals places {places}, allowed 1..=10")));
                    }
                    CustomToken::Integer { digits, .. } if !(1..=CUSTOM_MAX_DIGITS).contains(digits) => {
                        return Err(AgentError::new(format!("bad custom format tokens: integer digits {digits}, allowed 1..=9")));
                    }
                    _ => {}
                }
            }
            CellFormat::Custom {
                name: cf.str("name")?.unwrap_or("Пользовательский формат").to_string(),
                kind: lit(&ff, "kind", "number, text")?.unwrap_or_default(),
                tokens,
            }
        }
        o => return Err(AgentError::new(format!(
            "bad format '{o}': auto, number, currency, percent, fraction, scientific, text, checkbox, stars, slider, stepper, popupMenu, dateTime, duration, custom"
        ))),
    }))
}

/// Слово из списка (`date: "long"`) — вариант перечисления модели.
fn lit<T: serde::de::DeserializeOwned>(ff: &Option<Fields>, key: &str, allowed: &str) -> AResult<Option<T>> {
    match ff.as_ref().map(|ff| ff.str(key)).transpose()?.flatten() {
        Some(s) => serde_json::from_value(Value::String(s.to_string())).map(Some).map_err(|_| AgentError::new(format!("bad {key} '{s}': {allowed}"))),
        None => Ok(None),
    }
}

fn parse_borders(v: &Value, theme: &Theme) -> AResult<Option<CellBorders>> {
    if matches!(v, Value::Null) || v.as_str() == Some("default") {
        return Ok(None);
    }
    let bf = Fields::of(v, "borders")?;
    bf.allow(&["top", "right", "bottom", "left", "all"])?;
    let side = |key: &str| -> AResult<Option<Option<Stroke>>> {
        match bf.get(key) {
            None => Ok(None),
            Some(Value::String(s)) if s == "default" => Ok(Some(None)),
            // «Без линии» — толщина 0: перекрывает линию сетки.
            Some(Value::String(s)) if s == "none" => Ok(Some(Some(Stroke { color: Color::TRANSPARENT, width: 0.0, dash: DashStyle::Solid }))),
            Some(s) => parse_stroke(s, theme).map(Some).map_err(|e| e.context(format!("borders.{key}"))),
        }
    };
    let mut b = CellBorders::default();
    if let Some(all) = side("all")? {
        b = CellBorders { top: all.clone(), right: all.clone(), bottom: all.clone(), left: all };
    }
    for (key, slot) in [("top", &mut b.top), ("right", &mut b.right), ("bottom", &mut b.bottom), ("left", &mut b.left)] {
        if let Some(s) = side(key)? {
            *slot = s;
        }
    }
    Ok((!b.is_empty()).then_some(b))
}

fn parse_rule(v: &Value, theme: &Theme) -> AResult<HighlightRule> {
    let rf = Fields::of(v, "rule")?;
    rf.allow(&["if", "value", "from", "to", "text", "fill", "textColor", "bold", "italic"])?;
    let value = || rf.num("value")?.ok_or_else(|| AgentError::new("'value' (a number) is required"));
    let range = || -> AResult<(f64, f64)> {
        Ok((rf.num("from")?.ok_or_else(|| AgentError::new("'from' is required"))?, rf.num("to")?.ok_or_else(|| AgentError::new("'to' is required"))?))
    };
    let text = || rf.req_str("text").map(str::to_string);
    use HighlightCondition::*;
    let condition = match rf.req_str("if")? {
        "=" | "equal" => Equal { value: value()? },
        "!=" | "notEqual" => NotEqual { value: value()? },
        ">" | "greater" => GreaterThan { value: value()? },
        ">=" | "greaterOrEqual" => GreaterOrEqual { value: value()? },
        "<" | "less" => LessThan { value: value()? },
        "<=" | "lessOrEqual" => LessOrEqual { value: value()? },
        "between" => {
            let (from, to) = range()?;
            Between { from, to }
        }
        "notBetween" => {
            let (from, to) = range()?;
            NotBetween { from, to }
        }
        "textIs" => TextIs { text: text()? },
        "textIsNot" => TextIsNot { text: text()? },
        "startsWith" => TextStartsWith { text: text()? },
        "endsWith" => TextEndsWith { text: text()? },
        "contains" => TextContains { text: text()? },
        "notContains" => TextNotContains { text: text()? },
        "blank" => Blank,
        "notBlank" => NotBlank,
        o => return Err(AgentError::new(format!(
            "bad condition '{o}': =, !=, >, >=, <, <=, between, notBetween, textIs, textIsNot, startsWith, endsWith, contains, notContains, blank, notBlank"
        ))),
    };
    let color = |key: &str| rf.get(key).map(|c| optional_color(c, theme)).transpose().map(Option::flatten);
    Ok(HighlightRule {
        condition,
        fill: color("fill")?,
        text_color: color("textColor")?,
        bold: rf.bool("bold")?.unwrap_or(false),
        italic: rf.bool("italic")?.unwrap_or(false),
    })
}

/// Пункты меню стрелки у буквы столбца и номера строки (и меню ячеек) в `update`.
pub(super) const MENU_FIELDS: &[&str] = &["copyCells", "clearCells", "wrapCells", "autofill", "fitRows", "fitColumns", "addHeaderRowAbove", "addHeaderRowBelow", "convertToHeaderRow"];

/// `[row, col, rowEnd, colEnd]` — прямоугольник ячеек (0-based, концы включительно).
fn cell_rect(t: &TableObject, v: Option<&Value>, key: &str) -> AResult<(usize, usize, usize, usize)> {
    let (nr, nc) = (t.rows.len(), t.columns.len());
    let bad = || AgentError::new(format!("{key}: cells are [row, col, rowEnd, colEnd], 0-based and inclusive; the table is {nr} rows × {nc} cols"));
    let a = v.and_then(Value::as_array).filter(|a| a.len() == 4).ok_or_else(bad)?;
    let n: Vec<usize> = a.iter().map(|x| x.as_u64().map(|n| n as usize)).collect::<Option<_>>().ok_or_else(bad)?;
    let (r0, c0, r1, c1) = (n[0], n[1], n[2], n[3]);
    if r0 > r1 || c0 > c1 || r1 >= nr || c1 >= nc {
        return Err(bad());
    }
    Ok((r0, c0, r1, c1))
}

/// Ответ — вставленные строки: ссылки на таблицу из других таблиц слайда едут следом.
pub(super) fn apply_menu_edits(t: &mut TableObject, f: &Fields, mut measure: impl FnMut(&TextContent, f64) -> f64) -> AResult<Vec<RefShift>> {
    let mut shifts = Vec::new();
    // «Вырезать / Скопировать» и «Вставить» или «Вставить в текущем стиле».
    if let Some(v) = f.get("copyCells") {
        let usage = "copyCells must be {from: [row, col, rowEnd, colEnd], to: [row, col], cut?: bool, matchStyle?: bool}";
        let from = cell_rect(t, v.get("from"), "copyCells.from").map_err(|e| e.context(usage.to_string()))?;
        let to = v.get("to").and_then(Value::as_array).filter(|a| a.len() == 2).and_then(|a| Some((a[0].as_u64()? as usize, a[1].as_u64()? as usize))).ok_or_else(|| AgentError::new(usage))?;
        if to.0 > t.rows.len() || to.1 > t.columns.len() {
            return Err(AgentError::new(format!("copyCells.to: [row, col] within 0..{} × 0..{} (the table grows to fit)", t.rows.len(), t.columns.len())));
        }
        let flag = |k: &str| match v.get(k) {
            None => Ok(false),
            Some(b) => b.as_bool().ok_or_else(|| AgentError::new(usage)),
        };
        // Таблица дорастает под вставку: новые строки встают перед итогами.
        let (rows, footer) = (t.rows.len(), t.footer_rows as usize);
        t.copy_cells(from, to, flag("cut")?, flag("matchStyle")?);
        shifts.extend((rows..t.rows.len()).map(|n| RefShift::InsertRow { at: n - footer }));
    }
    // «Очистить все»: текст и оформление — как у новой ячейки.
    if f.has("clearCells") {
        let (r0, c0, r1, c1) = cell_rect(t, f.get("clearCells"), "clearCells")?;
        t.clear_cells(r0, c0, r1, c1);
    }
    // «Переносить по словам».
    if let Some(v) = f.get("wrapCells") {
        let usage = || AgentError::new("wrapCells must be {cells: [row, col, rowEnd, colEnd], wrap: bool}");
        let (r0, c0, r1, c1) = cell_rect(t, v.get("cells"), "wrapCells")?;
        let wrap = v.get("wrap").and_then(Value::as_bool).ok_or_else(usage)?;
        t.set_wrap(r0, c0, r1, c1, wrap);
    }
    // Автозаполнение: жёлтую точку ячеек тянут вниз или вправо.
    if let Some(v) = f.get("autofill") {
        let usage = || AgentError::new("autofill must be {cells: [row, col, rowEnd, colEnd], down: N} or {cells, right: N}");
        let from = cell_rect(t, v.get("cells"), "autofill")?;
        let n = |k: &str| v.get(k).map(|x| x.as_u64().map(|n| n as usize).ok_or_else(usage)).transpose();
        let (down, count) = match (n("down")?, n("right")?) {
            (Some(d), None) => (true, d),
            (None, Some(r)) => (false, r),
            _ => return Err(usage()),
        };
        if count > 0 && !t.autofill(from, down, count) {
            return Err(AgentError::new("autofill: nothing to fill (the cells are at the table edge) or merged cells are in the way — unmerge them first (as Keynote does)"));
        }
        // Как в редакторе, строки дорастают под длинный текст.
        t.grow_rows_to_text(None, &mut measure);
    }
    // «Подогнать ширину / высоту под размер содержимого».
    if let Some((a, b)) = super::table_range(t, f, "fitColumns")? {
        t.fit_columns(&(a..=b).collect::<Vec<_>>(), &mut measure);
    }
    if let Some((a, b)) = super::table_range(t, f, "fitRows")? {
        t.fit_rows(&(a..=b).collect::<Vec<_>>(), &mut measure);
    }
    // Строки заголовков из меню номера строки (номер строки).
    let row_of = |key: &str, rows: usize| -> AResult<Option<usize>> {
        f.get(key).map(|v| v.as_u64().map(|n| n as usize).filter(|n| *n < rows).ok_or_else(|| AgentError::new(format!("{key} must be a row number 0..{}", rows.saturating_sub(1))))).transpose()
    };
    let header_rule = "a table has at most 5 header rows";
    if let Some(row) = row_of("addHeaderRowAbove", t.rows.len())? {
        let total: f64 = t.rows.iter().map(|r| r.height).sum();
        if t.add_header_row_above(row) {
            shifts.push(RefShift::InsertRow { at: row });
            // Как в Keynote, общая высота таблицы не меняется.
            t.keep_height(row, total, &mut measure);
        } else {
            return Err(AgentError::new(format!("addHeaderRowAbove: only for the first body row (row {}, right under the headers); {header_rule}", t.header_rows)));
        }
    }
    if let Some(row) = row_of("addHeaderRowBelow", t.rows.len())? {
        let total: f64 = t.rows.iter().map(|r| r.height).sum();
        if t.add_header_row_below(row) {
            shifts.push(RefShift::InsertRow { at: row + 1 });
            // Как в Keynote, общая высота таблицы не меняется.
            t.keep_height(row + 1, total, &mut measure);
        } else {
            return Err(AgentError::new(format!("addHeaderRowBelow: only for a header row (0..{}); {header_rule}", t.header_rows)));
        }
    }
    if let Some(row) = row_of("convertToHeaderRow", t.rows.len())? {
        if !t.convert_to_header_row(row) {
            return Err(AgentError::new(format!("convertToHeaderRow: only for the first body row (row {}, not a footer row, not inside a vertically merged cell); {header_rule}", t.header_rows)));
        }
    }
    Ok(shifts)
}
