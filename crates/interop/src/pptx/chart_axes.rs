//! Оси диаграммы в PPTX («Оси» Keynote). Наши оси целиком — в своём расширении у оси значений,
//! PowerPoint видит масштаб, шаг, формат чисел, сетку, деления, подписи, их угол, названия и линию оси;
//! у чужих файлов то же читается из c:valAx и c:catAx.
use mk_model::{AxisScale, CategoryAxis, ChartAxes, ChartKind, ChartObject, Color, GridLine, LabelAngle, LabelNumber, LineStyle, NumberFormat, TickMarks, ValueAxis};

use super::chart::{format_code, read_label_format};
use super::xml::{El, Xml};

/// Расширение c:valAx с точными «Осями» MyKeynote (JSON модели).
const AXES_EXT: &str = "{6F3A2D18-5C4B-4F09-8E6A-93B1D7C04E25}";
const NS_MK: &str = "https://kurilov.cloud/mykeynote/chart";

fn val(x: &mut Xml, tag: &str, v: impl ToString) {
    x.empty(tag, &[("val", v.to_string())]);
}

fn num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 { format!("{}", v as i64) } else { v.to_string() }
}

/// Оси декартовой диаграммы: X (`c:catAx`, у точечной — `c:valAx`, id 1), Y (id 2) и, у двухосной, Y2 (3 и 4).
pub(crate) fn write_axes(x: &mut Xml, c: &ChartObject) {
    let a = &c.axes;
    let (cat_pos, val_pos) = if c.kind.horizontal() { ("l", "b") } else { ("b", "l") };
    // Шкалы, которых «Оси» не задают (X точечной, правая Y2), — как рисуем мы, иначе PowerPoint подберёт свои.
    let scales = mk_render::chart_scales(c);
    x.el(if c.kind.xy() { "c:valAx" } else { "c:catAx" }, &[], |x| {
        val(x, "c:axId", 1);
        if c.kind.xy() {
            fixed_scaling(x, scales.x);
        } else {
            x.el("c:scaling", &[], |x| val(x, "c:orientation", "minMax"));
        }
        val(x, "c:delete", 0);
        val(x, "c:axPos", cat_pos);
        let k = &a.category;
        if k.gridlines {
            grid(x, "c:majorGridlines", &k.grid);
        }
        title(x, k.title.as_deref());
        tick_labels(x, k.ticks, k.labels);
        axis_line(x, k.axis_line);
        angle(x, k.label_angle);
        val(x, "c:crossAx", 2);
        if c.kind.xy() {
            val(x, "c:crossBetween", "midCat");
            fixed_unit(x, scales.x);
        }
    });
    x.el("c:valAx", &[], |x| {
        val(x, "c:axId", 2);
        let v = &a.value;
        scaling(x, v);
        val(x, "c:delete", 0);
        val(x, "c:axPos", val_pos);
        if v.gridlines {
            grid(x, "c:majorGridlines", &v.grid);
        }
        if v.minor_gridlines {
            grid(x, "c:minorGridlines", &v.minor_grid);
        }
        title(x, v.title.as_deref());
        number_format(x, v);
        tick_labels(x, v.ticks, v.labels);
        axis_line(x, v.axis_line);
        angle(x, v.label_angle);
        val(x, "c:crossAx", 1);
        if c.kind.xy() {
            val(x, "c:crossBetween", "midCat");
        }
        if let Some(major) = major_unit(v) {
            val(x, "c:majorUnit", num(major));
            if v.minor_steps > 1 {
                val(x, "c:minorUnit", num(major / f64::from(v.minor_steps)));
            }
        }
        if !a.is_default() {
            let json = serde_json::to_string(a).unwrap_or_default();
            x.el("c:extLst", &[], |x| {
                x.el("c:ext", &[("uri", AXES_EXT.to_string()), ("xmlns:mk", NS_MK.to_string())], |x| x.empty("mk:axes", &[("json", json)]));
            });
        }
    });
    if (0..c.series.len()).any(|s| c.on_secondary(s)) {
        // Вторая пара: скрытая ось категорий и ось значений справа, у правого края; вид подписей — от Y1.
        x.el("c:catAx", &[], |x| {
            val(x, "c:axId", 3);
            x.el("c:scaling", &[], |x| val(x, "c:orientation", "minMax"));
            val(x, "c:delete", 1);
            val(x, "c:axPos", "b");
            val(x, "c:crossAx", 4);
        });
        x.el("c:valAx", &[], |x| {
            val(x, "c:axId", 4);
            fixed_scaling(x, scales.y2);
            val(x, "c:delete", 0);
            val(x, "c:axPos", "r");
            number_format(x, &a.value);
            tick_labels(x, a.value.ticks, a.value.labels);
            axis_line(x, a.value.axis_line);
            val(x, "c:crossAx", 3);
            val(x, "c:crosses", "max");
            fixed_unit(x, scales.y2);
        });
    }
}

