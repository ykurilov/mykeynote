//! PPTX: диаграмма уходит родной диаграммой PowerPoint (часть ppt/charts/chartN.xml)
//! и читается обратно с видом, данными, цветами и легендой.
mod common;

use common::*;
use mk_interop::{export_pptx, import_pptx};
use mk_model::*;
use std::io::Read;

fn part(bytes: &[u8], name: &str) -> Option<String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut f = zip.by_name(name).ok()?;
    let mut out = String::new();
    f.read_to_string(&mut out).unwrap();
    Some(out)
}

fn chart(kind: ChartKind, colors: bool) -> ChartObject {
    ChartObject {
        kind,
        categories: vec!["Зима".into(), "Лето & осень".into(), "Весна".into()],
        series: vec![
            ChartSeries { name: "Север".into(), values: vec![Some(10.0), Some(2.5), None], labels: None, ..Default::default() },
            ChartSeries { name: "Юг".into(), values: vec![Some(-3.0), Some(40.0), Some(7.0)], labels: None, ..Default::default() },
        ],
        // Цвета серий; у круговой и кольцевой — цвета долей (по категориям).
        colors: match (colors, matches!(kind, ChartKind::Pie | ChartKind::Donut)) {
            (false, _) => Vec::new(),
            (true, false) => vec![Color::rgb(200, 30, 30), Color::rgb(30, 60, 200)],
            (true, true) => vec![Color::rgb(200, 30, 30), Color::rgb(30, 60, 200), Color::rgb(20, 160, 60)],
        },
        legend: kind != ChartKind::Line,
        look: ChartLook::default(),
        axes: Default::default(),
        data_orientation: Default::default(),
        segments: None,
    }
}

fn doc_with(charts: &[ChartObject]) -> Document {
    let mut doc = sample_document();
    let mut slide = Slide::new("blank".into());
    for (i, c) in charts.iter().enumerate() {
        slide.objects.push(SlideObject::new(Frame { x: 40.0 + 10.0 * i as f64, y: 60.0, width: 400.0, height: 300.0, rotation: 0.0 }, ObjectContent::Chart(c.clone())));
    }
    doc.presentation.slides.push(slide.into());
    doc
}

fn charts_of(doc: &Document) -> Vec<ChartObject> {
    let slide = doc.presentation.slides.last().unwrap();
    slide.objects.iter().filter_map(|o| match &o.content {
        ObjectContent::Chart(c) => Some(c.clone()),
        _ => None,
    }).collect()
}

const KINDS: [ChartKind; 9] = [ChartKind::Column, ChartKind::Bar, ChartKind::Line, ChartKind::Area, ChartKind::Pie, ChartKind::Donut, ChartKind::StackedColumn, ChartKind::StackedBar, ChartKind::StackedArea];

#[test]
fn six_kinds_round_trip_with_data_colors_and_legend() {
    let mut want: Vec<ChartObject> = KINDS.iter().map(|k| chart(*k, true)).collect();
    want.push(chart(ChartKind::Column, false));
    let doc = doc_with(&want);
    let (back, report) = import_pptx(&export_pptx(&doc).unwrap()).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_eq!(charts_of(&back), want);
}

#[test]
fn chart_is_native_part_with_its_relationship() {
    let doc = doc_with(&[chart(ChartKind::Column, true), chart(ChartKind::Donut, false)]);
    let bytes = export_pptx(&doc).unwrap();
    let n = doc.presentation.slides.len();
    let slide = part(&bytes, &format!("ppt/slides/slide{n}.xml")).unwrap();
    assert!(slide.contains("drawingml/2006/chart"), "graphicFrame с диаграммой");
    let rels = part(&bytes, &format!("ppt/slides/_rels/slide{n}.xml.rels")).unwrap();
    assert!(rels.contains("relationships/chart") && rels.contains("../charts/chart1.xml") && rels.contains("../charts/chart2.xml"), "{rels}");
    let types = part(&bytes, "[Content_Types].xml").unwrap();
    assert!(types.contains("/ppt/charts/chart1.xml") && types.contains("drawingml.chart+xml"), "{types}");
    let c1 = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert!(c1.contains("<c:barChart>") && c1.contains("<c:barDir val=\"col\"/>") && c1.contains("Лето &amp; осень"), "{c1}");
    let c2 = part(&bytes, "ppt/charts/chart2.xml").unwrap();
    assert!(c2.contains("<c:doughnutChart>"), "{c2}");
}

