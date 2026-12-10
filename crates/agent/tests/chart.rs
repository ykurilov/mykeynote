//! Агент вставляет диаграмму (addChart) и правит её данные, вид, цвета и легенду (update).
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{BubbleSize, Frame, ReferenceKind, AxisScale, CategoryLabels, ConnectLine, DataSymbol, ErrorAmount, ErrorBars, TrendLine, ChartKind, ChartObject, Color, LabelAngle, LineStyle, NumberFormat, ObjectContent, TickMarks};
use mk_render::FontLibrary;

fn call(c: &Console, tool: &str, args: Value) -> (bool, String) {
    let out = c.call(&ToolCall::new(tool, args));
    (out.is_error, out.text())
}

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    call(&c, "new_document", json!({}));
    c
}

fn charts(c: &Console) -> Vec<ChartObject> {
    let doc = c.workspace().documents().last().unwrap().id.clone();
    c.workspace()
        .read(&doc, |s| {
            s.presentation().slides[0].objects.iter().filter_map(|o| match &o.content {
                ObjectContent::Chart(ch) => Some(ch.clone()),
                _ => None,
            }).collect()
        })
        .unwrap()
}

#[test]
fn add_chart_with_data_and_edit_it() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{
        "op": "addChart", "slide": 1, "kind": "bar", "frame": [100, 100, 800, 500], "ref": "c",
        "categories": ["Q1", "Q2"], "series": [{ "name": "Продажи", "values": [10, null] }], "colors": ["#ff0000"], "legend": true
    }] }));
    assert!(!err, "{out}");
    let ch = &charts(&c)[0];
    assert_eq!(ch.kind, ChartKind::Bar);
    assert_eq!(ch.categories, ["Q1", "Q2"]);
    assert_eq!(ch.series[0].values, [Some(10.0), None]);
    assert_eq!(ch.colors, [Color::rgb(255, 0, 0)]);
    assert!(ch.legend);

    let (_, outline) = call(&c, "read", json!({}));
    assert!(outline.contains("chart bar"), "{outline}");

    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": object_id(&c), "kind": "donut", "series": [{ "name": "А", "values": [1, 2] }, { "name": "Б", "values": [3, 4] }], "colors": "none", "legend": false }] }));
    assert!(!err, "{out}");
    let ch = &charts(&c)[0];
    assert_eq!(ch.kind, ChartKind::Donut);
    assert_eq!(ch.series.len(), 2);
    assert!(ch.colors.is_empty() && !ch.legend);
}

fn object_id(c: &Console) -> String {
    let doc = c.workspace().documents().last().unwrap().id.clone();
    c.workspace().read(&doc, |s| s.presentation().slides[0].objects.iter().find(|o| matches!(o.content, ObjectContent::Chart(_))).unwrap().id.0.clone()).unwrap()
}

#[test]
fn add_stacked_charts() {
    let c = console();
    for (name, kind) in [("stackedColumn", ChartKind::StackedColumn), ("stackedBar", ChartKind::StackedBar), ("stackedArea", ChartKind::StackedArea)] {
        let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": name }] }));
        assert!(!err, "{out}");
        assert_eq!(charts(&c).last().unwrap().kind, kind);
        let (_, outline) = call(&c, "read", json!({}));
        assert!(outline.contains(&format!("chart {name}")), "{outline}");
    }
}

#[test]
fn add_chart_without_data_takes_keynote_sample_and_rejects_bad_kind() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "column" }] }));
    assert!(!err, "{out}");
    assert_eq!(charts(&c)[0], ChartObject::sample(ChartKind::Column));
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "radar" }] }));
    assert!(err && out.contains("column"), "{out}");
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "categories": ["a"], "series": [{ "name": "s", "values": [1, 2] }] }] }));
    assert!(err && out.contains("values"), "{out}");
}

