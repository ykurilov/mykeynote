//! Импорт таблиц Keynote (`TST.TableInfoArchive` / `TST.TableModelArchive`):
//! размеры строк и столбцов, заголовки и итоги, объединения ячеек, данные
//! (строки, числа, Decimal128, даты, длительности, флажки, форматированный текст)
//! и оформление таблицы и ячеек.

use std::collections::{HashMap, HashSet};

use mk_model::{
    Bullet, CellBorders, CellFormat, Color, Fill, HighlightCondition, HighlightRule, Insets,
    ObjectContent, ObjectTitle, Paragraph, SlideObject, Stroke, TableCell,
    TableGridlines, TableLook, TableObject, TableRegion, TableRow, TextContent, TextRole, TextRun,
    VerticalAlign,
};

use super::import::Importer;
use super::package::KeynoteArchive;
use super::shapes::parse_drawable_base;
use super::style::{parse_fill, parse_stroke, style_chain, ShapeTextProps};
use super::text::read_text_content;
use super::wire::ProtoMsg;

/// Жёсткие пределы для защиты от патологических таблиц.
const MAX_TABLE_ROWS: usize = 500;
const MAX_TABLE_COLS: usize = 100;
const MAX_TABLE_CELLS: usize = 20_000;
const MAX_DATA_LIST_ENTRIES: usize = 50_000;
const MAX_MERGE_REGIONS: usize = 10_000;
const MAX_MERGE_STEPS: usize = 40_000;
const MAX_TILE_CELL_STEPS: usize = 40_000;
const MAX_TILES: usize = 1_000;

/// Разрешённый стиль таблицы (`TST.TableStyleArchive`).
#[derive(Default)]
struct ResolvedTableStyle {
    banded_rows: bool,
    banded_fill: Fill,
    v_strokes_visible: Option<bool>,
    h_strokes_visible: Option<bool>,
    hr_sep_visible: Option<bool>,
    hc_sep_visible: Option<bool>,
    footer_sep_visible: Option<bool>,
    table_border_visible: Option<bool>,
    hr_sep_stroke: Option<Stroke>,
    footer_sep_stroke: Option<Stroke>,
    border_stroke: Option<Stroke>,
    body_h_stroke: Option<Stroke>,
    body_h_stroke_set: bool,
    body_v_stroke: Option<Stroke>,
    body_v_stroke_set: bool,
}

/// Разрешённый стиль ячейки (`TST.CellStyleArchive`).
#[derive(Clone, Default)]
struct ResolvedCellStyle {
    fill: Fill,
    fill_set: bool,
    text_wrap: Option<bool>,
    valign: Option<VerticalAlign>,
    insets: Option<Insets>,
    borders: CellBorders,
}

/// Разобранные данные одной ячейки из бинарного буфера `TileRowInfo`.
#[derive(Default)]
struct RawCell {
    cell_type: u8,
    is_v5: bool,
    decimal: Option<f64>,
    double_val: Option<f64>,
    duration_val: Option<f64>,
    string_id: Option<u32>,
    rich_id: Option<u32>,
    cell_style_id: Option<u32>,
    text_style_id: Option<u32>,
    cond_style_id: Option<u32>,
    control_id: Option<u32>,
    num_format_id: Option<u32>,
    currency_format_id: Option<u32>,
    date_format_id: Option<u32>,
    duration_format_id: Option<u32>,
    text_format_id: Option<u32>,
    bool_format_id: Option<u32>,
    formula_id: Option<u32>,
}

