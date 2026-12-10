//! Импорт диаграмм Keynote (`TSCH.ChartDrawableArchive` / `TSCH.ChartArchive`):
//! все 13 плоских 2D-видов (и аккуратный перенос 3D / интерактивных / лепестковых
//! с записью в отчёт потерь), данные `ChartGridArchive`, цвета серий (P3),
//! легенда, заголовок, оси и внешний вид.

use std::collections::HashMap;

use mk_model::{
    AxisScale, BubbleSize, CategoryAxis, ChartAxes, ChartDataOrientation, ChartKind, ChartLook,
    ChartObject, ChartSeries, Color, ConnectLine, DataSymbol, ErrorAmount, ErrorBars, ErrorOptions,
    Fill, LabelNumber, LeaderKind, LineStyle, NumberFormat, ObjectContent, ObjectTitle,
    PieSegments, ReferenceKind, ReferenceLine, SeriesAxis, SeriesKind, SlideObject, TrendLine,
    ValueAxis, ValueLabelPosition,
};

use super::import::Importer;
use super::shapes::parse_drawable_base;
use super::style::{parse_fill, parse_line_end, parse_shadow, parse_stroke, style_chain};
use super::wire::ProtoMsg;

/// Жёсткие пределы для защиты от патологических диаграмм.
const MAX_CHART_ROWS: usize = 1_000;
const MAX_CHART_COLS: usize = 100;
const MAX_CHART_SERIES: usize = 100;

/// Импортировать `TSCH.ChartDrawableArchive` (5021) в `SlideObject(ObjectContent::Chart)`.
pub(crate) fn import_chart(
    imp: &mut Importer<'_>,
    drawable: &ProtoMsg,
    offset: (f64, f64),
) -> Option<SlideObject> {
    if !imp.claim_chart_slot() {
        return None;
    }
    let base = drawable.msg(1).map(|d| parse_drawable_base(&d, offset))?;
    // Основное содержимое диаграммы лежит в расширении 10000 (`TSCH.ChartArchive.unity`).
    let unity = drawable.msg(10000)?;

    // Дедупликация повторных ссылок на один и тот же источник данных (`mediator`, поле 8).
    if let Some(med_id) = unity.ref_id(8) {
        if !imp.claim_chart_source(med_id) {
            return None;
        }
    }

    let raw_type = unity.u32(1).unwrap_or(1);
    let (kind, downgrade_note) = map_chart_type(raw_type);
    if let Some(note) = downgrade_note {
        imp.skip(note);
    }

    let scatter_format = unity.u32(2).unwrap_or(1);
    let direction = unity.u32(5).unwrap_or(1); // 1 = by_row, 2 = by_column
    let data_orientation = if direction == 2 {
        ChartDataOrientation::Columns
    } else {
        ChartDataOrientation::Rows
    };

    // 1) Таблица данных `ChartGridArchive` (поле 7) с учётом общего лимита точек документа.
    let (categories, mut series) = match unity.msg(7) {
        Some(grid) => parse_chart_grid(imp, &grid, kind, direction, scatter_format)?,
        None => (Vec::new(), Vec::new()),
    };

    // 2) Цвета серий из `series_private_styles` (18) поверх `series_theme_styles` (17).
    let theme_series_ids = unity.repeated_ref_ids(17);
    let private_series_map = unity
        .msg(18)
        .map(|m| parse_sparse_ref_array(&m))
        .unwrap_or_default();

    let color_count = if kind.round() {
        categories.len().max(series.len()).min(MAX_CHART_SERIES)
    } else {
        series.len().min(MAX_CHART_SERIES)
    };
    let mut colors: Vec<Color> = Vec::new();
    for i in 0..color_count {
        let style_id = private_series_map
            .get(&(i as u32))
            .copied()
            .or_else(|| {
                if theme_series_ids.is_empty() {
                    None
                } else {
                    Some(theme_series_ids[i % theme_series_ids.len()])
                }
            });
        if let Some(sid) = style_id {
            if let Some(c) = resolve_series_color(imp, sid, kind) {
                colors.push(c);
            }
        }
    }
    // Если удалось собрать цвета не для всех серий, оставляем пустой вектор — возьмёт палитру темы.
    if colors.len() < color_count {
        colors.clear();
    }

    // 3) Свойства серий (`series_non_styles`, поле 19) и стили серий (`series_private_styles`/`series_theme_styles`):
    // тип серии в смешанной, метки значений, символы точек, линии соединения, тренды, погрешности, выноски круговой.
    let series_non_styles = unity
        .msg(19)
        .map(|m| parse_sparse_ref_array(&m))
        .unwrap_or_default();
    // В новой круговой/кольцевой Keynote значения процентов показаны по умолчанию (`PieSegments::default`),
    // и скрываются только явным `pieshowvaluelabels = false` (f44).
    let mut pie_segments = kind.round().then(PieSegments::default);
    let mut look = ChartLook::default();
    let mut pie_outside_pstyle_idx: Option<usize> = None;
    let mut pie_inside_pstyle_idx: Option<usize> = None;

    for (idx, s) in series.iter_mut().enumerate() {
        let style_id = private_series_map
            .get(&(idx as u32))
            .copied()
            .or_else(|| {
                if theme_series_ids.is_empty() {
                    None
                } else {
                    Some(theme_series_ids[idx % theme_series_ids.len()])
                }
            });
        if let Some(sid) = style_id {
            apply_series_style(
                imp,
                sid,
                kind,
                s,
                pie_segments.as_mut(),
                &mut pie_outside_pstyle_idx,
                &mut pie_inside_pstyle_idx,
            );
        }
        if let Some(&ns_id) = series_non_styles.get(&(idx as u32)) {
            apply_series_non_style(imp, ns_id, kind, idx, s, pie_segments.as_mut(), &mut look);
        }
    }

    // 4) Внешний вид (`chart_style`, поле 9) и общие настройки (`chart_non_style`, поле 10).
    if let Some(cs_id) = unity.ref_id(9) {
        apply_chart_style(imp, cs_id, &mut look);
    }

    let mut legend = false;
    let mut chart_title: Option<String> = None;
    if let Some(cns_id) = unity.ref_id(10) {
        apply_chart_non_style(imp, cns_id, &mut legend, &mut chart_title, pie_segments.as_mut());
    }

    // 5) Оси: `value_axis_styles` (13), `value_axis_nonstyles` (14),
    //         `category_axis_styles` (15), `category_axis_nonstyles` (16),
    //         и шрифт/кегль подписей из `ChartArchive.paragraph_styles` (20).
    let mut label_pstyle_idx: Option<usize> = None;
    let mut value_axis = ValueAxis::default();
    if let Some(id) = unity.repeated_ref_ids(13).first().copied() {
        apply_value_axis_style(imp, id, &mut value_axis, &mut label_pstyle_idx);
    }
    if let Some(id) = unity.repeated_ref_ids(14).first().copied() {
        apply_value_axis_non_style(imp, id, &mut value_axis);
    }
    // Опорные линии оси значений (`TSCH.ChartArchive` расширение 10005 → `ChartReferenceLinesArchive`).
    if let Some(ref_lines) = unity.msg(10005) {
        apply_reference_lines(imp, &ref_lines, &mut value_axis);
    }

    let mut category_axis = CategoryAxis::default();
    if let Some(id) = unity.repeated_ref_ids(15).first().copied() {
        apply_category_axis_style(imp, id, &mut category_axis, &mut label_pstyle_idx);
    }
    if let Some(id) = unity.repeated_ref_ids(16).first().copied() {
        apply_category_axis_non_style(imp, id, &mut category_axis);
    }

    let chart_pstyles = unity.repeated_ref_ids(20);
    let effective_pstyle_idx = if kind.round() {
        let outside = pie_segments.as_ref().is_some_and(|p| p.label_distance >= 100.0);
        if outside {
            pie_outside_pstyle_idx.or(pie_inside_pstyle_idx)
        } else {
            pie_inside_pstyle_idx.or(pie_outside_pstyle_idx)
        }
        .or(label_pstyle_idx)
    } else {
        label_pstyle_idx
    };
    if let Some(ps_id) = effective_pstyle_idx
        .and_then(|i| chart_pstyles.get(i).copied())
        .or_else(|| chart_pstyles.last().copied())
    {
        let resolved = imp.para_style(ps_id);
        if let Some(ff) = resolved.char_style.font_family {
            look.font_family = Some(ff);
        }
        if let Some(w) = resolved.char_style.font_weight {
            look.font_weight = Some(w);
            look.bold = w >= 600;
        } else if let Some(b) = resolved.char_style.bold {
            look.bold = b;
            look.font_weight = Some(if b { 700 } else { 400 });
        }
        if let Some(it) = resolved.char_style.italic {
            look.italic = it;
        }
        if let Some(sz) = resolved.char_style.font_size.filter(|s| s.is_finite() && *s > 0.0) {
            // `look.font_scale` — общий масштаб осей и легенды (`LABEL_SIZE = 34.0`),
            // а у круговой/кольцевой подписи долей рисуются от `VALUE_LABEL_SIZE = 50.0`,
            // поэтому им задаётся свой `label_font_scale` без уменьшения легенды.
            look.font_scale = (sz / 34.0).clamp(0.15, 3.0);
            if let Some(seg) = pie_segments.as_mut() {
                seg.label_font_scale = Some((sz / 50.0).clamp(0.15, 3.0));
            }
        }
    }

    let chart = ChartObject {
        kind,
        categories,
        series,
        colors,
        legend,
        look,
        axes: ChartAxes { value: value_axis, category: category_axis },
        data_orientation,
        segments: pie_segments,
    };

    let mut obj = SlideObject::new(base.geom.frame, ObjectContent::Chart(chart));
    obj.locked = base.locked;
    obj.lock_aspect = base.lock_aspect;
    obj.flip_horizontal = base.geom.flip_h;
    obj.flip_vertical = base.geom.flip_v;
    if let Some(title) = chart_title.filter(|t| !t.trim().is_empty()) {
        obj.title = Some(ObjectTitle::new(title.trim()));
    }
    Some(obj)
}