#[test]
fn add_chart_without_frame_lands_where_keynote_puts_it() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1 }] }));
    assert!(!err, "{out}");
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let (frame, size) = c.workspace().read(&doc, |s| {
        let p = s.presentation();
        let o = p.slides[0].objects.iter().find(|o| matches!(o.content, ObjectContent::Chart(_))).unwrap();
        (o.frame.clone(), p.slide_size)
    }).unwrap();
    let k = size.width / 1920.0;
    assert_eq!((frame.x, frame.y, frame.width, frame.height), ((178.0 * k).round(), (352.0 * k).round(), (1647.0 * k).round(), (456.0 * k).round()));
}

#[test]
fn add_chart_frame_depends_on_kind_like_keynote() {
    // Замер s42: у линий и областей рамка уже (1606), у полос сдвинута вправо (237, 1563).
    let c = console();
    for kind in ["line", "stackedArea", "bar"] {
        let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": kind }] }));
        assert!(!err, "{out}");
    }
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let (frames, size) = c.workspace().read(&doc, |s| {
        let p = s.presentation();
        let f: Vec<Frame> = p.slides[0].objects.iter().filter(|o| matches!(o.content, ObjectContent::Chart(_))).map(|o| o.frame.clone()).collect();
        (f, p.slide_size)
    }).unwrap();
    let k = size.width / 1920.0;
    let r = |v: f64| (v * k).round();
    let got: Vec<(f64, f64)> = frames.iter().map(|f| (f.x, f.width)).collect();
    assert_eq!(got, vec![(r(178.0), r(1606.0)), (r(178.0), r(1606.0)), (r(237.0), r(1563.0))]);
}

#[test]
fn agent_sets_axes_and_value_labels() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "ref": "c" }] }));
    assert!(!err, "{out}");
    let id = object_id(&c);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "axes": { "value": { "max": 120, "steps": 6, "suffix": " шт", "title": "Продажи" }, "category": { "gridlines": true } }, "valueLabels": ["outside", "none"] }] }));
    assert!(!err, "{out}");
    let ch = &charts(&c)[0];
    assert_eq!((ch.axes.value.max, ch.axes.value.steps, ch.axes.value.suffix.as_str(), ch.axes.value.title.as_deref()), (Some(120.0), Some(6), " шт", Some("Продажи")));
    assert!(ch.axes.category.gridlines);
    assert_eq!(ch.series[0].labels, Some(mk_model::ValueLabelPosition::Outside));
    assert_eq!(ch.series[1].labels, None);
    // null убирает «Макс.»; новые данные сохраняют подписи серий по порядку.
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "axes": { "value": { "max": null } }, "series": [{ "name": "А", "values": [1, 2, 3, 4] }] }] }));
    assert!(!err, "{out}");
    let ch = &charts(&c)[0];
    assert_eq!(ch.axes.value.max, None);
    assert_eq!(ch.series[0].labels, Some(mk_model::ValueLabelPosition::Outside));
    let (err, _) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "axes": { "value": { "min": 5, "max": 1 } } }] }));
    assert!(err);
}

#[test]
fn agent_switches_series_between_rows_and_columns_like_keynote() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "categories": ["Q1", "Q2", "Q3"], "series": [{ "name": "А", "values": [1, 2, null] }, { "name": "Б", "values": [4, 5, 6] }] }] }));
    assert!(!err, "{out}");
    let id = object_id(&c);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "seriesIn": "columns" }] }));
    assert!(!err, "{out}");
    let ch = &charts(&c)[0];
    assert_eq!(ch.data_orientation, mk_model::ChartDataOrientation::Columns);
    assert_eq!(ch.categories, ["А", "Б"]);
    assert_eq!(ch.series.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Q1", "Q2", "Q3"]);
    assert_eq!(ch.series[2].values, [None, Some(6.0)]);
    let (_, outline) = call(&c, "read", json!({}));
    assert!(outline.contains("series in columns"), "{outline}");
    // Повтор того же значения данные не трогает.
    call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "seriesIn": "columns" }] }));
    assert_eq!(charts(&c)[0].categories, ["А", "Б"]);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "seriesIn": "rows" }] }));
    assert!(!err, "{out}");
    let ch = &charts(&c)[0];
    assert_eq!((ch.data_orientation, ch.categories.clone()), (mk_model::ChartDataOrientation::Rows, vec!["Q1".to_string(), "Q2".into(), "Q3".into()]));
    let (err, _) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "seriesIn": "diagonal" }] }));
    assert!(err);
}