/// Keynote без встроенной книги с данными диаграмму из PPTX не берёт («Диаграммы неподдерживаемого типа
/// или размера были импортированы в виде изображений или удалены»): у каждой диаграммы своя книга xlsx,
/// на которую ссылается externalData, а в книге — те же ячейки, что в формулах серий.
#[test]
fn every_chart_carries_its_own_workbook_like_keynote_needs() {
    let doc = doc_with(&[chart(ChartKind::Column, true), chart(ChartKind::Donut, false)]);
    let bytes = export_pptx(&doc).unwrap();
    let types = part(&bytes, "[Content_Types].xml").unwrap();
    assert!(types.contains("Extension=\"xlsx\"") && types.contains("spreadsheetml.sheet"), "{types}");
    for i in 1..=2 {
        let c = part(&bytes, &format!("ppt/charts/chart{i}.xml")).unwrap();
        assert!(c.contains("<c:externalData r:id=\"rId1\"><c:autoUpdate val=\"0\"/></c:externalData>"), "{c}");
        let rels = part(&bytes, &format!("ppt/charts/_rels/chart{i}.xml.rels")).unwrap();
        let book = format!("../embeddings/Microsoft_Excel_Sheet{i}.xlsx");
        assert!(rels.contains("Id=\"rId1\"") && rels.contains("relationships/package") && rels.contains(&book), "{rels}");
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
        let mut xlsx = Vec::new();
        zip.by_name(&format!("ppt/embeddings/Microsoft_Excel_Sheet{i}.xlsx")).unwrap().read_to_end(&mut xlsx).unwrap();
        let workbook = part(&xlsx, "xl/workbook.xml").unwrap();
        assert!(workbook.contains("name=\"Sheet1\""), "{workbook}");
        let sheet = part(&xlsx, "xl/worksheets/sheet1.xml").unwrap();
        for cell in ["<c r=\"B1\" t=\"inlineStr\"><is><t>Север</t></is></c>", "<c r=\"C1\" t=\"inlineStr\"><is><t>Юг</t></is></c>",
            "<c r=\"A3\" t=\"inlineStr\"><is><t>Лето &amp; осень</t></is></c>", "<c r=\"B2\"><v>10</v></c>", "<c r=\"B3\"><v>2.5</v></c>",
            "<c r=\"C2\"><v>-3</v></c>", "<c r=\"C4\"><v>7</v></c>"] {
            assert!(sheet.contains(cell), "{cell} в {sheet}");
        }
        assert!(!sheet.contains("r=\"B4\""), "пустое значение — пустая ячейка: {sheet}");
        for name in ["[Content_Types].xml", "_rels/.rels", "xl/_rels/workbook.xml.rels"] {
            assert!(part(&xlsx, name).is_some(), "{name}");
        }
    }
}