fn map_chart_type(raw: u32) -> (ChartKind, Option<&'static str>) {
    match raw {
        1 => (ChartKind::Column, None),
        2 => (ChartKind::Bar, None),
        3 => (ChartKind::Line, None),
        4 => (ChartKind::Area, None),
        5 => (ChartKind::Pie, None),
        6 => (ChartKind::StackedColumn, None),
        7 => (ChartKind::StackedBar, None),
        8 => (ChartKind::StackedArea, None),
        9 => (ChartKind::Scatter, None),
        10 => (ChartKind::Mixed, None),
        11 => (ChartKind::TwoAxis, None),
        22 => (ChartKind::Bubble, None),
        25 => (ChartKind::Donut, None),
        // 3D-диаграммы → ближайшие 2D.
        12 => (ChartKind::Column, Some("3D-диаграмма перенесена как плоская (2D)")),
        13 => (ChartKind::Bar, Some("3D-диаграмма перенесена как плоская (2D)")),
        14 => (ChartKind::Line, Some("3D-диаграмма перенесена как плоская (2D)")),
        15 => (ChartKind::Area, Some("3D-диаграмма перенесена как плоская (2D)")),
        16 => (ChartKind::Pie, Some("3D-диаграмма перенесена как плоская (2D)")),
        17 => (ChartKind::StackedColumn, Some("3D-диаграмма перенесена как плоская (2D)")),
        18 => (ChartKind::StackedBar, Some("3D-диаграмма перенесена как плоская (2D)")),
        19 => (ChartKind::StackedArea, Some("3D-диаграмма перенесена как плоская (2D)")),
        26 => (ChartKind::Donut, Some("3D-диаграмма перенесена как плоская (2D)")),
        // Интерактивные (multi-data).
        20 => (ChartKind::Column, Some("интерактивная диаграмма перенесена как обычная 2D")),
        21 => (ChartKind::Bar, Some("интерактивная диаграмма перенесена как обычная 2D")),
        23 => (ChartKind::Scatter, Some("интерактивная диаграмма перенесена как обычная 2D")),
        24 => (ChartKind::Bubble, Some("интерактивная диаграмма перенесена как обычная 2D")),
        // Лепестковая (radar).
        27 => (ChartKind::Line, Some("лепестковая диаграмма перенесена как линейная")),
        _ => (ChartKind::Column, Some("неизвестный вид диаграммы перенесён как столбчатая")),
    }
}