#[test]
fn agent_sets_minimum_label_minor_gridlines_and_series_names() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1 }] }));
    assert!(!err, "{out}");
    let id = object_id(&c);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "axes": { "value": { "showMin": false, "minorSteps": 4, "minorGridlines": true }, "category": { "seriesNames": true } } }] }));
    assert!(!err, "{out}");
    let ch = &charts(&c)[0];
    assert_eq!((ch.axes.value.show_min, ch.axes.value.minor_steps, ch.axes.value.minor_gridlines, ch.axes.category.series_names), (false, 4, true, true));
    let (err, _) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "axes": { "value": { "minorSteps": 0 } } }] }));
    assert!(err, "второстепенных делений не меньше 1");
}

#[test]
fn agent_switches_value_axis_to_logarithmic_scale() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1 }] }));
    assert!(!err, "{out}");
    let id = object_id(&c);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "axes": { "value": { "scale": "logarithmic" } } }] }));
    assert!(!err, "{out}");
    assert_eq!(charts(&c)[0].axes.value.scale, AxisScale::Logarithmic);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "axes": { "value": { "scale": "spiral" } } }] }));
    assert!(err && out.contains("linear|logarithmic"), "{out}");
}

#[test]
fn agent_sets_data_type_label_angle_gridline_look_and_ticks() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1 }] }));
    assert!(!err, "{out}");
    let id = object_id(&c);
    let axes = json!({
        "value": { "format": "currency", "negativeParens": true, "labelAngle": "leftDiagonal", "ticks": "outside",
                   "grid": { "style": "dash", "color": "#ff0000", "width": 2, "shadow": true }, "minorGrid": { "style": "roundDash" } },
        "category": { "labelAngle": "rightVertical", "ticks": "center", "labelMode": "all", "grid": { "style": "solid" } }
    });
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "axes": axes }] }));
    assert!(!err, "{out}");
    let a = &charts(&c)[0].axes;
    assert_eq!((a.value.number_format, a.value.negative_parens, a.value.label_angle, a.value.ticks), (NumberFormat::Currency, true, LabelAngle::LeftDiagonal, TickMarks::Outside));
    assert_eq!((a.value.grid.style, a.value.grid.color, a.value.grid.width, a.value.grid.shadow), (LineStyle::Dash, Some(Color::rgb(255, 0, 0)), 2.0, true));
    assert_eq!(a.value.minor_grid.style, LineStyle::RoundDash);
    assert_eq!((a.category.label_angle, a.category.ticks, a.category.label_mode), (LabelAngle::RightVertical, TickMarks::Center, CategoryLabels::All));
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "axes": { "value": { "format": "roman" } } }] }));
    assert!(err && out.contains("number|currency|percent|fraction|scientific"), "{out}");
}

#[test]
fn agent_sets_trend_lines_error_bars_and_label_format() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1 }] }));
    assert!(!err, "{out}");
    let id = object_id(&c);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "valueLabels": "outside", "valueLabelFormat": "percent", "trendLines": ["linear", "movingAverage"], "errorBars": "negative" }] }));
    assert!(!err, "{out}");
    let s = &charts(&c)[0].series;
    assert_eq!(s.iter().map(|s| s.trend).collect::<Vec<_>>(), [Some(TrendLine::Linear), Some(TrendLine::MovingAverage)]);
    assert!(s.iter().all(|s| s.error_bars == Some(ErrorBars::Negative) && s.label_format == NumberFormat::Percent));
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "trendLines": "none", "errorBars": null }] }));
    assert!(!err, "{out}");
    assert!(charts(&c)[0].series.iter().all(|s| s.trend.is_none() && s.error_bars.is_none()));
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "trendLines": "cubic" }] }));
    assert!(err && out.contains("linear|logarithmic|polynomial|power|exponential|movingAverage"), "{out}");
}