/// Готовая шкала (мин., макс., делений): края — в c:scaling, шаг — в c:majorUnit.
fn fixed_scaling(x: &mut Xml, (lo, hi, _): (f64, f64, u32)) {
    x.el("c:scaling", &[], |x| {
        val(x, "c:orientation", "minMax");
        val(x, "c:max", num(hi));
        val(x, "c:min", num(lo));
    });
}

fn fixed_unit(x: &mut Xml, (lo, hi, ticks): (f64, f64, u32)) {
    if ticks > 0 && hi > lo {
        val(x, "c:majorUnit", num((hi - lo) / f64::from(ticks)));
    }
}

/// Шаг делений для PowerPoint: только при заданных «Мин.», «Макс.» и «Основных шагах» линейной шкалы.
fn major_unit(v: &ValueAxis) -> Option<f64> {
    let (min, max, steps) = (v.min?, v.max?, v.steps?);
    (v.scale == AxisScale::Linear && steps > 0 && max > min).then(|| (max - min) / f64::from(steps))
}

fn scaling(x: &mut Xml, v: &ValueAxis) {
    x.el("c:scaling", &[], |x| {
        if v.scale == AxisScale::Logarithmic {
            val(x, "c:logBase", 10);
        }
        val(x, "c:orientation", "minMax");
        if let Some(m) = v.max {
            val(x, "c:max", num(m));
        }
        if let Some(m) = v.min {
            val(x, "c:min", num(m));
        }
    });
}

fn grid(x: &mut Xml, tag: &str, g: &GridLine) {
    if *g == GridLine::default() {
        x.empty(tag, &[]);
        return;
    }
    x.el(tag, &[], |x| {
        x.el("c:spPr", &[], |x| {
            let mut ln = vec![("w", ((g.width * 12700.0).round() as i64).to_string())];
            if g.style == LineStyle::RoundDash {
                ln.push(("cap", "rnd".into()));
            }
            x.el("a:ln", &ln, |x| {
                if let Some(c) = g.color {
                    x.el("a:solidFill", &[], |x| val(x, "a:srgbClr", crate::pptx::chart::hex(c)));
                }
                match g.style {
                    LineStyle::Solid => {}
                    LineStyle::Dash => val(x, "a:prstDash", "dash"),
                    LineStyle::RoundDash => val(x, "a:prstDash", "sysDot"),
                }
            });
        });
    });
}

fn title(x: &mut Xml, t: Option<&str>) {
    let Some(t) = t else { return };
    x.el("c:title", &[], |x| {
        x.el("c:tx", &[], |x| {
            x.el("c:rich", &[], |x| {
                x.empty("a:bodyPr", &[]);
                x.el("a:p", &[], |x| x.el("a:r", &[], |x| x.text_el("a:t", &[], t)));
            });
        });
        val(x, "c:overlay", 0);
    });
}

/// «Тип данных» и число подписей оси; по умолчанию («Число», знаков сколько нужно, без разрядов) — не пишется.
fn number_format(x: &mut Xml, v: &ValueAxis) {
    let n = LabelNumber { decimals: v.decimals, thousands: v.thousands, negative_parens: v.negative_parens, prefix: v.prefix.clone(), suffix: v.suffix.clone(), ..Default::default() };
    if v.number_format == NumberFormat::Number && n.decimals.is_none() && !n.thousands && !n.negative_parens && n.prefix.is_empty() && n.suffix.is_empty() {
        return;
    }
    x.empty("c:numFmt", &[("formatCode", format_code(v.number_format, &n)), ("sourceLinked", "0".into())]);
}