fn parse_chart_grid(
    imp: &mut Importer<'_>,
    grid: &ProtoMsg,
    kind: ChartKind,
    direction: u32,
    scatter_format: u32,
) -> Option<(Vec<String>, Vec<ChartSeries>)> {
    let row_names: Vec<String> = grid
        .repeated_str(1)
        .into_iter()
        .take(MAX_CHART_ROWS)
        .map(str::to_string)
        .collect();
    let col_names: Vec<String> = grid
        .repeated_str(2)
        .into_iter()
        .take(MAX_CHART_COLS)
        .map(str::to_string)
        .collect();

    let mut rows: Vec<Vec<Option<f64>>> = Vec::new();
    for gr in grid.repeated_msg(3).into_iter().take(MAX_CHART_ROWS) {
        let vals: Vec<Option<f64>> = gr
            .repeated_msg(1)
            .into_iter()
            .take(MAX_CHART_COLS)
            .map(|gv| {
                gv.f64(1)
                    .or_else(|| gv.f64(3))
                    .or_else(|| gv.f64(4))
                    .or_else(|| gv.f64(2))
                    .filter(|v| v.is_finite())
            })
            .collect();
        if !imp.claim_chart_points(vals.len().max(1)) {
            return None;
        }
        rows.push(vals);
    }

    let n_rows = rows.len().max(row_names.len());
    let n_cols = rows
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(col_names.len());

    // Точечная (Scatter) и пузырьковая (Bubble).
    if kind.xy() {
        return Some(parse_xy_grid(&row_names, &col_names, &rows, kind, direction, scatter_format));
    }

    // Круговая и кольцевая: всегда одна серия с долями по категориям.
    // В Keynote у круговой каждая доля может лежать в столбцах при `direction == 2` (1 строка × N столбцов)
    // или в строках при `direction == 1` (N строк × 1 столбец) — выбираем ось, где реально лежат доли.
    if kind.round() {
        let slices_in_rows = if n_rows == 1 && n_cols > 1 {
            false
        } else if n_cols == 1 && n_rows > 1 {
            true
        } else {
            direction == 2
        };
        if slices_in_rows {
            let cats = (0..n_rows)
                .map(|r| row_names.get(r).cloned().unwrap_or_default())
                .collect();
            let values = (0..n_rows)
                .map(|r| rows.get(r).and_then(|row| row.first()).copied().flatten())
                .collect();
            let name = col_names.first().cloned().unwrap_or_else(|| "Серия 1".into());
            return Some((cats, vec![ChartSeries { name, values, ..Default::default() }]));
        } else {
            let cats = (0..n_cols)
                .map(|c| col_names.get(c).cloned().unwrap_or_default())
                .collect();
            let values = (0..n_cols)
                .map(|c| rows.first().and_then(|row| row.get(c)).copied().flatten())
                .collect();
            let name = row_names.first().cloned().unwrap_or_else(|| "Серия 1".into());
            return Some((cats, vec![ChartSeries { name, values, ..Default::default() }]));
        }
    }

    if direction == 2 {
        // Серии в столбцах (`series_direction_by_column`): строки — категории, столбцы — серии.
        let cats = (0..n_rows)
            .map(|r| row_names.get(r).cloned().unwrap_or_default())
            .collect();
        let series = (0..n_cols.min(MAX_CHART_SERIES))
            .map(|c| {
                let name = col_names
                    .get(c)
                    .cloned()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("Серия {}", c + 1));
                let values = (0..n_rows)
                    .map(|r| rows.get(r).and_then(|row| row.get(c)).copied().flatten())
                    .collect();
                ChartSeries { name, values, ..Default::default() }
            })
            .collect();
        Some((cats, series))
    } else {
        // Серии в строках (`series_direction_by_row`): столбцы — категории, строки — серии.
        let cats = (0..n_cols)
            .map(|c| col_names.get(c).cloned().unwrap_or_default())
            .collect();
        let series = (0..n_rows.min(MAX_CHART_SERIES))
            .map(|r| {
                let name = row_names
                    .get(r)
                    .cloned()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("Серия {}", r + 1));
                let values = (0..n_cols)
                    .map(|c| rows.get(r).and_then(|row| row.get(c)).copied().flatten())
                    .collect();
                ChartSeries { name, values, ..Default::default() }
            })
            .collect();
        Some((cats, series))
    }
}

fn parse_xy_grid(
    row_names: &[String],
    col_names: &[String],
    rows: &[Vec<Option<f64>>],
    kind: ChartKind,
    direction: u32,
    scatter_format: u32,
) -> (Vec<String>, Vec<ChartSeries>) {
    // Преобразуем в список колонок-векторов (либо строк, если direction == 1).
    let (tracks, track_names, pt_names): (Vec<Vec<Option<f64>>>, Vec<String>, Vec<String>) =
        if direction == 1 {
            let n_cols = rows.iter().map(Vec::len).max().unwrap_or(0).max(col_names.len());
            let tr = rows.to_vec();
            let pn = (0..n_cols)
                .map(|c| col_names.get(c).cloned().unwrap_or_default())
                .collect();
            (tr, row_names.to_vec(), pn)
        } else {
            let n_rows = rows.len().max(row_names.len());
            let n_cols = rows.iter().map(Vec::len).max().unwrap_or(0).max(col_names.len());
            let tr = (0..n_cols)
                .map(|c| {
                    (0..n_rows)
                        .map(|r| rows.get(r).and_then(|row| row.get(c)).copied().flatten())
                        .collect()
                })
                .collect();
            let pn = (0..n_rows)
                .map(|r| row_names.get(r).cloned().unwrap_or_default())
                .collect();
            (tr, col_names.to_vec(), pn)
        };

    let mut series = Vec::new();
    if kind.bubbles() {
        // Тройки: (X, Y, Size) на каждую серию (или shared X если scatter_format == 1).
        if scatter_format == 1 && tracks.len() >= 3 {
            let shared_x = tracks[0].clone();
            let mut idx = 1;
            while idx + 1 < tracks.len() && series.len() < MAX_CHART_SERIES {
                let name = track_names
                    .get(idx)
                    .cloned()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("Серия {}", series.len() + 1));
                series.push(ChartSeries {
                    name,
                    x: shared_x.clone(),
                    values: tracks[idx].clone(),
                    sizes: tracks[idx + 1].clone(),
                    ..Default::default()
                });
                idx += 2;
            }
        } else {
            let mut idx = 0;
            while idx + 2 < tracks.len() && series.len() < MAX_CHART_SERIES {
                let name = track_names
                    .get(idx + 1)
                    .cloned()
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("Серия {}", series.len() + 1));
                series.push(ChartSeries {
                    name,
                    x: tracks[idx].clone(),
                    values: tracks[idx + 1].clone(),
                    sizes: tracks[idx + 2].clone(),
                    ..Default::default()
                });
                idx += 3;
            }
        }
    } else if scatter_format == 1 && tracks.len() >= 2 {
        // Shared X в первом треке, остальные — Y серий.
        let shared_x = tracks[0].clone();
        for (i, y) in tracks.iter().enumerate().skip(1).take(MAX_CHART_SERIES) {
            let name = track_names
                .get(i)
                .cloned()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("Серия {}", series.len() + 1));
            series.push(ChartSeries { name, x: shared_x.clone(), values: y.clone(), ..Default::default() });
        }
    } else {
        // Отдельные пары (X, Y) на каждую серию.
        let mut idx = 0;
        while idx + 1 < tracks.len() && series.len() < MAX_CHART_SERIES {
            let name = track_names
                .get(idx + 1)
                .cloned()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("Серия {}", series.len() + 1));
            series.push(ChartSeries {
                name,
                x: tracks[idx].clone(),
                values: tracks[idx + 1].clone(),
                ..Default::default()
            });
            idx += 2;
        }
    }
    (pt_names, series)
}

fn parse_sparse_ref_array(msg: &ProtoMsg) -> HashMap<u32, u64> {
    let mut map = HashMap::new();
    for entry in msg.repeated_msg(2).into_iter().take(MAX_CHART_SERIES * 2) {
        if let (Some(idx), Some(oid)) = (entry.u32(1), entry.ref_id(2)) {
            map.insert(idx, oid);
        }
    }
    map
}

