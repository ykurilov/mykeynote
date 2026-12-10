//! Диаграмма ↔ часть PPTX `ppt/charts/chartN.xml` (DrawingML Chart): вид,
//! категории и серии (кэш значений и формулы на встроенную книгу xlsx — `chart_workbook`), цвета серий
//! (у круговой и кольцевой — цвета долей), легенда, у точечной — символы точек и соединительные линии.
use mk_model::{ThemePalette, BubbleSize, AUTO_SYMBOL_SIZE, ChartKind, ChartObject, ChartSeries, Color, ConnectLine, DashStyle, DataSymbol, LabelNumber, LeaderKind, LineEnd, NumberFormat, PieLeaderLines, PieSegments, Stroke, SeriesAxis, SeriesKind, ValueLabelPosition};

use super::common::{dash_from_name, dash_name, NS_A, NS_R};
use super::xml::{El, Xml};

pub(crate) const NS_C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
pub(crate) const CHART_CT: &str = "application/vnd.openxmlformats-officedocument.drawingml.chart+xml";
pub(crate) const CHART_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/chart";

fn round(kind: ChartKind) -> bool {
    kind.round()
}

/// Цвет документа (P3) в sRGB файла.
pub(crate) fn hex(c: Color) -> String {
    let c = crate::pptx::file_colors::to_file(c);
    format!("{:02X}{:02X}{:02X}", c.r, c.g, c.b)
}

fn val(x: &mut Xml, tag: &str, v: impl ToString) {
    x.empty(tag, &[("val", v.to_string())]);
}

fn solid(x: &mut Xml, c: Color) {
    x.el("c:spPr", &[], |x| x.el("a:solidFill", &[], |x| val(x, "a:srgbClr", hex(c))));
}

/// Столбец X серии `s` в книге данных: у первой — A (там и категории), у остальных — за значениями
/// и размерами серий, чтобы ни с чем не совпасть.
pub(crate) fn x_column(c: &ChartObject, s: usize) -> usize {
    let n = c.series.len();
    if s == 0 { 0 } else { n + if c.kind.bubbles() { n } else { 0 } + s }
}

/// Столбец размеров пузырьков серии `s`: сразу за значениями всех серий.
pub(crate) fn size_column(c: &ChartObject, s: usize) -> usize {
    c.series.len() + 1 + s
}

/// Столбец листа по номеру с нуля: A, B, … Z, AA …
pub(crate) fn column(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 {
            return s;
        }
        i = i / 26 - 1;
    }
}

fn str_cache(x: &mut Xml, f: &str, items: &[&str]) {
    x.el("c:strRef", &[], |x| {
        x.text_el("c:f", &[], f);
        x.el("c:strCache", &[], |x| {
            val(x, "c:ptCount", items.len());
            for (i, s) in items.iter().enumerate() {
                x.el("c:pt", &[("idx", i.to_string())], |x| x.text_el("c:v", &[], s));
            }
        });
    });
}

pub(crate) fn chart_xml(c: &ChartObject) -> String {
    chart_xml_marked(c, None)
}

/// Цвета серий (у круговой и кольцевой — долей), которых у диаграммы нет, — цветами темы,
/// как их рисует холст: без явных цветов Keynote и PowerPoint красят серии своими.
/// `Some(n)` — с n-го цвета они взяты у темы: так их и помечаем в PPTX.
pub(crate) fn with_theme_colors(c: &ChartObject, palette: &ThemePalette) -> (ChartObject, Option<usize>) {
    let needed = if round(c.kind) {
        c.categories.len().max(c.series.iter().map(|s| s.values.len()).max().unwrap_or(0))
    } else {
        c.series.len()
    };
    let own = c.colors.len();
    if own >= needed {
        return (c.clone(), None);
    }
    let theme = palette.chart_colors();
    let mut out = c.clone();
    out.colors.extend((own..needed).map(|i| if theme.is_empty() { palette.text } else { theme[i % theme.len()] }));
    (out, Some(own))
}

