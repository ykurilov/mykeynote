//! Диаграмма — объект слайда: вид, данные (категории × серии), цвета серий, легенда.
use mk_model::*;

fn sample() -> ChartObject {
    ChartObject {
        kind: ChartKind::Column,
        categories: vec!["2025".into(), "2026".into()],
        series: vec![
            ChartSeries { name: "Регион 1".into(), values: vec![Some(17.0), Some(26.0)], labels: None, ..Default::default() },
            ChartSeries { name: "Регион 2".into(), values: vec![Some(55.0), None], labels: None, ..Default::default() },
        ],
        colors: vec![Color::rgb(0x1f, 0x77, 0xb4), Color::rgb(0xff, 0x7f, 0x0e)],
        legend: true,
        look: ChartLook::default(),
        axes: Default::default(),
        data_orientation: Default::default(),
        segments: None,
    }
}

#[test]
fn chart_round_trips_and_empty_cells_stay_empty() {
    let content = ObjectContent::Chart(sample());
    let json = serde_json::to_string(&content).unwrap();
    assert!(json.contains("\"type\":\"chart\""), "{json}");
    assert!(json.contains("\"kind\":\"column\""), "{json}");
    assert!(json.contains("null"), "пустая ячейка данных: {json}");
    let back: ObjectContent = serde_json::from_str(&json).unwrap();
    assert_eq!(back, content);
}

#[test]
fn all_flat_kinds_parse() {
    for k in ["column", "bar", "line", "area", "pie", "donut", "stackedColumn", "stackedBar", "stackedArea"] {
        let kind: ChartKind = serde_json::from_str(&format!("\"{k}\"")).unwrap();
        assert_eq!(serde_json::to_string(&kind).unwrap(), format!("\"{k}\""));
    }
}

#[test]
fn chart_without_legend_and_colors_reads() {
    let json = r#"{"type":"chart","kind":"pie","categories":["А"],"series":[{"name":"С","values":[1]}]}"#;
    let ObjectContent::Chart(c) = serde_json::from_str::<ObjectContent>(json).unwrap() else { panic!() };
    assert!(!c.legend);
    assert!(c.colors.is_empty());
}

#[test]
fn chart_without_look_reads_with_keynote_defaults() {
    let json = r#"{"type":"chart","kind":"column","categories":["А"],"series":[{"name":"С","values":[1]}]}"#;
    let ObjectContent::Chart(c) = serde_json::from_str::<ObjectContent>(json).unwrap() else { panic!() };
    assert_eq!(c.look, ChartLook::default());
    assert!(!c.look.border);
    assert_eq!(c.look.font_scale, 1.0);
    assert_eq!((c.look.bar_gap, c.look.set_gap), (0.1, 0.4));
    // Вид по умолчанию не пишется в файл.
    let back = serde_json::to_string(&ObjectContent::Chart(c)).unwrap();
    assert!(!back.contains("look"), "{back}");
}

#[test]
fn chart_look_round_trips() {
    let mut c = sample();
    c.look = ChartLook {
        border: true,
        font_family: Some("Georgia".into()),
        bold: true,
        italic: true,
        font_weight: Some(500),
        font_scale: 1.25,
        corner_radius: 0.5,
        outer_corners_only: true,
        bar_gap: 0.2,
        set_gap: 0.6,
        background: Some(Color::rgb(250, 250, 200)),
        stroke: Some(Stroke { color: Color::rgb(0, 0, 0), width: 2.0, dash: DashStyle::Solid }),
        bubble_size: BubbleSize::Diameter,
        negative_bubbles: true,
    };
    c.series[0].name_labels = true;
    let json = serde_json::to_string(&ObjectContent::Chart(c.clone())).unwrap();
    let ObjectContent::Chart(back) = serde_json::from_str::<ObjectContent>(&json).unwrap() else { panic!() };
    assert_eq!(back, c);
}

#[test]
fn sample_has_keynote_months() {
    let c = ChartObject::sample(ChartKind::Column);
    assert_eq!(c.categories, ["Апрель", "Май", "Июнь", "Июль"]);
}