fn resolve_series_color(imp: &mut Importer<'_>, style_id: u64, kind: ChartKind) -> Option<Color> {
    let fill_fields: &[u32] = match kind {
        ChartKind::Bar | ChartKind::StackedBar => &[12, 13, 14, 7],
        ChartKind::Area | ChartKind::StackedArea => &[11, 15, 14, 6],
        ChartKind::Pie | ChartKind::Donut => &[17, 14, 10],
        ChartKind::Mixed | ChartKind::TwoAxis => &[16, 13, 15, 11, 14],
        _ => &[13, 12, 11, 17, 16, 15, 14, 8],
    };
    let stroke_fields: &[u32] = &[49, 51, 52, 48, 47, 46, 45, 50, 53];

    let mut color: Option<Color> = None;
    let chain = style_chain(imp.archive, style_id);
    for obj in chain {
        let Some(ext) = obj.msg.msg(10000) else { continue };
        let try_fills = |ext: &ProtoMsg, imp: &mut Importer<'_>| -> Option<Color> {
            for &f in fill_fields {
                if let Some(fm) = ext.msg(f) {
                    if let Some(c) = fill_representative_color(&parse_fill(&fm, |did| imp.media_from_data_id(did))) {
                        return Some(c);
                    }
                }
            }
            None
        };
        let try_strokes = |ext: &ProtoMsg| -> Option<Color> {
            for &f in stroke_fields {
                if let Some(st) = ext.msg(f).and_then(|s| parse_stroke(&s)) {
                    return Some(st.color);
                }
            }
            None
        };
        let found = if matches!(kind, ChartKind::Line | ChartKind::Scatter) {
            try_strokes(&ext).or_else(|| try_fills(&ext, imp))
        } else {
            try_fills(&ext, imp).or_else(|| try_strokes(&ext))
        };
        if found.is_some() {
            color = found;
        }
    }
    color
}

fn fill_representative_color(fill: &Fill) -> Option<Color> {
    match fill {
        Fill::Solid { color } => Some(*color),
        Fill::LinearGradient { stops, .. } | Fill::RadialGradient { stops } => {
            stops.first().map(|s| s.color)
        }
        _ => None,
    }
}

fn apply_chart_style(imp: &mut Importer<'_>, style_id: u64, look: &mut ChartLook) {
    let chain = style_chain(imp.archive, style_id);
    for obj in chain {
        let Some(ext) = obj.msg.msg(10000) else { continue };
        if let Some(bg) = ext.msg(8) {
            look.background = fill_representative_color(&parse_fill(&bg, |did| imp.media_from_data_id(did)));
        }
        if let Some(st) = ext.msg(9) {
            look.stroke = parse_stroke(&st);
        }
        if let Some(b) = ext.bool(18) {
            look.border = b;
        }
        if let Some(gap) = ext.f32(16).filter(|v| v.is_finite()) {
            // В Keynote interbargap/intersetgap заданы в процентах ширины столбца (например 25.0 → 0.25).
            look.bar_gap = ((gap as f64) / 100.0).clamp(0.0, 2.0);
        }
        if let Some(gap) = ext.f32(17).filter(|v| v.is_finite()) {
            look.set_gap = ((gap as f64) / 100.0).clamp(0.0, 2.0);
        }
        if let Some(r) = ext.f32(122).filter(|v| v.is_finite()) {
            look.corner_radius = (r as f64).clamp(0.0, 1.0);
        }
        if let Some(o) = ext.bool(123) {
            look.outer_corners_only = o;
        }
    }
}

fn apply_chart_non_style(
    imp: &Importer<'_>,
    style_id: u64,
    legend: &mut bool,
    title: &mut Option<String>,
    mut pie: Option<&mut PieSegments>,
) {
    let mut show_title = false;
    let mut raw_title: Option<String> = None;
    for obj in style_chain(imp.archive, style_id) {
        let Some(ext) = obj.msg.msg(10000) else { continue };
        if let Some(v) = ext.bool(20) {
            *legend = v;
        }
        if let Some(v) = ext.bool(21) {
            show_title = v;
        }
        if let Some(t) = ext.str(23) {
            raw_title = Some(t.to_string());
        }
        if let Some(p) = pie.as_deref_mut() {
            if let Some(ang) = ext.f32(19).filter(|v| v.is_finite()) {
                p.rotation = (ang as f64).to_degrees().rem_euclid(360.0);
            }
            if let Some(ct) = ext.i32(111).or_else(|| ext.i32(119)) {
                p.leader.kind = if ct == 1 { LeaderKind::Angled } else { LeaderKind::Straight };
            }
        }
    }
    if show_title {
        *title = raw_title;
    }
}

/// Прочитать из `TSCH.ChartSeriesStyleArchive` размер символа данных, толщину линии серии,
/// стиль линии тренда (`defaulttrendlinestroke`, f86) и стиль линий выноски круговой.
fn apply_series_style(
    imp: &Importer<'_>,
    style_id: u64,
    kind: ChartKind,
    series: &mut ChartSeries,
    mut pie: Option<&mut PieSegments>,
    pie_outside_pstyle_idx: &mut Option<usize>,
    pie_inside_pstyle_idx: &mut Option<usize>,
) {
    let sym_size_field = match kind {
        ChartKind::Line => 71,
        ChartKind::Area | ChartKind::StackedArea => 70,
        ChartKind::Scatter => 74,
        ChartKind::Mixed | ChartKind::TwoAxis => 73,
        _ => 71,
    };
    let line_stroke_field = match kind {
        ChartKind::Line => Some(48),
        ChartKind::Mixed | ChartKind::TwoAxis => Some(51),
        ChartKind::Scatter => Some(53),
        ChartKind::Area | ChartKind::StackedArea => Some(45),
        _ => None,
    };
    for obj in style_chain(imp.archive, style_id) {
        let Some(ext) = obj.msg.msg(10000) else { continue };
        if kind.round() {
            // Индекс стиля абзаца подписей долей: снаружи (29/153/27) и внутри (23/152/20).
            let out_idx = if kind == ChartKind::Donut {
                ext.i32(153).or_else(|| ext.i32(27))
            } else {
                ext.i32(29).or_else(|| ext.i32(27))
            };
            if let Some(i) = out_idx.filter(|&i| i >= 0) {
                *pie_outside_pstyle_idx = Some(i as usize);
            }
            let in_idx = if kind == ChartKind::Donut {
                ext.i32(152).or_else(|| ext.i32(20))
            } else {
                ext.i32(23).or_else(|| ext.i32(20))
            };
            if let Some(i) = in_idx.filter(|&i| i >= 0) {
                *pie_inside_pstyle_idx = Some(i as usize);
            }
        }
        if let Some(sz) = ext
            .f32(sym_size_field)
            .or_else(|| ext.f32(72))
            .filter(|v| v.is_finite() && *v > 0.0)
        {
            series.symbol_size = Some((sz as f64).clamp(2.0, 48.0));
        }
        if let Some(lsf) = line_stroke_field {
            if let Some(st) = ext.msg(lsf).and_then(|s| parse_stroke(&s)) {
                if st.width.is_finite() && st.width > 0.0 {
                    series.line_width = Some(st.width.clamp(0.25, 24.0));
                }
            }
        }
        // Линия тренда: `defaulttrendlinestroke` (поле 86).
        if let Some(st) = ext.msg(86).and_then(|s| parse_stroke(&s)) {
            series.trend_options.color = Some(st.color);
            if st.width.is_finite() && st.width > 0.0 {
                series.trend_options.width = Some(st.width.clamp(0.25, 24.0));
            }
        }
        if let Some(p) = pie.as_deref_mut() {
            if let Some(st) = ext.msg(128).and_then(|s| parse_stroke(&s)) {
                p.leader.stroke = st;
            }
            if let Some(m) = ext.msg(129) {
                p.leader.start = parse_line_end(&m);
            }
            if let Some(m) = ext.msg(130) {
                p.leader.end = parse_line_end(&m);
            }
        }
    }
}