#[test]
fn agent_sets_trend_options_like_keynote() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1 }] }));
    assert!(!err, "{out}");
    let id = object_id(&c);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "trendLines": "polynomial", "trendOptions": { "name": "План", "order": 4, "period": 3, "equation": true, "rSquared": true } }] }));
    assert!(!err, "{out}");
    let o = &charts(&c)[0].series[0].trend_options;
    assert_eq!((o.name.as_deref(), o.order, o.period, o.equation, o.r_squared), (Some("План"), 4, 3, true, true));
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "trendOptions": [{ "name": null, "equation": false }, {}] }] }));
    assert!(!err, "{out}");
    let s = &charts(&c)[0].series;
    assert_eq!((s[0].trend_options.name.clone(), s[0].trend_options.equation, s[0].trend_options.order), (None, false, 4));
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "trendOptions": { "order": 9 } }] }));
    assert!(err && out.contains("order"), "{out}");
}

#[test]
fn agent_sets_error_bar_size_like_keynote() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1 }] }));
    assert!(!err, "{out}");
    let id = object_id(&c);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "errorBars": "both", "errorOptions": { "use": "percent", "amount": 5, "autofit": false } }] }));
    assert!(!err, "{out}");
    let o = &charts(&c)[0].series[1].error_options;
    assert_eq!((o.amount_from, o.amount, o.autofit), (ErrorAmount::Percent, 5.0, false));
    for (name, want) in [("fixed", ErrorAmount::Fixed), ("standardDeviation", ErrorAmount::StandardDeviation), ("standardError", ErrorAmount::StandardError)] {
        let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "errorOptions": { "use": name } }] }));
        assert!(!err, "{out}");
        assert_eq!(charts(&c)[0].series[0].error_options.amount_from, want);
    }
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "errorOptions": { "use": "range" } }] }));
    assert!(err && out.contains("standardError"), "{out}");
}

#[test]
fn agent_sets_scatter_symbols_connecting_lines_and_x_errors_like_keynote() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "scatter" }] }));
    assert!(!err, "{out}");
    let id = object_id(&c);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "symbol": ["diamond", "none"], "symbolSize": 20, "connect": "curved",
        "xErrorBars": "positive", "xErrorOptions": { "use": "percent", "amount": 5 } }] }));
    assert!(!err, "{out}");
    let s = &charts(&c)[0].series;
    assert_eq!((s[0].symbol, s[1].symbol), (Some(DataSymbol::Diamond), Some(DataSymbol::None)));
    assert_eq!((s[1].symbol_size, s[1].connect), (Some(20.0), Some(ConnectLine::Curved)));
    assert_eq!((s[0].x_error_bars, s[0].x_error_options.amount_from, s[0].x_error_options.amount), (Some(ErrorBars::Positive), ErrorAmount::Percent, 5.0));
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "symbol": null, "symbolSize": null, "connect": "none", "xErrorBars": "none" }] }));
    assert!(!err, "{out}");
    let s = &charts(&c)[0].series[0];
    assert_eq!((s.symbol, s.symbol_size, s.connect, s.x_error_bars), (None, None, None, None));
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "symbol": "star" }] }));
    assert!(err && out.contains("triangleDown"), "{out}");
}

#[test]
fn agent_sets_line_and_area_data_symbols_and_line_connection_like_keynote() {
    // «Символы данных» у линейной и площадной, «Соединит. линии» у линейной — по умолчанию «Нет» и «Прямая».
    for kind in ["line", "area"] {
        let c = console();
        let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": kind }] }));
        assert!(!err, "{out}");
        let s = &charts(&c)[0].series[0];
        assert_eq!((s.line_symbol(), s.line_connect()), (DataSymbol::None, ConnectLine::Straight), "{kind}");
        let id = object_id(&c);
        let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "symbol": "square", "symbolSize": 12, "connect": "curved" }] }));
        assert!(!err, "{out}");
        let s = &charts(&c)[0].series[0];
        assert_eq!((s.symbol, s.symbol_size, s.line_connect()), (Some(DataSymbol::Square), Some(12.0), ConnectLine::Curved), "{kind}");
    }
}

