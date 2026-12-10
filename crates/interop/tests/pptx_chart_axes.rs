//! PPTX: оси диаграммы («Оси» Keynote) — наши уходят и возвращаются целиком, PowerPoint видит масштаб,
//! формат чисел, сетку, деления, подписи, угол и названия; чужие оси читаются по тем же элементам.
mod common;

use common::*;
use mk_interop::{export_pptx, import_pptx};
use mk_model::*;
use std::io::Read;

fn part(bytes: &[u8], name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = String::new();
    zip.by_name(name).unwrap().read_to_string(&mut out).unwrap();
    out
}

fn replace_part(bytes: &[u8], target: &str, xml: &str) -> Vec<u8> {
    use std::io::Write;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut out = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let name = f.name().unwrap_or_default().to_string();
        let mut data = Vec::new();
        f.read_to_end(&mut data).unwrap();
        out.start_file(&name, zip::write::SimpleFileOptions::default()).unwrap();
        out.write_all(if name == target { xml.as_bytes() } else { &data }).unwrap();
    }
    out.finish().unwrap().into_inner()
}

fn doc_with(c: &ChartObject) -> Document {
    let mut doc = sample_document();
    let mut slide = Slide::new("blank".into());
    slide.objects.push(SlideObject::new(Frame { x: 40.0, y: 60.0, width: 400.0, height: 300.0, rotation: 0.0 }, ObjectContent::Chart(c.clone())));
    doc.presentation.slides.push(slide.into());
    doc
}

fn back(bytes: &[u8]) -> ChartObject {
    let (doc, _) = import_pptx(bytes).unwrap();
    doc.presentation.slides.last().unwrap().objects.iter().find_map(|o| match &o.content {
        ObjectContent::Chart(c) => Some(c.clone()),
        _ => None,
    }).unwrap()
}

/// Оси, где всё не по умолчанию.
fn custom_axes() -> ChartAxes {
    let mut a = ChartAxes::default();
    let v = &mut a.value;
    v.title = Some("Выручка".into());
    (v.min, v.max, v.steps) = (Some(0.0), Some(50.0), Some(5));
    (v.decimals, v.thousands, v.prefix, v.suffix) = (Some(1), true, "≈".into(), " млн".into());
    (v.number_format, v.negative_parens) = (NumberFormat::Number, true);
    (v.show_min, v.minor_steps, v.minor_gridlines, v.axis_line) = (false, 2, true, true);
    v.label_angle = LabelAngle::LeftDiagonal;
    v.grid = GridLine { style: LineStyle::Dash, color: Some(Color::rgb(200, 30, 40)), width: 2.0, shadow: true };
    v.minor_grid = GridLine { style: LineStyle::RoundDash, color: None, width: 0.5, shadow: false };
    v.ticks = TickMarks::Outside;
    v.reference_lines = vec![ReferenceLine::new(ReferenceKind::Average)];
    let c = &mut a.category;
    c.title = Some("Месяцы".into());
    (c.gridlines, c.axis_line, c.series_names, c.label_mode) = (true, false, true, CategoryLabels::Last);
    (c.label_angle, c.ticks) = (LabelAngle::RightVertical, TickMarks::Center);
    a
}

#[test]
fn our_axes_come_back_whole() {
    let mut c = ChartObject::sample(ChartKind::Column);
    c.axes = custom_axes();
    assert_eq!(back(&export_pptx(&doc_with(&c)).unwrap()).axes, c.axes);
    // Логарифмическая шкала и выключенные подписи — тоже.
    c.axes.value.scale = AxisScale::Logarithmic;
    (c.axes.value.labels, c.axes.category.labels) = (false, false);
    (c.axes.value.min, c.axes.value.number_format) = (Some(1.0), NumberFormat::Percent);
    assert_eq!(back(&export_pptx(&doc_with(&c)).unwrap()).axes, c.axes);
}