fn map_symbol_type(v: i32) -> DataSymbol {
    match v {
        0 => DataSymbol::None,
        1 => DataSymbol::Circle,
        2 => DataSymbol::Triangle,
        3 => DataSymbol::TriangleDown,
        4 => DataSymbol::Square,
        5 => DataSymbol::Diamond,
        6 => DataSymbol::Cross,
        7 => DataSymbol::Plus,
        _ => DataSymbol::Circle,
    }
}

fn map_trend_type(v: i32) -> Option<TrendLine> {
    // В Keynote 14.5 `trendlinetype` (f62) нумеруется с 1 (0 = выключено, 1 = Линейная).
    match v {
        1 => Some(TrendLine::Linear),
        2 => Some(TrendLine::Logarithmic),
        3 => Some(TrendLine::Polynomial),
        4 => Some(TrendLine::Power),
        5 => Some(TrendLine::Exponential),
        6 => Some(TrendLine::MovingAverage),
        _ => None,
    }
}

fn map_error_bars(v: i32) -> Option<ErrorBars> {
    // В Keynote 14.5 `defaulterrorbarsetting` (f10/f11) задаёт направление (1 = Both, 2 = Positive, 3 = Negative).
    match v {
        1 => Some(ErrorBars::Both),
        2 => Some(ErrorBars::Positive),
        3 => Some(ErrorBars::Negative),
        _ => None,
    }
}

fn parse_chart_number_format(fmt: &ProtoMsg) -> (NumberFormat, LabelNumber) {
    let nf = match fmt.u32(1).unwrap_or(256) {
        257 => NumberFormat::Currency,
        258 => NumberFormat::Percent,
        259 => NumberFormat::Scientific,
        262 => NumberFormat::Fraction,
        _ => NumberFormat::Number,
    };
    let decimals = fmt.u32(2).filter(|&d| d < 250).map(|d| d.min(10) as u8);
    let thousands = fmt.bool(5).unwrap_or(false);
    let negative_parens = matches!(fmt.u32(4), Some(2 | 3));
    (
        nf,
        LabelNumber {
            decimals,
            thousands,
            negative_parens,
            prefix: String::new(),
            suffix: String::new(),
            ..LabelNumber::default()
        },
    )
}