#[test]
fn scatter_round_trips_x_and_y() {
    // Точечная уходит scatterChart с xVal и yVal; категорий у неё нет, X по порядку не пишется в модель.
    let mut with_x = chart(ChartKind::Scatter, true);
    with_x.series[0].x = vec![Some(1.5), Some(-2.0), None];
    let plain = chart(ChartKind::Scatter, false);
    let doc = doc_with(&[with_x.clone(), plain.clone()]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert!(xml.contains("<c:scatterChart>") && xml.contains("<c:xVal>") && xml.contains("<c:yVal>"), "{xml}");
    let (back, report) = import_pptx(&bytes).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let got = charts_of(&back);
    for (g, w) in got.iter().zip([&with_x, &plain]) {
        assert_eq!(g.kind, ChartKind::Scatter);
        assert_eq!(g.series, w.series);
        assert_eq!(g.colors, w.colors);
    }
}

#[test]
fn scatter_round_trips_symbols_and_connecting_lines() {
    // Символ точек — c:marker c:symbol и c:size; соединительная линия — линия серии, кривая — c:smooth.
    let mut c = chart(ChartKind::Scatter, true);
    c.series[0].symbol = Some(DataSymbol::Diamond);
    c.series[0].symbol_size = Some(20.0);
    c.series[0].connect = Some(ConnectLine::Curved);
    c.series[1].symbol = Some(DataSymbol::None);
    c.series[1].connect = Some(ConnectLine::Straight);
    let plain = chart(ChartKind::Scatter, true);
    let bytes = export_pptx(&doc_with(&[c.clone(), plain.clone()])).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert!(xml.contains(r#"<c:symbol val="diamond"/>"#) && xml.contains(r#"<c:size val="20"/>"#) && xml.contains(r#"<c:smooth val="1"/>"#), "{xml}");
    let (back, _) = import_pptx(&bytes).unwrap();
    let got = charts_of(&back);
    assert_eq!(got[0].series, c.series);
    assert_eq!(got[0].colors, c.colors);
    assert_eq!(got[1].series, plain.series);
}

#[test]
fn value_label_number_type_and_autofit_round_trip_exactly() {
    // «Авто» знаков без разделителя тысяч, «Тип данных» (валюта, проценты, научное) и «Автоподбор» возвращаются
    // как были; PowerPoint видит близкий формат Excel.
    let mut c = chart(ChartKind::Column, true);
    c.series[0].labels = Some(ValueLabelPosition::Inside);
    c.series[0].label_number = LabelNumber { decimals: None, thousands: false, autofit: false, ..LabelNumber::default() };
    c.series[1].labels = Some(ValueLabelPosition::Outside);
    c.series[1].label_format = NumberFormat::Percent;
    c.series[1].label_number = LabelNumber { decimals: Some(1), ..LabelNumber::default() };
    let mut money = chart(ChartKind::Line, true);
    money.series[0].labels = Some(ValueLabelPosition::Outside);
    money.series[0].label_format = NumberFormat::Currency;
    money.series[1].labels = Some(ValueLabelPosition::Outside);
    money.series[1].label_format = NumberFormat::Scientific;
    let bytes = export_pptx(&doc_with(&[c.clone(), money.clone()])).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert!(xml.contains(r##"formatCode="#,##0.0&quot; %&quot;""##), "{xml}");
    let xml2 = part(&bytes, "ppt/charts/chart2.xml").unwrap();
    assert!(xml2.contains(r##"formatCode="#,##0.00&quot; ₽&quot;""##) && xml2.contains(r#"formatCode="0.00E+00""#), "{xml2}");
    let (back, _) = import_pptx(&bytes).unwrap();
    let got = charts_of(&back);
    for (g, w) in [(&got[0], &c), (&got[1], &money)] {
        for (gs, ws) in g.series.iter().zip(&w.series) {
            assert_eq!((gs.label_format, &gs.label_number), (ws.label_format, &ws.label_number), "{}", ws.name);
        }
    }
}

#[test]
fn line_round_trips_data_symbols_and_curved_connection() {
    // У линейной символы — c:marker (по умолчанию «Нет» = c:symbol none), «Соединит. линии» «Кривая» — c:smooth.
    let mut c = chart(ChartKind::Line, true);
    c.series[0].symbol = Some(DataSymbol::Diamond);
    c.series[0].symbol_size = Some(20.0);
    c.series[0].connect = Some(ConnectLine::Curved);
    let plain = chart(ChartKind::Line, true);
    let bytes = export_pptx(&doc_with(&[c.clone(), plain.clone()])).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert!(xml.contains(r#"<c:symbol val="diamond"/>"#) && xml.contains(r#"<c:size val="20"/>"#) && xml.contains(r#"<c:smooth val="1"/>"#), "{xml}");
    assert!(xml.contains(r#"<c:symbol val="none"/>"#), "вторая серия без символов: {xml}");
    let (back, _) = import_pptx(&bytes).unwrap();
    let got = charts_of(&back);
    assert_eq!(got[0].series, c.series);
    assert_eq!(got[1].series, plain.series, "по умолчанию — без символов и прямая");
}

#[test]
fn bubble_round_trips_labels_size_mode_and_negative_bubbles() {
    // «Метки пузырьков» — c:dLbls (имя серии, размер), «Данные пузырька» — c:sizeRepresents и c:showNegBubbles.
    let mut c = chart(ChartKind::Bubble, true);
    c.series[0].name_labels = true;
    c.series[1].labels = Some(ValueLabelPosition::Center);
    c.look.bubble_size = BubbleSize::Diameter;
    c.look.negative_bubbles = true;
    let bytes = export_pptx(&doc_with(&[c.clone()])).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert!(xml.contains(r#"<c:sizeRepresents val="w"/>"#) && xml.contains(r#"<c:showNegBubbles val="1"/>"#) && xml.contains(r#"<c:showSerName val="1"/>"#), "{xml}");
    let (back, _) = import_pptx(&bytes).unwrap();
    let got = &charts_of(&back)[0];
    assert_eq!(got.series, c.series);
    assert_eq!((got.look.bubble_size, got.look.negative_bubbles), (BubbleSize::Diameter, true));
}

#[test]
fn bubble_round_trips_sizes() {
    let mut c = chart(ChartKind::Bubble, true);
    c.series[0].x = vec![Some(1.5), Some(3.0), None];
    c.series[0].sizes = vec![Some(2.0), Some(8.0), None];
    let plain = chart(ChartKind::Bubble, false);
    let doc = doc_with(&[c.clone(), plain.clone()]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert!(xml.contains("<c:bubbleChart>") && xml.contains("<c:bubbleSize>"), "{xml}");
    let (back, report) = import_pptx(&bytes).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    for (g, w) in charts_of(&back).iter().zip([&c, &plain]) {
        assert_eq!(g.kind, ChartKind::Bubble);
        assert_eq!(g.series, w.series);
        assert_eq!(g.colors, w.colors);
    }
}

#[test]
fn mixed_round_trips_series_kinds_in_order() {
    // Смешанная уходит несколькими диаграммами в одном поле: barChart, lineChart, areaChart; порядок серий — по c:order.
    let mut c = chart(ChartKind::Mixed, true);
    c.series[0].kind = Some(SeriesKind::Line);
    c.series[1].kind = Some(SeriesKind::Column);
    let mut area = chart(ChartKind::Mixed, false);
    area.series[1].kind = Some(SeriesKind::Area);
    let doc = doc_with(&[c.clone(), area.clone()]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert!(xml.contains("<c:barChart>") && xml.contains("<c:lineChart>"), "{xml}");
    let (back, report) = import_pptx(&bytes).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    for (g, w) in charts_of(&back).iter().zip([&c, &area]) {
        assert_eq!(g.kind, ChartKind::Mixed);
        let kinds = |c: &ChartObject| (0..c.series.len()).map(|s| c.series_kind(s)).collect::<Vec<_>>();
        assert_eq!(kinds(g), kinds(w));
        assert_eq!(g.series.iter().map(|s| &s.values).collect::<Vec<_>>(), w.series.iter().map(|s| &s.values).collect::<Vec<_>>());
        assert_eq!(g.colors, w.colors);
    }
}

#[test]
fn two_axis_round_trips_series_axes() {
    // Двухосная: серии Y2 — в своей диаграмме со второй парой осей (ось значений справа).
    let mut c = chart(ChartKind::TwoAxis, true);
    let mut swapped = chart(ChartKind::TwoAxis, false);
    swapped.series[0].axis = Some(SeriesAxis::Secondary);
    swapped.series[1].axis = Some(SeriesAxis::Primary);
    swapped.series[1].kind = Some(SeriesKind::Column);
    c.series[1].kind = Some(SeriesKind::Area);
    let doc = doc_with(&[c.clone(), swapped.clone()]);
    let bytes = export_pptx(&doc).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert_eq!(xml.matches("<c:valAx>").count(), 2, "{xml}");
    let (back, report) = import_pptx(&bytes).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    for (g, w) in charts_of(&back).iter().zip([&c, &swapped]) {
        assert_eq!(g.kind, ChartKind::TwoAxis);
        let look = |c: &ChartObject| (0..c.series.len()).map(|s| (c.series_kind(s), c.on_secondary(s))).collect::<Vec<_>>();
        assert_eq!(look(g), look(w));
        assert_eq!(g.series.iter().map(|s| &s.values).collect::<Vec<_>>(), w.series.iter().map(|s| &s.values).collect::<Vec<_>>());
        assert_eq!(g.colors, w.colors);
    }
}

#[test]
fn column_value_labels_round_trip_place_and_number_format() {
    // «Метки значений» столбцов — c:dLbls: c:dLblPos (Снизу inBase, По середине ctr, Сверху inEnd, Снаружи outEnd)
    // и c:numFmt из «Десятичных знаков», «Разделителя тысяч», вида минуса, префикса и суффикса.
    let mut c = chart(ChartKind::Column, true);
    c.series[0].labels = Some(ValueLabelPosition::Inside);
    c.series[0].label_number = LabelNumber { decimals: Some(2), thousands: true, negative_parens: true, prefix: "$".into(), suffix: " шт".into(), autofit: true };
    c.series[1].labels = Some(ValueLabelPosition::Bottom);
    let bytes = export_pptx(&doc_with(&[c.clone()])).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert!(xml.contains(r#"<c:dLblPos val="inEnd"/>"#) && xml.contains(r#"<c:dLblPos val="inBase"/>"#), "{xml}");
    assert!(xml.contains(r#"formatCode="&quot;$&quot;#,##0.00&quot; шт&quot;;&quot;$&quot;(#,##0.00)&quot; шт&quot;""#), "{xml}");
    let (back, _) = import_pptx(&bytes).unwrap();
    let got = &charts_of(&back)[0];
    assert_eq!(got.series[0].labels, Some(ValueLabelPosition::Inside));
    assert_eq!(got.series[0].label_number, c.series[0].label_number);
    assert_eq!(got.series[1].labels, Some(ValueLabelPosition::Bottom));
    assert_eq!(got.series[1].label_number, LabelNumber::default());
}

#[test]
fn pie_segments_round_trip_and_reach_powerpoint_labels() {
    // «Сегменты» новой круговой — проценты белыми по центру долей; свои настройки — точно обратно.
    let mut pie = ChartObject::sample(ChartKind::Pie);
    let mut donut = ChartObject::sample(ChartKind::Donut);
    let s = donut.segments.as_mut().unwrap();
    (s.names, s.format, s.label_distance, s.explode, s.rotation) = (true, NumberFormat::Number, 40.0, 12.0, 30.0);
    s.number.suffix = " шт".into();
    s.leader = PieLeaderLines { show: true, kind: LeaderKind::Angled, stroke: Stroke { color: Color::rgb(200, 30, 40), width: 2.0, dash: DashStyle::RoundDot }, start: LineEnd::OpenCircle, end: LineEnd::Arrow };
    pie.colors = Vec::new();
    let old = chart(ChartKind::Pie, true);
    let doc = doc_with(&[pie.clone(), donut.clone(), old.clone()]);
    let bytes = export_pptx(&doc).unwrap();
    let c1 = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    for tag in ["<c:showPercent val=\"1\"/>", "<c:showVal val=\"0\"/>", "<c:showCatName val=\"0\"/>", "FFFFFF", "formatCode=\"0%\""] {
        assert!(c1.contains(tag), "нет {tag} в {c1}");
    }
    assert!(c1.contains("<c:dLblPos val=\"ctr\"/>"), "{c1}");
    assert!(c1.contains("<c:showLeaderLines val=\"1\"/>"), "линии выноски PowerPoint: {c1}");
    assert!(c1.contains("<c:leaderLines><c:spPr><a:ln w=\"6350\"><a:solidFill><a:srgbClr val=\"000000\"/></a:solidFill></a:ln></c:spPr></c:leaderLines>"), "вид линий выноски: {c1}");
    let c2 = part(&bytes, "ppt/charts/chart2.xml").unwrap();
    assert!(!c2.contains("c:dLblPos"), "у кольцевой места метки в PPTX нет: {c2}");
    for tag in ["<c:showCatName val=\"1\"/>", "<c:showVal val=\"1\"/>", "<c:explosion val=\"12\"/>", "<c:firstSliceAng val=\"330\"/>"] {
        assert!(c2.contains(tag), "нет {tag} в {c2}");
    }
    let c3 = part(&bytes, "ppt/charts/chart3.xml").unwrap();
    assert!(!c3.contains("c:dLbls"), "у круговой без «Сегментов» меток нет");
    let (back, _) = import_pptx(&bytes).unwrap();
    assert_eq!(charts_of(&back), [pie, donut, old]);
}

#[test]
fn foreign_pie_labels_angle_and_explosion_are_read() {
    let mut pie = chart(ChartKind::Pie, false);
    pie.segments = Some(PieSegments { names: true, values: true, format: NumberFormat::Percent, explode: 10.0, rotation: 90.0, ..PieSegments::default() });
    let bytes = export_pptx(&doc_with(&[pie])).unwrap();
    // Чужой файл: без нашего расширения.
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    let start = xml.find("<c:extLst><c:ext uri=\"{2C6E").expect("расширение сегментов");
    let end = start + xml[start..].find("</c:extLst>").unwrap() + "</c:extLst>".len();
    let foreign = format!("{}{}", &xml[..start], &xml[end..]);
    let bytes = replace_part(&bytes, "ppt/charts/chart1.xml", &foreign);
    let (back, _) = import_pptx(&bytes).unwrap();
    let s = charts_of(&back)[0].segments.clone().unwrap();
    assert!(s.names && s.values);
    assert_eq!((s.format, s.explode, s.rotation), (NumberFormat::Percent, 10.0, 90.0));
    assert!(s.leader.show, "у PowerPoint линии выноски включены");
}

#[test]
fn foreign_pie_without_leader_lines_reads_them_off() {
    let mut pie = chart(ChartKind::Pie, false);
    pie.segments = Some(PieSegments { leader: PieLeaderLines { show: false, ..PieLeaderLines::default() }, ..PieSegments::default() });
    pie.segments.as_mut().unwrap().leader.stroke = Stroke { color: Color::rgb(200, 30, 40), width: 2.0, dash: DashStyle::Dash };
    let bytes = export_pptx(&doc_with(&[pie])).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert!(xml.contains("<c:showLeaderLines val=\"0\"/>"), "{xml}");
    let start = xml.find("<c:extLst><c:ext uri=\"{2C6E").unwrap();
    let end = start + xml[start..].find("</c:extLst>").unwrap() + "</c:extLst>".len();
    let bytes = replace_part(&bytes, "ppt/charts/chart1.xml", &format!("{}{}", &xml[..start], &xml[end..]));
    let (back, _) = import_pptx(&bytes).unwrap();
    let l = charts_of(&back)[0].segments.clone().unwrap().leader;
    assert!(!l.show);
    // Цвет, толщину и штрих PowerPoint хранит в c:leaderLines.
    assert_eq!(l.stroke, Stroke { color: Color::rgb(200, 30, 40), width: 2.0, dash: DashStyle::Dash });
}

#[test]
fn foreign_pie_leader_keeps_round_dots_and_transparency() {
    // Без нашего расширения: круглые точки (prstDash sysDot + cap rnd) и прозрачность цвета (a:alpha) — из c:leaderLines.
    let mut pie = chart(ChartKind::Pie, false);
    pie.segments = Some(PieSegments::default());
    pie.segments.as_mut().unwrap().leader.stroke = Stroke { color: Color::rgba(10, 120, 200, 128), width: 1.5, dash: DashStyle::RoundDot };
    let bytes = export_pptx(&doc_with(&[pie])).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert!(xml.contains("<a:alpha val=\"50196\"/>"), "прозрачность в PPTX: {xml}");
    let start = xml.find("<c:extLst><c:ext uri=\"{2C6E").unwrap();
    let end = start + xml[start..].find("</c:extLst>").unwrap() + "</c:extLst>".len();
    let bytes = replace_part(&bytes, "ppt/charts/chart1.xml", &format!("{}{}", &xml[..start], &xml[end..]));
    let (back, _) = import_pptx(&bytes).unwrap();
    let l = charts_of(&back)[0].segments.clone().unwrap().leader;
    assert_eq!(l.stroke, Stroke { color: Color::rgba(10, 120, 200, 128), width: 1.5, dash: DashStyle::RoundDot });
}

#[test]
fn pie_label_distance_reads_within_keynote_limits() {
    // У Keynote «Расстояние от центра» 30–200 % (замер s56): старое 400 из нашего расширения — 200, 0 — 30.
    for (written, read) in [(400.0, 200.0), (0.0, 30.0)] {
        let mut pie = ChartObject::sample(ChartKind::Pie);
        pie.segments.as_mut().unwrap().label_distance = written;
        let (back, _) = import_pptx(&export_pptx(&doc_with(&[pie])).unwrap()).unwrap();
        assert_eq!(charts_of(&back)[0].segments.clone().unwrap().label_distance, read, "{written}");
    }
}

fn replace_part(bytes: &[u8], target: &str, xml: &str) -> Vec<u8> {
    use std::io::Write;
    let mut src = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..src.len() {
        let mut f = src.by_index(i).unwrap();
        let name = f.name().unwrap_or_default().to_string();
        out.start_file(&name, zip::write::SimpleFileOptions::default()).unwrap();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf).unwrap();
        out.write_all(if name == target { xml.as_bytes() } else { &buf }).unwrap();
    }
    out.finish().unwrap().into_inner()
}

#[test]
fn theme_colors_go_to_pptx_explicitly_and_come_back_as_theme() {
    // Без явных цветов Keynote и PowerPoint красили серии своими цветами: пишем цвета нашей темы
    // в c:spPr каждой серии (у круговой — каждой доли), а обратно они читаются снова цветами темы.
    let doc = doc_with(&[chart(ChartKind::Column, false), chart(ChartKind::Pie, false), {
        let mut c = chart(ChartKind::Line, false);
        c.colors = vec![Color::rgb(200, 30, 30)];
        c
    }]);
    let theme = doc.presentation.theme.palette.chart_colors().to_vec();
    assert!(theme.len() >= 3, "в теме есть цвета диаграмм");
    // В файле — sRGB: цвета документа в P3.
    let hex = |c: Color| {
        let c = mk_render::p3_to_srgb_keep_hue(c).0;
        format!("<a:srgbClr val=\"{:02X}{:02X}{:02X}\"/>", c.r, c.g, c.b)
    };
    let bytes = export_pptx(&doc).unwrap();
    let column = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    assert!(column.contains(&hex(theme[0])) && column.contains(&hex(theme[1])), "столбцы цветами темы: {column}");
    let pie = part(&bytes, "ppt/charts/chart2.xml").unwrap();
    assert!((0..3).all(|i| pie.contains(&hex(theme[i]))), "доли цветами темы: {pie}");
    let line = part(&bytes, "ppt/charts/chart3.xml").unwrap();
    assert!(line.contains(&hex(Color::rgb(200, 30, 30))) && line.contains(&hex(theme[1])), "своя первая, вторая — темы: {line}");
    let (back, _) = import_pptx(&bytes).unwrap();
    let got = charts_of(&back);
    assert!(got[0].colors.is_empty() && got[1].colors.is_empty(), "обратно — снова цвета темы: {:?} {:?}", got[0].colors, got[1].colors);
    assert_eq!(got[2].colors, vec![Color::rgb(200, 30, 30)]);
}

fn sheet_of(bytes: &[u8], i: usize) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xlsx = Vec::new();
    zip.by_name(&format!("ppt/embeddings/Microsoft_Excel_Sheet{i}.xlsx")).unwrap().read_to_end(&mut xlsx).unwrap();
    part(&xlsx, "xl/worksheets/sheet1.xml").unwrap()
}

#[test]
fn workbook_holds_x_and_sizes_of_every_series_where_formulas_point() {
    // Точечная и пузырьковая: X первой серии — в A, у остальных и размеры пузырьков — свои столбцы за
    // значениями всех серий, и формулы c:f смотрят туда же. 26 серий — столбец Z занят значениями.
    let mut bubble = chart(ChartKind::Bubble, false);
    bubble.series = (0..26).map(|s| ChartSeries {
        name: format!("С{s}"),
        values: vec![Some(s as f64), Some(1.0)],
        x: vec![Some(100.0 + s as f64), Some(200.0)],
        sizes: vec![Some(1000.0 + s as f64), Some(7.0)],
        labels: None,
        ..Default::default()
    }).collect();
    let mut scatter = chart(ChartKind::Scatter, false);
    for (s, series) in scatter.series.iter_mut().enumerate() {
        series.x = vec![Some(10.0 * (s + 1) as f64), Some(f64::NAN), Some(5.0)];
    }
    scatter.series[0].values[1] = Some(f64::INFINITY);
    let bytes = export_pptx(&doc_with(&[bubble, scatter])).unwrap();
    // Пузырьковая: значения серий B…AA, размеры AB…BA, X серий 2…26 — BB…BZ.
    let xml = part(&bytes, "ppt/charts/chart1.xml").unwrap();
    let sheet = sheet_of(&bytes, 1);
    for (f, cell) in [("Sheet1!$A$2:$A$3", "<c r=\"A2\"><v>100</v></c>"), ("Sheet1!$Z$2:$Z$3", "<c r=\"Z2\"><v>24</v></c>"),
        ("Sheet1!$AB$2:$AB$3", "<c r=\"AB2\"><v>1000</v></c>"), ("Sheet1!$BA$2:$BA$3", "<c r=\"BA2\"><v>1025</v></c>"),
        ("Sheet1!$BB$2:$BB$3", "<c r=\"BB2\"><v>101</v></c>"), ("Sheet1!$BZ$2:$BZ$3", "<c r=\"BZ2\"><v>125</v></c>")] {
        assert!(xml.contains(f), "формула {f}");
        assert!(sheet.contains(cell), "{cell} в листе");
    }
    // Точечная: X второй серии — D; NaN и бесконечность — пустые ячейки.
    let xml = part(&bytes, "ppt/charts/chart2.xml").unwrap();
    let sheet = sheet_of(&bytes, 2);
    assert!(xml.contains("Sheet1!$A$2:$A$4") && xml.contains("Sheet1!$D$2:$D$4"), "{xml}");
    for cell in ["<c r=\"A2\"><v>10</v></c>", "<c r=\"D2\"><v>20</v></c>", "<c r=\"A4\"><v>5</v></c>"] {
        assert!(sheet.contains(cell), "{cell} в {sheet}");
    }
    for empty in ["r=\"A3\"", "r=\"D3\"", "r=\"B3\""] {
        assert!(!sheet.contains(empty), "не число — пустая ячейка {empty}: {sheet}");
    }
    assert!(!sheet.contains("NaN") && !sheet.contains("inf"), "{sheet}");
}

#[test]
fn currency_labels_go_out_with_the_document_region_sign_and_digits() {
    // Документ с регионом Индонезия: «Валюта» на слайде — «Rp» без копеек, так же и в PowerPoint.
    let mut money = chart(ChartKind::Column, true);
    money.series[0].labels = Some(ValueLabelPosition::Outside);
    money.series[0].label_format = NumberFormat::Currency;
    let mut doc = doc_with(&[money]);
    doc.presentation.locale = mk_model::DocumentLocale { language: Some("ru".into()), region: Some("ID".into()) };
    let xml = part(&export_pptx(&doc).unwrap(), "ppt/charts/chart1.xml").unwrap();
    assert!(xml.contains(r##"formatCode="#,##0&quot; Rp&quot;""##), "{xml}");
}