/// Импортировать `TST.TableInfoArchive` в `SlideObject(ObjectContent::Table)`.
pub(crate) fn import_table(
    imp: &mut Importer<'_>,
    table_info: &ProtoMsg,
    offset: (f64, f64),
) -> Option<SlideObject> {
    let base = table_info.msg(1).map(|d| parse_drawable_base(&d, offset))?;
    let model_id = table_info.ref_id(2)?;
    if !imp.claim_table_model(model_id) {
        return None;
    }
    let model_obj = imp.archive.get(model_id)?;
    let model = &model_obj.msg;

    let raw_rows = model.u32(6).unwrap_or(0) as usize;
    let raw_cols = model.u32(7).unwrap_or(0) as usize;
    if raw_rows == 0 || raw_cols == 0 {
        return None;
    }

    let mut num_rows = raw_rows.min(MAX_TABLE_ROWS);
    let num_cols = raw_cols.min(MAX_TABLE_COLS);
    if num_rows.saturating_mul(num_cols) > MAX_TABLE_CELLS {
        num_rows = (MAX_TABLE_CELLS / num_cols).max(1);
    }
    if num_rows < raw_rows || num_cols < raw_cols {
        imp.skip("таблица обрезана по пределу числа строк/ячеек");
    }
    if !imp.claim_table_cells(num_rows.saturating_mul(num_cols)) {
        return None;
    }

    let header_rows = model.u32(9).unwrap_or(0).min(mk_model::max_edge_rows(num_rows, 0));
    let header_columns = (model.u32(10).unwrap_or(0) as usize).min(num_cols) as u32;
    let footer_rows = model
        .u32(11)
        .unwrap_or(0)
        .min(mk_model::max_edge_rows(num_rows, header_rows));

    let def_row_h = sanitize_dim(model.f64(16), 36.0);
    let def_col_w = sanitize_dim(model.f64(17), 120.0);

    let data_store = model.msg(4);

    // Высоты строк и ширины столбцов из HeaderStorage / HeaderStorageBucket.
    let mut row_heights = vec![def_row_h; num_rows];
    let mut col_widths = vec![def_col_w; num_cols];
    if let Some(ds) = &data_store {
        if let Some(rh) = ds.msg(1) {
            fill_header_sizes_from_storage(imp.archive, &rh, &mut row_heights);
        }
        if let Some(ch_ref) = ds.ref_id(2) {
            fill_header_sizes_from_ref(imp.archive, ch_ref, &mut col_widths);
        } else if let Some(ch) = ds.msg(2) {
            fill_header_sizes_from_storage(imp.archive, &ch, &mut col_widths);
        }
    }

    // Стиль таблицы и дефолтные стили частей (тело, заголовки, итоги).
    let tstyle = model
        .ref_id(3)
        .map(|sid| resolve_table_style(imp, sid))
        .unwrap_or_default();

    let body_cs = model.ref_id(18).map(|id| resolve_cell_style(imp, id)).unwrap_or_default();
    let hr_cs = model.ref_id(19).map(|id| resolve_cell_style(imp, id)).unwrap_or_default();
    let hc_cs = model.ref_id(20).map(|id| resolve_cell_style(imp, id)).unwrap_or_default();
    let fr_cs = model.ref_id(21).map(|id| resolve_cell_style(imp, id)).unwrap_or_default();

    let body_ts = model.ref_id(24).map(|id| imp.para_style(id));
    let hr_ts = model.ref_id(25).map(|id| imp.para_style(id));
    let hc_ts = model.ref_id(26).map(|id| imp.para_style(id));
    let fr_ts = model.ref_id(27).map(|id| imp.para_style(id));

    // В Keynote 14+ линии ячеек и сетки часто хранятся в `TableModelArchive.stroke_sidecar` (поле 49),
    // а поля `TableStylePropertiesArchive` при этом обнулены `TSDEmptyPattern`.
    // Если и стиль таблицы явно сбрасывает линии (`TSDEmptyPattern`), и `stroke_sidecar` пустой —
    // таблица в Keynote без сетки и рамки, серую сетку по умолчанию не дорисовываем.
    // Волосная 0,5 пт чёрная сетка по умолчанию в Keynote на светлом фоне выглядит мягкой серой (~#bfbfc2).
    let has_sidecar = model.ref_id(49).is_some();
    let sidecar_stroke = model
        .ref_id(49)
        .and_then(|sid| parse_stroke_sidecar(imp.archive, sid))
        .map(|mut st| {
            if st.color == Color::BLACK && st.width <= 0.55 {
                st.color = Color::rgba(0, 0, 0, 58);
                st.width = 1.0;
            }
            st
        });

    let explicit_stroke_info = has_sidecar || tstyle.body_h_stroke_set || tstyle.body_v_stroke_set;
    let border = tstyle
        .body_h_stroke
        .clone()
        .or_else(|| tstyle.body_v_stroke.clone())
        .or_else(|| sidecar_stroke.clone())
        .or_else(|| {
            (!explicit_stroke_info).then(|| Stroke {
                color: Color::rgba(0, 0, 0, 58),
                width: 1.0,
                dash: mk_model::DashStyle::Solid,
            })
        });

    let gridlines = if border.is_none() {
        TableGridlines {
            body_horizontal: false,
            body_vertical: false,
            header_rows: false,
            header_columns: false,
            footer_rows: false,
        }
    } else {
        TableGridlines {
            body_horizontal: tstyle.h_strokes_visible.unwrap_or(true),
            body_vertical: tstyle.v_strokes_visible.unwrap_or(true),
            header_rows: tstyle.hr_sep_visible.unwrap_or(true),
            header_columns: tstyle.hc_sep_visible.unwrap_or(true),
            footer_rows: tstyle.footer_sep_visible.unwrap_or(true),
        }
    };

    // Внешние края ячеек уже рисуются сеткой `border`; отдельный `outline` ставим,
    // только если в стиле таблицы явно задан свой контур, отличный от сетки.
    let outline = if tstyle.table_border_visible.unwrap_or(true) {
        tstyle.border_stroke.clone().filter(|o| Some(o) != border.as_ref())
    } else {
        None
    };

    let alternating_rows = if tstyle.banded_rows {
        match tstyle.banded_fill {
            Fill::Solid { color } => Some(color),
            _ => None,
        }
    } else {
        None
    };

    let sidecar_hr_sep = if header_rows > 0 {
        model
            .ref_id(49)
            .and_then(|sid| parse_sidecar_header_separator(imp.archive, sid, header_rows as usize, num_rows))
    } else {
        None
    };

    let look = TableLook {
        body_fill: body_cs.fill.clone(),
        header_row_fill: hr_cs.fill.clone(),
        header_column_fill: hc_cs.fill.clone(),
        footer_fill: fr_cs.fill.clone(),
        header_text_color: hr_ts
            .as_ref()
            .and_then(|s| s.char_style.color)
            .or_else(|| hc_ts.as_ref().and_then(|s| s.char_style.color)),
        body_text_color: body_ts.as_ref().and_then(|s| s.char_style.color),
        separator: sidecar_hr_sep
            .or_else(|| tstyle.hr_sep_stroke.clone())
            .or_else(|| tstyle.footer_sep_stroke.clone()),
    };

    // Справочники DataStore: строки, стили, формулы, rich text, форматы, элементы управления, условные стили, объединения.
    let mut strings: HashMap<u32, String> = HashMap::new();
    let mut style_refs: HashMap<u32, u64> = HashMap::new();
    let mut formulas: HashMap<u32, ProtoMsg> = HashMap::new();
    let mut rich_refs: HashMap<u32, u64> = HashMap::new();
    let mut legacy_formats: HashMap<u32, ProtoMsg> = HashMap::new();
    let mut v5_formats: HashMap<u32, ProtoMsg> = HashMap::new();
    let mut legacy_custom_formats: HashMap<u32, ProtoMsg> = HashMap::new();
    let mut controls: HashMap<u32, ProtoMsg> = HashMap::new();
    let mut popup_refs: HashMap<u32, u64> = HashMap::new();
    let mut cond_refs: HashMap<u32, u64> = HashMap::new();
    let mut merges: HashMap<(usize, usize), (u32, u32)> = HashMap::new();
    let mut covered: HashSet<(usize, usize)> = HashSet::new();
    let mut raw_cells: HashMap<(usize, usize), RawCell> = HashMap::new();
    let mut had_unsupported_formulas = false;
    let mut had_unsupported_cond = false;
    let doc_custom_formats = collect_doc_custom_formats(imp.archive);
    let table_uuid = model.msg(1).and_then(|u| super::formula::parse_uuid(&u));

    let mut merge_limit_hit = false;
    let mut tile_limit_hit = false;

    if let Some(ds) = &data_store {
        if let Some(id) = ds.ref_id(4) {
            read_string_table(imp.archive, id, &mut strings);
        }
        if let Some(id) = ds.ref_id(5) {
            read_ref_table(imp.archive, id, 4, &mut style_refs);
        }
        if let Some(id) = ds.ref_id(6) {
            read_msg_table(imp.archive, id, 5, &mut formulas);
        }
        if let Some(id) = ds.ref_id(11) {
            read_msg_table(imp.archive, id, 6, &mut legacy_formats);
        }
        if let Some(id) = ds.ref_id(15) {
            read_msg_table(imp.archive, id, 8, &mut legacy_custom_formats);
        }
        if let Some(id) = ds.ref_id(22) {
            read_msg_table(imp.archive, id, 6, &mut v5_formats);
        }
        if let Some(id) = ds.ref_id(16) {
            read_ref_table(imp.archive, id, 4, &mut popup_refs);
        }
        if let Some(id) = ds.ref_id(18) {
            read_ref_table(imp.archive, id, 4, &mut cond_refs);
        }
        if let Some(id) = ds.ref_id(21) {
            read_msg_table(imp.archive, id, 12, &mut controls);
        }
        if let Some(id) = ds.ref_id(17) {
            read_rich_text_table(imp.archive, id, &mut rich_refs);
        }
        if let Some(id) = ds.ref_id(13) {
            merge_limit_hit =
                read_merge_regions(imp.archive, id, num_rows, num_cols, &mut merges, &mut covered);
        }
        if let Some(tiles) = ds.msg(3) {
            tile_limit_hit = read_tiles(
                imp.archive,
                &tiles,
                num_rows,
                num_cols,
                &mut raw_cells,
            );
        }
    }

    if merge_limit_hit {
        imp.skip("превышен предел разбора объединений ячеек таблицы — часть объединений пропущена");
    }
    if tile_limit_hit {
        imp.skip("превышен предел разбора ячеек таблицы — часть ячеек пропущена");
    }

    // Кэш разрешённых стилей ячеек и условных стилей внутри этой таблицы.
    let mut cell_style_cache: HashMap<u64, ResolvedCellStyle> = HashMap::new();
    let mut cond_style_cache: HashMap<u64, Vec<HighlightRule>> = HashMap::new();
    // Для ячеек с декодированной формулой запоминаем кэшированное значение из файла на случай ошибки расчёта.
    let mut formula_fallbacks: Vec<(usize, usize, usize, String)> = Vec::new();

    // Собираем строки и ячейки. Закрытые объединением клетки пропускаем (контракт TableObject::layout).
    let mut table_rows = Vec::with_capacity(num_rows);
    for r in 0..num_rows {
        let mut cells = Vec::new();
        for c in 0..num_cols {
            if covered.contains(&(r, c)) {
                continue;
            }
            let region = table_region(r, c, num_rows, header_rows, header_columns, footer_rows);
            let default_cs = match region {
                TableRegion::HeaderRow => &hr_cs,
                TableRegion::HeaderColumn => &hc_cs,
                TableRegion::Footer => &fr_cs,
                TableRegion::Body => &body_cs,
            };
            let default_ts = match region {
                TableRegion::HeaderRow => hr_ts.as_ref().or(body_ts.as_ref()),
                TableRegion::HeaderColumn => hc_ts.as_ref().or(body_ts.as_ref()),
                TableRegion::Footer => fr_ts.as_ref().or(body_ts.as_ref()),
                TableRegion::Body => body_ts.as_ref(),
            };

            let raw = raw_cells.get(&(r, c));
            let own_cs = raw
                .and_then(|rc| rc.cell_style_id)
                .and_then(|k| style_refs.get(&k).copied())
                .map(|oid| {
                    if let Some(cached) = cell_style_cache.get(&oid) {
                        cached.clone()
                    } else {
                        let resolved = resolve_cell_style(imp, oid);
                        cell_style_cache.insert(oid, resolved.clone());
                        resolved
                    }
                });

            let own_ts = raw
                .and_then(|rc| rc.text_style_id)
                .and_then(|k| style_refs.get(&k).copied())
                .map(|oid| imp.para_style(oid));

            let effective_valign = own_cs
                .as_ref()
                .and_then(|s| s.valign)
                .or(default_cs.valign)
                .unwrap_or(VerticalAlign::Middle);
            let effective_insets = own_cs
                .as_ref()
                .and_then(|s| s.insets)
                .or(default_cs.insets)
                .unwrap_or_else(|| Insets::uniform(4.0));
            let text_wrap = own_cs
                .as_ref()
                .and_then(|s| s.text_wrap)
                .or(default_cs.text_wrap)
                .unwrap_or(true);

            let (mut cell_text, base_format) =
                build_cell_text(imp, raw, &strings, &rich_refs, default_ts, own_ts.as_ref(), effective_valign, effective_insets);

            // Живая формула ячейки из `DataStore.f6` (`formula_table`).
            // Если декодировать не удалось — оставляем вычисленное значение из файла и пишем в отчёт.
            if let Some(fid) = raw.and_then(|rc| rc.formula_id) {
                let decoded = formulas
                    .get(&fid)
                    .and_then(|fmsg| super::formula::decode_formula(fmsg, r, c, table_uuid));
                if let Some(expr) = decoded {
                    let cached_text = cell_text.body.text();
                    replace_cell_text(&mut cell_text, &expr);
                    formula_fallbacks.push((r, cells.len(), c, cached_text));
                } else {
                    had_unsupported_formulas = true;
                }
            }

            let cell_format = raw
                .and_then(|rc| {
                    resolve_cell_format(
                        imp.archive,
                        rc,
                        &v5_formats,
                        &legacy_formats,
                        &doc_custom_formats,
                        &legacy_custom_formats,
                        &controls,
                        &popup_refs,
                    )
                })
                .or(base_format);

            let highlights = raw
                .and_then(|rc| rc.cond_style_id)
                .and_then(|k| cond_refs.get(&k).copied())
                .map(|oid| {
                    if let Some(cached) = cond_style_cache.get(&oid) {
                        cached.clone()
                    } else {
                        let resolved = resolve_conditional_style_set(
                            imp,
                            oid,
                            &mut cell_style_cache,
                            &mut had_unsupported_cond,
                        );
                        cond_style_cache.insert(oid, resolved.clone());
                        resolved
                    }
                })
                .unwrap_or_default();

            // Убираем наследование маркера списка в ячейках таблицы, если не задано явно.
            for p in &mut cell_text.body.paragraphs {
                if p.style.bullet.is_none() {
                    p.style.bullet = Some(Bullet::None);
                }
            }

            let fill = match own_cs.as_ref() {
                Some(cs) if cs.fill_set && cs.fill != default_cs.fill => cs.fill.clone(),
                _ => Fill::None,
            };

            let borders = own_cs
                .as_ref()
                .map(|cs| cs.borders.clone())
                .filter(|b| !b.is_empty());

            let (col_span, row_span) = merges.get(&(r, c)).copied().unwrap_or((1, 1));

            cells.push(TableCell {
                text: cell_text,
                fill,
                col_span,
                row_span,
                format: cell_format,
                borders,
                highlights,
                no_wrap: !text_wrap,
            });
        }
        table_rows.push(TableRow { height: row_heights[r], cells });
    }

    if had_unsupported_cond {
        imp.skip("часть правил условного выделения таблицы не поддерживается и пропущена");
    }

    let total_w: f64 = col_widths.iter().sum();
    let total_h: f64 = row_heights.iter().sum();
    let mut frame = base.geom.frame;
    if total_w > 1.0 && total_w.is_finite() {
        frame.width = total_w;
    }
    if total_h > 1.0 && total_h.is_finite() {
        frame.height = total_h;
    }

    let mut table = TableObject {
        columns: col_widths,
        rows: table_rows,
        border,
        header_rows,
        header_columns,
        footer_rows,
        gridlines: Some(gridlines),
        outline,
        title_in_outline: model.bool(37).unwrap_or(false),
        alternating_rows,
        look: Some(look),
    };

    // Проверяем перенесённые формулы через движок `mk-model`: если формула дала ошибку расчёта,
    // а в файле было обычное значение — возвращаем кэшированное значение и предупреждаем в отчёте.
    if !formula_fallbacks.is_empty() {
        let vals = table.values();
        for (r, cell_idx, c, cached_text) in formula_fallbacks {
            let cell = &mut table.rows[r].cells[cell_idx];
            if vals.cell(r, c, cell) == mk_model::FORMULA_ERROR && cached_text != mk_model::FORMULA_ERROR {
                replace_cell_text(&mut cell.text, &cached_text);
                had_unsupported_formulas = true;
            }
        }
    }
    if had_unsupported_formulas {
        imp.skip("часть формул таблицы Keynote не поддерживается — оставлены вычисленные значения");
    }

    let mut obj = SlideObject::new(frame, ObjectContent::Table(table));
    obj.locked = base.locked;
    obj.lock_aspect = base.lock_aspect;
    obj.flip_horizontal = base.geom.flip_h;
    obj.flip_vertical = base.geom.flip_v;

    if model.bool(22) == Some(true) {
        if let Some(name) = model.str(8).map(str::trim).filter(|s| !s.is_empty()) {
            obj.title = Some(ObjectTitle::new(name));
        }
    }

    Some(obj)
}