fn apply_series_non_style(
    imp: &Importer<'_>,
    style_id: u64,
    kind: ChartKind,
    series_idx: usize,
    series: &mut ChartSeries,
    mut pie: Option<&mut PieSegments>,
    look: &mut ChartLook,
) {
    let mut show_symbol: Option<bool> = None;
    let mut symbol_type: Option<i32> = None;
    let mut scatter_show_line: Option<bool> = None;
    let mut raw_line_type: Option<i32> = None;

    let mut show_trend: Option<bool> = None;
    let mut trend_type: Option<i32> = None;
    let mut trend_show_label: Option<bool> = None;
    let mut trend_label: Option<String> = None;

    let mut show_err_y: Option<bool> = None;
    let mut err_type_y: Option<i32> = None;
    let mut err_setting_y: Option<i32> = None;
    let mut err_fixed_y: Option<f64> = None;
    let mut err_pct_y: Option<f64> = None;
    let mut err_std_y: Option<f64> = None;

    let mut show_err_x: Option<bool> = None;
    let mut err_type_x: Option<i32> = None;
    let mut err_setting_x: Option<i32> = None;
    let mut err_fixed_x: Option<f64> = None;
    let mut err_pct_x: Option<f64> = None;
    let mut err_std_x: Option<f64> = None;

    for obj in style_chain(imp.archive, style_id) {
        let Some(ext) = obj.msg.msg(10000) else { continue };
        // Тип серии в смешанной / двухосной диаграмме (поле 26).
        if matches!(kind, ChartKind::Mixed | ChartKind::TwoAxis) {
            if let Some(st) = ext.u32(26) {
                series.kind = match st {
                    1 => Some(SeriesKind::Area),
                    2 => Some(SeriesKind::Line),
                    3 => Some(SeriesKind::Column),
                    _ => series.kind,
                };
            }
            if kind == ChartKind::TwoAxis {
                series.axis = Some(if series_idx == 0 { SeriesAxis::Primary } else { SeriesAxis::Secondary });
            }
        }
        // Метки значений для 2D-диаграмм.
        let show_vals = ext
            .bool(39)
            .or_else(|| ext.bool(41))
            .or_else(|| ext.bool(42))
            .or_else(|| ext.bool(38))
            .or_else(|| ext.bool(43))
            .or_else(|| ext.bool(45))
            .or_else(|| ext.bool(40));
        if let Some(show) = show_vals {
            series.labels = show.then_some(ValueLabelPosition::KEYNOTE);
        }
        // Формат чисел меток значений серии (`defaultnumberformat`, поле 98).
        if let Some(fmt) = ext.msg(98) {
            let (nf, ln) = parse_chart_number_format(&fmt);
            series.label_format = nf;
            series.label_number = ln;
        }
        // Показ имён серий (рассеивание / пузырьковая).
        if let Some(v) = ext.bool(67).or_else(|| ext.bool(65)) {
            series.name_labels = v;
        }
        // Символы данных (линейная, с областями, смешанная, рассеивание).
        let ss = match kind {
            ChartKind::Line => ext.bool(33),
            ChartKind::Area | ChartKind::StackedArea => ext.bool(32),
            ChartKind::Scatter => ext.bool(36),
            ChartKind::Mixed | ChartKind::TwoAxis => ext.bool(35).or_else(|| ext.bool(34)),
            _ => None,
        };
        if let Some(v) = ss {
            show_symbol = Some(v);
        }
        let st = match kind {
            ChartKind::Line => ext.i32(48),
            ChartKind::Area | ChartKind::StackedArea => ext.i32(47),
            ChartKind::Scatter => ext.i32(51),
            ChartKind::Mixed | ChartKind::TwoAxis => ext.i32(50).or_else(|| ext.i32(49)),
            _ => None,
        };
        if let Some(v) = st {
            symbol_type = Some(v);
        }
        // Соединительные линии (прямая / кривая).
        if let Some(v) = ext.bool(29) {
            scatter_show_line = Some(v);
        }
        let lt = match kind {
            ChartKind::Line => ext.i32(18),
            ChartKind::Scatter => ext.i32(20),
            ChartKind::Bubble => ext.i32(17),
            ChartKind::Mixed | ChartKind::TwoAxis => ext.i32(19),
            _ => None,
        };
        if let Some(v) = lt {
            raw_line_type = Some(v);
        }
        // Линия тренда (поля 37, 54–56, 59–62).
        if let Some(v) = ext.bool(37) {
            show_trend = Some(v);
        }
        if let Some(v) = ext.i32(62) {
            trend_type = Some(v);
        }
        if let Some(ord) = ext.i32(55) {
            series.trend_options.order = ord.clamp(2, 6) as u8;
        }
        if let Some(per) = ext.i32(56) {
            series.trend_options.period = per.clamp(2, 10) as u8;
        }
        if let Some(v) = ext.bool(59) {
            series.trend_options.equation = v;
        }
        if let Some(v) = ext.bool(61) {
            series.trend_options.r_squared = v;
        }
        if let Some(v) = ext.bool(60) {
            trend_show_label = Some(v);
        }
        if let Some(s) = ext.str(54) {
            trend_label = Some(s.to_string());
        }
        // Планки погрешностей Y (поля 6, 8, 10, 12, 14, 27) и X (поля 7, 9, 11, 13, 15, 28).
        if let Some(v) = ext.bool(27) {
            show_err_y = Some(v);
        }
        if let Some(v) = ext.i32(14) {
            err_type_y = Some(v);
        }
        if let Some(v) = ext.i32(10) {
            err_setting_y = Some(v);
        }
        if let Some(v) = ext.f32(6).filter(|v| v.is_finite()) {
            err_fixed_y = Some(v as f64);
        }
        if let Some(v) = ext.f32(8).filter(|v| v.is_finite()) {
            err_pct_y = Some(v as f64);
        }
        if let Some(v) = ext.f32(12).filter(|v| v.is_finite()) {
            err_std_y = Some(v as f64);
        }
        if let Some(v) = ext.bool(28) {
            show_err_x = Some(v);
        }
        if let Some(v) = ext.i32(15) {
            err_type_x = Some(v);
        }
        if let Some(v) = ext.i32(11) {
            err_setting_x = Some(v);
        }
        if let Some(v) = ext.f32(7).filter(|v| v.is_finite()) {
            err_fixed_x = Some(v as f64);
        }
        if let Some(v) = ext.f32(9).filter(|v| v.is_finite()) {
            err_pct_x = Some(v as f64);
        }
        if let Some(v) = ext.f32(13).filter(|v| v.is_finite()) {
            err_std_x = Some(v as f64);
        }
        // Настройки пузырьковой диаграммы.
        if kind == ChartKind::Bubble {
            if let Some(v) = ext.bool(30) {
                look.negative_bubbles = v;
            }
            if let Some(d) = ext.i32(46) {
                look.bubble_size = if d == 1 { BubbleSize::Diameter } else { BubbleSize::Area };
            }
        }
        // Настройки долей круговой / кольцевой диаграммы.
        if let Some(p) = pie.as_deref_mut() {
            if let Some(v) = ext.bool(31) {
                p.names = v;
            }
            if let Some(v) = ext.bool(44) {
                p.values = v;
            }
            if let Some(en) = ext.i32(102).or_else(|| ext.i32(110)) {
                p.leader.show = en != 0;
            }
            if let Some(fmt) = ext.msg(99) {
                let (nf, ln) = parse_chart_number_format(&fmt);
                p.format = nf;
                p.number = ln;
            }
            // В Keynote 14.5 поле 147 (`pielabelexplosion`) хранится в процентах (напр. 85.37),
            // а старое поле 16 — в долях радиуса (напр. 0.85).
            if let Some(ex) = ext.f32(147).filter(|v| v.is_finite()) {
                let pct = if ex <= 2.5 { (ex as f64) * 100.0 } else { ex as f64 };
                p.label_distance = pct.clamp(30.0, 200.0);
            } else if let Some(ex) = ext.f32(16).filter(|v| v.is_finite()) {
                let pct = if ex <= 2.5 { (ex as f64) * 100.0 } else { ex as f64 };
                p.label_distance = pct.clamp(30.0, 200.0);
            }
            if let Some(we) = ext.f32(63).filter(|v| v.is_finite()) {
                p.explode = ((we as f64) * 100.0).clamp(0.0, 100.0);
            }
        }
    }

    // Финализация символов данных.
    if show_symbol == Some(false) {
        series.symbol = Some(DataSymbol::None);
    } else if show_symbol == Some(true) {
        series.symbol = Some(symbol_type.map(map_symbol_type).unwrap_or(DataSymbol::Circle));
    } else if let Some(st) = symbol_type {
        if st > 0 {
            series.symbol = Some(map_symbol_type(st));
        }
    }

    // Финализация соединительной линии (в Keynote 14.5: 1 = Прямая, 2 = Кривая).
    if kind == ChartKind::Scatter {
        if scatter_show_line == Some(true) {
            series.connect = Some(if raw_line_type == Some(2) {
                ConnectLine::Curved
            } else {
                ConnectLine::Straight
            });
        }
    } else if let Some(lt) = raw_line_type {
        series.connect = Some(if lt == 2 { ConnectLine::Curved } else { ConnectLine::Straight });
    }

    // Финализация линии тренда. В Keynote по умолчанию линия тренда чёрная (1,5 пт),
    // если в стиле серии (`f86`) не задан другой цвет/толщина.
    if show_trend == Some(true) {
        series.trend = trend_type.and_then(map_trend_type).or(Some(TrendLine::Linear));
        if series.trend_options.color.is_none() {
            series.trend_options.color = Some(Color::rgb(0, 0, 0));
        }
        if series.trend_options.width.is_none() {
            series.trend_options.width = Some(1.5);
        }
        if trend_show_label == Some(true) {
            series.trend_options.name = trend_label.filter(|s| !s.trim().is_empty());
        }
    }

    // Финализация планок погрешностей (Y и X).
    // В Keynote 14.5: `defaulterrorbarsetting` (f10/f11) = направление (1 = ±, 2 = +, 3 = -),
    // а `defaulterrorbartype` (f14/f15) = способ расчёта (0 = Fixed, 1 = Percent, 2 = StdDev, 3 = StdError).
    let build_err_opts = |err_type: Option<i32>, fixed: Option<f64>, pct: Option<f64>, std: Option<f64>| {
        let mut opts = ErrorOptions::default();
        match err_type.unwrap_or(0) {
            0 => {
                opts.amount_from = ErrorAmount::Fixed;
                if let Some(v) = fixed {
                    opts.amount = v.abs();
                }
            }
            1 => {
                opts.amount_from = ErrorAmount::Percent;
                if let Some(v) = pct {
                    opts.amount = (v * 100.0).abs();
                }
            }
            2 => {
                opts.amount_from = ErrorAmount::StandardDeviation;
                if let Some(v) = std {
                    opts.amount = v.abs();
                }
            }
            3 => {
                opts.amount_from = ErrorAmount::StandardError;
                opts.amount = 1.0;
            }
            _ => {}
        }
        opts
    };
    if show_err_y == Some(true) {
        series.error_bars = err_setting_y.and_then(map_error_bars).or(Some(ErrorBars::Both));
        series.error_options = build_err_opts(err_type_y, err_fixed_y, err_pct_y, err_std_y);
    }
    if show_err_x == Some(true) {
        series.x_error_bars = err_setting_x.and_then(map_error_bars).or(Some(ErrorBars::Both));
        series.x_error_options = build_err_opts(err_type_x, err_fixed_x, err_pct_x, err_std_x);
    }
}

