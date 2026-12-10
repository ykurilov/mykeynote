//! Диаграмма для агента: addChart и поля диаграммы в `update` — вид, данные
//! (категории и серии, как окно «Править данные» Keynote), цвета, легенда,
//! вид («Диаграмма»), оси («Оси») и подписи значений («Серии»).
use serde_json::Value;

use mk_model::*;

use crate::output::{AResult, AgentError};
use crate::values::{parse_color, parse_line_end, parse_stroke, Fields};

/// Поля диаграммы в `addChart` и `update`.
pub(super) const CHART_FIELDS: &[&str] = &["kind", "categories", "series", "colors", "legend", "look", "axes", "valueLabels", "seriesIn", "valueLabelFormat", "valueLabelNumber", "trendLines", "trendOptions", "errorBars", "errorOptions", "seriesKind", "seriesAxis", "symbol", "symbolSize", "connect", "lineWidth", "xErrorBars", "xErrorOptions", "nameLabels", "segments"];

const KINDS: &[(&str, ChartKind)] = &[
    ("column", ChartKind::Column),
    ("bar", ChartKind::Bar),
    ("line", ChartKind::Line),
    ("area", ChartKind::Area),
    ("pie", ChartKind::Pie),
    ("donut", ChartKind::Donut),
    ("stackedColumn", ChartKind::StackedColumn),
    ("stackedBar", ChartKind::StackedBar),
    ("stackedArea", ChartKind::StackedArea),
    ("scatter", ChartKind::Scatter), ("bubble", ChartKind::Bubble), ("mixed", ChartKind::Mixed), ("twoAxis", ChartKind::TwoAxis),
];

pub(crate) fn kind_name(kind: ChartKind) -> &'static str {
    KINDS.iter().find(|(_, k)| *k == kind).map(|(n, _)| *n).unwrap_or("column")
}