#[test]
fn axes_and_value_labels_default_like_keynote_and_round_trip() {
    let json = r#"{"type":"chart","kind":"column","categories":["А"],"series":[{"name":"С","values":[1]}]}"#;
    let ObjectContent::Chart(mut c) = serde_json::from_str::<ObjectContent>(json).unwrap() else { panic!() };
    assert!(c.axes.value.labels && c.axes.value.gridlines && !c.axes.value.axis_line);
    assert!(c.axes.category.labels && !c.axes.category.gridlines);
    assert_eq!(c.series[0].labels, None);
    let back = serde_json::to_string(&ObjectContent::Chart(c.clone())).unwrap();
    assert!(!back.contains("axes") && !back.contains("labels"), "{back}");

    c.axes.value = ValueAxis { title: Some("Рубли".into()), min: Some(0.0), max: Some(200.0), steps: Some(4), decimals: Some(1), thousands: true, prefix: "₽".into(), ..ValueAxis::default() };
    c.axes.category = CategoryAxis { title: Some("Месяц".into()), labels: false, gridlines: true, axis_line: false, series_names: true, ..CategoryAxis::default() };
    c.series[0].labels = Some(ValueLabelPosition::Inside);
    let json = serde_json::to_string(&ObjectContent::Chart(c.clone())).unwrap();
    let ObjectContent::Chart(back) = serde_json::from_str::<ObjectContent>(&json).unwrap() else { panic!() };
    assert_eq!(back, c);
}

#[test]
fn value_format_like_keynote() {
    let mut a = ValueAxis::default();
    assert_eq!(a.format(25.0), "25");
    assert_eq!(a.format(2.5), "2,5");
    a.decimals = Some(2);
    a.thousands = true;
    a.prefix = "$".into();
    a.suffix = " млн".into();
    assert_eq!(a.format(1234567.0), "$1\u{a0}234\u{a0}567,00 млн");
    assert_eq!(a.format(-1500.5), "$-1\u{a0}500,50 млн");
}

#[test]
fn series_in_columns_is_stored_and_old_files_read_as_rows() {
    let json = serde_json::to_string(&ObjectContent::Chart(sample())).unwrap();
    assert!(!json.contains("dataOrientation"), "по умолчанию поле не пишется: {json}");
    let back: ObjectContent = serde_json::from_str(&json).unwrap();
    let ObjectContent::Chart(c) = back else { panic!() };
    assert_eq!(c.data_orientation, ChartDataOrientation::Rows);
    let cols = ObjectContent::Chart(ChartObject { data_orientation: ChartDataOrientation::Columns, ..sample() });
    let json = serde_json::to_string(&cols).unwrap();
    assert!(json.contains("\"dataOrientation\":\"columns\""), "{json}");
    assert_eq!(serde_json::from_str::<ObjectContent>(&json).unwrap(), cols);
}

#[test]
fn value_data_types_like_keynote() {
    let mut a = ValueAxis::default();
    a.number_format = NumberFormat::Currency;
    a.thousands = true;
    assert_eq!(a.format(1234.5), "1\u{a0}234,50\u{a0}₽");
    a.number_format = NumberFormat::Percent;
    a.thousands = false;
    assert_eq!(a.format(25.0), "25\u{a0}%");
    a.number_format = NumberFormat::Fraction;
    assert_eq!(a.format(2.5), "2 1/2");
    assert_eq!(a.format(3.0), "3");
    a.number_format = NumberFormat::Scientific;
    assert_eq!(a.format(1500.0), "1,50E+3");
    a.number_format = NumberFormat::Number;
    a.negative_parens = true;
    assert_eq!(a.format(-100.0), "(100)");
}

#[test]
fn new_axis_settings_default_like_keynote_and_round_trip() {
    let v = ValueAxis::default();
    assert_eq!((v.number_format, v.negative_parens, v.label_angle, v.ticks), (NumberFormat::Number, false, LabelAngle::Horizontal, TickMarks::None));
    assert_eq!((v.grid.style, v.grid.width, v.grid.shadow), (LineStyle::Solid, 1.0, false));
    let c = CategoryAxis::default();
    assert_eq!(c.label_mode, CategoryLabels::Auto);
    let mut chart = sample();
    chart.axes.value.grid = GridLine { style: LineStyle::RoundDash, color: Some(Color::rgb(255, 0, 0)), width: 2.0, shadow: true };
    chart.axes.category.label_angle = LabelAngle::RightDiagonal;
    chart.axes.category.ticks = TickMarks::Outside;
    let back: ChartObject = serde_json::from_str(&serde_json::to_string(&chart).unwrap()).unwrap();
    assert_eq!(back, chart);
}

#[test]
fn series_trend_error_bars_and_label_format_round_trip_and_old_files_read() {
    let mut c = sample();
    c.series[0].trend = Some(TrendLine::MovingAverage);
    c.series[0].error_bars = Some(ErrorBars::Both);
    c.series[1].label_format = NumberFormat::Percent;
    let json = serde_json::to_string(&c).unwrap();
    assert_eq!(serde_json::from_str::<ChartObject>(&json).unwrap(), c);
    let plain = serde_json::to_value(&sample()).unwrap();
    assert!(plain["series"][0].get("trend").is_none() && plain["series"][0].get("labelFormat").is_none(), "умолчания не пишутся: {plain}");
}