fn apply_value_axis_style(
    imp: &Importer<'_>,
    style_id: u64,
    axis: &mut ValueAxis,
    label_pstyle_idx: &mut Option<usize>,
) {
    for obj in style_chain(imp.archive, style_id) {
        let Some(ext) = obj.msg.msg(10000) else { continue };
        if let Some(idx) = ext.i32(8).or_else(|| ext.i32(7)).filter(|&i| i >= 0) {
            *label_pstyle_idx = Some(idx as usize);
        }
        if let Some(v) = ext.bool(25) {
            axis.axis_line = v;
        }
        if let Some(v) = ext.bool(28) {
            axis.gridlines = v;
        }
        if let Some(v) = ext.bool(31) {
            axis.show_min = v;
        }
        if let Some(v) = ext.bool(33) {
            axis.minor_gridlines = v;
        }
        if let Some(st) = ext.msg(17).and_then(|s| parse_stroke(&s)) {
            axis.grid.color = Some(st.color);
            axis.grid.width = st.width;
            axis.grid.style = match st.dash {
                mk_model::DashStyle::Solid => LineStyle::Solid,
                mk_model::DashStyle::RoundDot => LineStyle::RoundDash,
                _ => LineStyle::Dash,
            };
        }
    }
}

fn apply_value_axis_non_style(imp: &Importer<'_>, style_id: u64, axis: &mut ValueAxis) {
    let mut show_title = false;
    let mut raw_title: Option<String> = None;
    for obj in style_chain(imp.archive, style_id) {
        let Some(ext) = obj.msg.msg(10000) else { continue };
        if let Some(v) = ext.bool(11).or_else(|| ext.bool(10)) {
            axis.labels = v;
        }
        if let Some(v) = ext.bool(14) {
            show_title = v;
        }
        if let Some(t) = ext.str(16) {
            raw_title = Some(t.to_string());
        }
        if let Some(steps) = ext.i32(5).filter(|&n| (1..=50).contains(&n)) {
            axis.steps = Some(steps as u32);
        }
        if let Some(sc) = ext.u32(8) {
            axis.scale = if sc == 1 { AxisScale::Logarithmic } else { AxisScale::Linear };
        }
        // ChartsNSNumberDoubleArchive { number = 1 (double) }.
        if let Some(max) = ext.msg(17).and_then(|m| m.f64(1)).filter(|v| v.is_finite()) {
            axis.max = Some(max);
        }
        if let Some(min) = ext.msg(18).and_then(|m| m.f64(1)).filter(|v| v.is_finite()) {
            axis.min = Some(min);
        }
        // TSK.FormatStructArchive (поле 42 или 2): формат чисел и число знаков после запятой.
        if let Some(fmt) = ext.msg(42).or_else(|| ext.msg(2)) {
            if let Some(ft) = fmt.u32(1) {
                axis.number_format = match ft {
                    257 => NumberFormat::Currency,
                    258 => NumberFormat::Percent,
                    259 => NumberFormat::Scientific,
                    260 => NumberFormat::Fraction,
                    _ => NumberFormat::Number,
                };
            }
            // В Keynote decimal_places >= 250 означает «Авто»; 0..=15 — явное число знаков.
            if let Some(dp) = fmt.u32(2).filter(|&d| d <= 15) {
                axis.decimals = Some(dp as u8);
            }
            if let Some(ns) = fmt.u32(4) {
                axis.negative_parens = matches!(ns, 2 | 3);
            }
            if let Some(th) = fmt.bool(5) {
                axis.thousands = th;
            }
        }
    }
    // В Keynote автоматическая линейная шкала значений по умолчанию имеет 4 основных шага.
    if axis.steps.is_none() && axis.scale == AxisScale::Linear {
        axis.steps = Some(4);
    }
    if show_title {
        axis.title = raw_title.filter(|t| !t.trim().is_empty());
    }
}

fn apply_category_axis_style(
    imp: &Importer<'_>,
    style_id: u64,
    axis: &mut CategoryAxis,
    label_pstyle_idx: &mut Option<usize>,
) {
    for obj in style_chain(imp.archive, style_id) {
        let Some(ext) = obj.msg.msg(10000) else { continue };
        if label_pstyle_idx.is_none() {
            if let Some(idx) = ext.i32(6).or_else(|| ext.i32(7)).filter(|&i| i >= 0) {
                *label_pstyle_idx = Some(idx as usize);
            }
        }
        if let Some(v) = ext.bool(24) {
            axis.axis_line = v;
        }
        if let Some(v) = ext.bool(27) {
            axis.gridlines = v;
        }
        if let Some(st) = ext.msg(16).and_then(|s| parse_stroke(&s)) {
            axis.grid.color = Some(st.color);
            axis.grid.width = st.width;
        }
    }
}

fn apply_category_axis_non_style(imp: &Importer<'_>, style_id: u64, axis: &mut CategoryAxis) {
    let mut show_title = false;
    let mut raw_title: Option<String> = None;
    for obj in style_chain(imp.archive, style_id) {
        let Some(ext) = obj.msg.msg(10000) else { continue };
        if let Some(v) = ext.bool(9).or_else(|| ext.bool(10)) {
            axis.labels = v;
        }
        if let Some(v) = ext.bool(12) {
            axis.series_names = v;
        }
        if let Some(v) = ext.bool(13) {
            show_title = v;
        }
        if let Some(t) = ext.str(15) {
            raw_title = Some(t.to_string());
        }
    }
    if show_title {
        axis.title = raw_title.filter(|t| !t.trim().is_empty());
    }
}