pub(super) fn parse_kind(v: &str) -> AResult<ChartKind> {
    KINDS.iter().find(|(n, _)| *n == v).map(|(_, k)| *k).ok_or_else(|| {
        AgentError::new(format!("unknown chart kind '{v}': {}", KINDS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")))
    })
}

/// Набор цветов страницы `n` (1–6) окна «Диаграмма» на панели, как `chartStyles` в
/// app/src/editor/logic/chart.ts: цвета диаграмм темы, оттенки первого, зелёные, тёплые, лиловые, серые.
pub(super) fn color_set(theme: &Theme, n: u64) -> AResult<Vec<Color>> {
    color_set_of(theme.palette.chart_colors(), n)
}

fn color_set_of(accents: &[Color], n: u64) -> AResult<Vec<Color>> {
    let a = |i: usize| accents.get(i % accents.len().max(1)).map_or(Color::rgb(0x80, 0x80, 0x80), |c| Color::rgb(c.r, c.g, c.b));
    let mix = |c: Color, to: Color, t: f64| {
        let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round().clamp(0.0, 255.0) as u8;
        Color::rgb(m(c.r, to.r), m(c.g, to.g), m(c.b, to.b))
    };
    let hex = |list: &[u32]| list.iter().map(|v| Color::rgb((v >> 16) as u8, (v >> 8) as u8, *v as u8)).collect::<Vec<_>>();
    Ok(match n {
        1 => (0..6).map(a).collect(),
        2 => {
            let c = a(0);
            let mut v = vec![mix(c, Color::WHITE, 0.25), c];
            v.extend([0.27, 0.52, 0.65, 0.82].map(|t| mix(c, Color::BLACK, t)));
            v
        }
        3 => [vec![a(1)], hex(&[0x357975, 0x54ae32, 0x6ce4cf, 0x306f1d, 0x4ba59d])].concat(),
        4 => hex(&[0xefbd40, 0xf09837, 0xec612a, 0xdb3b26, 0xa62a17, 0x7d1e0f]),
        5 => hex(&[0xbb3979, 0x7a448c, 0xde68a5, 0x8c275c, 0x9672c5, 0xb998e3]),
        6 => hex(&[0x53585e, 0x7a8088, 0xa8abaf, 0x1d1d1e, 0x8e939e, 0x323232]),
        _ => return Err(AgentError::new("colorSet: 1–6 (page of the toolbar Chart window)")),
    })
}

/// Применить поля диаграммы; данные проверяются вместе: у каждой серии по значению на категорию.
pub(super) fn apply_chart_fields(c: &mut ChartObject, f: &Fields, theme: &Theme) -> AResult<()> {
    if let Some(k) = f.str("kind")? {
        c.kind = parse_kind(k)?;
    }
    if let Some(v) = f.str("seriesIn")? {
        c.set_data_orientation(match v {
            "rows" => ChartDataOrientation::Rows,
            "columns" => ChartDataOrientation::Columns,
            _ => return Err(AgentError::new(format!("seriesIn: rows|columns, got '{v}'"))),
        });
    }
    if let Some(list) = f.array("categories")? {
        c.categories = list.iter().map(|v| match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        }).collect();
    }
    if let Some(list) = f.array("series")? {
        let old: Vec<Option<ValueLabelPosition>> = c.series.iter().map(|s| s.labels).collect();
        c.series = list
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let name = s.get("name").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| format!("Серия {}", i + 1));
                let values = s.get("values").and_then(Value::as_array).ok_or_else(|| AgentError::new(format!("series[{i}]: values:[number|null] is required")))?;
                let values = values
                    .iter()
                    .map(|v| match v {
                        Value::Null => Ok(None),
                        v => v.as_f64().filter(|n| n.is_finite()).map(Some).ok_or_else(|| AgentError::new(format!("series[{i}]: values must be numbers or null"))),
                    })
                    .collect::<AResult<Vec<_>>>()?;
                // X точек точечной и пузырьковой, размеры пузырей: по одному на значение, null — пустая ячейка.
                let per_point = |key: &str| -> AResult<Vec<Option<f64>>> {
                    match s.get(key).and_then(Value::as_array) {
                        None => Ok(Vec::new()),
                        Some(list) if list.len() > values.len() => Err(AgentError::new(format!("series[{i}]: {key} has {} entries for {} values", list.len(), values.len()))),
                        Some(list) => list
                            .iter()
                            .map(|v| match v {
                                Value::Null => Ok(None),
                                v => v.as_f64().filter(|n| n.is_finite()).map(Some).ok_or_else(|| AgentError::new(format!("series[{i}]: {key} must be numbers or null"))),
                            })
                            .collect(),
                    }
                };
                let x = per_point("x")?;
                let sizes = per_point("sizes")?;
                let labels = match s.get("labels") {
                    Some(v) => parse_label_position(v)?,
                    None => old.get(i).copied().flatten(),
                };
                Ok(ChartSeries { name, values, x, sizes, labels, ..Default::default() })
            })
            .collect::<AResult<Vec<_>>>()?;
    }
    if let Some(v) = f.get("colors") {
        c.colors = match v {
            Value::String(s) if s == "none" => Vec::new(),
            Value::Array(list) => list.iter().map(|c| parse_color(c, theme)).collect::<AResult<Vec<_>>>()?,
            _ => return Err(AgentError::new("colors: [color] or \"none\"")),
        };
    }
    if let Some(l) = f.bool("legend")? {
        c.legend = l;
    }
    if let Some(v) = f.get("look") {
        apply_look(&mut c.look, &Fields::of(v, "look")?, theme)?;
    }
    if let Some(v) = f.get("axes") {
        apply_axes(&mut c.axes, &Fields::of(v, "axes")?, theme)?;
    }
    if let Some(v) = f.get("valueLabels") {
        match v {
            Value::Array(list) => {
                if list.len() != c.series.len() {
                    return Err(AgentError::new(format!("valueLabels: {} entries for {} series", list.len(), c.series.len())));
                }
                for (s, v) in c.series.iter_mut().zip(list) {
                    s.labels = parse_label_position(v)?;
                }
            }
            v => {
                let pos = parse_label_position(v)?;
                c.series.iter_mut().for_each(|s| s.labels = pos);
            }
        }
    }
    if let Some(v) = f.get("valueLabelFormat") {
        per_series(c, v, "valueLabelFormat", |s, v| {
            s.label_format = parse_number_format(v, "valueLabelFormat")?;
            Ok(())
        })?;
    }
    if f.has("segments") {
        apply_segments(c, f.get("segments").unwrap_or(&Value::Null), theme)?;
    }
    if let Some(v) = f.get("valueLabelNumber") {
        per_series(c, v, "valueLabelNumber", |s, v| parse_label_number(&mut s.label_number, v))?;
    }
    if f.has("trendLines") {
        let v = f.get("trendLines").unwrap_or(&Value::Null);
        per_series(c, v, "trendLines", |s, v| {
            s.trend = match v.as_str() {
                None if v.is_null() => None,
                Some("none") => None,
                Some("linear") => Some(TrendLine::Linear),
                Some("logarithmic") => Some(TrendLine::Logarithmic),
                Some("polynomial") => Some(TrendLine::Polynomial),
                Some("power") => Some(TrendLine::Power),
                Some("exponential") => Some(TrendLine::Exponential),
                Some("movingAverage") => Some(TrendLine::MovingAverage),
                _ => return Err(AgentError::new(format!("trendLines: linear|logarithmic|polynomial|power|exponential|movingAverage|none, got {v}"))),
            };
            Ok(())
        })?;
    }
    if let Some(v) = f.get("trendOptions") {
        per_series(c, v, "trendOptions", |s, v| {
            let f = Fields::of(v, "trendOptions")?;
            f.allow(&["name", "order", "period", "equation", "rSquared", "color", "width"])?;
            let o = &mut s.trend_options;
            if f.has("name") {
                o.name = f.str("name")?.map(str::to_string);
            }
            if let Some(n) = f.num_in("order", 2.0, 6.0)? {
                o.order = n as u8;
            }
            if let Some(n) = f.num_in("period", 2.0, 100.0)? {
                o.period = n as u8;
            }
            if let Some(b) = f.bool("equation")? {
                o.equation = b;
            }
            if let Some(b) = f.bool("rSquared")? {
                o.r_squared = b;
            }
            if f.has("color") {
                o.color = match f.get("color") {
                    Some(Value::Null) | None => None,
                    Some(v) => Some(super::parse_color(v, theme)?),
                };
            }
            if f.has("width") {
                o.width = match f.get("width") {
                    Some(Value::Null) | None => None,
                    Some(_) => f.num_in("width", 0.25, 24.0)?,
                };
            }
            Ok(())
        })?;
    }
    if f.has("seriesKind") {
        let v = f.get("seriesKind").unwrap_or(&Value::Null);
        per_series(c, v, "seriesKind", |s, v| {
            s.kind = match v.as_str() {
                None if v.is_null() => None,
                Some("column") => Some(SeriesKind::Column),
                Some("line") => Some(SeriesKind::Line),
                Some("area") => Some(SeriesKind::Area),
                _ => return Err(AgentError::new(format!("seriesKind: column|line|area (mixed chart), got {v}"))),
            };
            Ok(())
        })?;
    }
    if f.has("seriesAxis") {
        let v = f.get("seriesAxis").unwrap_or(&Value::Null);
        per_series(c, v, "seriesAxis", |s, v| {
            s.axis = match v.as_str() {
                None if v.is_null() => None,
                Some("primary") => Some(SeriesAxis::Primary),
                Some("secondary") => Some(SeriesAxis::Secondary),
                _ => return Err(AgentError::new(format!("seriesAxis: primary|secondary (twoAxis chart), got {v}"))),
            };
            Ok(())
        })?;
    }
    if f.has("errorBars") {
        per_series(c, f.get("errorBars").unwrap_or(&Value::Null), "errorBars", |s, v| {
            s.error_bars = parse_error_bars(v, "errorBars")?;
            Ok(())
        })?;
    }
    if let Some(v) = f.get("errorOptions") {
        per_series(c, v, "errorOptions", |s, v| parse_error_options(&mut s.error_options, v, "errorOptions", true))?;
    }
    // Рассеивание, как у Keynote: погрешности по X, символы точек и соединительные линии.
    if f.has("xErrorBars") {
        per_series(c, f.get("xErrorBars").unwrap_or(&Value::Null), "xErrorBars", |s, v| {
            s.x_error_bars = parse_error_bars(v, "xErrorBars")?;
            Ok(())
        })?;
    }
    if let Some(v) = f.get("xErrorOptions") {
        per_series(c, v, "xErrorOptions", |s, v| parse_error_options(&mut s.x_error_options, v, "xErrorOptions", false))?;
    }
    if f.has("symbol") {
        per_series(c, f.get("symbol").unwrap_or(&Value::Null), "symbol", |s, v| {
            s.symbol = match v.as_str() {
                None if v.is_null() => None,
                Some("none") => Some(DataSymbol::None),
                Some("circle") => Some(DataSymbol::Circle),
                Some("triangle") => Some(DataSymbol::Triangle),
                Some("triangleDown") => Some(DataSymbol::TriangleDown),
                Some("square") => Some(DataSymbol::Square),
                Some("diamond") => Some(DataSymbol::Diamond),
                Some("cross") => Some(DataSymbol::Cross),
                Some("plus") => Some(DataSymbol::Plus),
                _ => return Err(AgentError::new(format!("symbol: none|circle|triangle|triangleDown|square|diamond|cross|plus, got {v}"))),
            };
            Ok(())
        })?;
    }
    if f.has("symbolSize") {
        per_series(c, f.get("symbolSize").unwrap_or(&Value::Null), "symbolSize", |s, v| {
            s.symbol_size = match v {
                Value::Null => None,
                v => match v.as_f64() {
                    Some(n) if (1.0..=100.0).contains(&n) => Some(n),
                    _ => return Err(AgentError::new(format!("symbolSize: 1–100 or null (auto), got {v}"))),
                },
            };
            Ok(())
        })?;
    }
    if f.has("connect") {
        per_series(c, f.get("connect").unwrap_or(&Value::Null), "connect", |s, v| {
            s.connect = match v.as_str() {
                None if v.is_null() => None,
                Some("none") => None,
                Some("straight") => Some(ConnectLine::Straight),
                Some("curved") => Some(ConnectLine::Curved),
                _ => return Err(AgentError::new(format!("connect: straight|curved|none, got {v}"))),
            };
            Ok(())
        })?;
    }
    if f.has("lineWidth") {
        per_series(c, f.get("lineWidth").unwrap_or(&Value::Null), "lineWidth", |s, v| {
            s.line_width = match v {
                Value::Null => None,
                v => match v.as_f64() {
                    Some(n) if (0.25..=24.0).contains(&n) => Some(n),
                    _ => return Err(AgentError::new(format!("lineWidth: 0.25–24 or null (auto), got {v}"))),
                },
            };
            Ok(())
        })?;
    }
    if f.has("nameLabels") {
        per_series(c, f.get("nameLabels").unwrap_or(&Value::Null), "nameLabels", |s, v| {
            s.name_labels = match v {
                Value::Null => false,
                Value::Bool(b) => *b,
                _ => return Err(AgentError::new(format!("nameLabels: true|false, got {v}"))),
            };
            Ok(())
        })?;
    }
    // У точечной категорий нет: строк данных столько, сколько точек у самой длинной серии.
    if c.kind.xy() {
        let n = c.series.iter().map(|s| s.values.len()).max().unwrap_or(0).max(c.categories.len());
        c.categories.resize(n, String::new());
        c.series.iter_mut().for_each(|s| s.values.resize(n, None));
    }
    let n = c.categories.len();
    if let Some((i, s)) = c.series.iter().enumerate().find(|(_, s)| s.values.len() != n) {
        return Err(AgentError::new(format!("series[{i}] has {} values, the chart has {n} categories", s.values.len())));
    }
    Ok(())
}