#[test]
fn powerpoint_sees_scale_format_grid_ticks_titles_and_angle() {
    let mut c = ChartObject::sample(ChartKind::Column);
    c.axes = custom_axes();
    let xml = part(&export_pptx(&doc_with(&c)).unwrap(), "ppt/charts/chart1.xml");
    let val = &xml[xml.find("<c:valAx>").unwrap()..];
    let cat = &xml[xml.find("<c:catAx>").unwrap()..xml.find("<c:valAx>").unwrap()];
    // Сетка C81E28 в P3 документа — в файле sRGB D60023: вне охвата, край с тем же оттенком.
    for tag in [
        "<c:scaling><c:orientation val=\"minMax\"/><c:max val=\"50\"/><c:min val=\"0\"/></c:scaling>",
        "<c:numFmt formatCode=\"&quot;≈&quot;#,##0.0&quot; млн&quot;;&quot;≈&quot;(#,##0.0)&quot; млн&quot;\" sourceLinked=\"0\"/>",
        "<c:majorGridlines><c:spPr><a:ln w=\"25400\"><a:solidFill><a:srgbClr val=\"D60023\"/></a:solidFill><a:prstDash val=\"dash\"/></a:ln></c:spPr></c:majorGridlines>",
        "<c:minorGridlines><c:spPr><a:ln w=\"6350\" cap=\"rnd\"><a:prstDash val=\"sysDot\"/></a:ln></c:spPr></c:minorGridlines>",
        "<c:majorTickMark val=\"out\"/>",
        "<c:tickLblPos val=\"nextTo\"/>",
        "<a:bodyPr rot=\"-2700000\" vert=\"horz\"/>",
        "<a:t>Выручка</a:t>",
        "<c:majorUnit val=\"10\"/>",
        "<c:minorUnit val=\"5\"/>",
    ] {
        assert!(val.contains(tag), "нет {tag} у оси значений: {val}");
    }
    for tag in ["<a:t>Месяцы</a:t>", "<c:majorGridlines/>", "<c:majorTickMark val=\"cross\"/>", "<a:bodyPr rot=\"5400000\" vert=\"horz\"/>", "<a:ln><a:noFill/></a:ln>"] {
        assert!(cat.contains(tag), "нет {tag} у оси категорий: {cat}");
    }
    // Логарифмическая шкала и выключенные подписи.
    c.axes.value.scale = AxisScale::Logarithmic;
    c.axes.value.labels = false;
    let xml = part(&export_pptx(&doc_with(&c)).unwrap(), "ppt/charts/chart1.xml");
    let val = &xml[xml.find("<c:valAx>").unwrap()..];
    assert!(val.contains("<c:scaling><c:logBase val=\"10\"/><c:orientation val=\"minMax\"/>"), "{val}");
    assert!(val.contains("<c:tickLblPos val=\"none\"/>"), "{val}");
    // По умолчанию: сетка оси значений есть, её линии нет; у оси категорий линия есть, делений нет.
    let xml = part(&export_pptx(&doc_with(&ChartObject::sample(ChartKind::Column))).unwrap(), "ppt/charts/chart1.xml");
    let val = &xml[xml.find("<c:valAx>").unwrap()..];
    assert!(val.contains("<c:majorGridlines/>") && val.contains("<a:ln><a:noFill/></a:ln>") && val.contains("<c:majorTickMark val=\"none\"/>"), "{val}");
    assert!(!val.contains("c:numFmt"), "формат по умолчанию не пишется: {val}");
}

#[test]
fn foreign_axes_read_from_powerpoint_elements() {
    // Чужой файл: наши оси без расширения MyKeynote — всё, что PowerPoint хранит, читается.
    let mut c = ChartObject::sample(ChartKind::Column);
    c.axes = custom_axes();
    c.axes.value.number_format = NumberFormat::Percent;
    let bytes = export_pptx(&doc_with(&c)).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml");
    let start = xml.find("<c:extLst><c:ext uri=\"{6F3A").expect("расширение осей");
    let end = start + xml[start..].find("</c:extLst>").unwrap() + "</c:extLst>".len();
    let a = back(&replace_part(&bytes, "ppt/charts/chart1.xml", &format!("{}{}", &xml[..start], &xml[end..]))).axes;
    let (v, k) = (&a.value, &a.category);
    assert_eq!((v.title.as_deref(), v.min, v.max, v.steps), (Some("Выручка"), Some(0.0), Some(50.0), Some(5)));
    assert_eq!((v.number_format, v.decimals, v.thousands, v.negative_parens, v.prefix.as_str(), v.suffix.as_str()), (NumberFormat::Percent, Some(1), true, true, "≈", " млн"));
    assert_eq!((v.labels, v.gridlines, v.minor_gridlines, v.axis_line, v.ticks, v.label_angle, v.minor_steps), (true, true, true, true, TickMarks::Outside, LabelAngle::LeftDiagonal, 2));
    assert_eq!(v.grid, GridLine { style: LineStyle::Dash, color: Some(Color::rgb(200, 30, 40)), width: 2.0, shadow: false });
    assert_eq!(v.minor_grid, GridLine { style: LineStyle::RoundDash, color: None, width: 0.5, shadow: false });
    assert_eq!((k.title.as_deref(), k.labels, k.gridlines, k.axis_line, k.ticks, k.label_angle), (Some("Месяцы"), true, true, false, TickMarks::Center, LabelAngle::RightVertical));
    // Чужой без сетки, с логарифмом и без подписей.
    let plain = xml[..start].to_string() + &xml[end..];
    let plain = plain.replacen("<c:orientation val=\"minMax\"/><c:max", "<c:logBase val=\"10\"/><c:orientation val=\"minMax\"/><c:max", 1);
    let vstart = plain.find("<c:valAx>").unwrap();
    let mut valx = plain[vstart..].to_string();
    let g0 = valx.find("<c:majorGridlines>").unwrap();
    let g1 = valx.find("</c:minorGridlines>").unwrap() + "</c:minorGridlines>".len();
    valx.replace_range(g0..g1, "");
    let valx = valx.replacen("<c:tickLblPos val=\"nextTo\"/>", "<c:tickLblPos val=\"none\"/>", 1);
    let v = back(&replace_part(&bytes, "ppt/charts/chart1.xml", &format!("{}{}", &plain[..vstart], valx))).axes.value;
    assert_eq!((v.scale, v.gridlines, v.minor_gridlines, v.labels), (AxisScale::Logarithmic, false, false, false));
}