/// Диаграмма с пометкой «цвета с `theme_from`-го — от темы» (см. `with_theme_colors`).
pub(crate) fn chart_xml_marked(c: &ChartObject, theme_from: Option<usize>) -> String {
    let n = c.categories.len();
    let mut x = Xml::new();
    x.el("c:chartSpace", &[("xmlns:c", NS_C.into()), ("xmlns:a", NS_A.into()), ("xmlns:r", NS_R.into())], |x| {
        val(x, "c:roundedCorners", 0);
        x.el("c:chart", &[], |x| {
            val(x, "c:autoTitleDeleted", 1);
            x.el("c:plotArea", &[], |x| {
                x.empty("c:layout", &[]);
                // Смешанная — несколько диаграмм в одном поле: области, столбцы, линии; у остальных — одна.
                // У двухосной серии правой оси — в своих диаграммах со второй парой осей (3 и 4).
                let mut groups: Vec<(ChartKind, bool, Vec<usize>)> = Vec::new();
                for s in 0..c.series.len() {
                    let (kind, right) = (c.series_kind(s), c.on_secondary(s));
                    match groups.iter_mut().find(|g| g.0 == kind && g.1 == right) {
                        Some(g) => g.2.push(s),
                        None => groups.push((kind, right, vec![s])),
                    }
                }
                if groups.is_empty() {
                    groups.push((c.series_kind(0), false, Vec::new()));
                }
                groups.sort_by_key(|g| (g.1, if g.0.area() { 0 } else if g.0.bars() { 1 } else { 2 }));
                for (kind, right, members) in groups {
                    let ax: (u8, u8) = if right { (3, 4) } else { (1, 2) };
                    let tag = match kind {
                        ChartKind::Column | ChartKind::Bar | ChartKind::StackedColumn | ChartKind::StackedBar => "c:barChart",
                        ChartKind::Line => "c:lineChart",
                        ChartKind::Area | ChartKind::StackedArea => "c:areaChart",
                        ChartKind::Pie => "c:pieChart",
                        ChartKind::Donut => "c:doughnutChart",
                        ChartKind::Scatter => "c:scatterChart",
                        ChartKind::Bubble => "c:bubbleChart",
                        ChartKind::Mixed | ChartKind::TwoAxis => unreachable!("смешанная и двухосная разбиты на виды серий"),
                    };
                    x.el(tag, &[], |x| {
                        match kind {
                            k if k.bars() => {
                                val(x, "c:barDir", if k.horizontal() { "bar" } else { "col" });
                                val(x, "c:grouping", if k.stacked() { "stacked" } else { "clustered" });
                            }
                            ChartKind::StackedArea => val(x, "c:grouping", "stacked"),
                            ChartKind::Line | ChartKind::Area => val(x, "c:grouping", "standard"),
                            ChartKind::Scatter => val(x, "c:scatterStyle", "lineMarker"),
                            _ => {}
                        }
                        val(x, "c:varyColors", u8::from(round(kind)));
                        for &s in &members {
                            let series = &c.series[s];
                            let col = column(s + 1);
                            x.el("c:ser", &[], |x| {
                                val(x, "c:idx", s);
                                val(x, "c:order", s);
                                x.el("c:tx", &[], |x| str_cache(x, &format!("Sheet1!${col}$1"), &[&series.name]));
                                let segments = c.segments.as_ref().filter(|_| round(kind) && s == 0);
                                if let Some(seg) = segments.filter(|g| g.explode > 0.0) {
                                    val(x, "c:explosion", seg.explode.round().clamp(0.0, 400.0) as i64);
                                }
                                if round(kind) {
                                    for (i, color) in c.colors.iter().enumerate() {
                                        x.el("c:dPt", &[], |x| {
                                            val(x, "c:idx", i);
                                            val(x, "c:bubble3D", 0);
                                            solid(x, *color);
                                        });
                                    }
                                    if let Some(seg) = segments {
                                        write_pie_labels(x, seg, kind == ChartKind::Pie);
                                    }
                                } else if kind == ChartKind::Scatter {
                                    // Линия серии — соединительная линия (без неё выключена), маркер — символ точек цвета серии.
                                    x.el("c:spPr", &[], |x| {
                                        x.el("a:ln", &[("w", "25400".to_string())], |x| match (series.connect, c.colors.get(s)) {
                                            (None, _) => x.empty("a:noFill", &[]),
                                            (Some(_), Some(color)) => x.el("a:solidFill", &[], |x| x.empty("a:srgbClr", &[("val", hex(*color))])),
                                            (Some(_), None) => {}
                                        })
                                    });
                                    x.el("c:marker", &[], |x| {
                                        val(x, "c:symbol", symbol_name(series.symbol_shape()));
                                        // Размер — всегда при символе («Авто» = 13): маркер без размера и цвета пишут только
                                        // наши выгрузки до символов линейной, там кружок означал «Нет».
                                        if series.line_symbol() != DataSymbol::None {
                                            val(x, "c:size", series.symbol_diameter().round().clamp(2.0, 72.0) as i64);
                                        }
                                        if let Some(color) = c.colors.get(s) {
                                            solid(x, *color);
                                        }
                                    });
                                } else if let Some(color) = c.colors.get(s) {
                                    solid(x, *color);
                                }
                                if kind == ChartKind::Line {
                                    // «Символы данных» линейной; у площадной в PPTX символов нет (areaChart без c:marker).
                                    x.el("c:marker", &[], |x| {
                                        val(x, "c:symbol", symbol_name(series.line_symbol()));
                                        if let Some(size) = series.symbol_size {
                                            val(x, "c:size", size.round().clamp(2.0, 72.0) as i64);
                                        }
                                        if let Some(color) = c.colors.get(s) {
                                            solid(x, *color);
                                        }
                                    });
                                }
                                let numbers = |x: &mut Xml, tag: &str, f: String, count: usize, values: &[Option<f64>]| {
                                    x.el(tag, &[], |x| {
                                        x.el("c:numRef", &[], |x| {
                                            x.text_el("c:f", &[], &f);
                                            x.el("c:numCache", &[], |x| {
                                                x.text_el("c:formatCode", &[], "General");
                                                val(x, "c:ptCount", count);
                                                for (i, v) in values.iter().enumerate() {
                                                    if let Some(v) = v {
                                                        x.el("c:pt", &[("idx", i.to_string())], |x| x.text_el("c:v", &[], &v.to_string()));
                                                    }
                                                }
                                            });
                                        });
                                    });
                                };
                                // Метки рассеивания и пузырей: имя серии и значение (у пузырей — размер).
                                if kind.xy() && (series.labels.is_some() || series.name_labels) {
                                    let shown = series.labels.is_some();
                                    x.el("c:dLbls", &[], |x| {
                                        val(x, "c:showLegendKey", 0);
                                        val(x, "c:showVal", u8::from(shown && !kind.bubbles()));
                                        val(x, "c:showCatName", 0);
                                        val(x, "c:showSerName", u8::from(series.name_labels));
                                        val(x, "c:showPercent", 0);
                                        val(x, "c:showBubbleSize", u8::from(shown && kind.bubbles()));
                                    });
                                }
                                // Метки значений столбцов, линий и областей: место, число и белые цифры внутри столбца.
                                if let (false, false, Some(pos)) = (kind.xy(), round(kind), series.labels) {
                                    x.el("c:dLbls", &[], |x| {
                                        if let Some(code) = label_format_code(series) {
                                            x.empty("c:numFmt", &[("formatCode", code), ("sourceLinked", "0".into())]);
                                        }
                                        if kind.bars() && pos != ValueLabelPosition::Outside {
                                            x.el("c:txPr", &[], |x| {
                                                x.empty("a:bodyPr", &[]);
                                                x.empty("a:lstStyle", &[]);
                                                x.el("a:p", &[], |x| {
                                                    x.el("a:pPr", &[], |x| x.el("a:defRPr", &[], |x| x.el("a:solidFill", &[], |x| val(x, "a:srgbClr", "FFFFFF"))));
                                                    x.empty("a:endParaRPr", &[("lang", "ru-RU".into())]);
                                                });
                                            });
                                        }
                                        if let Some(at) = label_place(kind, pos) {
                                            val(x, "c:dLblPos", at);
                                        }
                                        val(x, "c:showLegendKey", 0);
                                        val(x, "c:showVal", 1);
                                        val(x, "c:showCatName", 0);
                                        val(x, "c:showSerName", 0);
                                        val(x, "c:showPercent", 0);
                                        val(x, "c:showBubbleSize", 0);
                                        write_label_number(x, series);
                                    });
                                }
                                if kind.xy() {
                                    let xs: Vec<Option<f64>> = (0..series.values.len()).map(|i| series.x_at(i)).collect();
                                    let xc = column(x_column(c, s));
                                    numbers(x, "c:xVal", format!("Sheet1!${xc}$2:${xc}${}", xs.len() + 1), xs.len(), &xs);
                                    numbers(x, "c:yVal", format!("Sheet1!${col}$2:${col}${}", series.values.len() + 1), series.values.len(), &series.values);
                                    if kind.bubbles() {
                                        let sizes: Vec<Option<f64>> = (0..series.values.len()).map(|i| series.size_at(i)).collect();
                                        let zc = column(size_column(c, s));
                                        numbers(x, "c:bubbleSize", format!("Sheet1!${zc}$2:${zc}${}", sizes.len() + 1), sizes.len(), &sizes);
                                        val(x, "c:bubble3D", 0);
                                    }
                                } else {
                                    let cats: Vec<&str> = c.categories.iter().map(String::as_str).collect();
                                    x.el("c:cat", &[], |x| str_cache(x, &format!("Sheet1!$A$2:$A${}", n + 1), &cats));
                                    numbers(x, "c:val", format!("Sheet1!${col}$2:${col}${}", n + 1), n, &series.values);
                                }
                                if kind == ChartKind::Line {
                                    val(x, "c:smooth", u8::from(series.line_connect() == ConnectLine::Curved));
                                }
                                if kind == ChartKind::Scatter {
                                    val(x, "c:smooth", u8::from(series.connect == Some(ConnectLine::Curved)));
                                }
                            });
                        }
                        match kind {
                            k if k.bars() => {
                                val(x, "c:gapWidth", 25);
                                if k.stacked() {
                                    val(x, "c:overlap", 100);
                                }
                                val(x, "c:axId", ax.0);
                                val(x, "c:axId", ax.1);
                            }
                            ChartKind::Line => {
                                val(x, "c:marker", 1);
                                val(x, "c:axId", ax.0);
                                val(x, "c:axId", ax.1);
                            }
                            ChartKind::Bubble => {
                                val(x, "c:bubbleScale", 100);
                                val(x, "c:showNegBubbles", u8::from(c.look.negative_bubbles));
                                val(x, "c:sizeRepresents", if c.look.bubble_size == BubbleSize::Diameter { "w" } else { "area" });
                                val(x, "c:axId", ax.0);
                                val(x, "c:axId", ax.1);
                            }
                            _ if kind.area() || kind.xy() => {
                                val(x, "c:axId", ax.0);
                                val(x, "c:axId", ax.1);
                            }
                            ChartKind::Pie => val(x, "c:firstSliceAng", first_slice_angle(c)),
                            ChartKind::Donut => {
                                val(x, "c:firstSliceAng", first_slice_angle(c));
                                val(x, "c:holeSize", 50);
                            }
                            _ => {}
                        }
                    });
                }
                if !round(c.kind) {
                    super::chart_axes::write_axes(x, c);
                }
            });
            if c.legend {
                x.el("c:legend", &[], |x| {
                    val(x, "c:legendPos", "t");
                    val(x, "c:overlay", 0);
                });
            }
            val(x, "c:plotVisOnly", 1);
        });
        // Книга с данными (chart_workbook): без неё Keynote диаграмму не берёт.
        x.el("c:externalData", &[("r:id", "rId1".into())], |x| val(x, "c:autoUpdate", 0));
        if let Some(from) = theme_from {
            x.el("c:extLst", &[], |x| {
                x.el("c:ext", &[("uri", THEME_COLORS_EXT.to_string()), ("xmlns:mk", NS_MK.to_string())], |x| x.empty("mk:themeColors", &[("from", from.to_string())]));
            });
        }
    });
    x.finish()
}