/// Вид из вкладки «Диаграмма»: граница, шрифт, углы, зазоры, фон, обводка.
fn apply_look(l: &mut ChartLook, f: &Fields, theme: &Theme) -> AResult<()> {
    f.allow(&["border", "font", "bold", "italic", "fontWeight", "fontScale", "cornerRadius", "outerCornersOnly", "barGap", "setGap", "background", "stroke", "bubbleSize", "negativeBubbles"])?;
    if let Some(b) = f.bool("border")? { l.border = b; }
    if let Some(v) = f.get("font") {
        l.font_family = match v {
            Value::Null => None,
            Value::String(s) if s == "none" || s.is_empty() => None,
            Value::String(s) => Some(s.clone()),
            _ => return Err(AgentError::new("look.font: family name or \"none\"")),
        };
    }
    if let Some(b) = f.bool("bold")? { l.bold = b; }
    if let Some(b) = f.bool("italic")? { l.italic = b; }
    if let Some(v) = f.get("fontWeight") {
        l.font_weight = match v {
            Value::Null => None,
            _ => Some(f.num_in("fontWeight", 100.0, 900.0)?.unwrap().round() as u16),
        };
    }
    if let Some(n) = f.num_in("fontScale", 0.25, 4.0)? { l.font_scale = n; }
    if let Some(n) = f.num_in("cornerRadius", 0.0, 1.0)? { l.corner_radius = n; }
    if let Some(b) = f.bool("outerCornersOnly")? { l.outer_corners_only = b; }
    if let Some(n) = f.num_in("barGap", 0.0, 5.0)? { l.bar_gap = n; }
    if let Some(n) = f.num_in("setGap", 0.0, 5.0)? { l.set_gap = n; }
    if let Some(v) = f.get("background") {
        l.background = match v {
            Value::Null => None,
            Value::String(s) if s == "none" => None,
            v => Some(parse_color(v, theme)?),
        };
    }
    if let Some(v) = f.get("stroke") { l.stroke = parse_stroke(v, theme)?; }
    if let Some(v) = f.get("bubbleSize") {
        l.bubble_size = match v.as_str() {
            Some("area") => BubbleSize::Area,
            Some("diameter") => BubbleSize::Diameter,
            _ => return Err(AgentError::new(format!("look.bubbleSize: area|diameter, got {v}"))),
        };
    }
    if let Some(b) = f.bool("negativeBubbles")? { l.negative_bubbles = b; }
    Ok(())
}