#[test]
fn agent_sets_bubble_labels_and_bubble_data_like_keynote() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "bubble" }] }));
    assert!(!err, "{out}");
    let id = object_id(&c);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "nameLabels": [true, false], "valueLabels": "center",
        "look": { "bubbleSize": "diameter", "negativeBubbles": true } }] }));
    assert!(!err, "{out}");
    let ch = &charts(&c)[0];
    assert_eq!((ch.series[0].name_labels, ch.series[1].name_labels), (true, false));
    assert_eq!((ch.look.bubble_size, ch.look.negative_bubbles), (BubbleSize::Diameter, true));
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "look": { "bubbleSize": "radius" } }] }));
    assert!(err && out.contains("area|diameter"), "{out}");
}

#[test]
fn agent_adds_reference_lines_like_keynote() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1 }] }));
    assert!(!err, "{out}");
    let id = object_id(&c);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "axes": { "value": { "referenceLines": [{ "kind": "average", "stroke": { "color": "#224488", "width": 2.5, "dash": "dash" }, "shadow": true }, { "kind": "custom", "value": 30, "name": "План", "showName": false, "showValue": true }] } } }] }));
    assert!(!err, "{out}");
    let lines = charts(&c)[0].axes.value.reference_lines.clone();
    assert_eq!(lines.iter().map(|l| (l.kind, l.name.as_str(), l.show_name, l.show_value)).collect::<Vec<_>>(), [(ReferenceKind::Average, "Среднее", true, false), (ReferenceKind::Custom, "План", false, true)]);
    assert_eq!(lines[1].value, 30.0);
    let st = lines[0].stroke.as_ref().expect("reference line stroke");
    assert_eq!(st.color, Color::rgb(0x22, 0x44, 0x88));
    assert!((st.width - 2.5).abs() < 1e-6);
    assert_eq!(st.dash, mk_model::DashStyle::Dash);
    assert!(lines[0].shadow);
    assert_eq!(lines[1].stroke, None);
    assert!(!lines[1].shadow);
    let (err, full) = call(&c, "read", json!({ "detail": "full" }));
    assert!(!err && full.contains("\"#224488\"") && full.contains("2.5") && full.contains("\"shadow\":true"), "{full}");
    // Сброс stroke через null и выключение shadow возвращают стиль по умолчанию.
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "axes": { "value": { "referenceLines": [{ "kind": "average", "stroke": null, "shadow": false }] } } }] }));
    assert!(!err, "{out}");
    assert_eq!(charts(&c)[0].axes.value.reference_lines[0].stroke, None);
    assert!(!charts(&c)[0].axes.value.reference_lines[0].shadow);
    let bad = |lines: Value| call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "axes": { "value": { "referenceLines": lines } } }] }));
    let (err, out) = bad(json!([{ "kind": "median" }, { "kind": "median" }]));
    assert!(err && out.contains("once"), "{out}");
    let (err, out) = bad(json!([{ "kind": "custom" }]));
    assert!(err && out.contains("value"), "{out}");
    let (err, out) = bad(json!([{ "kind": "mode" }]));
    assert!(err && out.contains("average|median|minimum|maximum|custom"), "{out}");
    let (err, out) = bad(json!(null));
    assert!(!err, "{out}");
    assert!(charts(&c)[0].axes.value.reference_lines.is_empty());
}

#[test]
fn add_scatter_chart_with_x_values() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "scatter", "series": [{ "name": "Рост", "x": [1.5, null, 4], "values": [10, 20, 30] }, { "name": "Вес", "values": [5, 6] }] }] }));
    assert!(!err, "{out}");
    let chart = charts(&c).last().unwrap().clone();
    assert_eq!(chart.kind, ChartKind::Scatter);
    assert_eq!(chart.series[0].x, vec![Some(1.5), None, Some(4.0)]);
    assert!(chart.series[1].x.is_empty(), "без x — точки по порядку");
    let (_, outline) = call(&c, "read", json!({}));
    assert!(outline.contains("chart scatter"), "{outline}");
    // X длиннее значений — ошибка с подсказкой.
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "scatter", "series": [{ "name": "s", "x": [1, 2, 3], "values": [1] }] }] }));
    assert!(err && out.contains("x"), "{out}");
}