fn sanitize_dim(v: Option<f64>, fallback: f64) -> f64 {
    match v {
        Some(x) if x.is_finite() && x >= 4.0 && x <= 10_000.0 => x,
        _ => fallback,
    }
}

fn table_region(
    row: usize,
    col: usize,
    total_rows: usize,
    header_rows: u32,
    header_columns: u32,
    footer_rows: u32,
) -> TableRegion {
    if row < header_rows as usize {
        TableRegion::HeaderRow
    } else if footer_rows > 0 && row + footer_rows as usize >= total_rows {
        TableRegion::Footer
    } else if col < header_columns as usize {
        TableRegion::HeaderColumn
    } else {
        TableRegion::Body
    }
}

fn fill_header_sizes_from_storage(archive: &KeynoteArchive, storage: &ProtoMsg, out: &mut [f64]) {
    for bid in storage.repeated_ref_ids(2).into_iter().take(256) {
        fill_header_sizes_from_ref(archive, bid, out);
    }
}

fn fill_header_sizes_from_ref(archive: &KeynoteArchive, id: u64, out: &mut [f64]) {
    let Some(obj) = archive.get(id) else { return };
    // Если это HeaderStorage, рекурсивно обойдём его buckets (поле 2 — repeated Reference).
    let headers = obj.msg.repeated_msg(2);
    let mut handled_bucket = false;
    for h in &headers {
        // У HeaderStorageBucket.Header есть index (1, varint) и size (2, float32).
        if let (Some(idx), Some(sz)) = (h.u32(1), h.f32(2)) {
            handled_bucket = true;
            let idx = idx as usize;
            if idx < out.len() && sz.is_finite() && sz >= 4.0 && sz <= 10_000.0 {
                out[idx] = sz as f64;
            }
        }
    }
    if !handled_bucket {
        // Возможно это HeaderStorage с repeated TSP.Reference в поле 2.
        for bid in obj.msg.repeated_ref_ids(2).into_iter().take(256) {
            if bid != id {
                if let Some(bobj) = archive.get(bid) {
                    for h in bobj.msg.repeated_msg(2).into_iter().take(MAX_TABLE_ROWS * 2) {
                        if let (Some(idx), Some(sz)) = (h.u32(1), h.f32(2)) {
                            let idx = idx as usize;
                            if idx < out.len() && sz.is_finite() && sz >= 4.0 && sz <= 10_000.0 {
                                out[idx] = sz as f64;
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Прочитать базовую линию сетки из `TST.StrokeSidecarArchive` (поле 49 `TableModelArchive`).
/// Слои линий лежат в полях 4 (left), 5 (right), 6 (top), 7 (bottom) → `TST.StrokeLayerArchive` → `stroke_runs (2)` → `stroke (3)`.
fn parse_stroke_sidecar(archive: &KeynoteArchive, sidecar_id: u64) -> Option<Stroke> {
    let sc = archive.get(sidecar_id)?;
    for field in [6u32, 7, 4, 5] {
        for layer_id in sc.msg.repeated_ref_ids(field).into_iter().take(16) {
            let Some(layer) = archive.get(layer_id) else { continue };
            for run in layer.msg.repeated_msg(2).into_iter().take(16) {
                if let Some(st) = run.msg(3).and_then(|s| parse_stroke(&s)) {
                    return Some(st);
                }
            }
        }
    }
    None
}

/// Прочитать линию-разделитель под строкой заголовка из `TST.StrokeSidecarArchive` (Keynote 14+):
/// `f7` (`bottom_row_stroke_layers`) последней строки заголовка и `f6` (`top_row_stroke_layers`)
/// первой строки тела таблицы.
fn parse_sidecar_header_separator(
    archive: &KeynoteArchive,
    sidecar_id: u64,
    header_rows: usize,
    num_rows: usize,
) -> Option<Stroke> {
    let sc = archive.get(sidecar_id)?;
    let row_stroke = |field: u32, target_row: usize| -> Option<Stroke> {
        let refs = sc.msg.repeated_ref_ids(field);
        let layer_id = refs
            .iter()
            .copied()
            .find(|&id| {
                archive
                    .get(id)
                    .and_then(|l| l.msg.u32(1))
                    .is_some_and(|r| r as usize == target_row)
            })
            .or_else(|| refs.get(target_row).copied())?;
        let layer = archive.get(layer_id)?;
        // Берём самый протяжённый отрезок строки с видимой обводкой.
        layer
            .msg
            .repeated_msg(2)
            .into_iter()
            .filter_map(|run| {
                let len = run.u32(2).unwrap_or(1);
                let st = run.msg(3).and_then(|s| parse_stroke(&s))?;
                (st.width > 0.0).then_some((len, st))
            })
            .max_by_key(|(len, _)| *len)
            .map(|(_, st)| st)
    };
    let hr_bottom = row_stroke(7, header_rows - 1);
    let body_top = if header_rows < num_rows { row_stroke(6, header_rows) } else { None };
    let candidate = match (hr_bottom, body_top) {
        (Some(a), Some(b)) => Some(if b.width > a.width { b } else { a }),
        (a, b) => a.or(b),
    }?;
    let body_inner = if header_rows + 1 < num_rows { row_stroke(7, header_rows) } else { None };
    // Ставим разделитель, если он отличается от обычной линии сетки (толще или другого цвета).
    let distinct = match body_inner {
        Some(ref inner) => candidate.width > inner.width + 0.25 || candidate.color != inner.color,
        None => true,
    };
    distinct.then_some(candidate)
}

fn resolve_table_style(imp: &mut Importer<'_>, style_id: u64) -> ResolvedTableStyle {
    let mut out = ResolvedTableStyle::default();
    let chain = style_chain(imp.archive, style_id);
    for obj in chain {
        let Some(tp) = obj.msg.msg(11) else { continue };
        if let Some(b) = tp.bool(1) {
            out.banded_rows = b;
        }
        if let Some(f) = tp.msg(2) {
            out.banded_fill = parse_fill(&f, |did| imp.media_from_data_id(did));
        }
        if let Some(v) = tp.bool(33) {
            out.v_strokes_visible = Some(v);
        }
        if let Some(v) = tp.bool(34) {
            out.h_strokes_visible = Some(v);
        }
        if let Some(v) = tp.bool(35).or_else(|| tp.bool(43)) {
            out.hr_sep_visible = Some(v);
        }
        if let Some(v) = tp.bool(36).or_else(|| tp.bool(42)) {
            out.hc_sep_visible = Some(v);
        }
        if let Some(v) = tp.bool(37).or_else(|| tp.bool(44)) {
            out.footer_sep_visible = Some(v);
        }
        if let Some(v) = tp.bool(38) {
            out.table_border_visible = Some(v);
        }
        if let Some(st) = tp.msg(46) {
            out.hr_sep_stroke = parse_stroke(&st);
        }
        if let Some(st) = tp.msg(54) {
            out.footer_sep_stroke = parse_stroke(&st);
        }
        if let Some(st) = tp.msg(58).or_else(|| tp.msg(47)) {
            out.border_stroke = parse_stroke(&st);
        }
        if let Some(st) = tp.msg(60) {
            out.body_h_stroke_set = true;
            out.body_h_stroke = parse_stroke(&st);
        }
        if let Some(st) = tp.msg(61) {
            out.body_v_stroke_set = true;
            out.body_v_stroke = parse_stroke(&st);
        }
    }
    out
}

fn resolve_cell_style(imp: &mut Importer<'_>, style_id: u64) -> ResolvedCellStyle {
    let mut out = ResolvedCellStyle::default();
    let chain = style_chain(imp.archive, style_id);
    for obj in chain {
        let Some(cp) = obj.msg.msg(11) else { continue };
        // Поле 1 (cell_fill): пустое FillArchive {} у ребёнка сбрасывает родительскую заливку в Fill::None.
        if cp.has(1) {
            out.fill_set = true;
            out.fill = cp
                .msg(1)
                .map(|f| parse_fill(&f, |did| imp.media_from_data_id(did)))
                .unwrap_or(Fill::None);
        }
        if let Some(w) = cp.bool(3) {
            out.text_wrap = Some(w);
        }
        if let Some(va) = cp.u32(8) {
            out.valign = Some(match va {
                0 => VerticalAlign::Top,
                2 => VerticalAlign::Bottom,
                _ => VerticalAlign::Middle,
            });
        }
        if let Some(pad) = cp.msg(9) {
            if !pad.fields.is_empty() {
                let f = |n: u32| pad.f32(n).filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(4.0) as f64;
                out.insets = Some(Insets { left: f(1), top: f(2), right: f(3), bottom: f(4) });
            }
        }
        if let Some(st) = cp.msg(10) {
            out.borders.top = parse_stroke(&st);
        }
        if let Some(st) = cp.msg(11) {
            out.borders.right = parse_stroke(&st);
        }
        if let Some(st) = cp.msg(12) {
            out.borders.bottom = parse_stroke(&st);
        }
        if let Some(st) = cp.msg(13) {
            out.borders.left = parse_stroke(&st);
        }
    }
    out
}

fn for_each_data_list_entry<F>(archive: &KeynoteArchive, list_id: u64, mut f: F)
where
    F: FnMut(&ProtoMsg),
{
    let Some(list_obj) = archive.get(list_id) else { return };
    let mut count = 0usize;
    for entry in list_obj.msg.repeated_msg(3) {
        if count >= MAX_DATA_LIST_ENTRIES {
            return;
        }
        f(&entry);
        count += 1;
    }
    // Сегменты (поле 4 — repeated Reference на TableDataListSegment, у которого entries в поле 3).
    let mut seen = HashSet::new();
    seen.insert(list_id);
    for seg_id in list_obj.msg.repeated_ref_ids(4).into_iter().take(256) {
        if !seen.insert(seg_id) {
            continue;
        }
        let Some(seg) = archive.get(seg_id) else { continue };
        for entry in seg.msg.repeated_msg(3) {
            if count >= MAX_DATA_LIST_ENTRIES {
                return;
            }
            f(&entry);
            count += 1;
        }
    }
}

fn read_string_table(archive: &KeynoteArchive, list_id: u64, out: &mut HashMap<u32, String>) {
    for_each_data_list_entry(archive, list_id, |entry| {
        if let (Some(k), Some(s)) = (entry.u32(1), entry.str(3)) {
            out.insert(k, s.to_string());
        }
    });
}

fn read_ref_table(
    archive: &KeynoteArchive,
    list_id: u64,
    ref_field: u32,
    out: &mut HashMap<u32, u64>,
) {
    for_each_data_list_entry(archive, list_id, |entry| {
        if let (Some(k), Some(r)) = (entry.u32(1), entry.ref_id(ref_field)) {
            out.insert(k, r);
        }
    });
}

fn read_msg_table(
    archive: &KeynoteArchive,
    list_id: u64,
    msg_field: u32,
    out: &mut HashMap<u32, ProtoMsg>,
) {
    for_each_data_list_entry(archive, list_id, |entry| {
        if let (Some(k), Some(m)) = (entry.u32(1), entry.msg(msg_field)) {
            out.insert(k, m);
        }
    });
}

fn read_rich_text_table(archive: &KeynoteArchive, list_id: u64, out: &mut HashMap<u32, u64>) {
    for_each_data_list_entry(archive, list_id, |entry| {
        let Some(k) = entry.u32(1) else { return };
        let payload_id = entry.ref_id(9).or_else(|| entry.ref_id(4));
        if let Some(pid) = payload_id {
            if let Some(payload) = archive.get(pid) {
                if let Some(storage_id) = payload.msg.ref_id(1) {
                    out.insert(k, storage_id);
                }
            }
        }
    });
}

fn read_merge_regions(
    archive: &KeynoteArchive,
    map_id: u64,
    num_rows: usize,
    num_cols: usize,
    merges: &mut HashMap<(usize, usize), (u32, u32)>,
    covered: &mut HashSet<(usize, usize)>,
) -> bool {
    let Some(obj) = archive.get(map_id) else { return false };
    let mut occupied: HashSet<(usize, usize)> = HashSet::new();
    let mut steps = 0usize;
    for range in obj.msg.repeated_msg(1).into_iter().take(MAX_MERGE_REGIONS) {
        if steps >= MAX_MERGE_STEPS {
            return true;
        }
        let Some(origin) = range.msg(1) else { continue };
        let Some(size) = range.msg(2) else { continue };

        let (row, col) = if let Some(exp) = origin.msg(2) {
            (exp.u32(1).unwrap_or(0) as usize, exp.u32(2).unwrap_or(0) as usize)
        } else if let Some(packed) = origin.f32_bits(1) {
            ((packed & 0xffff) as usize, ((packed >> 16) & 0xff) as usize)
        } else {
            continue;
        };

        let (span_cols, span_rows) = if size.has(2) || size.has(3) {
            (size.u32(2).unwrap_or(1) as usize, size.u32(3).unwrap_or(1) as usize)
        } else if let Some(packed) = size.f32_bits(1) {
            ((packed & 0xffff) as usize, ((packed >> 16) & 0xffff) as usize)
        } else {
            continue;
        };

        if row >= num_rows || col >= num_cols || span_rows == 0 || span_cols == 0 {
            continue;
        }
        let r_end = (row + span_rows).min(num_rows);
        let c_end = (col + span_cols).min(num_cols);
        let actual_rs = r_end - row;
        let actual_cs = c_end - col;
        if actual_rs <= 1 && actual_cs <= 1 {
            continue;
        }
        // Проверяем, не перекрывается ли область ни с одной уже занятой объединением клеткой,
        // одновременно учитывая общий потолок шагов `MAX_MERGE_STEPS`.
        let mut overlaps = false;
        'check: for rr in row..r_end {
            for cc in col..c_end {
                steps += 1;
                if occupied.contains(&(rr, cc)) {
                    overlaps = true;
                    break 'check;
                }
                if steps >= MAX_MERGE_STEPS {
                    return true;
                }
            }
        }
        if overlaps {
            continue;
        }
        merges.insert((row, col), (actual_cs as u32, actual_rs as u32));
        for rr in row..r_end {
            for cc in col..c_end {
                occupied.insert((rr, cc));
                if rr != row || cc != col {
                    covered.insert((rr, cc));
                }
            }
        }
    }
    false
}

fn read_tiles(
    archive: &KeynoteArchive,
    tile_storage: &ProtoMsg,
    num_rows: usize,
    num_cols: usize,
    out: &mut HashMap<(usize, usize), RawCell>,
) -> bool {
    let tile_size = tile_storage.u32(2).filter(|&s| s > 0).unwrap_or(256) as usize;
    let mut seen_tile_ids: HashSet<usize> = HashSet::new();
    let mut seen_tile_refs: HashSet<u64> = HashSet::new();
    let mut steps = 0usize;

    for entry in tile_storage.repeated_msg(1).into_iter().take(MAX_TILES) {
        if steps >= MAX_TILE_CELL_STEPS {
            return true;
        }
        let tile_id = entry.u32(1).unwrap_or(0) as usize;
        if !seen_tile_ids.insert(tile_id) {
            continue;
        }
        let Some(tile_ref) = entry.ref_id(2) else { continue };
        if !seen_tile_refs.insert(tile_ref) {
            continue;
        }
        let Some(tile_obj) = archive.get(tile_ref) else { continue };
        let base_row = tile_id.saturating_mul(tile_size);
        let mut seen_rows: HashSet<usize> = HashSet::new();

        for row_info in tile_obj.msg.repeated_msg(5).into_iter().take(MAX_TABLE_ROWS) {
            if steps >= MAX_TILE_CELL_STEPS {
                return true;
            }
            let local_r = row_info.u32(1).unwrap_or(0) as usize;
            let row_idx = base_row.saturating_add(local_r);
            if row_idx >= num_rows || !seen_rows.insert(row_idx) {
                continue;
            }

            // Сначала пробуем современный BNC v5 буфер (поля 6 и 7), иначе pre-BNC (поля 3 и 4).
            let v5_buf = row_info.bytes(6).filter(|b| !b.is_empty());
            let v5_offs = row_info.bytes(7).filter(|b| !b.is_empty());
            if let (Some(buf), Some(offs)) = (v5_buf, v5_offs) {
                let wide = row_info.bool(8).unwrap_or(false);
                if decode_row_cells(buf, offs, wide, true, row_idx, num_cols, out, &mut steps) {
                    return true;
                }
            } else if let (Some(buf), Some(offs)) = (row_info.bytes(3), row_info.bytes(4)) {
                if decode_row_cells(buf, offs, false, false, row_idx, num_cols, out, &mut steps) {
                    return true;
                }
            }
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn decode_row_cells(
    buf: &[u8],
    offs: &[u8],
    wide_offsets: bool,
    is_v5: bool,
    row_idx: usize,
    num_cols: usize,
    out: &mut HashMap<(usize, usize), RawCell>,
    steps: &mut usize,
) -> bool {
    let stride = if wide_offsets { 4 } else { 2 };
    let count = (offs.len() / stride).min(num_cols);
    for col_idx in 0..count {
        *steps = steps.saturating_add(1);
        if *steps > MAX_TILE_CELL_STEPS {
            return true;
        }
        let off = if wide_offsets {
            let v = u32::from_le_bytes(offs[col_idx * 4..col_idx * 4 + 4].try_into().unwrap());
            if v == u32::MAX {
                continue;
            }
            v as usize
        } else {
            let v = u16::from_le_bytes(offs[col_idx * 2..col_idx * 2 + 2].try_into().unwrap());
            if v == u16::MAX {
                continue;
            }
            v as usize
        };
        if off >= buf.len() {
            continue;
        }
        let slice = &buf[off..];
        let parsed = if is_v5 || slice.first().copied().unwrap_or(0) >= 5 {
            decode_cell_v5(slice)
        } else {
            decode_cell_legacy(slice)
        };
        if let Some(cell) = parsed {
            out.insert((row_idx, col_idx), cell);
        }
    }
    false
}

/// Декодировать запись ячейки в формате Storage v5 (`cell_storage_buffer`).
fn decode_cell_v5(buf: &[u8]) -> Option<RawCell> {
    if buf.len() < 12 {
        return None;
    }
    let cell_type = buf[1];
    let fields_mask = u32::from_le_bytes(buf[8..12].try_into().ok()?);

    let mut cell = RawCell { cell_type, is_v5: true, ..Default::default() };
    let mut pos = 12usize;

    for bit in 0..25u32 {
        if (fields_mask & (1u32 << bit)) == 0 {
            continue;
        }
        match bit {
            0 => {
                if pos + 16 > buf.len() {
                    break;
                }
                cell.decimal = decode_bid128_to_f64(&buf[pos..pos + 16]);
                pos += 16;
            }
            1 => {
                if pos + 8 > buf.len() {
                    break;
                }
                let v = f64::from_le_bytes(buf[pos..pos + 8].try_into().ok()?);
                if v.is_finite() {
                    cell.double_val = Some(v);
                }
                pos += 8;
            }
            2 => {
                if pos + 8 > buf.len() {
                    break;
                }
                let v = f64::from_le_bytes(buf[pos..pos + 8].try_into().ok()?);
                if v.is_finite() {
                    cell.duration_val = Some(v);
                }
                pos += 8;
            }
            _ => {
                if pos + 4 > buf.len() {
                    break;
                }
                let v = u32::from_le_bytes(buf[pos..pos + 4].try_into().ok()?);
                pos += 4;
                match bit {
                    3 => cell.string_id = Some(v),
                    4 => cell.rich_id = Some(v),
                    5 => cell.cell_style_id = Some(v),
                    6 => cell.text_style_id = Some(v),
                    7 => cell.cond_style_id = Some(v),
                    9 => {
                        if v != 0 {
                            cell.formula_id = Some(v);
                        }
                    }
                    10 => cell.control_id = Some(v),
                    13 => cell.num_format_id = Some(v),
                    14 => cell.currency_format_id = Some(v),
                    15 => cell.date_format_id = Some(v),
                    16 => cell.duration_format_id = Some(v),
                    17 => cell.text_format_id = Some(v),
                    18 => cell.bool_format_id = Some(v),
                    _ => {}
                }
            }
        }
    }
    Some(cell)
}

/// Упрощённый безопасный декодер ячеек pre-BNC (Storage v3/v4).
fn decode_cell_legacy(buf: &[u8]) -> Option<RawCell> {
    if buf.len() < 12 {
        return None;
    }
    let cell_type = buf[1];
    let flags = u32::from_le_bytes(buf[4..8].try_into().ok()?);
    let mut cell = RawCell { cell_type, is_v5: false, ..Default::default() };
    let mut pos = 12usize;

    // В pre-BNC v3/v4 сначала идут style/format/formula поля по битам flags (0..11), затем payload по cell_type.
    for bit in 0..12u32 {
        if (flags & (1u32 << bit)) != 0 {
            if pos + 4 > buf.len() {
                return Some(cell);
            }
            let v = u32::from_le_bytes(buf[pos..pos + 4].try_into().ok()?);
            pos += 4;
            match bit {
                0 => cell.cell_style_id = Some(v),
                1 => cell.text_style_id = Some(v),
                2 => cell.cond_style_id = Some(v),
                3 => {
                    if v != 0 {
                        cell.formula_id = Some(v);
                    }
                }
                4 => cell.control_id = Some(v),
                6 => cell.num_format_id = Some(v),
                7 => cell.currency_format_id = Some(v),
                8 => cell.date_format_id = Some(v),
                9 => cell.duration_format_id = Some(v),
                10 => cell.text_format_id = Some(v),
                11 => cell.bool_format_id = Some(v),
                _ => {}
            }
        }
    }
    match cell_type {
        2 | 5 | 6 | 7 | 10 => {
            if pos + 8 <= buf.len() {
                let v = f64::from_le_bytes(buf[pos..pos + 8].try_into().ok()?);
                if v.is_finite() {
                    if cell_type == 7 {
                        cell.duration_val = Some(v);
                    } else {
                        cell.double_val = Some(v);
                    }
                }
            }
        }
        3 => {
            if pos + 4 <= buf.len() {
                cell.string_id = Some(u32::from_le_bytes(buf[pos..pos + 4].try_into().ok()?));
            }
        }
        9 => {
            if pos + 4 <= buf.len() {
                cell.rich_id = Some(u32::from_le_bytes(buf[pos..pos + 4].try_into().ok()?));
            }
        }
        _ => {}
    }
    Some(cell)
}

/// Декодирование IEEE 754-2008 Decimal128 (BID encoding, little-endian) в `f64`.
fn decode_bid128_to_f64(bytes: &[u8]) -> Option<f64> {
    if bytes.len() != 16 {
        return None;
    }
    let lo = u64::from_le_bytes(bytes[0..8].try_into().ok()?);
    let hi = u64::from_le_bytes(bytes[8..16].try_into().ok()?);
    let sign = (hi >> 63) != 0;

    // Special values: NaN / Infinity (верхние биты 62..58 == 0b11110 или 0b11111).
    let g = (hi >> 58) & 0x1f;
    if g >= 0b11110 {
        return None;
    }

    let (exp_biased, coeff_hi): (i32, u64) = if (hi >> 61) & 0b11 == 0b11 {
        // Альтернативная кодировка (старшие биты комбинации = 11): экспонента в битах 60..47, мантисса 100 || bits 46..0.
        let exp = ((hi >> 47) & 0x3fff) as i32;
        let mant = (hi & ((1u64 << 47) - 1)) | (1u64 << 49);
        (exp, mant)
    } else {
        let exp = ((hi >> 49) & 0x3fff) as i32;
        let mant = hi & ((1u64 << 49) - 1);
        (exp, mant)
    };

    let coeff: u128 = ((coeff_hi as u128) << 64) | (lo as u128);
    if coeff == 0 {
        return Some(0.0);
    }
    let exp = exp_biased - 6176;
    if !(-300..=300).contains(&exp) {
        return None;
    }
    let val = (coeff as f64) * 10f64.powi(exp);
    if !val.is_finite() {
        return None;
    }
    Some(if sign { -val } else { val })
}

fn build_cell_text(
    imp: &mut Importer<'_>,
    raw: Option<&RawCell>,
    strings: &HashMap<u32, String>,
    rich_refs: &HashMap<u32, u64>,
    default_ts: Option<&super::style::ResolvedParaStyle>,
    own_ts: Option<&super::style::ResolvedParaStyle>,
    valign: VerticalAlign,
    insets: Insets,
) -> (TextContent, Option<CellFormat>) {
    // Базовые стили ячейки: сначала стиль региона таблицы, поверх — свой стиль ячейки.
    let mut base_char = default_ts.map(|s| s.char_style.clone()).unwrap_or_default();
    let mut base_para = default_ts.map(|s| s.para_style.clone()).unwrap_or_default();
    if let Some(ots) = own_ts {
        base_char = base_char.merged(&ots.char_style);
        base_para = base_para.merged(&ots.para_style);
    }
    if base_para.space_before.is_none() {
        base_para.space_before = Some(0.0);
    }
    if base_para.space_after.is_none() {
        base_para.space_after = Some(0.0);
    }

    let props = ShapeTextProps { valign: Some(valign), insets: Some(insets), ..Default::default() };

    // 1) Rich text ячейка (type 9 или наличие rich_id).
    if let Some(storage_id) = raw.and_then(|r| r.rich_id).and_then(|k| rich_refs.get(&k).copied()) {
        if let Some(mut tc) = read_text_content(imp, storage_id, TextRole::Label, &props) {
            tc.char_style = base_char.merged(&tc.char_style);
            tc.paragraph_style = base_para.merged(&tc.paragraph_style);
            return (tc, None);
        }
    }

    // 2) Обычное значение ячейки.
    let (text, format) = match raw {
        None => (String::new(), None),
        Some(r) => match r.cell_type {
            3 => (r.string_id.and_then(|k| strings.get(&k)).cloned().unwrap_or_default(), None),
            2 => {
                let num = r.decimal.or(r.double_val);
                (num.map(format_number).unwrap_or_default(), None)
            }
            10 => {
                let num = r.decimal.or(r.double_val);
                (num.map(format_number).unwrap_or_default(), None)
            }
            6 => {
                let b = r.double_val.unwrap_or(0.0) != 0.0;
                (if b { "1".into() } else { "0".into() }, Some(CellFormat::Checkbox))
            }
            5 => {
                let s = r.double_val.map(format_cocoa_date).unwrap_or_default();
                (s, None)
            }
            7 => {
                let s = r.duration_val.or(r.double_val).map(format_duration).unwrap_or_default();
                (s, None)
            }
            8 => ("Ошибка".into(), None),
            _ => {
                let s = r
                    .string_id
                    .and_then(|k| strings.get(&k))
                    .cloned()
                    .or_else(|| r.decimal.or(r.double_val).map(format_number))
                    .unwrap_or_default();
                (s, None)
            }
        },
    };

    let mut tc = TextContent::new(TextRole::Label, &text);
    tc.char_style = base_char;
    tc.paragraph_style = base_para;
    tc.vertical_align = valign;
    tc.insets = insets;
    (tc, format)
}

fn format_number(v: f64) -> String {
    if !v.is_finite() {
        return String::new();
    }
    if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Перевод секунд от Cocoa Epoch (`2001-01-01T00:00:00Z`) в `DD.MM.YYYY`.
fn format_cocoa_date(cocoa_secs: f64) -> String {
    if !cocoa_secs.is_finite() {
        return String::new();
    }
    const UNIX_OFFSET: i64 = 978_307_200; // 2001-01-01 в секундах от 1970-01-01
    let unix = (cocoa_secs.round() as i64).saturating_add(UNIX_OFFSET);
    let days = unix.div_euclid(86_400);
    // Алгоритм Hinnant (civil_from_days).
    let z = days.saturating_add(719_468);
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{d:02}.{m:02}.{year:04}")
}

fn format_duration(secs: f64) -> String {
    if !secs.is_finite() {
        return String::new();
    }
    let neg = secs < 0.0;
    let total = secs.abs().round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    let prefix = if neg { "-" } else { "" };
    if h > 0 {
        format!("{prefix}{h}:{m:02}:{s:02}")
    } else {
        format!("{prefix}{m}:{s:02}")
    }
}

/// Вспомогательный метод чтения raw bits `fixed32` из `ProtoMsg`.
trait Fixed32Bits {
    fn f32_bits(&self, field: u32) -> Option<u32>;
}

impl Fixed32Bits for ProtoMsg {
    fn f32_bits(&self, field: u32) -> Option<u32> {
        self.fields.iter().rev().find_map(|(f, v)| match v {
            super::wire::WireValue::Fixed32(b) if *f == field => Some(*b),
            _ => None,
        })
    }
}

/// Символ валюты по ISO-коду из `TSK.FormatStructArchive.currency_code`.
fn currency_symbol_for_code(code: &str) -> String {
    match code.trim().to_ascii_uppercase().as_str() {
        "RUB" | "RUR" => "₽".into(),
        "USD" => "$".into(),
        "EUR" => "€".into(),
        "GBP" => "£".into(),
        "JPY" | "CNY" => "¥".into(),
        "UAH" => "₴".into(),
        "KZT" => "₸".into(),
        "TRY" => "₺".into(),
        "KRW" => "₩".into(),
        "INR" => "₹".into(),
        "THB" => "฿".into(),
        "VND" => "₫".into(),
        "PLN" => "zł".into(),
        "ILS" => "₪".into(),
        "BRL" => "R$".into(),
        "CAD" => "CA$".into(),
        "AUD" => "A$".into(),
        "IDR" => "Rp".into(),
        "" => "$".into(),
        other => other.into(),
    }
}

/// Знаки после запятой из `TSK.FormatStructArchive.decimal_places` (253 = Авто → `None`).
fn format_decimals(fmt: &ProtoMsg) -> Option<u8> {
    fmt.u32(2).filter(|&d| d < 250).map(|d| d.min(15) as u8)
}

/// Разбор пунктов всплывающего меню из `TST.PopUpMenuModel`.
fn read_popup_items(archive: &KeynoteArchive, model_id: u64) -> Vec<String> {
    let Some(obj) = archive.get(model_id) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    // Современный формат: `tsce_item` (поле 2) → `TSCE.CellValueArchive`.
    for item in obj.msg.repeated_msg(2).into_iter().take(256) {
        if let Some(s) = item.msg(5).and_then(|sv| sv.str(1).map(str::to_string)) {
            items.push(s);
        } else if let Some(n) = item.msg(4) {
            let val = n.f64(1).or_else(|| {
                let lo = n.u64(7)?;
                let hi = n.u64(8)?;
                let mut b = [0u8; 16];
                b[..8].copy_from_slice(&lo.to_le_bytes());
                b[8..].copy_from_slice(&hi.to_le_bytes());
                decode_bid128_to_f64(&b)
            });
            if let Some(v) = val {
                items.push(format_number(v));
            }
        }
    }
    if items.is_empty() {
        // Устаревший формат: `item` (поле 1) → `PopUpMenuModel.CellValue`.
        for item in obj.msg.repeated_msg(1).into_iter().take(256) {
            if let Some(s) = item.msg(5).and_then(|sv| sv.str(1).map(str::to_string)) {
                items.push(s);
            } else if let Some(v) = item.msg(4).and_then(|nv| nv.f64(1)) {
                items.push(format_number(v));
            }
        }
    }
    items
}

/// Заменить текст ячейки, сохраняя стили абзаца и символов.
fn replace_cell_text(content: &mut TextContent, new_text: &str) {
    let style = content
        .body
        .paragraphs
        .first()
        .map(|p| p.style.clone())
        .unwrap_or_default();
    let run_style = content
        .body
        .paragraphs
        .first()
        .and_then(|p| p.runs.first())
        .map(|r| r.style.clone())
        .unwrap_or_default();
    content.body.paragraphs = vec![Paragraph {
        style,
        level: 0,
        runs: vec![TextRun {
            text: new_text.to_string(),
            style: run_style,
            char_style_name: None,
        }],
    }];
}

/// Собрать словарь пользовательских форматов документа из `TSK.CustomFormatListArchive` (тип 222).
fn collect_doc_custom_formats(archive: &KeynoteArchive) -> HashMap<(u64, u64), ProtoMsg> {
    let mut map = HashMap::new();
    for obj in archive.objects.values() {
        if obj.msg_type != super::types::TSK_CUSTOM_FORMAT_LIST {
            continue;
        }
        let uuids = obj.msg.repeated_msg(1);
        let formats = obj.msg.repeated_msg(2);
        for (u, f) in uuids.into_iter().zip(formats.into_iter()) {
            if let Some(key) = super::formula::parse_uuid(&u) {
                map.insert(key, f);
            }
        }
    }
    map
}

/// Определить `CellFormat` ячейки из `TST.CellSpecArchive` (элемент управления) и `TSK.FormatStructArchive`.
#[allow(clippy::too_many_arguments)]
fn resolve_cell_format(
    archive: &KeynoteArchive,
    raw: &RawCell,
    v5_formats: &HashMap<u32, ProtoMsg>,
    legacy_formats: &HashMap<u32, ProtoMsg>,
    doc_custom_formats: &HashMap<(u64, u64), ProtoMsg>,
    legacy_custom_formats: &HashMap<u32, ProtoMsg>,
    controls: &HashMap<u32, ProtoMsg>,
    popup_refs: &HashMap<u32, u64>,
) -> Option<CellFormat> {
    // Раздельные таблицы форматов `ds.f22` (Storage v5) и `ds.f11` (pre-BNC):
    // без отката в чужую карту, чтобы совпавший ключ не подтянул чужой формат.
    let table = if raw.is_v5 { v5_formats } else { legacy_formats };
    let lookup_fmt = |k: u32| table.get(&k);

    // Выбираем формат строго по типу ячейки: у строковых ячеек (`cell_type == 3`) Keynote может
    // хранить неактивный `num_format_id` / `currency_format_id` «на случай ввода числа».
    let fmt_msg = match raw.cell_type {
        10 => raw
            .currency_format_id
            .and_then(lookup_fmt)
            .or_else(|| raw.num_format_id.and_then(lookup_fmt)),
        2 => raw.num_format_id.and_then(lookup_fmt),
        3 => raw.text_format_id.and_then(lookup_fmt),
        6 => raw.bool_format_id.and_then(lookup_fmt),
        5 | 7 => None,
        _ => raw
            .currency_format_id
            .and_then(lookup_fmt)
            .or_else(|| raw.num_format_id.and_then(lookup_fmt))
            .or_else(|| raw.text_format_id.and_then(lookup_fmt))
            .or_else(|| raw.bool_format_id.and_then(lookup_fmt)),
    };

    // 1) Элемент управления ячейки (`TST.CellSpecArchive`: флажок, звёзды, ползунок, степпер, меню).
    if let Some(spec) = raw.control_id.and_then(|k| controls.get(&k)) {
        match spec.u32(1).unwrap_or(0) {
            8 => return Some(CellFormat::Checkbox),
            6 => return Some(CellFormat::StarRating),
            5 => {
                let min = spec.f64(3).filter(|v| v.is_finite()).unwrap_or(0.0);
                let max = spec.f64(4).filter(|v| v.is_finite()).unwrap_or(100.0);
                let step = spec.f64(5).filter(|v| v.is_finite() && *v > 0.0).unwrap_or(1.0);
                let decimals = fmt_msg.and_then(format_decimals);
                return Some(CellFormat::Slider { min, max, step, decimals });
            }
            4 => {
                let min = spec.f64(3).filter(|v| v.is_finite()).unwrap_or(0.0);
                let max = spec.f64(4).filter(|v| v.is_finite()).unwrap_or(100.0);
                let step = spec.f64(5).filter(|v| v.is_finite() && *v > 0.0).unwrap_or(1.0);
                let decimals = fmt_msg.and_then(format_decimals);
                return Some(CellFormat::Stepper { min, max, step, decimals });
            }
            7 => {
                let model_id = spec.ref_id(6).or_else(|| {
                    fmt_msg
                        .and_then(|f| f.u32(39))
                        .and_then(|k| popup_refs.get(&k).copied())
                });
                let items = model_id
                    .map(|id| read_popup_items(archive, id))
                    .unwrap_or_default();
                let start_blank = !spec.bool(7).unwrap_or(true);
                return Some(CellFormat::PopupMenu { items, start_blank });
            }
            _ => {}
        }
    }

    // 2) Числовой/текстовый формат из `TSK.FormatStructArchive`.
    let fmt = fmt_msg?;
    match fmt.u32(1)? {
        256 => Some(CellFormat::Number {
            decimals: format_decimals(fmt),
            thousands: fmt.bool(5).unwrap_or(false),
        }),
        257 => Some(CellFormat::Currency {
            symbol: currency_symbol_for_code(fmt.str(3).unwrap_or("")),
            decimals: format_decimals(fmt).unwrap_or(2),
            thousands: fmt.bool(5).unwrap_or(true),
        }),
        258 => Some(CellFormat::Percent { decimals: format_decimals(fmt) }),
        259 => Some(CellFormat::Scientific { decimals: format_decimals(fmt).unwrap_or(2) }),
        260 => Some(CellFormat::Text),
        262 => {
            let acc = fmt.i32(11).unwrap_or(-1);
            let denominator = match acc {
                -1 => 9,
                -2 => 99,
                -3 => 999,
                n if n > 0 => (n as u32).min(999),
                _ => 9,
            };
            Some(CellFormat::Fraction { denominator })
        }
        263 => Some(CellFormat::Checkbox),
        267 => Some(CellFormat::StarRating),
        270 | 271 | 274 => resolve_custom_format(fmt, doc_custom_formats, legacy_custom_formats),
        _ => {
            // Иногда `custom_uid` (f41) или встроенный `custom_format` (f42) заданы при другом коде типа.
            if fmt.msg(42).is_some() || fmt.msg(41).is_some() {
                resolve_custom_format(fmt, doc_custom_formats, legacy_custom_formats)
            } else {
                None
            }
        }
    }
}

/// Разбор пользовательского формата ячейки (`TSK.CustomFormatArchive` → `CellFormat::Custom`).
fn resolve_custom_format(
    fmt: &ProtoMsg,
    doc_custom_formats: &HashMap<(u64, u64), ProtoMsg>,
    legacy_custom_formats: &HashMap<u32, ProtoMsg>,
) -> Option<CellFormat> {
    let cf_owned = fmt
        .msg(42)
        .or_else(|| {
            fmt.msg(41)
                .and_then(|u| super::formula::parse_uuid(&u))
                .and_then(|k| doc_custom_formats.get(&k).cloned())
        })
        .or_else(|| fmt.u32(17).and_then(|id| legacy_custom_formats.get(&id).cloned()));

    if let Some(cf) = cf_owned {
        let name = cf
            .str(1)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Пользовательский")
            .to_string();
        let def = cf.msg(3)?;
        let ftype = cf
            .u32(5)
            .or_else(|| cf.u32(2))
            .or_else(|| def.u32(1))
            .or_else(|| fmt.u32(1))
            .unwrap_or(270);
        return parse_custom_format_struct(&name, ftype, &def);
    }

    let ftype = fmt.u32(1).unwrap_or(270);
    if fmt.str(18).is_some() {
        return parse_custom_format_struct("Пользовательский", ftype, fmt);
    }
    None
}

fn parse_custom_format_struct(name: &str, ftype: u32, def: &ProtoMsg) -> Option<CellFormat> {
    let pattern = def.str(18)?;
    if pattern.is_empty() {
        return None;
    }
    if ftype == 271 {
        let tokens = parse_custom_text_tokens(pattern);
        if tokens.is_empty() {
            return None;
        }
        return Some(CellFormat::Custom {
            name: name.to_string(),
            kind: mk_model::CustomKind::Text,
            tokens,
        });
    }
    let scale_factor = def.f64(19).filter(|v| v.is_finite() && *v > 0.0).unwrap_or(1.0);
    let currency = currency_symbol_for_code(def.str(3).unwrap_or(""));
    let thousands_flag = def.bool(5).unwrap_or(false);
    let tokens = parse_custom_number_tokens(pattern, scale_factor, &currency, thousands_flag);
    if tokens.is_empty() {
        return None;
    }
    Some(CellFormat::Custom {
        name: name.to_string(),
        kind: mk_model::CustomKind::Number,
        tokens,
    })
}

fn push_literal_splitting_spaces(tokens: &mut Vec<mk_model::CustomToken>, raw: &str) {
    let mut buf = String::new();
    for ch in raw.chars() {
        if ch == '\u{a0}' {
            if !buf.is_empty() {
                tokens.push(mk_model::CustomToken::Literal { text: std::mem::take(&mut buf) });
            }
            tokens.push(mk_model::CustomToken::Space);
        } else {
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        tokens.push(mk_model::CustomToken::Literal { text: buf });
    }
}

fn parse_custom_text_tokens(pattern: &str) -> Vec<mk_model::CustomToken> {
    const CUSTOM_TEXT_PLACEHOLDER: char = '\u{e421}';
    let mut tokens = Vec::new();
    let mut lit = String::new();
    let mut chars = pattern.chars().peekable();
    let mut in_quotes = false;
    while let Some(ch) = chars.next() {
        if ch == '\'' {
            if chars.peek() == Some(&'\'') {
                chars.next();
                lit.push('\'');
            } else {
                in_quotes = !in_quotes;
            }
        } else if !in_quotes && ch == CUSTOM_TEXT_PLACEHOLDER {
            if !lit.is_empty() {
                push_literal_splitting_spaces(&mut tokens, &std::mem::take(&mut lit));
            }
            tokens.push(mk_model::CustomToken::CellText);
        } else {
            lit.push(ch);
        }
    }
    if !lit.is_empty() {
        push_literal_splitting_spaces(&mut tokens, &lit);
    }
    tokens
}

fn scale_unit_for_factor(scale_factor: f64) -> Option<mk_model::ScaleUnit> {
    if (scale_factor - 1e-3).abs() < 1e-5 {
        Some(mk_model::ScaleUnit::Thousands)
    } else if (scale_factor - 1e-6).abs() < 1e-8 {
        Some(mk_model::ScaleUnit::Millions)
    } else if (scale_factor - 1e-9).abs() < 1e-11 {
        Some(mk_model::ScaleUnit::Billions)
    } else if (scale_factor - 1e-12).abs() < 1e-14 {
        Some(mk_model::ScaleUnit::Trillions)
    } else {
        None
    }
}

fn parse_custom_number_tokens(
    pattern: &str,
    scale_factor: f64,
    currency: &str,
    thousands_flag: bool,
) -> Vec<mk_model::CustomToken> {
    let mut tokens = Vec::new();
    let mut lit = String::new();
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0usize;
    let mut in_quotes = false;
    let mut scale_unit = scale_unit_for_factor(scale_factor);

    while i < chars.len() {
        let ch = chars[i];
        if ch == '\'' {
            if i + 1 < chars.len() && chars[i + 1] == '\'' {
                lit.push('\'');
                i += 2;
            } else {
                in_quotes = !in_quotes;
                i += 1;
            }
            continue;
        }
        if !in_quotes && ch == '\u{00a4}' {
            if !lit.is_empty() {
                push_literal_splitting_spaces(&mut tokens, &std::mem::take(&mut lit));
            }
            tokens.push(mk_model::CustomToken::Currency { symbol: currency.to_string() });
            i += 1;
            continue;
        }
        if !in_quotes && matches!(ch, '#' | '0') {
            if !lit.is_empty() {
                push_literal_splitting_spaces(&mut tokens, &std::mem::take(&mut lit));
            }
            // Целая часть: `[#0,]+`
            let mut int_thousands = thousands_flag;
            let mut int_zeros = 0u8;
            while i < chars.len() && matches!(chars[i], '#' | '0' | ',') {
                match chars[i] {
                    ',' => int_thousands = true,
                    '0' => int_zeros = int_zeros.saturating_add(1),
                    _ => {}
                }
                i += 1;
            }
            tokens.push(mk_model::CustomToken::Integer {
                thousands: int_thousands,
                digits: int_zeros.clamp(1, mk_model::CUSTOM_MAX_DIGITS),
            });
            // Дробная часть: `.[#0]+`
            if i < chars.len() && chars[i] == '.' {
                i += 1;
                let mut places = 0u8;
                let mut zeros = false;
                while i < chars.len() && matches!(chars[i], '#' | '0') {
                    places = places.saturating_add(1);
                    if chars[i] == '0' {
                        zeros = true;
                    }
                    i += 1;
                }
                if places > 0 {
                    tokens.push(mk_model::CustomToken::Decimals {
                        places: places.clamp(1, mk_model::CUSTOM_MAX_PLACES),
                        zeros,
                    });
                }
            }
            // Если есть масштаб (`scale_factor = 1e-3..1e-12`), ставим `Scale { unit }`,
            // пропуская дублирующую букву разряда (`K`/`M`/`B`/`T`), если она идёт сразу следом.
            if let Some(unit) = scale_unit.take() {
                tokens.push(mk_model::CustomToken::Scale { unit });
                if i < chars.len() && chars[i].to_string() == unit.letter() {
                    i += 1;
                }
            }
            continue;
        }
        lit.push(ch);
        i += 1;
    }
    if !lit.is_empty() {
        push_literal_splitting_spaces(&mut tokens, &lit);
    }
    if let Some(unit) = scale_unit {
        tokens.push(mk_model::CustomToken::Scale { unit });
    }
    tokens
}

/// Прочитать числовой аргумент `TST.FormulaPredArgArchive` (double или BID128).
fn pred_arg_number(arg: &ProtoMsg) -> Option<f64> {
    let data = arg.msg(2)?;
    if let Some(v) = data.f64(1).filter(|v| v.is_finite()) {
        return Some(v);
    }
    let lo = data.u64(2)?;
    let hi = data.u64(3)?;
    let mut b = [0u8; 16];
    b[..8].copy_from_slice(&lo.to_le_bytes());
    b[8..].copy_from_slice(&hi.to_le_bytes());
    decode_bid128_to_f64(&b)
}

/// Прочитать строковый аргумент `TST.FormulaPredArgArchive`.
fn pred_arg_string(arg: &ProtoMsg) -> Option<String> {
    arg.msg(2)?.str(4).map(|s| s.to_string())
}

/// Перевод `TST.FormulaPredicateArchive` в `HighlightCondition`.
/// В Keynote 14.5 поле `predicate_type` (f1) совпадает с кодами операторов `TSCE.ASTNodeType`:
/// 7 = GreaterThan, 8 = GreaterOrEqual, 9 = LessThan, 10 = LessOrEqual, 11 = Equal/TextIs, 12 = NotEqual/TextIsNot;
/// `param_value0` (f4) — ссылка на саму ячейку (`arg_type = 4`), `param_value1` (f5) — первый порог,
/// `param_value2` (f6) — второй порог (для диапазонов).
fn parse_highlight_condition(pred: &ProtoMsg) -> Option<HighlightCondition> {
    let ptype = pred.i32(1)?;
    // Приоритет у f5 (`param_value1`), с откатом на f4 (`param_value0`) для старых/упрощённых записей.
    let num1 = || {
        pred.msg(5)
            .and_then(|a| pred_arg_number(&a))
            .or_else(|| pred.msg(4).and_then(|a| pred_arg_number(&a)))
    };
    let num_pair = || {
        let a = pred.msg(5).and_then(|m| pred_arg_number(&m));
        let b = pred.msg(6).and_then(|m| pred_arg_number(&m));
        if let (Some(a), Some(b)) = (a, b) {
            return Some((a, b));
        }
        let a = pred.msg(4).and_then(|m| pred_arg_number(&m))?;
        let b = pred.msg(5).and_then(|m| pred_arg_number(&m))?;
        Some((a, b))
    };
    let text1 = || {
        pred.msg(5)
            .and_then(|a| pred_arg_string(&a))
            .or_else(|| pred.msg(4).and_then(|a| pred_arg_string(&a)))
    };
    match ptype {
        7 => Some(HighlightCondition::GreaterThan { value: num1()? }),
        8 => Some(HighlightCondition::GreaterOrEqual { value: num1()? }),
        9 => Some(HighlightCondition::LessThan { value: num1()? }),
        10 => Some(HighlightCondition::LessOrEqual { value: num1()? }),
        11 => {
            if let Some(value) = num1() {
                Some(HighlightCondition::Equal { value })
            } else {
                Some(HighlightCondition::TextIs { text: text1()? })
            }
        }
        12 => {
            if let Some(value) = num1() {
                Some(HighlightCondition::NotEqual { value })
            } else {
                Some(HighlightCondition::TextIsNot { text: text1()? })
            }
        }
        13 | 14 => {
            let (from, to) = num_pair()?;
            if ptype == 13 {
                Some(HighlightCondition::Between { from, to })
            } else {
                Some(HighlightCondition::NotBetween { from, to })
            }
        }
        15 => Some(HighlightCondition::TextStartsWith { text: text1()? }),
        16 => Some(HighlightCondition::TextEndsWith { text: text1()? }),
        17 => Some(HighlightCondition::TextContains { text: text1()? }),
        18 => Some(HighlightCondition::TextNotContains { text: text1()? }),
        30 => Some(HighlightCondition::Blank),
        31 => Some(HighlightCondition::NotBlank),
        _ => None,
    }
}

/// Разбор набора правил условного выделения (`TST.ConditionalStyleSetArchive`).
fn resolve_conditional_style_set(
    imp: &mut Importer<'_>,
    set_id: u64,
    cell_style_cache: &mut HashMap<u64, ResolvedCellStyle>,
    had_unsupported: &mut bool,
) -> Vec<HighlightRule> {
    let Some(obj) = imp.archive.get(set_id) else {
        return Vec::new();
    };
    let Some(rules_wrap) = obj.msg.msg(3) else {
        return Vec::new();
    };
    let rules = rules_wrap.repeated_msg(1);
    if rules.len() > 64 {
        imp.skip("в наборе условного выделения таблицы больше 64 правил — лишние пропущены");
    }
    let mut out = Vec::new();
    for rule in rules.into_iter().take(64) {
        let Some(pred) = rule.msg(1) else {
            *had_unsupported = true;
            continue;
        };
        let Some(condition) = parse_highlight_condition(&pred) else {
            *had_unsupported = true;
            continue;
        };
        let fill = rule.ref_id(2).and_then(|cs_id| {
            let cs = if let Some(cached) = cell_style_cache.get(&cs_id) {
                cached.clone()
            } else {
                let resolved = resolve_cell_style(imp, cs_id);
                cell_style_cache.insert(cs_id, resolved.clone());
                resolved
            };
            match cs.fill {
                Fill::Solid { color } => Some(color),
                _ => None,
            }
        });
        let (text_color, bold, italic) = rule
            .ref_id(3)
            .map(|ts_id| {
                let ts = imp.para_style(ts_id);
                (
                    ts.char_style.color,
                    ts.char_style.bold.unwrap_or(false),
                    ts.char_style.italic.unwrap_or(false),
                )
            })
            .unwrap_or((None, false, false));
        if fill.is_none() && text_color.is_none() && !bold && !italic {
            *had_unsupported = true;
            continue;
        }
        out.push(HighlightRule { condition, fill, text_color, bold, italic });
    }
    out
}