/// Поле серий: одно значение для всех или список по сериям.
fn per_series(c: &mut ChartObject, v: &Value, what: &str, mut set: impl FnMut(&mut ChartSeries, &Value) -> AResult<()>) -> AResult<()> {
    match v {
        Value::Array(list) => {
            if list.len() != c.series.len() {
                return Err(AgentError::new(format!("{what}: {} entries for {} series", list.len(), c.series.len())));
            }
            c.series.iter_mut().zip(list).try_for_each(|(s, v)| set(s, v))
        }
        v => c.series.iter_mut().try_for_each(|s| set(s, v)),
    }
}

fn parse_error_bars(v: &Value, what: &str) -> AResult<Option<ErrorBars>> {
    Ok(match v.as_str() {
        None if v.is_null() => None,
        Some("none") => None,
        Some("both") => Some(ErrorBars::Both),
        Some("positive") => Some(ErrorBars::Positive),
        Some("negative") => Some(ErrorBars::Negative),
        _ => return Err(AgentError::new(format!("{what}: both|positive|negative|none, got {v}"))),
    })
}

/// `autofit` — только у погрешностей по Y: у Keynote у погрешностей оси X «Автоподбора» нет.
fn parse_error_options(o: &mut ErrorOptions, v: &Value, what: &str, autofit: bool) -> AResult<()> {
    let f = Fields::of(v, what)?;
    f.allow(if autofit { &["use", "amount", "autofit"] } else { &["use", "amount"] })?;
    if let Some(u) = f.str("use")? {
        o.amount_from = match u {
            "fixed" => ErrorAmount::Fixed,
            "percent" => ErrorAmount::Percent,
            "standardDeviation" => ErrorAmount::StandardDeviation,
            "standardError" => ErrorAmount::StandardError,
            _ => return Err(AgentError::new(format!("{what}.use: fixed|percent|standardDeviation|standardError, got '{u}'"))),
        };
    }
    if let Some(a) = f.num_in("amount", 0.0, 1e9)? {
        o.amount = a;
    }
    if let Some(b) = f.bool("autofit")? {
        o.autofit = b;
    }
    Ok(())
}