#[test]
fn reference_lines_resolve_like_keynote_and_round_trip() {
    assert!(ValueAxis::default().reference_lines.is_empty());
    let mut c = sample();
    let plain = serde_json::to_string(&c).unwrap();
    assert!(!plain.contains("referenceLines"), "пустой список не пишется в файл");
    c.series = vec![
        ChartSeries { name: "А".into(), values: vec![Some(1.0), Some(4.0), None], ..Default::default() },
        ChartSeries { name: "Б".into(), values: vec![Some(10.0), Some(2.0)], ..Default::default() },
    ];
    let line = ReferenceLine::new(ReferenceKind::Average);
    assert_eq!((line.name.as_str(), line.show_name, line.show_value), ("Среднее", true, false));
    let at = |k| ReferenceLine::new(k).resolve(&c);
    assert_eq!(at(ReferenceKind::Average), Some(4.25));
    assert_eq!(at(ReferenceKind::Median), Some(3.0));
    assert_eq!(at(ReferenceKind::Minimum), Some(1.0));
    assert_eq!(at(ReferenceKind::Maximum), Some(10.0));
    let custom = ReferenceLine { value: 7.5, ..ReferenceLine::new(ReferenceKind::Custom) };
    assert_eq!((custom.name.as_str(), custom.resolve(&c)), ("Пользовательский", Some(7.5)));
    let names: Vec<_> = [ReferenceKind::Median, ReferenceKind::Minimum, ReferenceKind::Maximum].map(|k| ReferenceLine::new(k).name).into();
    assert_eq!(names, ["Медиана", "Минимум", "Максимум"]);
    c.axes.value.reference_lines = vec![line, custom];
    let back: ChartObject = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(back, c);
    let mut empty = c.clone();
    empty.series.clear();
    assert_eq!(ReferenceLine::new(ReferenceKind::Median).resolve(&empty), None);
}

#[test]
fn stacked_chart_scale_takes_the_largest_category_sum() {
    let mut c = sample();
    assert_eq!(c.max_value(), 55.0);
    c.kind = ChartKind::StackedColumn;
    assert!(c.kind.stacked() && !c.kind.horizontal() && c.kind.bars());
    assert_eq!(c.max_value(), 72.0);
    assert!(ChartKind::StackedBar.horizontal() && ChartKind::StackedArea.stacked() && !ChartKind::StackedArea.bars());
}