/// Ось с идентификатором `id` из XML части диаграммы.
fn axis_with_id<'a>(xml: &'a str, id: u32) -> &'a str {
    let at = xml.find(&format!("<c:axId val=\"{id}\"/><c:scaling>")).unwrap_or_else(|| panic!("нет оси {id}: {xml}"));
    let end = at + xml[at..].find("Ax>").unwrap();
    &xml[at..end]
}

#[test]
fn scatter_x_and_secondary_y_scales_go_to_powerpoint_as_drawn() {
    // X точечной: наибольший X 7 — у нас 0…8 по 2, PowerPoint получает те же края и шаг.
    let mut s = ChartObject::sample(ChartKind::Scatter);
    for series in &mut s.series {
        series.x = series.values.iter().enumerate().map(|(i, _)| Some(i as f64 * 2.0 + 1.0)).collect();
    }
    let max_x = s.max_x();
    assert!(max_x > 0.0);
    let scales = mk_render::chart_scales(&s);
    let xml = part(&export_pptx(&doc_with(&s)).unwrap(), "ppt/charts/chart1.xml");
    let x = axis_with_id(&xml, 1);
    let num = |v: f64| if v.fract() == 0.0 { format!("{}", v as i64) } else { v.to_string() };
    assert!(x.contains(&format!("<c:max val=\"{}\"/><c:min val=\"{}\"/>", num(scales.x.1), num(scales.x.0))), "{x}");
    assert!(x.contains(&format!("<c:majorUnit val=\"{}\"/>", num((scales.x.1 - scales.x.0) / f64::from(scales.x.2)))), "{x}");
    assert!(scales.x.1 >= max_x, "край не ближе наибольшего X");
    let y = axis_with_id(&xml, 2);
    assert!(x.contains("<c:crossBetween val=\"midCat\"/>") && y.contains("<c:crossBetween val=\"midCat\"/>"), "{y}");
    // Правая Y2 двухосной: от нуля, столько же делений, сколько у левой.
    let mut t = ChartObject::sample(ChartKind::TwoAxis);
    t.series[1].axis = Some(SeriesAxis::Secondary);
    let scales = mk_render::chart_scales(&t);
    let xml = part(&export_pptx(&doc_with(&t)).unwrap(), "ppt/charts/chart1.xml");
    let y2 = axis_with_id(&xml, 4);
    assert!(y2.contains(&format!("<c:max val=\"{}\"/><c:min val=\"0\"/>", num(scales.y2.1))), "{y2}");
    assert!(y2.contains(&format!("<c:majorUnit val=\"{}\"/>", num(scales.y2.1 / f64::from(scales.y2.2)))), "{y2}");
}

#[test]
fn foreign_axis_without_tick_mark_reads_cross_as_the_schema_says() {
    let bytes = export_pptx(&doc_with(&ChartObject::sample(ChartKind::Column))).unwrap();
    let xml = part(&bytes, "ppt/charts/chart1.xml").replace("<c:majorTickMark val=\"none\"/>", "");
    let a = back(&replace_part(&bytes, "ppt/charts/chart1.xml", &xml)).axes;
    assert_eq!((a.value.ticks, a.category.ticks), (TickMarks::Center, TickMarks::Center));
}