/// Формат чисел меток: number|currency|percent|fraction|scientific; `what` — имя поля для ошибки.
fn parse_number_format(v: &Value, what: &str) -> AResult<NumberFormat> {
    Ok(match v.as_str() {
        Some("number") => NumberFormat::Number,
        Some("currency") => NumberFormat::Currency,
        Some("percent") => NumberFormat::Percent,
        Some("fraction") => NumberFormat::Fraction,
        Some("scientific") => NumberFormat::Scientific,
        _ => return Err(AgentError::new(format!("{what}: number|currency|percent|fraction|scientific, got {v}"))),
    })
}

/// «Сегменты» круговой и кольцевой: метки долей, их число и место, сдвиг и поворот долей; null — без меток.
fn apply_segments(c: &mut ChartObject, v: &Value, theme: &Theme) -> AResult<()> {
    if !c.kind.round() {
        return Err(AgentError::new("segments: pie and donut only"));
    }
    if v.is_null() {
        c.segments = None;
        return Ok(());
    }
    let f = Fields::of(v, "segments")?;
    f.allow(&["names", "values", "format", "number", "labelDistance", "explode", "rotation", "leader", "labelFontScale"])?;
    let mut s = c.pie_segments();
    if let Some(b) = f.bool("names")? { s.names = b; }
    if let Some(b) = f.bool("values")? { s.values = b; }
    if let Some(v) = f.get("format") { s.format = parse_number_format(v, "segments.format")?; }
    if let Some(v) = f.get("number") { parse_label_number(&mut s.number, v)?; }
    if let Some(n) = f.num_in("labelDistance", 30.0, 200.0)? { s.label_distance = n; }
    if let Some(n) = f.num_in("explode", 0.0, 100.0)? { s.explode = n; }
    if let Some(n) = f.num_in("rotation", 0.0, 360.0)? { s.rotation = n % 360.0; }
    if let Some(v) = f.get("leader") { apply_leader(&mut s.leader, v, theme)?; }
    if let Some(v) = f.get("labelFontScale") {
        s.label_font_scale = match v {
            Value::Null => None,
            _ => f.num_in("labelFontScale", 0.15, 4.0)?,
        };
    }
    c.segments = Some(s);
    Ok(())
}