/// Символ точек в PPTX; у PowerPoint нет треугольника вершиной вниз — уходит треугольником.
fn symbol_name(shape: DataSymbol) -> &'static str {
    match shape {
        DataSymbol::None => "none",
        DataSymbol::Circle => "circle",
        DataSymbol::Triangle | DataSymbol::TriangleDown => "triangle",
        DataSymbol::Square => "square",
        DataSymbol::Diamond => "diamond",
        DataSymbol::Cross => "x",
        DataSymbol::Plus => "plus",
    }
}

fn read_symbol(name: &str) -> Option<DataSymbol> {
    Some(match name {
        "none" => DataSymbol::None,
        "triangle" => DataSymbol::Triangle,
        "square" => DataSymbol::Square,
        "diamond" => DataSymbol::Diamond,
        "x" => DataSymbol::Cross,
        "plus" => DataSymbol::Plus,
        _ => return None,
    })
}

fn val_attr<'a>(el: &'a El, name: &str) -> Option<&'a str> {
    el.child(name).and_then(|c| c.attr("val"))
}

fn srgb(sp_pr: Option<&El>) -> Option<Color> {
    let h = sp_pr?.path(&["solidFill", "srgbClr"])?.attr("val")?;
    let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
    Some(crate::pptx::file_colors::from_file(Color::rgb(byte(0)?, byte(2)?, byte(4)?)))
}

/// Значения кэша по номерам точек (`ptCount` — длина, пропуски — `None`).
fn cache_points(cache: Option<&El>) -> Vec<Option<String>> {
    let Some(cache) = cache else { return Vec::new() };
    let count = cache.child("ptCount").and_then(|p| p.attr_i64("val")).unwrap_or(0).max(0) as usize;
    let mut out = vec![None; count];
    for pt in cache.children_named("pt") {
        let Some(i) = pt.attr_i64("idx").filter(|i| *i >= 0).map(|i| i as usize) else { continue };
        if i >= out.len() {
            out.resize(i + 1, None);
        }
        out[i] = pt.child("v").map(|v| v.text.clone());
    }
    out
}

/// Подписи из `c:tx` / `c:cat`: ссылка с кэшем или готовые строки.
fn strings(el: Option<&El>) -> Vec<Option<String>> {
    let Some(el) = el else { return Vec::new() };
    for path in [&["strRef", "strCache"][..], &["strLit"], &["numRef", "numCache"], &["numLit"]] {
        if let Some(cache) = el.path(path) {
            return cache_points(Some(cache));
        }
    }
    el.child("v").map(|v| vec![Some(v.text.clone())]).unwrap_or_default()
}

/// `c:grouping` «stacked» или «percentStacked»: серии с накоплением.
fn stacked(el: &El) -> bool {
    matches!(val_attr(el, "grouping"), Some("stacked" | "percentStacked"))
}