fn tick_labels(x: &mut Xml, ticks: TickMarks, labels: bool) {
    let mark = match ticks {
        TickMarks::None => "none",
        TickMarks::Inside => "in",
        TickMarks::Center => "cross",
        TickMarks::Outside => "out",
    };
    val(x, "c:majorTickMark", mark);
    val(x, "c:minorTickMark", "none");
    val(x, "c:tickLblPos", if labels { "nextTo" } else { "none" });
}

fn axis_line(x: &mut Xml, on: bool) {
    x.el("c:spPr", &[], |x| {
        if on {
            x.el("a:ln", &[("w", "9525".into())], |x| x.el("a:solidFill", &[], |x| val(x, "a:srgbClr", "808080")));
        } else {
            x.el("a:ln", &[], |x| x.empty("a:noFill", &[]));
        }
    });
}

/// «Угол метки» — поворот подписей (против часовой — минус), в 60000-х долях градуса.
fn angle(x: &mut Xml, a: LabelAngle) {
    if a == LabelAngle::Horizontal {
        return;
    }
    x.el("c:txPr", &[], |x| {
        x.empty("a:bodyPr", &[("rot", ((a.degrees() * 60000.0).round() as i64).to_string()), ("vert", "horz".into())]);
        x.empty("a:lstStyle", &[]);
        x.el("a:p", &[], |x| {
            x.el("a:pPr", &[], |x| x.empty("a:defRPr", &[]));
            x.empty("a:endParaRPr", &[("lang", "ru-RU".into())]);
        });
    });
}

/// Оси из c:plotArea: наши — точно из расширения, чужие — по элементам PowerPoint.
pub(crate) fn read_axes(plot: &El, kind: ChartKind) -> ChartAxes {
    let vals: Vec<&El> = plot.children_named("valAx").collect();
    if let Some(a) = vals.iter().find_map(|v| ours(v)) {
        return a;
    }
    let pos = |a: &El| a.child("axPos").and_then(|p| p.attr("val")).unwrap_or_default().to_string();
    let x_pos = if kind.horizontal() { "l" } else { "b" };
    let x_axis = if kind.xy() { vals.iter().copied().find(|a| pos(a) == x_pos) } else { plot.child("catAx") };
    let y_axis = vals.iter().copied().find(|a| pos(a) != "r" && !x_axis.is_some_and(|x| std::ptr::eq(x, *a)));
    ChartAxes { value: y_axis.map(read_value).unwrap_or_default(), category: x_axis.map(read_category).unwrap_or_default() }
}

fn ours(axis: &El) -> Option<ChartAxes> {
    let ext = axis.child("extLst")?.children_named("ext").find(|e| e.attr("uri") == Some(AXES_EXT))?;
    serde_json::from_str(ext.child("axes")?.attr("json")?).ok()
}

fn read_value(el: &El) -> ValueAxis {
    let mut v = ValueAxis::default();
    let scaling = el.child("scaling");
    if scaling.and_then(|s| s.child("logBase")).is_some() {
        v.scale = AxisScale::Logarithmic;
    }
    v.min = scaling.and_then(|s| s.child("min")).and_then(|m| m.attr_f64("val"));
    v.max = scaling.and_then(|s| s.child("max")).and_then(|m| m.attr_f64("val"));
    v.gridlines = el.child("majorGridlines").is_some();
    v.grid = el.child("majorGridlines").map(read_grid).unwrap_or_default();
    v.minor_gridlines = el.child("minorGridlines").is_some();
    v.minor_grid = el.child("minorGridlines").map(read_grid).unwrap_or_default();
    v.title = read_title(el);
    if let Some(code) = el.child("numFmt").and_then(|f| f.attr("formatCode")).filter(|c| !c.eq_ignore_ascii_case("general")) {
        let (f, n) = read_label_format(code);
        v.number_format = f;
        (v.decimals, v.negative_parens, v.prefix, v.suffix) = (n.decimals, n.negative_parens, n.prefix, n.suffix);
        v.thousands = n.decimals.is_some() && n.thousands;
    }
    v.ticks = read_ticks(el);
    v.labels = read_labels(el);
    v.axis_line = read_line(el).unwrap_or(v.axis_line);
    v.label_angle = read_angle(el);
    let unit = |name: &str| el.child(name).and_then(|u| u.attr_f64("val")).filter(|u| *u > 0.0);
    if let (Some(major), Some(min), Some(max)) = (unit("majorUnit"), v.min, v.max) {
        v.steps = Some(((max - min) / major).round().max(1.0) as u32);
    }
    if let (Some(major), Some(minor)) = (unit("majorUnit"), unit("minorUnit")) {
        v.minor_steps = (major / minor).round().clamp(1.0, 10.0) as u32;
    }
    v
}