/// «Линии выноски» долей: галочка, вид, обводка и концы; указанное меняется, остальное остаётся.
fn apply_leader(l: &mut PieLeaderLines, v: &Value, theme: &Theme) -> AResult<()> {
    let f = Fields::of(v, "segments.leader")?;
    f.allow(&["show", "kind", "color", "width", "dash", "start", "end"])?;
    if let Some(b) = f.bool("show")? { l.show = b; }
    match f.str("kind")? {
        None => {}
        Some("straight") => l.kind = LeaderKind::Straight,
        Some("angled") => l.kind = LeaderKind::Angled,
        Some(o) => return Err(AgentError::new(format!("bad segments.leader.kind '{o}': straight or angled"))),
    }
    if let Some(c) = f.get("color") { l.stroke.color = parse_color(c, theme)?; }
    if let Some(w) = f.num_in("width", 0.0, 100.0)? { l.stroke.width = w; }
    if let Some(d) = f.get("dash") {
        l.stroke.dash = parse_stroke(&serde_json::json!({ "dash": d }), theme)?.map_or(DashStyle::Solid, |s| s.dash);
    }
    if let Some(e) = f.str("start")? { l.start = parse_line_end(e)?; }
    if let Some(e) = f.str("end")? { l.end = parse_line_end(e)?; }
    Ok(())
}

/// «Число» меток значений: знаки (null — «Авто»), тысячи, минус в скобках, префикс, суффикс, автоподбор.
fn parse_label_number(n: &mut LabelNumber, v: &Value) -> AResult<()> {
    let f = Fields::of(v, "valueLabelNumber")?;
    f.allow(&["decimals", "thousands", "negativeParens", "prefix", "suffix", "autofit"])?;
    if f.has("decimals") {
        n.decimals = match f.get("decimals") {
            None | Some(Value::Null) => None,
            Some(_) => f.num_in("decimals", 0.0, 10.0)?.map(|d| d.round() as u8),
        };
    }
    if let Some(b) = f.bool("thousands")? {
        n.thousands = b;
    }
    if let Some(b) = f.bool("negativeParens")? {
        n.negative_parens = b;
    }
    if let Some(t) = f.str("prefix")? {
        n.prefix = t.to_string();
    }
    if let Some(t) = f.str("suffix")? {
        n.suffix = t.to_string();
    }
    if let Some(b) = f.bool("autofit")? {
        n.autofit = b;
    }
    Ok(())
}

fn parse_label_position(v: &Value) -> AResult<Option<ValueLabelPosition>> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) => match s.as_str() {
            "none" => Ok(None),
            "outside" => Ok(Some(ValueLabelPosition::Outside)),
            "inside" => Ok(Some(ValueLabelPosition::Inside)),
            "center" => Ok(Some(ValueLabelPosition::Center)),
            "bottom" => Ok(Some(ValueLabelPosition::Bottom)),
            _ => Err(AgentError::new(format!("value labels '{s}': outside, inside, center, bottom or none"))),
        },
        _ => Err(AgentError::new("value labels: outside, inside, center, bottom or none")),
    }
}

fn opt_title(f: &Fields, key: &str, to: &mut Option<String>) -> AResult<()> {
    if f.has(key) {
        *to = f.str(key)?.filter(|s| !s.is_empty()).map(str::to_string);
    }
    Ok(())
}