/// Прочитать опорные линии (`TSCH.ChartReferenceLinesArchive`, расширение 10005 на `ChartArchive`)
/// для основной оси значений (`axis_type == 2`, `ordinal == 0`).
/// В живом Keynote 14.5: `f1` — список осей с `NonStyle` (`type=5031`, `item.f1`) и UUID (`item.f2`),
/// `f2` — переопределения `ReferenceLineStyleArchive` (`type=5030`) по оси (`f1 = axis_id`,
/// `f2 = SparseReferenceArrayArchive { f2: [{ f1: index, f2: ref(style_id) }] }`),
/// `f3` — базовый `ReferenceLineStyleArchive` (`type=5030`, по умолчанию чёрная 1,75 пт).
fn apply_reference_lines(imp: &Importer<'_>, ref_lines: &ProtoMsg, axis: &mut ValueAxis) {
    const MAX_REF_LINES: usize = 32;
    let default_style_id = ref_lines.ref_id(3);
    let mut style_by_index: HashMap<usize, u64> = HashMap::new();
    let mut style_by_uuid: HashMap<(u64, u64), u64> = HashMap::new();
    for sm in ref_lines.repeated_msg(2) {
        if let Some(aid) = sm.msg(1) {
            let axis_type = aid.u32(1).unwrap_or(2);
            let ordinal = aid.u32(2).unwrap_or(0);
            if axis_type != 2 || ordinal != 0 {
                continue;
            }
        }
        // Живой Keynote 14.5: `sm.f2` — `TSCH.SparseReferenceArrayArchive`, внутри `repeated f2`:
        // `entry.f1` = 0-based индекс линии в `axis_map.f2`, `entry.f2` = `TSP.Reference(style_id)`.
        for container in sm.repeated_msg(2) {
            let mut found_sparse = false;
            for entry in container.repeated_msg(2) {
                if let (Some(idx), Some(sid)) = (entry.u32(1), entry.ref_id(2)) {
                    style_by_index.insert(idx as usize, sid);
                    found_sparse = true;
                }
            }
            // Запасной разбор для формата `{ f1: ref(style_id), f2: UUID }`.
            if !found_sparse {
                if let (Some(sid), Some(u)) = (container.ref_id(1), container.msg(2)) {
                    if let (Some(lo), Some(hi)) = (u.u64(1), u.u64(2)) {
                        style_by_uuid.insert((lo, hi), sid);
                    }
                }
            }
        }
    }
    for axis_map in ref_lines.repeated_msg(1) {
        if let Some(aid) = axis_map.msg(1) {
            let axis_type = aid.u32(1).unwrap_or(2);
            let ordinal = aid.u32(2).unwrap_or(0);
            // В `TSCH.AxisType`: 1 = X (категории), 2 = Y (значения); берём основную ось значений.
            if axis_type != 2 || ordinal != 0 {
                continue;
            }
        }
        for (idx, item) in axis_map.repeated_msg(2).into_iter().enumerate() {
            if axis.reference_lines.len() >= MAX_REF_LINES {
                break;
            }
            let Some(ns_id) = item.ref_id(1) else { continue };
            let uuid = item.msg(2).and_then(|u| Some((u.u64(1)?, u.u64(2)?)));
            let style_id = style_by_index
                .get(&idx)
                .copied()
                .or_else(|| uuid.and_then(|k| style_by_uuid.get(&k).copied()))
                .or(default_style_id);
            if let Some(rl) = parse_reference_line(imp, ns_id, style_id) {
                axis.reference_lines.push(rl);
            }
        }
    }
}

/// Разобрать одну опорную линию из `TSCH.ReferenceLineNonStyleArchive` (`ext 10000`)
/// и её стиль линии из `TSCH.ReferenceLineStyleArchive` (`type=5030`, `ext 10000`, `f1 = stroke`).
/// Поля `TSCHArchives_GEN.ReferenceLineNonStyleArchive`:
/// `f1 = type`, `f2 = show_line`, `f3 = show_label`, `f4 = show_value_label`,
/// `f5 = label`, `f6 = custom_value (ChartsNSNumberDoubleArchive { f1: f64 })`.
fn parse_reference_line(
    imp: &Importer<'_>,
    non_style_id: u64,
    style_id: Option<u64>,
) -> Option<ReferenceLine> {
    let mut kind: Option<ReferenceKind> = None;
    let mut unknown_kind = false;
    let mut show_line = true;
    let mut show_name = true;
    let mut show_value = false;
    let mut label: Option<String> = None;
    let mut custom_value: f64 = 0.0;
    let mut seen_any = false;

    for obj in style_chain(imp.archive, non_style_id) {
        let Some(ext) = obj.msg.msg(10000) else { continue };
        seen_any = true;
        if let Some(t) = ext.i32(1) {
            // Сверено живым Keynote 14.5 по всем 5 видам опорных линий:
            // 1 = Минимум, 2 = Максимум, 3 = Среднее, 4 = Медиана, 5 = Пользовательский (0 и прочие — пропуск).
            match t {
                1 => {
                    kind = Some(ReferenceKind::Minimum);
                    unknown_kind = false;
                }
                2 => {
                    kind = Some(ReferenceKind::Maximum);
                    unknown_kind = false;
                }
                3 => {
                    kind = Some(ReferenceKind::Average);
                    unknown_kind = false;
                }
                4 => {
                    kind = Some(ReferenceKind::Median);
                    unknown_kind = false;
                }
                5 => {
                    kind = Some(ReferenceKind::Custom);
                    unknown_kind = false;
                }
                _ => {
                    unknown_kind = true;
                }
            }
        }
        if let Some(v) = ext.bool(2) {
            show_line = v;
        }
        if let Some(v) = ext.bool(3) {
            show_name = v;
        }
        if let Some(v) = ext.bool(4) {
            show_value = v;
        }
        if let Some(s) = ext.str(5) {
            label = Some(s.to_string());
        }
        if let Some(v) = ext.msg(6).and_then(|m| m.f64(1)).filter(|v| v.is_finite()) {
            custom_value = v;
        }
    }

    if !seen_any || !show_line || unknown_kind {
        return None;
    }
    let kind = kind?;
    let mut stroke: Option<mk_model::Stroke> = None;
    let mut shadow = false;
    if let Some(sid) = style_id {
        for obj in style_chain(imp.archive, sid) {
            if let Some(ext) = obj.msg.msg(10000) {
                if let Some(st) = ext.msg(1).and_then(|m| parse_stroke(&m)) {
                    stroke = Some(st);
                }
                if let Some(sh) = ext.msg(2) {
                    shadow = parse_shadow(&sh).is_some();
                }
            }
        }
    }
    let name = label
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| kind.label().to_string());
    Some(ReferenceLine {
        kind,
        name,
        show_name,
        show_value,
        value: if kind == ReferenceKind::Custom { custom_value } else { 0.0 },
        stroke,
        shadow,
    })
}