#[test]
fn trend_options_default_to_keynote_and_stay_out_of_the_file() {
    let o = TrendOptions::default();
    assert_eq!((o.order, o.period, o.equation, o.r_squared, o.name.clone()), (2, 2, false, false, None));
    let mut c = sample();
    c.series[0].trend = Some(TrendLine::Polynomial);
    let json = serde_json::to_string(&c).unwrap();
    assert!(!json.contains("trendOptions"), "{json}");
    c.series[0].trend_options = TrendOptions { order: 4, equation: true, ..o };
    let json = serde_json::to_string(&c).unwrap();
    assert!(json.contains("\"order\":4") && json.contains("\"equation\":true"), "{json}");
    let back: ChartObject = serde_json::from_str(&json).unwrap();
    assert_eq!(back, c);
    let partial: TrendOptions = serde_json::from_str(r#"{"rSquared":true}"#).unwrap();
    assert_eq!((partial.order, partial.r_squared), (2, true));
}

#[test]
fn error_options_default_to_keynote_fixed_ten_with_autofit() {
    let o = ErrorOptions::default();
    assert_eq!((o.amount_from, o.amount, o.autofit), (ErrorAmount::Fixed, 10.0, true));
    let mut c = sample();
    c.series[0].error_bars = Some(ErrorBars::Both);
    assert!(!serde_json::to_string(&c).unwrap().contains("errorOptions"));
    c.series[0].error_options = ErrorOptions { amount_from: ErrorAmount::Percent, amount: 5.0, autofit: false };
    let json = serde_json::to_string(&c).unwrap();
    assert!(json.contains("\"amountFrom\":\"percent\""), "{json}");
    assert_eq!(serde_json::from_str::<ChartObject>(&json).unwrap(), c);
}

#[test]
fn scatter_points_pair_x_with_values() {
    // Точечная: у каждой точки X и Y; без X точки идут по порядку с 1.
    assert!(ChartKind::Scatter.xy() && !ChartKind::Scatter.round() && !ChartKind::Scatter.bars());
    assert!(!ChartKind::Line.xy());
    let mut c = ChartObject::sample(ChartKind::Scatter);
    assert_eq!(c.series[0].x_at(0), Some(1.0));
    assert_eq!(c.series[0].x_at(3), Some(4.0));
    assert_eq!(c.max_x(), 4.0);
    c.series[0].x = vec![Some(2.5), None, Some(40.0)];
    assert_eq!(c.series[0].x_at(0), Some(2.5));
    assert_eq!(c.series[0].x_at(1), None, "пустая ячейка X — без точки");
    assert_eq!(c.max_x(), 40.0);
    // Пустой X не пишется в файл, заданный — пишется.
    let json = serde_json::to_string(&c.series[1]).unwrap();
    assert!(!json.contains("\"x\""), "{json}");
    let json = serde_json::to_string(&c.series[0]).unwrap();
    assert!(json.contains("\"x\":[2.5,null,40.0]"), "{json}");
}

#[test]
fn bubble_sizes_go_with_points() {
    // Пузырьковая: точки по X и Y, у каждой ещё размер; без размеров все пузыри одинаковые.
    assert!(ChartKind::Bubble.xy() && ChartKind::Bubble.bubbles() && !ChartKind::Scatter.bubbles());
    let mut c = ChartObject::sample(ChartKind::Bubble);
    assert_eq!(c.series[0].size_at(2), Some(1.0));
    assert_eq!(c.max_size(), 1.0);
    c.series[1].sizes = vec![Some(4.0), None];
    assert_eq!(c.series[1].size_at(0), Some(4.0));
    assert_eq!(c.series[1].size_at(1), None, "пустой размер — без пузыря");
    assert_eq!(c.max_size(), 4.0);
    let json = serde_json::to_string(&c).unwrap();
    assert!(json.contains("\"sizes\""), "{json}");
    assert!(!serde_json::to_string(&ChartObject::sample(ChartKind::Bubble)).unwrap().contains("sizes"));
}

#[test]
fn mixed_chart_gives_each_series_its_kind() {
    // Смешанная, как у Keynote: первая серия — линия, остальные — столбцы, пока не выбран свой «Тип серии».
    let mut c = ChartObject::sample(ChartKind::Mixed);
    assert!(!ChartKind::Mixed.bars() && !ChartKind::Mixed.xy() && !ChartKind::Mixed.round());
    assert_eq!(c.series_kind(0), ChartKind::Line);
    assert_eq!(c.series_kind(1), ChartKind::Column);
    c.series[0].kind = Some(SeriesKind::Area);
    assert_eq!(c.series_kind(0), ChartKind::Area);
    // У других видов серия — вид диаграммы, свой тип серии не действует.
    c.kind = ChartKind::Bar;
    assert_eq!(c.series_kind(0), ChartKind::Bar);
    assert!(serde_json::to_string(&c).unwrap().contains("\"kind\":\"area\""));
}

#[test]
fn two_axis_chart_puts_series_on_y1_or_y2() {
    // Двухосная: как смешанная, и у каждой серии своя ось; как у Keynote, первая линией на Y1, остальные столбцами на Y2.
    let mut c = ChartObject::sample(ChartKind::TwoAxis);
    assert_eq!((c.series_kind(0), c.series_kind(1)), (ChartKind::Line, ChartKind::Column));
    assert!(!c.on_secondary(0) && c.on_secondary(1));
    // Шкала Y1 — по своим сериям, Y2 — по своим.
    assert_eq!(c.max_value(), 96.0);
    assert_eq!(c.max_secondary(), 70.0);
    c.series[1].axis = Some(SeriesAxis::Primary);
    assert!(!c.on_secondary(1));
    assert_eq!(c.max_secondary(), 0.0);
    // У смешанной вторая ось не действует.
    c.kind = ChartKind::Mixed;
    c.series[1].axis = Some(SeriesAxis::Secondary);
    assert!(!c.on_secondary(1));
    assert_eq!(c.max_value(), 96.0);
}

#[test]
fn value_label_numbers_have_their_own_format_like_keynote() {
    // Замер s43: «Число» у меток — «Десятичные знаки» (Авто), вид минуса «-100», «Разделитель тысяч» включён,
    // «Префикс», «Суффикс», «Место: Сверху», «Автоподбор» включён.
    let n = LabelNumber::default();
    assert_eq!((n.decimals, n.thousands, n.negative_parens, n.autofit), (None, true, false, true));
    assert!(n.prefix.is_empty() && n.suffix.is_empty());
    assert_eq!(ValueLabelPosition::KEYNOTE, ValueLabelPosition::Inside, "«Сверху» — внутри у конца столбца");
    let mut s = ChartSeries { name: "А".into(), values: vec![Some(1.0)], ..Default::default() };
    assert_eq!(s.label_text(1234.5), "1\u{a0}234,5");
    s.label_number = LabelNumber { decimals: Some(2), thousands: false, negative_parens: true, prefix: "$".into(), suffix: " шт".into(), autofit: false };
    assert_eq!(s.label_text(-1234.5), "$(1234,50) шт");
    // В файл пишется только отличие от умолчания; старые файлы читаются с умолчанием.
    let mut c = sample();
    let plain = serde_json::to_value(&c).unwrap();
    assert!(plain["series"][0].get("labelNumber").is_none(), "{plain}");
    c.series[0].label_number = s.label_number.clone();
    c.series[0].labels = Some(ValueLabelPosition::Bottom);
    let json = serde_json::to_string(&c).unwrap();
    assert!(json.contains(r#""labels":"bottom""#), "{json}");
    assert_eq!(serde_json::from_str::<ChartObject>(&json).unwrap(), c);
}

#[test]
fn new_pie_is_like_keynote_six_months_percent_labels_square_frame() {
    // Замер s48: 6 долей Апрель…Сентябрь — 35, 29, 11, 10, 8, 7 %; «Значения» включены процентами, метки на 67 %.
    for kind in [ChartKind::Pie, ChartKind::Donut] {
        let c = ChartObject::sample(kind);
        assert_eq!(c.categories, ["Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь"]);
        assert_eq!(c.series.len(), 1);
        let total: f64 = c.series[0].values.iter().flatten().sum();
        let shares: Vec<i64> = c.series[0].values.iter().flatten().map(|v| (v / total * 100.0).round() as i64).collect();
        assert_eq!(shares, [35, 29, 11, 10, 8, 7]);
        let s = c.segments.clone().expect("у новой круговой свои «Сегменты»");
        assert!(s.values && !s.names);
        assert_eq!(s.format, NumberFormat::Percent);
        assert_eq!(s.label_distance, 67.0);
        // «Линии выноски» у новой круговой Keynote: включены, «Прямая», чёрная сплошная 0,5 пт, без концов (s48).
        let l = &s.leader;
        assert!(l.show);
        assert_eq!(l.kind, LeaderKind::Straight);
        assert_eq!((l.stroke.color, l.stroke.width, l.stroke.dash), (Color::rgb(0, 0, 0), 0.5, DashStyle::Solid));
        assert_eq!((l.start, l.end), (LineEnd::None, LineEnd::None));
        assert_eq!(kind.new_frame(), (689.0, 324.0, 542.0, 542.0));
    }
    assert!(ChartObject::sample(ChartKind::Column).segments.is_none());
    assert_eq!(ChartObject::sample(ChartKind::Column).categories.len(), 4);
}

#[test]
fn pie_labels_show_share_or_value_with_name() {
    let mut s = PieSegments::default();
    assert_eq!(s.label_lines("Апрель", 35.0, 100.0), ["35\u{a0}%"]);
    assert_eq!(s.label_lines("Май", 1.0, 3.0), ["33\u{a0}%"]);
    s.names = true;
    s.format = NumberFormat::Number;
    assert_eq!(s.label_lines("Май", 1234.0, 5000.0), ["Май", "1\u{a0}234"]);
    s.values = false;
    assert_eq!(s.label_lines("Май", 1.0, 3.0), ["Май"]);
    // Диаграмма без своих «Сегментов» (старая или из чужого файла) меток не пишет.
    let old: ChartObject = serde_json::from_value(serde_json::json!({"kind": "pie", "categories": ["А"], "series": [{"name": "1", "values": [1.0]}]})).unwrap();
    assert!(old.pie_segments().label_lines("А", 1.0, 1.0).is_empty());
}

#[test]
fn pie_segments_without_leader_field_read_with_keynote_leader_lines() {
    let s: PieSegments = serde_json::from_str(r#"{"names":true}"#).unwrap();
    assert_eq!(s.leader, PieLeaderLines::default());
    let mut t = s.clone();
    t.leader = PieLeaderLines { show: false, kind: LeaderKind::Angled, start: LineEnd::Arrow, ..PieLeaderLines::default() };
    let json = serde_json::to_string(&t).unwrap();
    assert!(json.contains(r#""leader":{"show":false,"kind":"angled""#), "{json}");
    assert_eq!(serde_json::from_str::<PieSegments>(&json).unwrap(), t);
}