#[test]
fn add_bubble_chart_with_sizes() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "bubble", "series": [{ "name": "Рынки", "x": [1, 2], "values": [10, 20], "sizes": [3, null] }] }] }));
    assert!(!err, "{out}");
    let chart = charts(&c).last().unwrap().clone();
    assert_eq!(chart.kind, ChartKind::Bubble);
    assert_eq!(chart.series[0].sizes, vec![Some(3.0), None]);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "bubble", "series": [{ "name": "s", "values": [1], "sizes": [1, 2] }] }] }));
    assert!(err && out.contains("sizes"), "{out}");
}

#[test]
fn mixed_chart_takes_series_kinds() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "mixed", "seriesKind": ["line", "area"] }] }));
    assert!(!err, "{out}");
    let chart = charts(&c).last().unwrap().clone();
    assert_eq!(chart.kind, ChartKind::Mixed);
    assert_eq!((chart.series_kind(0), chart.series_kind(1)), (ChartKind::Line, ChartKind::Area));
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "mixed", "seriesKind": "pie" }] }));
    assert!(err && out.contains("seriesKind"), "{out}");
}

#[test]
fn two_axis_chart_takes_series_axes() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "twoAxis", "seriesAxis": ["secondary", "primary"] }] }));
    assert!(!err, "{out}");
    let chart = charts(&c).last().unwrap().clone();
    assert_eq!(chart.kind, ChartKind::TwoAxis);
    assert!(chart.on_secondary(0) && !chart.on_secondary(1));
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "twoAxis", "seriesAxis": "left" }] }));
    assert!(err && out.contains("seriesAxis"), "{out}");
}

#[test]
fn agent_sets_value_label_place_and_number() {
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "ref": "c" }] }));
    assert!(!err, "{out}");
    let id = object_id(&c);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "valueLabels": ["bottom", "inside"], "valueLabelNumber": { "decimals": 1, "thousands": false, "negativeParens": true, "prefix": "$", "suffix": " шт", "autofit": false } }] }));
    assert!(!err, "{out}");
    let ch = &charts(&c)[0];
    assert_eq!(ch.series[0].labels, Some(mk_model::ValueLabelPosition::Bottom));
    let n = &ch.series[1].label_number;
    assert_eq!((n.decimals, n.thousands, n.negative_parens, n.prefix.as_str(), n.suffix.as_str(), n.autofit), (Some(1), false, true, "$", " шт", false));
    // decimals: null — снова «Авто».
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "valueLabelNumber": [{ "decimals": null }, {}] }] }));
    assert!(!err, "{out}");
    assert_eq!(charts(&c)[0].series[0].label_number.decimals, None);
    assert_eq!(charts(&c)[0].series[1].label_number.decimals, Some(1));
    let (err, _) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "valueLabelNumber": { "decimals": 11 } }] }));
    assert!(err, "больше 10 знаков нельзя");
}