/// Диаграмма из корня части; `None` — вид, которого у нас нет (отчёт пишет вызывающий).
pub(crate) fn read_chart(root: &El) -> Option<ChartObject> {
    let chart = root.child("chart")?;
    let plot = chart.child("plotArea")?;
    let parts: Vec<(ChartKind, &El)> = plot.children.iter().filter_map(|el| {
        let kind = match el.name.as_str() {
            "barChart" => match (val_attr(el, "barDir") == Some("bar"), stacked(el)) {
                (true, true) => ChartKind::StackedBar,
                (true, false) => ChartKind::Bar,
                (false, true) => ChartKind::StackedColumn,
                (false, false) => ChartKind::Column,
            },
            "lineChart" => ChartKind::Line,
            "areaChart" => if stacked(el) { ChartKind::StackedArea } else { ChartKind::Area },
            "pieChart" => ChartKind::Pie,
            "doughnutChart" => ChartKind::Donut,
            "scatterChart" => ChartKind::Scatter,
            "bubbleChart" => ChartKind::Bubble,
            _ => return None,
        };
        Some((kind, el))
    }).collect();
    // Столбцы, линии и области в одном поле — смешанная; другие сочетания — по первой диаграмме.
    let shape = |k: ChartKind| match k {
        ChartKind::Column => Some(SeriesKind::Column),
        ChartKind::Line => Some(SeriesKind::Line),
        ChartKind::Area => Some(SeriesKind::Area),
        _ => None,
    };
    let mixed = parts.len() > 1 && parts.iter().all(|p| shape(p.0).is_some());
    let parts = if mixed { &parts[..] } else { parts.get(..1)? };
    // Ось значений диаграммы справа (axPos r) — серии на Y2, диаграмма двухосная.
    let right_ids: Vec<&str> = plot.children_named("valAx").filter(|a| val_attr(a, "axPos") == Some("r")).filter_map(|a| val_attr(a, "axId")).collect();
    let on_right = |el: &El| el.children_named("axId").any(|id| id.attr("val").is_some_and(|v| right_ids.contains(&v)));
    let two_axis = mixed && parts.iter().any(|p| on_right(p.1));
    let kind = if two_axis { ChartKind::TwoAxis } else if mixed { ChartKind::Mixed } else { parts[0].0 };
    let mut categories = Vec::new();
    // Серии со своим c:order и цветом: у смешанной они разбросаны по диаграммам.
    let mut read: Vec<(i64, ChartSeries, Option<Color>)> = Vec::new();
    let mut colors = Vec::new();
    let mut segments = None;
    for (s, (part, el, ser)) in parts.iter().flat_map(|(k, el)| el.children_named("ser").map(move |ser| (*k, *el, ser))).enumerate() {
        let series_kind = if mixed { shape(part) } else { None };
        let axis = two_axis.then(|| if on_right(el) { SeriesAxis::Secondary } else { SeriesAxis::Primary });
        let name = strings(ser.child("tx")).into_iter().next().flatten().unwrap_or_else(|| format!("Серия {}", s + 1));
        if categories.is_empty() {
            categories = strings(ser.child("cat")).into_iter().map(Option::unwrap_or_default).collect();
        }
        let numbers = |tag: &str| -> Vec<Option<f64>> {
            cache_points(ser.path(&[tag, "numRef", "numCache"]).or_else(|| ser.path(&[tag, "numLit"])))
                .into_iter()
                .map(|v| v.and_then(|v| v.trim().parse::<f64>().ok()))
                .collect()
        };
        let values = numbers(if kind.xy() { "yVal" } else { "val" });
        // X точечной: по порядку с 1 — как без X.
        let mut x = if kind.xy() { numbers("xVal") } else { Vec::new() };
        if x.iter().enumerate().all(|(i, v)| *v == Some(i as f64 + 1.0)) {
            x.clear();
        }
        // Размеры пузырей: все 1 — как без размеров.
        let mut sizes = if kind.bubbles() { numbers("bubbleSize") } else { Vec::new() };
        if sizes.iter().all(|v| *v == Some(1.0)) {
            sizes.clear();
        }
        if round(kind) {
            if s == 0 {
                segments = read_pie_segments(el, ser);
                let mut points: Vec<(usize, Color)> = ser.children_named("dPt")
                    .filter_map(|d| Some((d.child("idx")?.attr_i64("val")? as usize, srgb(d.child("spPr"))?)))
                    .collect();
                points.sort_by_key(|p| p.0);
                colors = points.into_iter().map(|p| p.1).collect();
            }
        }
        let color = if round(kind) { None } else { srgb(if kind == ChartKind::Scatter { ser.path(&["marker", "spPr"]) } else { ser.child("spPr") }) };
        let order = ser.child("order").and_then(|o| o.attr_i64("val")).unwrap_or(s as i64);
        let mut read_series = ChartSeries { name, values, x, sizes, kind: series_kind, axis, labels: None, ..Default::default() };
        if kind == ChartKind::Scatter {
            read_series.symbol = ser.path(&["marker", "symbol"]).and_then(|m| m.attr("val")).and_then(read_symbol);
            read_series.symbol_size = ser.path(&["marker", "size"]).and_then(|m| m.attr_f64("val"));
            // Линия серии без «нет заливки» — соединительная линия; c:smooth — кривая.
            let line = ser.path(&["spPr", "ln"]);
            if line.is_some_and(|l| l.child("noFill").is_none()) {
                let smooth = val_attr(ser, "smooth").is_some_and(|v| v == "1" || v == "true");
                read_series.connect = Some(if smooth { ConnectLine::Curved } else { ConnectLine::Straight });
            }
        }
        // Серия на линейном графике — у простой линейной и у линий смешанной.
        let series_line = part == ChartKind::Line;
        if series_line {
            // Символы линейной: «Нет» и прямая — умолчания, их не храним.
            // Кружок без размера и цвета — наша прежняя выгрузка, где у линий точек не было: читаем «Нет».
            let marker = ser.child("marker");
            let old_ours = marker.is_some_and(|m| m.child("size").is_none() && m.child("spPr").is_none());
            read_series.symbol = marker.and_then(|m| m.child("symbol")).and_then(|m| m.attr("val")).map(|v| read_symbol(v).unwrap_or(DataSymbol::Circle)).filter(|&v| v != DataSymbol::None && !old_ours);
            // Размер «Авто» (13) не храним.
            read_series.symbol_size = marker.and_then(|m| m.child("size")).and_then(|m| m.attr_f64("val")).filter(|&v| read_series.symbol.is_some() && v != AUTO_SYMBOL_SIZE);
            read_series.connect = val_attr(ser, "smooth").is_some_and(|v| v == "1" || v == "true").then_some(ConnectLine::Curved);
        }
        if !kind.xy() && !round(kind) && ser.path(&["dLbls", "showVal"]).and_then(|v| v.attr("val")).is_some_and(|v| v == "1" || v == "true") {
            read_series.labels = Some(read_place(ser.path(&["dLbls", "dLblPos"]).and_then(|v| v.attr("val"))));
            // Наше число меток — точно из расширения; чужой файл — из формата Excel.
            if let Some((format, number)) = ser.child("dLbls").and_then(read_label_number) {
                (read_series.label_format, read_series.label_number) = (format, number);
            } else if let Some(code) = ser.path(&["dLbls", "numFmt"]).and_then(|f| f.attr("formatCode")) {
                (read_series.label_format, read_series.label_number) = read_label_format(code);
            }
        }
        if kind.xy() {
            let on = |tag: &str| ser.path(&["dLbls", tag]).and_then(|v| v.attr("val")).is_some_and(|v| v == "1" || v == "true");
            read_series.name_labels = on("showSerName");
            if on(if kind.bubbles() { "showBubbleSize" } else { "showVal" }) {
                read_series.labels = Some(if kind.bubbles() { ValueLabelPosition::Center } else { ValueLabelPosition::Outside });
            }
        }
        read.push((order, read_series, color));
    }
    read.sort_by_key(|r| r.0);
    if !round(kind) {
        colors = read.iter().filter_map(|r| r.2).collect();
    }
    let mut series: Vec<ChartSeries> = read.into_iter().map(|r| r.1).collect();
    let n = categories.len().max(series.iter().map(|s| s.values.len()).max().unwrap_or(0));
    categories.resize(n, String::new());
    for s in &mut series {
        s.values.resize(n, None);
    }
    let mut look = mk_model::ChartLook::default();
    if kind.bubbles() {
        look.negative_bubbles = val_attr(parts[0].1, "showNegBubbles").is_some_and(|v| v == "1" || v == "true");
        if val_attr(parts[0].1, "sizeRepresents") == Some("w") {
            look.bubble_size = BubbleSize::Diameter;
        }
    }
    // Цвета, которые наша выгрузка взяла у темы, — снова цвета темы.
    let theme_from = root.child("extLst").and_then(|e| e.children_named("ext").find(|e| e.attr("uri") == Some(THEME_COLORS_EXT))).and_then(|e| e.child("themeColors")).and_then(|t| t.attr_i64("from"));
    if let Some(from) = theme_from {
        colors.truncate(from.max(0) as usize);
    }
    Some(ChartObject { kind, categories, series, colors, legend: chart.child("legend").is_some(), look, axes: if round(kind) { Default::default() } else { super::chart_axes::read_axes(plot, kind) }, data_orientation: Default::default(), segments })
}