fn read_category(el: &El) -> CategoryAxis {
    let mut k = CategoryAxis::default();
    k.gridlines = el.child("majorGridlines").is_some();
    k.grid = el.child("majorGridlines").map(read_grid).unwrap_or_default();
    k.title = read_title(el);
    k.ticks = read_ticks(el);
    k.labels = read_labels(el);
    k.axis_line = read_line(el).unwrap_or(k.axis_line);
    k.label_angle = read_angle(el);
    k
}

fn read_grid(el: &El) -> GridLine {
    let Some(ln) = el.path(&["spPr", "ln"]) else { return GridLine::default() };
    let mut g = GridLine::default();
    if let Some(w) = ln.attr_i64("w") {
        g.width = (w as f64 / 12700.0).clamp(0.0, 100.0);
    }
    g.color = ln.path(&["solidFill", "srgbClr"]).and_then(|c| c.attr("val")).and_then(|v| Color::parse(&format!("#{v}"))).map(crate::pptx::file_colors::from_file);
    g.style = match ln.child("prstDash").and_then(|d| d.attr("val")) {
        None | Some("solid") => LineStyle::Solid,
        Some("sysDot" | "sysDash" | "dot") if ln.attr("cap") == Some("rnd") => LineStyle::RoundDash,
        Some(_) => LineStyle::Dash,
    };
    g
}

fn read_title(el: &El) -> Option<String> {
    let rich = el.path(&["title", "tx", "rich"])?;
    let mut runs = Vec::new();
    rich.descendants("t", &mut runs);
    let t: String = runs.iter().map(|r| r.text.as_str()).collect();
    (!t.is_empty()).then_some(t)
}

fn read_ticks(el: &El) -> TickMarks {
    match el.child("majorTickMark").and_then(|m| m.attr("val")) {
        Some("in") => TickMarks::Inside,
        Some("cross") => TickMarks::Center,
        Some("out") => TickMarks::Outside,
        // Нет элемента — по схеме «cross».
        None => TickMarks::Center,
        _ => TickMarks::None,
    }
}

fn read_labels(el: &El) -> bool {
    el.child("delete").and_then(|d| d.attr_bool("val")) != Some(true) && el.child("tickLblPos").and_then(|p| p.attr("val")) != Some("none")
}

/// Линия оси: «нет заливки» — нет, другая линия — есть, ничего — как по умолчанию.
fn read_line(el: &El) -> Option<bool> {
    let ln = el.path(&["spPr", "ln"])?;
    Some(ln.child("noFill").is_none())
}

fn read_angle(el: &El) -> LabelAngle {
    let rot = el.path(&["txPr", "bodyPr"]).and_then(|b| b.attr_f64("rot")).unwrap_or(0.0) / 60000.0;
    [LabelAngle::Horizontal, LabelAngle::LeftVertical, LabelAngle::LeftDiagonal, LabelAngle::RightDiagonal, LabelAngle::RightVertical]
        .into_iter()
        .min_by(|a, b| (f64::from(a.degrees()) - rot).abs().total_cmp(&(f64::from(b.degrees()) - rot).abs()))
        .unwrap_or_default()
}