#[test]
fn agent_adds_pie_like_keynote_and_sets_segments() {
    // Замер s48: новая круговая — квадрат посередине, 6 месяцев, проценты в долях.
    let c = console();
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "kind": "pie" }] }));
    assert!(!err, "{out}");
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let (frame, size) = c.workspace().read(&doc, |s| {
        let p = s.presentation();
        (p.slides[0].objects.iter().find(|o| matches!(o.content, ObjectContent::Chart(_))).unwrap().frame.clone(), p.slide_size)
    }).unwrap();
    assert_eq!(frame.width, frame.height, "квадрат: {frame:?}");
    assert!(((frame.x + frame.width / 2.0) - size.width / 2.0).abs() <= 1.0, "посередине: {frame:?}");
    let ch = &charts(&c)[0];
    assert_eq!(ch.categories.len(), 6);
    assert!(ch.segments.as_ref().is_some_and(|s| s.values && s.format == mk_model::NumberFormat::Percent));
    let id = object_id(&c);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "segments": { "names": true, "labelDistance": 40, "explode": 10, "rotation": 45, "format": "number", "number": { "suffix": " шт" } } }] }));
    assert!(!err, "{out}");
    let s = charts(&c)[0].segments.clone().unwrap();
    assert!(s.names && s.values);
    assert_eq!((s.label_distance, s.explode, s.rotation, s.format, s.number.suffix.as_str()), (40.0, 10.0, 45.0, mk_model::NumberFormat::Number, " шт"));
    // «Расстояние от центра» у Keynote 30–200 % (замер s56): 25 и 999 — ошибка, 200 — можно.
    for bad in [25, 999] {
        let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "segments": { "labelDistance": bad } }] }));
        assert!(err && out.contains("200"), "{bad}: {out}");
    }
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "segments": { "labelDistance": 200 } }] }));
    assert!(!err, "{out}");
    assert_eq!(charts(&c)[0].segments.clone().unwrap().label_distance, 200.0);
    // «Линии выноски»: вид, обводка и концы; нетронутое остаётся.
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "segments": { "leader": { "kind": "angled", "color": "#ff0000", "width": 2, "dash": "dot", "end": "arrow" } } }] }));
    assert!(!err, "{out}");
    let l = charts(&c)[0].segments.clone().unwrap().leader;
    assert!(l.show);
    assert_eq!((l.kind, l.stroke.color, l.stroke.width, l.stroke.dash, l.start, l.end), (mk_model::LeaderKind::Angled, mk_model::Color::rgb(255, 0, 0), 2.0, mk_model::DashStyle::Dot, mk_model::LineEnd::None, mk_model::LineEnd::Arrow));
    let (err, _) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "segments": { "leader": { "show": false } } }] }));
    assert!(!err);
    assert!(!charts(&c)[0].segments.clone().unwrap().leader.show);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "segments": { "leader": { "kind": "curved" } } }] }));
    assert!(err && out.contains("straight"), "{out}");
    let (err, _) = call(&c, "edit", json!({ "ops": [{ "op": "update", "object": id, "segments": null }] }));
    assert!(!err);
    assert!(charts(&c)[0].segments.is_none());
}

#[test]
fn add_chart_with_a_color_set_of_the_chart_window() {
    let c = console();
    let doc = c.workspace().documents().last().unwrap().id.clone();
    let accents: Vec<Color> = c.workspace().read(&doc, |s| s.presentation().theme.palette.chart_colors().to_vec()).unwrap();
    let opaque = |c: Color| Color::rgb(c.r, c.g, c.b);
    let (err, out) = call(&c, "edit", json!({ "ops": [
        { "op": "addChart", "slide": 1, "colorSet": 1 },
        { "op": "addChart", "slide": 1, "colorSet": 2 },
        { "op": "addChart", "slide": 1, "kind": "pie", "colorSet": 4 },
        { "op": "addChart", "slide": 1, "colorSet": 3, "colors": ["#ff0000"] }
    ] }));
    assert!(!err, "{out}");
    let ch = charts(&c);
    // Столбцы: цвет на каждую серию (у образца их две).
    assert_eq!(ch[0].colors, [opaque(accents[0]), opaque(accents[1 % accents.len()])]);
    let (light, own) = (ch[1].colors[0], ch[1].colors[1]);
    assert_eq!(own, opaque(accents[0]));
    assert!(light.r >= own.r && light.g >= own.g && light.b >= own.b && light != own, "{light:?} светлее {own:?}");
    // Круговая: цвет на каждую долю, тёплый набор Keynote.
    let warm = [0xefbd40u32, 0xf09837, 0xec612a, 0xdb3b26, 0xa62a17, 0x7d1e0f].map(|v| Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
    assert_eq!(ch[2].colors, warm[..ch[2].categories.len()]);
    assert_eq!(ch[3].colors, [Color::rgb(255, 0, 0)]);
    let (err, out) = call(&c, "edit", json!({ "ops": [{ "op": "addChart", "slide": 1, "colorSet": 7 }] }));
    assert!(err && out.contains("colorSet"), "{out}");
}