#[cfg(test)]
mod tests {
    use super::column;

    #[test]
    fn foreign_label_formats_keep_type_digits_and_text() {
        use mk_model::NumberFormat;
        let (f, n) = super::read_label_format("0.0%");
        assert_eq!((f, n.decimals, n.thousands), (NumberFormat::Percent, Some(1), false));
        let (f, n) = super::read_label_format("#,##0 \"₽\"");
        assert_eq!((f, n.decimals, n.thousands, n.suffix.as_str()), (NumberFormat::Currency, Some(0), true, ""));
        let (f, n) = super::read_label_format("\"$\"#,##0.00");
        assert_eq!((f, n.decimals, n.prefix.as_str()), (NumberFormat::Number, Some(2), "$"));
        let (f, n) = super::read_label_format("$#,##0.00_);($#,##0.00)");
        assert_eq!((f, n.decimals, n.prefix.as_str(), n.negative_parens), (NumberFormat::Number, Some(2), "$", true));
        let (f, n) = super::read_label_format("0.000E+00");
        assert_eq!((f, n.decimals), (NumberFormat::Scientific, Some(3)));
        let (f, _) = super::read_label_format("# ?/?");
        assert_eq!(f, NumberFormat::Fraction);
    }

    #[test]
    fn currency_sign_of_the_document_region_is_currency_a_foreign_one_stays_text() {
        use mk_model::{DocumentLocale, NumberFormat};
        let id = DocumentLocale { language: Some("ru".into()), region: Some("ID".into()) };
        let (f, n) = id.run(|| super::read_label_format("\"Rp\"#,##0"));
        assert_eq!((f, n.decimals, n.prefix.as_str()), (NumberFormat::Currency, Some(0), ""));
        let (f, n) = id.run(|| super::read_label_format("#,##0\" Rp\""));
        assert_eq!((f, n.suffix.as_str()), (NumberFormat::Currency, ""));
        let us = DocumentLocale { language: Some("en".into()), region: Some("US".into()) };
        assert_eq!(us.run(|| super::read_label_format("\"$\"#,##0.00")).0, NumberFormat::Currency);
        let (f, n) = super::read_label_format("\"$\"#,##0.00");
        assert_eq!((f, n.prefix.as_str()), (NumberFormat::Number, "$"), "в рублёвом документе «$» — текст");
    }