/// Вкладка «Оси»: `value` и `category`; null у числа или названия — убрать.
fn apply_axes(a: &mut ChartAxes, f: &Fields, theme: &Theme) -> AResult<()> {
    f.allow(&["value", "category"])?;
    if let Some(v) = f.get("value") {
        let f = Fields::of(v, "axes.value")?;
        f.allow(&["title", "labels", "gridlines", "axisLine", "min", "max", "steps", "decimals", "thousands", "prefix", "suffix", "showMin", "minorSteps", "minorGridlines", "scale", "format", "negativeParens", "labelAngle", "grid", "minorGrid", "ticks", "referenceLines"])?;
        let x = &mut a.value;
        opt_title(&f, "title", &mut x.title)?;
        if let Some(b) = f.bool("labels")? { x.labels = b; }
        if let Some(b) = f.bool("gridlines")? { x.gridlines = b; }
        if let Some(b) = f.bool("axisLine")? { x.axis_line = b; }
        if f.has("min") { x.min = f.num_in("min", -1e15, 1e15)?; }
        if f.has("max") { x.max = f.num_in("max", -1e15, 1e15)?; }
        if f.has("steps") {
            x.steps = f.uint("steps")?;
            if x.steps.is_some_and(|n| !(1..=50).contains(&n)) { return Err(AgentError::new("axes.value.steps must be 1..50")); }
        }
        if f.has("decimals") {
            x.decimals = f.uint("decimals")?.map(|d| d.min(10) as u8);
        }
        if let Some(b) = f.bool("thousands")? { x.thousands = b; }
        if f.has("prefix") { x.prefix = f.str("prefix")?.unwrap_or("").to_string(); }
        if f.has("suffix") { x.suffix = f.str("suffix")?.unwrap_or("").to_string(); }
        if let Some(b) = f.bool("showMin")? { x.show_min = b; }
        if f.has("minorSteps") {
            match f.uint("minorSteps")? {
                Some(n) if (1..=10).contains(&n) => x.minor_steps = n,
                _ => return Err(AgentError::new("axes.value.minorSteps must be 1..10")),
            }
        }
        if let Some(b) = f.bool("minorGridlines")? { x.minor_gridlines = b; }
        if let Some(s) = f.str("scale")? {
            x.scale = match s {
                "linear" => AxisScale::Linear,
                "logarithmic" => AxisScale::Logarithmic,
                _ => return Err(AgentError::new(format!("axes.value.scale: linear|logarithmic, got '{s}'"))),
            };
        }
        if let Some(s) = f.str("format")? {
            x.number_format = match s {
                "number" => NumberFormat::Number,
                "currency" => NumberFormat::Currency,
                "percent" => NumberFormat::Percent,
                "fraction" => NumberFormat::Fraction,
                "scientific" => NumberFormat::Scientific,
                _ => return Err(AgentError::new(format!("axes.value.format: number|currency|percent|fraction|scientific, got '{s}'"))),
            };
        }
        if let Some(b) = f.bool("negativeParens")? { x.negative_parens = b; }
        axis_look(&f, "axes.value", &mut x.label_angle, &mut x.ticks, &mut x.grid, theme)?;
        if let Some(v) = f.get("minorGrid") { apply_grid(&mut x.minor_grid, &Fields::of(v, "axes.value.minorGrid")?, theme)?; }
        if f.has("referenceLines") { x.reference_lines = reference_lines(f.get("referenceLines"), theme)?; }
        if let (Some(lo), Some(hi)) = (x.min, x.max) {
            if hi <= lo { return Err(AgentError::new("axes.value: max must be greater than min")); }
        }
    }
    if let Some(v) = f.get("category") {
        let f = Fields::of(v, "axes.category")?;
        f.allow(&["title", "labels", "gridlines", "axisLine", "seriesNames", "labelMode", "labelAngle", "grid", "ticks"])?;
        let x = &mut a.category;
        opt_title(&f, "title", &mut x.title)?;
        if let Some(b) = f.bool("labels")? { x.labels = b; }
        if let Some(b) = f.bool("gridlines")? { x.gridlines = b; }
        if let Some(b) = f.bool("axisLine")? { x.axis_line = b; }
        if let Some(b) = f.bool("seriesNames")? { x.series_names = b; }
        if let Some(s) = f.str("labelMode")? {
            x.label_mode = match s {
                "auto" => CategoryLabels::Auto,
                "all" => CategoryLabels::All,
                "last" => CategoryLabels::Last,
                _ => return Err(AgentError::new(format!("axes.category.labelMode: auto|all|last, got '{s}'"))),
            };
        }
        axis_look(&f, "axes.category", &mut x.label_angle, &mut x.ticks, &mut x.grid, theme)?;
    }
    Ok(())
}

/// «Базовые линии» оси значений: список целиком; null или [] — убрать все.
/// Каждая — `kind` average|median|minimum|maximum|custom (кроме custom — не больше одной), `name`, `showName`, `showValue`, `stroke`, `shadow`, у custom — `value`.
fn reference_lines(v: Option<&Value>, theme: &Theme) -> AResult<Vec<ReferenceLine>> {
    let Some(v) = v else { return Ok(Vec::new()) };
    let Value::Array(items) = v else { return Err(AgentError::new("axes.value.referenceLines must be a list")) };
    if items.len() > 10 { return Err(AgentError::new("axes.value.referenceLines: at most 10 lines")); }
    let mut out: Vec<ReferenceLine> = Vec::new();
    for item in items {
        let f = Fields::of(item, "axes.value.referenceLines[]")?;
        f.allow(&["kind", "name", "showName", "showValue", "value", "stroke", "shadow"])?;
        let kind = match f.str("kind")? {
            Some("average") => ReferenceKind::Average,
            Some("median") => ReferenceKind::Median,
            Some("minimum") => ReferenceKind::Minimum,
            Some("maximum") => ReferenceKind::Maximum,
            Some("custom") => ReferenceKind::Custom,
            other => return Err(AgentError::new(format!("axes.value.referenceLines[].kind: average|median|minimum|maximum|custom, got {other:?}"))),
        };
        if kind != ReferenceKind::Custom && out.iter().any(|l| l.kind == kind) {
            return Err(AgentError::new(format!("axes.value.referenceLines: each kind except custom only once, '{}' repeats", f.str("kind")?.unwrap_or(""))));
        }
        let mut line = ReferenceLine::new(kind);
        if let Some(s) = f.str("name")? { line.name = s.to_string(); }
        if let Some(b) = f.bool("showName")? { line.show_name = b; }
        if let Some(b) = f.bool("showValue")? { line.show_value = b; }
        if kind == ReferenceKind::Custom {
            line.value = f.num_in("value", -1e15, 1e15)?.ok_or_else(|| AgentError::new("axes.value.referenceLines: custom line needs a value"))?;
        }
        if let Some(sv) = f.get("stroke") { line.stroke = parse_stroke(sv, theme)?; }
        if let Some(b) = f.bool("shadow")? { line.shadow = b; }
        out.push(line);
    }
    Ok(out)
}