    #[test]
    fn old_line_markers_of_ours_read_as_no_symbols_and_foreign_circles_stay() {
        // Прежние наши выгрузки писали у каждой линии <c:marker><c:symbol val="circle"/></c:marker> — точек не было.
        use mk_model::*;
        let c = ChartObject {
            kind: ChartKind::Line,
            categories: vec!["А".into(), "Б".into()],
            series: vec![ChartSeries { name: "Ряд".into(), values: vec![Some(1.0), Some(2.0)], ..Default::default() }],
            colors: Vec::new(),
            legend: false,
            look: ChartLook::default(),
            axes: Default::default(),
            data_orientation: Default::default(),
            segments: None,
        };
        let xml = super::chart_xml(&c);
        let (a, b) = (xml.find("<c:marker>").unwrap(), xml.find("</c:marker>").unwrap() + "</c:marker>".len());
        let with = |marker: &str| super::read_chart(&super::super::xml::parse(format!("{}{marker}{}", &xml[..a], &xml[b..]).as_bytes()).unwrap()).unwrap().series[0].clone();
        assert_eq!(with(r#"<c:marker><c:symbol val="circle"/></c:marker>"#).symbol, None);
        let foreign = with(r#"<c:marker><c:symbol val="circle"/><c:size val="7"/></c:marker>"#);
        assert_eq!((foreign.symbol, foreign.symbol_size), (Some(DataSymbol::Circle), Some(7.0)));
        let auto = with(r#"<c:marker><c:symbol val="square"/><c:size val="13"/></c:marker>"#);
        assert_eq!((auto.symbol, auto.symbol_size), (Some(DataSymbol::Square), None));
    }

    #[test]
    fn sheet_columns_go_past_z() {
        assert_eq!([column(0), column(1), column(25), column(26), column(27)], ["A", "B", "Z", "AA", "AB"].map(String::from));
    }
}

/// «Место» метки значения в PPTX: у столбцов внутри и снаружи, у линий над и под точкой; у областей места нет.
/// У столбцов с накоплением «Снаружи» нельзя — ставится «Сверху».
fn label_place(kind: ChartKind, pos: ValueLabelPosition) -> Option<&'static str> {
    if kind.bars() {
        return Some(match pos {
            ValueLabelPosition::Outside if !kind.stacked() => "outEnd",
            ValueLabelPosition::Outside | ValueLabelPosition::Inside => "inEnd",
            ValueLabelPosition::Center => "ctr",
            ValueLabelPosition::Bottom => "inBase",
        });
    }
    (kind == ChartKind::Line).then_some(match pos {
        ValueLabelPosition::Outside => "t",
        ValueLabelPosition::Center => "ctr",
        ValueLabelPosition::Inside | ValueLabelPosition::Bottom => "b",
    })
}

/// Место метки из c:dLblPos; нет — «Снаружи».
fn read_place(at: Option<&str>) -> ValueLabelPosition {
    match at {
        Some("inEnd") => ValueLabelPosition::Inside,
        Some("inBase" | "b") => ValueLabelPosition::Bottom,
        Some("ctr") => ValueLabelPosition::Center,
        _ => ValueLabelPosition::Outside,
    }
}

/// Есть метки, чьё «Место» PPTX не передаёт (линия «Сверху», области, накопление «Снаружи»), — для отчёта экспорта.
pub(crate) fn label_places_lost(c: &ChartObject) -> bool {
    !c.kind.xy() && !round(c.kind) && c.series.iter().enumerate().any(|(s, series)| series.labels.is_some_and(|pos| label_place(c.series_kind(s), pos).map(|at| read_place(Some(at))) != Some(pos)))
}

/// Формат Excel меток для PowerPoint: «Тип данных», знаки, тысячи, минус в скобках, префикс и суффикс;
/// умолчание «Число» — без формата. «Авто» знаков у числа и процентов — General.
fn label_format_code(series: &ChartSeries) -> Option<String> {
    let (f, n) = (series.label_format, &series.label_number);
    if f == NumberFormat::Number && n.decimals.is_none() && n.thousands && !n.negative_parens && n.prefix.is_empty() && n.suffix.is_empty() {
        return None;
    }
    Some(format_code(f, n))
}

/// Формат Excel по «Типу данных» и числу: знаки, тысячи, минус в скобках, префикс и суффикс.
/// «Валюта» — знак и число знаков региона документа, как у нас на слайде.
pub(crate) fn format_code(f: NumberFormat, n: &LabelNumber) -> String {
    let currency = mk_model::current_currency();
    let quote = |t: &str| if t.is_empty() { String::new() } else { format!("\"{}\"", t.replace('"', "")) };
    let base = if n.thousands { "#,##0" } else { "0" };
    let fixed = |d: u8| format!("{base}{}", if d > 0 { format!(".{}", "0".repeat(d as usize)) } else { String::new() });
    let digits = match f {
        NumberFormat::Scientific => match n.decimals.unwrap_or(2) {
            0 => "0E+00".to_string(),
            d => format!("0.{}E+00", "0".repeat(d as usize)),
        },
        NumberFormat::Fraction => "# ?/?".to_string(),
        NumberFormat::Currency => fixed(n.decimals.unwrap_or(currency.digits)),
        NumberFormat::Number | NumberFormat::Percent => n.decimals.map_or_else(|| "General".to_string(), fixed),
    };
    let unit = match f {
        NumberFormat::Currency => format!("\" {}\"", currency.symbol.replace('"', "")),
        NumberFormat::Percent => "\" %\"".to_string(),
        _ => String::new(),
    };
    let (pre, post) = (quote(&n.prefix), quote(&n.suffix));
    let positive = format!("{pre}{digits}{unit}{post}");
    if n.negative_parens { format!("{positive};{pre}({digits}{unit}){post}") } else { positive }
}

/// «Угол поворота» круговой (против часовой) — в c:firstSliceAng PowerPoint (по часовой от 12 часов).
fn first_slice_angle(c: &ChartObject) -> i64 {
    let rot = c.segments.as_ref().map_or(0.0, |s| s.rotation);
    ((360.0 - rot.round()).rem_euclid(360.0)) as i64
}

const DASHES: [DashStyle; 5] = [DashStyle::Solid, DashStyle::Dash, DashStyle::Dot, DashStyle::LongDash, DashStyle::RoundDot];

/// Вид линии выноски в расширении «Сегментов».
fn dash_key(d: DashStyle) -> &'static str {
    match d {
        DashStyle::Solid => "solid",
        DashStyle::Dash => "dash",
        DashStyle::Dot => "dot",
        DashStyle::LongDash => "longDash",
        DashStyle::RoundDot => "roundDot",
        _ => "solid",
    }
}

/// Расширение c:dLbls круговой с точными «Сегментами» MyKeynote.
const SEGMENTS_EXT: &str = "{2C6E0B71-93F4-4D2A-A8E5-51B7C40D9E62}";

/// Метки долей круговой: белые по центру долей, имя категории и значение или доля; точные «Сегменты» — в расширении.
/// `pie` — круговая: у кольцевой (doughnutChart) PowerPoint c:dLblPos не принимает.
fn write_pie_labels(x: &mut Xml, seg: &PieSegments, pie: bool) {
    let percent = seg.format == NumberFormat::Percent;
    x.el("c:dLbls", &[], |x| {
        let n = &seg.number;
        if percent {
            let d = n.decimals.unwrap_or(0);
            let digits = if d > 0 { format!("0.{}", "0".repeat(d as usize)) } else { "0".into() };
            x.empty("c:numFmt", &[("formatCode", format!("{digits}%")), ("sourceLinked", "0".into())]);
        } else if let Some(code) = label_format_code(&ChartSeries { label_format: seg.format, label_number: n.clone(), ..Default::default() }) {
            x.empty("c:numFmt", &[("formatCode", code), ("sourceLinked", "0".into())]);
        }
        x.el("c:txPr", &[], |x| {
            x.empty("a:bodyPr", &[]);
            x.empty("a:lstStyle", &[]);
            x.el("a:p", &[], |x| {
                x.el("a:pPr", &[], |x| x.el("a:defRPr", &[], |x| x.el("a:solidFill", &[], |x| val(x, "a:srgbClr", "FFFFFF"))));
                x.empty("a:endParaRPr", &[("lang", "ru-RU".into())]);
            });
        });
        if pie {
            val(x, "c:dLblPos", "ctr");
        }
        val(x, "c:showLegendKey", 0);
        val(x, "c:showVal", u8::from(seg.values && !percent));
        val(x, "c:showCatName", u8::from(seg.names));
        val(x, "c:showSerName", 0);
        val(x, "c:showPercent", u8::from(seg.values && percent));
        val(x, "c:showBubbleSize", 0);
        val(x, "c:showLeaderLines", u8::from(seg.leader.show));
        // Вид линий выноски: цвет, толщина и штрих — PowerPoint хранит; «Косую» и концы — нет (отчёт экспорта).
        let st = &seg.leader.stroke;
        x.el("c:leaderLines", &[], |x| {
            x.el("c:spPr", &[], |x| {
                let mut ln = vec![("w", ((st.width * 12700.0).round() as i64).to_string())];
                if st.dash == DashStyle::RoundDot {
                    ln.push(("cap", "rnd".into()));
                }
                x.el("a:ln", &ln, |x| {
                    x.el("a:solidFill", &[], |x| {
                        if st.color.a == 255 {
                            val(x, "a:srgbClr", hex(st.color));
                        } else {
                            let alpha = (f64::from(st.color.a) / 255.0 * 100_000.0).round() as i64;
                            x.el("a:srgbClr", &[("val", hex(st.color))], |x| val(x, "a:alpha", alpha));
                        }
                    });
                    if let Some(d) = dash_name(st.dash) {
                        x.empty("a:prstDash", &[("val", d.into())]);
                    }
                });
            });
        });
        let flag = |b: bool| (if b { "1" } else { "0" }).to_string();
        let l = &seg.leader;
        let mut attrs = vec![
            ("names", flag(seg.names)),
            ("values", flag(seg.values)),
            ("format", format_name(seg.format).to_string()),
            ("thousands", flag(n.thousands)),
            ("negativeParens", flag(n.negative_parens)),
            ("prefix", n.prefix.clone()),
            ("suffix", n.suffix.clone()),
            ("labelDistance", seg.label_distance.to_string()),
            ("explode", seg.explode.to_string()),
            ("rotation", seg.rotation.to_string()),
            ("leader", flag(l.show)),
            ("leaderKind", (if l.kind == LeaderKind::Angled { "angled" } else { "straight" }).to_string()),
            ("leaderColor", l.stroke.color.to_hex()),
            ("leaderWidth", l.stroke.width.to_string()),
            ("leaderDash", dash_key(l.stroke.dash).to_string()),
            ("leaderStart", l.start.key().to_string()),
            ("leaderEnd", l.end.key().to_string()),
        ];
        if let Some(d) = n.decimals {
            attrs.push(("decimals", d.to_string()));
        }
        x.el("c:extLst", &[], |x| {
            x.el("c:ext", &[("uri", SEGMENTS_EXT.to_string()), ("xmlns:mk", NS_MK.to_string())], |x| x.empty("mk:segments", &attrs));
        });
    });
}

/// «Сегменты» круговой: наши — точно из расширения; чужие — метки, поворот и сдвиг долей; ничего нет — `None`.
fn read_pie_segments(part: &El, ser: &El) -> Option<PieSegments> {
    let labels = ser.child("dLbls");
    if let Some(el) = labels.and_then(|l| l.child("extLst")).and_then(|e| e.children_named("ext").find(|e| e.attr("uri") == Some(SEGMENTS_EXT))).and_then(|e| e.child("segments")) {
        let on = |name: &str, default: bool| el.attr(name).map_or(default, |v| v == "1" || v == "true");
        let num = |name: &str, default: f64| el.attr_f64(name).filter(|v| v.is_finite()).unwrap_or(default);
        return Some(PieSegments {
            names: on("names", false),
            values: on("values", true),
            format: read_format_name(el.attr("format").unwrap_or_default()),
            number: LabelNumber {
                decimals: el.attr_i64("decimals").map(|d| d.clamp(0, 10) as u8),
                thousands: on("thousands", true),
                negative_parens: on("negativeParens", false),
                prefix: el.attr("prefix").unwrap_or_default().to_string(),
                suffix: el.attr("suffix").unwrap_or_default().to_string(),
                autofit: true,
            },
            label_distance: num("labelDistance", 67.0).clamp(30.0, 200.0),
            explode: num("explode", 0.0).clamp(0.0, 400.0),
            rotation: num("rotation", 0.0),
            leader: {
                let d = PieLeaderLines::default();
                let end = |name: &str, default: LineEnd| el.attr(name).and_then(LineEnd::from_key).unwrap_or(default);
                PieLeaderLines {
                    show: on("leader", d.show),
                    kind: if el.attr("leaderKind") == Some("angled") { LeaderKind::Angled } else { LeaderKind::Straight },
                    stroke: Stroke {
                        color: el.attr("leaderColor").and_then(Color::parse).unwrap_or(d.stroke.color),
                        width: num("leaderWidth", d.stroke.width).clamp(0.0, 100.0),
                        dash: DASHES.into_iter().find(|k| Some(dash_key(*k)) == el.attr("leaderDash")).unwrap_or_default(),
                    },
                    start: end("leaderStart", d.start),
                    end: end("leaderEnd", d.end),
                }
            },
            label_font_scale: None,
        });
    }
    let on = |tag: &str| labels.and_then(|l| l.child(tag)).and_then(|v| v.attr("val")).is_some_and(|v| v == "1" || v == "true");
    let (names, value, percent) = (on("showCatName"), on("showVal"), on("showPercent"));
    let angle = part.child("firstSliceAng").and_then(|a| a.attr_f64("val")).unwrap_or(0.0);
    let explode = ser.child("explosion").and_then(|a| a.attr_f64("val")).unwrap_or(0.0).clamp(0.0, 400.0);
    if !names && !value && !percent && angle == 0.0 && explode == 0.0 {
        return None;
    }
    let mut seg = PieSegments { names, values: value || percent, explode, rotation: (360.0 - angle).rem_euclid(360.0), ..PieSegments::default() };
    // c:showLeaderLines нет — у PowerPoint линии выноски по умолчанию включены.
    if let Some(ln) = labels.and_then(|l| l.path(&["leaderLines", "spPr", "ln"])) {
        let st = &mut seg.leader.stroke;
        if let Some(w) = ln.attr_i64("w") {
            st.width = (w as f64 / 12700.0).clamp(0.0, 100.0);
        }
        if let Some(clr) = ln.path(&["solidFill", "srgbClr"]) {
            if let Some(c) = clr.attr("val").and_then(|v| Color::parse(&format!("#{v}"))).map(crate::pptx::file_colors::from_file) {
                let a = clr.child("alpha").and_then(|a| a.attr_i64("val")).map_or(255, |v| (v.clamp(0, 100_000) as f64 / 100_000.0 * 255.0).round() as u8);
                st.color = Color { a, ..c };
            }
        }
        st.dash = ln.child("prstDash").and_then(|d| d.attr("val")).map_or(DashStyle::Solid, dash_from_name);
        if st.dash == DashStyle::Dot && ln.attr("cap") == Some("rnd") {
            st.dash = DashStyle::RoundDot;
        }
    }
    seg.leader.show = labels.and_then(|l| l.child("showLeaderLines")).and_then(|v| v.attr("val")).is_none_or(|v| v == "1" || v == "true");
    if !percent {
        let code = labels.and_then(|l| l.child("numFmt")).and_then(|f| f.attr("formatCode"));
        (seg.format, seg.number) = code.map_or((NumberFormat::Number, LabelNumber::default()), read_label_format);
    }
    Some(seg)
}

fn read_format_name(name: &str) -> NumberFormat {
    match name {
        "currency" => NumberFormat::Currency,
        "percent" => NumberFormat::Percent,
        "fraction" => NumberFormat::Fraction,
        "scientific" => NumberFormat::Scientific,
        _ => NumberFormat::Number,
    }
}

/// Расширение c:dLbls с точным числом меток MyKeynote: PowerPoint его пропускает.
const THEME_COLORS_EXT: &str = "{9B4E27C1-6D3A-4F58-B0E2-1A7C5D83F946}";
const LABELS_EXT: &str = "{6F1B9C3E-4A0D-4E57-9B1E-7D3C2A51B0F4}";
const NS_MK: &str = "https://kurilov.cloud/mykeynote/chart";

fn format_name(f: NumberFormat) -> &'static str {
    match f {
        NumberFormat::Number => "number",
        NumberFormat::Currency => "currency",
        NumberFormat::Percent => "percent",
        NumberFormat::Fraction => "fraction",
        NumberFormat::Scientific => "scientific",
    }
}

/// «Тип данных» и число меток, если не умолчание, — в расширение (знаки «Авто», «Автоподбор» Excel не хранит).
fn write_label_number(x: &mut Xml, series: &ChartSeries) {
    let (f, n) = (series.label_format, &series.label_number);
    if f == NumberFormat::Number && n.is_default() {
        return;
    }
    let flag = |b: bool| (if b { "1" } else { "0" }).to_string();
    let mut attrs = vec![("format", format_name(f).to_string()), ("thousands", flag(n.thousands)), ("negativeParens", flag(n.negative_parens)), ("prefix", n.prefix.clone()), ("suffix", n.suffix.clone()), ("autofit", flag(n.autofit))];
    if let Some(d) = n.decimals {
        attrs.push(("decimals", d.to_string()));
    }
    x.el("c:extLst", &[], |x| {
        x.el("c:ext", &[("uri", LABELS_EXT.to_string()), ("xmlns:mk", NS_MK.to_string())], |x| x.empty("mk:labelNumber", &attrs));
    });
}

fn read_label_number(labels: &El) -> Option<(NumberFormat, LabelNumber)> {
    let el = labels.child("extLst")?.children_named("ext").find(|e| e.attr("uri") == Some(LABELS_EXT))?.child("labelNumber")?;
    let format = read_format_name(el.attr("format")?);
    let on = |name: &str, default: bool| el.attr(name).map_or(default, |v| v == "1" || v == "true");
    let number = LabelNumber {
        decimals: el.attr_i64("decimals").map(|d| d.clamp(0, 10) as u8),
        thousands: on("thousands", true),
        negative_parens: on("negativeParens", false),
        prefix: el.attr("prefix").unwrap_or_default().to_string(),
        suffix: el.attr("suffix").unwrap_or_default().to_string(),
        autofit: on("autofit", true),
    };
    Some((format, number))
}

/// «Тип данных» и число меток из формата Excel — нашего или чужого: текст в кавычках, символы валют,
/// `\x` и `[$₽-419]` до цифр — префикс, после — суффикс; `%`, `₽`, `E+00`, `?/?` дают тип.
pub(crate) fn read_label_format(code: &str) -> (NumberFormat, LabelNumber) {
    let mut n = LabelNumber::default();
    let mut sections = code.split(';');
    let first = sections.next().unwrap_or_default();
    n.negative_parens = sections.next().is_some_and(|neg| neg.contains('('));
    let general = first.to_ascii_lowercase().find("general");
    let (mut pre, mut core, mut post) = (String::new(), String::new(), String::new());
    let mut chars = first.char_indices().peekable();
    while let Some((at, ch)) = chars.next() {
        if general == Some(at) {
            core.push_str("General");
            for _ in 0..6 {
                chars.next();
            }
            continue;
        }
        let seen = !core.is_empty();
        let text: Option<String> = match ch {
            '"' => Some(chars.by_ref().map(|(_, c)| c).take_while(|&c| c != '"').collect()),
            '\\' => chars.next().map(|(_, c)| c.to_string()),
            '_' | '*' => {
                chars.next();
                None
            }
            '[' => {
                let inner: String = chars.by_ref().map(|(_, c)| c).take_while(|&c| c != ']').collect();
                inner.strip_prefix('$').map(|t| t.split('-').next().unwrap_or_default().to_string())
            }
            '0' | '#' | '?' | '.' | ',' | '/' => {
                core.push(ch);
                None
            }
            'E' | 'e' if seen => {
                core.push('E');
                if let Some(&(_, sign @ ('+' | '-'))) = chars.peek() {
                    core.push(sign);
                    chars.next();
                }
                None
            }
            ' ' if seen && chars.peek().is_some_and(|&(_, c)| matches!(c, '0' | '#' | '?')) => {
                core.push(' ');
                None
            }
            c => Some(c.to_string()),
        };
        if let Some(t) = text {
            if core.is_empty() { pre.push_str(&t) } else { post.push_str(&t) }
        }
    }
    let mut format = NumberFormat::Number;
    if core.contains('E') {
        format = NumberFormat::Scientific;
    } else if core.contains('/') {
        format = NumberFormat::Fraction;
    }
    // Знак процента, рубля или валюты региона документа у цифр — тип данных, не текст.
    // Чужой знак («$» в рублёвом документе) остаётся текстом: «Валюта» у нас — только своего региона.
    let region = mk_model::current_currency().symbol;
    for (unit, kind) in [("%", NumberFormat::Percent), ("₽", NumberFormat::Currency), ("р.", NumberFormat::Currency), ("руб.", NumberFormat::Currency), (region, NumberFormat::Currency)] {
        if format != NumberFormat::Number {
            break;
        }
        let trimmed = post.trim_start();
        if let Some(rest) = trimmed.strip_prefix(unit) {
            post = rest.to_string();
            format = kind;
        } else if let Some(rest) = pre.trim_end().strip_suffix(unit) {
            pre = rest.to_string();
            format = kind;
        }
    }
    let blank = |t: String| if t.trim().is_empty() { String::new() } else { t };
    (n.prefix, n.suffix) = (blank(pre), blank(post));
    if core != "General" {
        let digits = core.split('E').next().unwrap_or_default();
        n.thousands = digits.contains(',');
        if format != NumberFormat::Fraction {
            n.decimals = Some(digits.split_once('.').map_or(0, |(_, f)| f.chars().filter(|c| *c == '0').count().min(10) as u8));
        }
    }
    (format, n)
}