/// Общее у обеих осей: «Угол метки», «Деления» и вид основных линий сетки.
fn axis_look(f: &Fields, what: &str, angle: &mut LabelAngle, ticks: &mut TickMarks, grid: &mut GridLine, theme: &Theme) -> AResult<()> {
    if let Some(s) = f.str("labelAngle")? {
        *angle = match s {
            "horizontal" => LabelAngle::Horizontal,
            "leftVertical" => LabelAngle::LeftVertical,
            "leftDiagonal" => LabelAngle::LeftDiagonal,
            "rightDiagonal" => LabelAngle::RightDiagonal,
            "rightVertical" => LabelAngle::RightVertical,
            _ => return Err(AgentError::new(format!("{what}.labelAngle: horizontal|leftVertical|leftDiagonal|rightDiagonal|rightVertical, got '{s}'"))),
        };
    }
    if let Some(s) = f.str("ticks")? {
        *ticks = match s {
            "none" => TickMarks::None,
            "inside" => TickMarks::Inside,
            "center" => TickMarks::Center,
            "outside" => TickMarks::Outside,
            _ => return Err(AgentError::new(format!("{what}.ticks: none|inside|center|outside, got '{s}'"))),
        };
    }
    if let Some(v) = f.get("grid") {
        apply_grid(grid, &Fields::of(v, &format!("{what}.grid"))?, theme)?;
    }
    Ok(())
}

/// Вид линий сетки: `style` solid|dash|roundDash, `color` (null — по теме), `width` 0.25..20, `shadow`.
fn apply_grid(g: &mut GridLine, f: &Fields, theme: &Theme) -> AResult<()> {
    f.allow(&["style", "color", "width", "shadow"])?;
    if let Some(s) = f.str("style")? {
        g.style = match s {
            "solid" => LineStyle::Solid,
            "dash" => LineStyle::Dash,
            "roundDash" => LineStyle::RoundDash,
            _ => return Err(AgentError::new(format!("grid.style: solid|dash|roundDash, got '{s}'"))),
        };
    }
    match f.get("color") {
        Some(Value::Null) => g.color = None,
        Some(v) => g.color = Some(parse_color(v, theme)?),
        None => {}
    }
    if let Some(w) = f.num_in("width", 0.25, 20.0)? { g.width = w; }
    if let Some(b) = f.bool("shadow")? { g.shadow = b; }
    Ok(())
}

/// Строка диаграммы для `read`.
pub(crate) fn summary(c: &ChartObject) -> String {
    let series: Vec<&str> = c.series.iter().map(|s| s.name.as_str()).collect();
    format!(" chart {} {} categories, series {:?}{}", kind_name(c.kind), c.categories.len(), series, if c.legend { " legend" } else { "" }) + if c.data_orientation.is_rows() { "" } else { " series in columns" }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Общая таблица с `chartStyles` страницы: все шесть наборов на двух наборах акцентов.
    #[test]
    fn color_sets_match_the_shared_table() {
        let table: serde_json::Value = serde_json::from_str(include_str!("../../../../app/src/editor/logic/fixtures/chartColorSets.json")).unwrap();
        let color = |v: &serde_json::Value| {
            let n = u32::from_str_radix(&v.as_str().unwrap()[1..7], 16).unwrap();
            Color::rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
        };
        for case in table["cases"].as_array().unwrap() {
            let accents: Vec<Color> = case["accents"].as_array().unwrap().iter().map(color).collect();
            for (i, set) in case["sets"].as_array().unwrap().iter().enumerate() {
                let want: Vec<Color> = set.as_array().unwrap().iter().map(color).collect();
                assert_eq!(color_set_of(&accents, i as u64 + 1).unwrap(), want, "набор {}", i + 1);
            }
        }
        assert!(color_set_of(&[], 7).is_err());
    }
}
