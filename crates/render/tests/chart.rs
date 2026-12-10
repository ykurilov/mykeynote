//! Отрисовка диаграмм: шесть плоских видов, подписи категорий и легенда.
use std::sync::{Arc, OnceLock};

use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

const RED: Color = Color::rgb(230, 20, 20);
const BLUE: Color = Color::rgb(20, 40, 230);
const GREEN: Color = Color::rgb(20, 200, 40);

/// Диаграмма 800×500 в (100,100): две категории, серии «А» (красная) и «Б» (синяя).
fn chart(kind: ChartKind) -> ChartObject {
    ChartObject {
        kind,
        categories: vec!["Зима".into(), "Лето".into()],
        series: vec![
            ChartSeries { name: "А".into(), values: vec![Some(100.0), Some(50.0)], labels: None, ..Default::default() },
            ChartSeries { name: "Б".into(), values: vec![Some(25.0), None], labels: None, ..Default::default() },
        ],
        colors: vec![RED, BLUE],
        legend: true,
        look: ChartLook::default(),
        axes: Default::default(),
        data_orientation: Default::default(),
        segments: None,
    }
}

fn doc(c: ChartObject) -> Document {
    let mut p = new_presentation(default_theme());
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.layout = layout_ids::BLANK.into();
    slide.objects.clear();
    slide.objects.push(SlideObject::new(Frame { x: 100.0, y: 100.0, width: 800.0, height: 500.0, rotation: 0.0 }, ObjectContent::Chart(c)));
    Document { presentation: p, media: MediaLibrary::default() }
}

fn scene(d: &Document) -> Scene {
    slide_scene(&d.presentation, &d.presentation.slides[0], fonts(), &SceneOptions::default())
}

fn png(d: &Document) -> image::RgbaImage {
    let bytes = rasterize_png(&scene(d), &d.media, fonts(), 1920).unwrap();
    image::load_from_memory(&bytes).unwrap().to_rgba8()
}

fn texts(d: &Document) -> Vec<String> {
    fn walk(nodes: &[Node], out: &mut Vec<String>) {
        for n in nodes {
            match n {
                Node::Group(g) => walk(&g.children, out),
                Node::Glyphs(r) => out.push(r.text.clone()),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&scene(d).nodes, &mut out);
    out
}

/// Число пикселей цвета `c` (с допуском).
fn count(img: &image::RgbaImage, c: Color) -> usize {
    img.pixels().filter(|p| (p[0] as i32 - c.r as i32).abs() < 40 && (p[1] as i32 - c.g as i32).abs() < 40 && (p[2] as i32 - c.b as i32).abs() < 40).count()
}

/// Ограничивающий прямоугольник пикселей цвета `c`: (x0, y0, x1, y1).
fn bounds(img: &image::RgbaImage, c: Color) -> (u32, u32, u32, u32) {
    let mut b = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if (p[0] as i32 - c.r as i32).abs() < 40 && (p[1] as i32 - c.g as i32).abs() < 40 && (p[2] as i32 - c.b as i32).abs() < 40 {
            b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
        }
    }
    b
}

#[test]
fn column_chart_draws_series_bars_with_heights_by_value() {
    let img = png(&doc(ChartObject { legend: false, ..chart(ChartKind::Column) }));
    let (red, blue) = (bounds(&img, RED), bounds(&img, BLUE));
    assert!(count(&img, RED) > 0 && count(&img, BLUE) > 0);
    // Столбец 100 вчетверо выше столбца 25; низы на одной оси.
    let (rh, bh) = ((red.3 - red.1) as f32, (blue.3 - blue.1) as f32);
    assert!((rh / bh - 4.0).abs() < 0.5, "высоты {rh} и {bh}");
    assert!((red.3 as i32 - blue.3 as i32).abs() <= 2);
}

#[test]
fn bar_chart_draws_horizontal_bars() {
    let img = png(&doc(ChartObject { legend: false, ..chart(ChartKind::Bar) }));
    let (red, blue) = (bounds(&img, RED), bounds(&img, BLUE));
    let (rw, bw) = ((red.2 - red.0) as f32, (blue.2 - blue.0) as f32);
    assert!((rw / bw - 4.0).abs() < 0.5, "длины {rw} и {bw}");
    assert!((red.0 as i32 - blue.0 as i32).abs() <= 2, "начала полос на одной оси");
}

#[test]
fn stacked_column_puts_series_one_above_another() {
    let img = png(&doc(ChartObject { legend: false, ..chart(ChartKind::StackedColumn) }));
    let (red, blue) = (bounds(&img, RED), bounds(&img, BLUE));
    // Синий 25 стоит на красном 100 в той же колонке: низ синего — верх красного, ширины равны.
    assert!((blue.3 as i32 - red.1 as i32).abs() <= 3, "синий {blue:?} на красном {red:?}");
    assert!((blue.0 as i32 - red.0 as i32).abs() <= 2, "одна колонка");
    let (rh, bh) = ((red.3 - red.1) as f32, (blue.3 - blue.1) as f32);
    let first_col = (red.3 - blue.1) as f32;
    assert!(rh / bh > 1.5 && first_col > bh, "высоты {rh} {bh}");
}

#[test]
fn stacked_bar_and_area_stack_along_values() {
    let img = png(&doc(ChartObject { legend: false, ..chart(ChartKind::StackedBar) }));
    let (red, blue) = (bounds(&img, RED), bounds(&img, BLUE));
    assert!((blue.0 as i32 - red.2 as i32).abs() <= 3, "синяя полоса продолжает красную: {blue:?} {red:?}");
    let mut c = chart(ChartKind::StackedArea);
    c.legend = false;
    c.series[1].values = vec![Some(25.0), Some(25.0)];
    let img = png(&doc(c));
    let (red, blue) = (bounds(&img, RED), bounds(&img, BLUE));
    assert!(blue.1 < red.1, "синяя область над красной: {blue:?} {red:?}");
}

#[test]
fn line_and_area_charts_use_series_colors() {
    for kind in [ChartKind::Line, ChartKind::Area] {
        // Без легенды: цвета должны быть у самих серий; серии пересекаются, чтобы ни одна область не пряталась под другой целиком.
        let mut c = chart(kind);
        c.legend = false;
        c.series[1].values = vec![Some(150.0), Some(10.0)];
        let img = png(&doc(c));
        assert!(count(&img, RED) > 0, "{kind:?}: нет красной серии");
        assert!(count(&img, BLUE) > 0, "{kind:?}: нет синей серии");
    }
    // Область залита: красного у неё больше, чем у линии.
    let line = count(&png(&doc(chart(ChartKind::Line))), RED);
    let area = count(&png(&doc(chart(ChartKind::Area))), RED);
    assert!(area > line * 3, "линия {line}, область {area}");
}

#[test]
fn pie_shares_follow_first_series_and_donut_has_a_hole() {
    // Круговая: доли по первой серии — 100 и 50, т. е. 2:1.
    let img = png(&doc(chart(ChartKind::Pie)));
    let (red, blue) = (count(&img, RED) as f32, count(&img, BLUE) as f32);
    assert!((red / blue - 2.0).abs() < 0.3, "доли {red} и {blue}");
    let donut = png(&doc(chart(ChartKind::Donut)));
    assert!((count(&donut, RED) as f32) < red * 0.9, "у кольца середина пустая");
}

#[test]
fn chart_writes_category_labels_and_legend() {
    let t = texts(&doc(chart(ChartKind::Column))).join("|");
    for word in ["Зима", "Лето", "А", "Б"] {
        assert!(t.contains(word), "нет «{word}» в {t}");
    }
    let mut no_legend = chart(ChartKind::Column);
    no_legend.legend = false;
    let t = texts(&doc(no_legend));
    assert!(!t.iter().any(|s| s == "А"), "без легенды имён серий нет: {t:?}");
    // У круговой легенда — категории.
    let t = texts(&doc(chart(ChartKind::Pie))).join("|");
    assert!(t.contains("Зима") && t.contains("Лето"));
}

#[test]
fn chart_without_colors_takes_theme_chart_colors_or_accents() {
    let mut c = chart(ChartKind::Column);
    c.colors.clear();
    let mut d = doc(c);
    // Белая тема — цвета диаграмм Keynote.
    let first = d.presentation.theme.palette.chart_colors()[0];
    assert_eq!(first, Color::rgb(71, 159, 248));
    assert!(count(&png(&d), first) > 100);
    // Тема без своих цветов диаграмм — акценты.
    Arc::make_mut(&mut d.presentation.theme).palette.chart_colors.clear();
    let accent = d.presentation.theme.palette.accents[0];
    assert!(count(&png(&d), accent) > 100);
}

/// Цвет пикселя слайда.
fn at(img: &image::RgbaImage, x: u32, y: u32) -> Color {
    let p = img.get_pixel(x, y);
    Color::rgb(p[0], p[1], p[2])
}

fn near(a: Color, b: Color) -> bool {
    (a.r as i32 - b.r as i32).abs() < 40 && (a.g as i32 - b.g as i32).abs() < 40 && (a.b as i32 - b.b as i32).abs() < 40
}

/// Первый красный столбец (набор «Зима»): границы по x на высоте y=590 и верх.
fn first_red(img: &image::RgbaImage) -> (u32, u32, u32) {
    let xs: Vec<u32> = (0..500).filter(|&x| near(at(img, x, 590), RED)).collect();
    let (x0, x1) = (xs[0], *xs.last().unwrap());
    let mid = (x0 + x1) / 2;
    let top = (0..600).find(|&y| near(at(img, mid, y), RED)).unwrap();
    (x0, x1, top)
}

fn look(f: impl FnOnce(&mut ChartLook)) -> Document {
    let mut c = ChartObject { legend: false, ..chart(ChartKind::Column) };
    f(&mut c.look);
    doc(c)
}

#[test]
fn column_plot_fills_the_frame_and_labels_go_outside_like_keynote() {
    // Рамка 800×500 в (100,100): 2 набора по 400; столбец b: 2b + 0,1b + 0,4b = 400 → b ≈ 153,8,
    // первый красный от 100 + 0,2b до + b; низ — низ рамки, столбец 100 — до верха рамки.
    let img = png(&look(|_| {}));
    let (x0, x1, top) = first_red(&img);
    let b = 400.0 / 2.5;
    assert!((x0 as f32 - (100.0 + 0.2 * b)).abs() <= 3.0, "левый край {x0}");
    assert!((x1 as f32 - (100.0 + 1.2 * b)).abs() <= 3.0, "правый край {x1}");
    assert!((top as i32 - 100).abs() <= 2, "столбец 100 — до верха рамки: {top}");
    assert!((bounds(&img, RED).3 as i32 - 600).abs() <= 2, "низ — низ рамки");
}

#[test]
fn gaps_change_bar_width() {
    let (x0, x1, _) = first_red(&png(&look(|l| { l.bar_gap = 0.0; l.set_gap = 0.0; })));
    // Без зазоров два столбца делят набор пополам: 200.
    assert!(((x1 - x0) as i32 - 200).abs() <= 3, "{x0}..{x1}");
}

#[test]
fn rounded_corners_cut_the_bar_top() {
    let square = png(&look(|_| {}));
    let round = png(&look(|l| l.corner_radius = 1.0));
    let (x0, x1, top) = first_red(&square);
    assert!(near(at(&square, x0 + 2, top + 2), RED));
    assert!(!near(at(&round, x0 + 2, top + 2), RED), "угол срезан");
    assert!(near(at(&round, (x0 + x1) / 2, top + 2), RED), "середина верха на месте");
}

#[test]
fn border_background_and_stroke_draw() {
    let plain = png(&look(|_| {}));
    let border = png(&look(|l| l.border = true));
    // Левый край рамки посередине высоты: без «Границы» светло, с ней — тёмная линия.
    let dark = |c: Color| (c.r as u32 + c.g as u32 + c.b as u32) < 600;
    assert!(!dark(at(&plain, 100, 410)) && dark(at(&border, 100, 410)));
    let yellow = Color::rgb(250, 240, 120);
    let bg = png(&look(|l| l.background = Some(yellow)));
    assert!(near(at(&bg, 880, 140), yellow), "фон под областью построения");
    let green = Color::rgb(10, 160, 10);
    let st = png(&look(|l| l.stroke = Some(Stroke { color: green, width: 6.0, dash: DashStyle::Solid })));
    assert!(near(at(&st, 500, 600), green) || near(at(&st, 500, 101), green) || near(at(&st, 899, 410), green), "обводка по краю");
}

#[test]
fn font_scale_and_family_reach_labels() {
    fn sizes(d: &Document) -> Vec<f32> {
        fn walk(nodes: &[Node], out: &mut Vec<f32>) {
            for n in nodes {
                match n {
                    Node::Group(g) => walk(&g.children, out),
                    Node::Glyphs(r) => out.push(r.size),
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&scene(d).nodes, &mut out);
        out
    }
    let base = sizes(&look(|_| {}));
    let big = sizes(&look(|l| l.font_scale = 1.5));
    assert!(!base.is_empty());
    assert!((big[0] / base[0] - 1.5).abs() < 0.05, "{base:?} {big:?}");
}

#[test]
fn value_axis_scale_format_and_title_reach_labels() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    c.axes.value = ValueAxis { max: Some(200.0), steps: Some(4), suffix: " %".into(), title: Some("Доля".into()), ..ValueAxis::default() };
    c.axes.category.title = Some("Сезон".into());
    let t = texts(&doc(c));
    for want in ["0 %", "50 %", "100 %", "150 %", "200 %", "Доля", "Сезон"] {
        assert!(t.iter().any(|s| s == want), "нет «{want}» в {t:?}");
    }
}

#[test]
fn axis_labels_and_gridlines_switch_off() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    c.axes.value.labels = false;
    c.axes.category.labels = false;
    let t = texts(&doc(c.clone()));
    assert!(!t.iter().any(|s| s == "Зима" || s == "100"), "{t:?}");
    // Без сетки слева от первого столбца (x = 110) нет серых линий.
    let grey = |img: &image::RgbaImage| (100..600u32).filter(|y| { let p = img.get_pixel(110, *y); p[0] < 235 && (p[0] as i32 - p[2] as i32).abs() < 8 }).count();
    let with = grey(&png(&doc(c.clone())));
    c.axes.value.gridlines = false;
    let without = grey(&png(&doc(c)));
    assert!(without < with, "сетка не выключилась: {with} → {without}");
}

#[test]
fn value_labels_are_written_at_bars() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    c.axes.value.labels = false;
    c.series[1].labels = Some(ValueLabelPosition::Outside);
    let t = texts(&doc(c));
    assert!(t.iter().any(|s| s == "25"), "{t:?}");
    assert!(!t.iter().any(|s| s == "100"), "подписи только у серии «Б»: {t:?}");
}

#[test]
fn minimum_value_label_hides_and_category_line_is_on_like_keynote() {
    assert!(CategoryAxis::default().axis_line, "у Keynote «Линия оси» категорий включена");
    assert!(ValueAxis::default().show_min, "у Keynote «Показывать минимальное значение» включено");
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    assert!(texts(&doc(c.clone())).iter().any(|s| s == "0"));
    c.axes.value.show_min = false;
    let t = texts(&doc(c));
    assert!(!t.iter().any(|s| s == "0") && t.iter().any(|s| s == "100"), "{t:?}");
}

#[test]
fn minor_gridlines_split_each_major_step() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    c.axes.value.minor_steps = 3;
    let grey = |img: &image::RgbaImage| (100..600u32).filter(|y| { let p = img.get_pixel(110, *y); p[0] < 240 && (p[0] as i32 - p[2] as i32).abs() < 8 }).count();
    let off = grey(&png(&doc(c.clone())));
    c.axes.value.minor_gridlines = true;
    let on = grey(&png(&doc(c)));
    assert!(on > off * 2, "неосновные линии сетки не нарисованы: {off} → {on}");
}

#[test]
fn series_names_go_under_each_bar() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    let count = |c: &ChartObject| texts(&doc(c.clone())).iter().filter(|s| *s == "А").count();
    assert_eq!(count(&c), 0);
    c.axes.category.series_names = true;
    assert_eq!(count(&c), 2, "по подписи «А» под столбцом в каждой категории");
}

#[test]
fn logarithmic_scale_puts_powers_of_ten_on_the_axis() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    c.series = vec![ChartSeries { name: "А".into(), values: vec![Some(3.0), Some(700.0)], labels: None, ..Default::default() }];
    c.axes.value.scale = AxisScale::Logarithmic;
    let t = texts(&doc(c.clone()));
    for want in ["1", "10", "100", "1000"] {
        assert!(t.iter().any(|s| s == want), "нет «{want}» в {t:?}");
    }
    assert!(!t.iter().any(|s| s == "200"), "{t:?}");
    // На логарифмической шкале столбец 3 — около шестой части столбца 700 (на линейной — меньше сотой).
    let img = png(&doc(c));
    let red = |x0: u32, x1: u32| (x0..x1).flat_map(|x| (0..img.height()).map(move |y| (x, y))).filter(|&(x, y)| near(at(&img, x, y), RED)).count() as f64;
    let ratio = red(100, 500) / red(500, 900);
    assert!(ratio > 0.1 && ratio < 0.3, "отношение площадей {ratio}");
}

/// Обводки сцены (без заливки): цвет, толщина, штрих.
fn strokes(d: &Document) -> Vec<StrokePaint> {
    fn walk(nodes: &[Node], out: &mut Vec<StrokePaint>) {
        for n in nodes {
            match n {
                Node::Group(g) => walk(&g.children, out),
                Node::Path(p) if p.fill.is_none() => out.extend(p.stroke.clone()),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&scene(d).nodes, &mut out);
    out
}

#[test]
fn gridline_type_colour_and_width_reach_the_lines() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    c.axes.value.grid = GridLine { style: LineStyle::Dash, color: Some(GREEN), width: 3.0, shadow: false };
    let s = strokes(&doc(c.clone()));
    let grid: Vec<_> = s.iter().filter(|p| p.color == GREEN).collect();
    assert!(grid.len() >= 3, "{s:?}");
    assert!(grid.iter().all(|p| p.width == 3.0 && !p.dash.is_empty()));
    c.axes.value.grid.shadow = true;
    assert!(strokes(&doc(c)).len() > s.len(), "у сетки с тенью есть линии тени");
}

#[test]
fn tick_marks_go_on_both_axes() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    c.axes.value.gridlines = false;
    let before = strokes(&doc(c.clone())).len();
    c.axes.value.ticks = TickMarks::Outside;
    c.axes.category.ticks = TickMarks::Inside;
    let after = strokes(&doc(c)).len();
    // 4–6 делений значений и 3 границы двух категорий.
    assert!(after >= before + 7, "{before} → {after}");
}

#[test]
fn label_angle_turns_category_labels() {
    fn turned(nodes: &[Node], text: &str) -> bool {
        nodes.iter().any(|n| match n {
            Node::Group(g) => (g.transform.b.abs() > 0.1 && has(&g.children, text)) || turned(&g.children, text),
            _ => false,
        })
    }
    fn has(nodes: &[Node], text: &str) -> bool {
        nodes.iter().any(|n| match n {
            Node::Group(g) => has(&g.children, text),
            Node::Glyphs(r) => r.text == text,
            _ => false,
        })
    }
    let mut c = chart(ChartKind::Column);
    assert!(!turned(&scene(&doc(c.clone())).nodes, "Зима"));
    c.axes.category.label_angle = LabelAngle::LeftDiagonal;
    assert!(turned(&scene(&doc(c.clone())).nodes, "Зима"));
    c.axes.value.label_angle = LabelAngle::RightVertical;
    assert!(turned(&scene(&doc(c)).nodes, "100"));
}

#[test]
fn category_labels_thin_out_automatically_and_show_all_on_request() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    c.categories = (1..=40).map(|i| format!("К{i}")).collect();
    for s in &mut c.series { s.values = vec![Some(10.0); 40]; }
    let shown = |c: &ChartObject| texts(&doc(c.clone())).iter().filter(|s| s.starts_with('К')).count();
    assert!(shown(&c) < 40, "автоподбор прореживает тесные подписи");
    c.axes.category.label_mode = CategoryLabels::All;
    assert_eq!(shown(&c), 40);
    c.axes.category.label_mode = CategoryLabels::Last;
    assert!(texts(&doc(c)).iter().any(|s| s == "К40"));
}

#[test]
fn trend_line_and_error_bars_draw_in_series_colour_and_ink() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    c.categories.push("Осень".into());
    c.series[0].values.push(Some(70.0));
    c.series[1].values.push(Some(10.0));
    let red = |c: &ChartObject| strokes(&doc(c.clone())).iter().filter(|p| p.color == RED).count();
    assert_eq!(red(&c), 0);
    for kind in [TrendLine::Linear, TrendLine::Logarithmic, TrendLine::Polynomial, TrendLine::Power, TrendLine::Exponential, TrendLine::MovingAverage] {
        c.series[0].trend = Some(kind);
        assert_eq!(red(&c), 1, "линия тренда {kind:?} серии «А» её цветом");
    }
    c.series[0].trend = None;
    let before = strokes(&doc(c.clone())).len();
    c.series[0].error_bars = Some(ErrorBars::Both);
    // У каждого из трёх столбцов: черта и две засечки.
    assert!(strokes(&doc(c.clone())).len() >= before + 9);
    c.series[0].error_bars = Some(ErrorBars::Positive);
    assert!(strokes(&doc(c)).len() >= before + 6);
}

#[test]
fn series_value_labels_follow_their_data_type() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    c.axes.value.labels = false;
    c.series[1].labels = Some(ValueLabelPosition::Outside);
    c.series[1].label_format = NumberFormat::Currency;
    // Формат меток свой, не оси: префикс оси к ним не идёт.
    c.axes.value.prefix = "~".into();
    c.series[1].label_number.prefix = "$".into();
    let t = texts(&doc(c));
    assert!(t.iter().any(|s| s.contains("$25,00")) && !t.iter().any(|s| s.contains("~25")), "{t:?}");
}

#[test]
fn reference_line_draws_across_plot_with_name_and_value() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    c.axes.value.labels = false;
    let before = strokes(&doc(c.clone())).len();
    c.axes.value.reference_lines = vec![ReferenceLine::new(ReferenceKind::Maximum)];
    let d = doc(c.clone());
    assert_eq!(strokes(&d).len(), before + 1, "одна линия поперёк области построения");
    assert!(
        strokes(&d).iter().any(|s| (s.width - 1.75).abs() < 0.05),
        "по умолчанию опорная линия толще сетки (1,75 пт, как в Keynote 14.5)"
    );
    let t = texts(&d);
    assert!(t.iter().any(|s| s.contains("Максимум")) && !t.iter().any(|s| s.contains("Максимум 100")), "{t:?}");
    // Когда включены и название, и значение — две строки друг под другом, а не в одну строку с пробелом.
    c.axes.value.reference_lines[0].show_value = true;
    let both = texts(&doc(c.clone()));
    assert!(
        both.iter().any(|s| s == "Максимум")
            && both.iter().any(|s| s == "100")
            && !both.iter().any(|s| s.contains("Максимум 100")),
        "название и значение должны идти на двух строках: {both:?}"
    );
    c.axes.value.reference_lines[0].show_name = false;
    let t = texts(&doc(c.clone()));
    assert!(t.iter().any(|s| s == "100") && !t.iter().any(|s| s.contains("Максимум")), "{t:?}");
    // Свои цвет, толщина, пунктир и тень опорной линии рисуются и реально видны на растре.
    c.axes.value.reference_lines[0].stroke = Some(mk_model::Stroke { color: Color::rgb(220, 30, 30), width: 3.5, dash: mk_model::DashStyle::Dash });
    c.axes.value.reference_lines[0].shadow = true;
    let styled = doc(c.clone());
    let styled_strokes = strokes(&styled);
    assert!(
        styled_strokes.iter().any(|s| s.color == Color::rgb(220, 30, 30) && (s.width - 3.5).abs() < 0.05 && !s.dash.is_empty()),
        "свой стиль опорной линии должен применяться в рендере"
    );
    assert!(
        styled_strokes.iter().any(|s| s.color.r == 0 && s.color.g == 0 && s.color.b == 0 && s.color.a > 0 && s.color.a < 40 && s.width > 5.0),
        "при shadow=true под опорной линией рисуются мягкие слои тени"
    );
    let img = png(&styled);
    let red_px = img.pixels().filter(|p| p[0] > 180 && p[1] < 80 && p[2] < 80).count();
    assert!(red_px > 100, "опорная линия с тенью должна быть видна на растре (red_px={red_px})");
    c.kind = ChartKind::Pie;
    assert!(!texts(&doc(c)).iter().any(|s| s == "100" || s.contains("Максимум")), "у круговой базовых линий нет");
}

/// Точки серии «А» по пяти категориям; вторая серия пустая.
fn trend_chart(values: [f64; 5], trend: TrendLine, options: TrendOptions) -> Document {
    let mut c = chart(ChartKind::Line);
    c.legend = false;
    c.categories = (1..=5).map(|i| i.to_string()).collect();
    c.series[0].values = values.iter().map(|v| Some(*v)).collect();
    c.series[0].trend = Some(trend);
    c.series[0].trend_options = options;
    c.series[1].values = vec![None; 5];
    doc(c)
}

#[test]
fn trend_writes_name_equation_and_r_squared_like_keynote() {
    // y = x³ на x = 1…5: полином третьего порядка ложится точно.
    let cubes = [1.0, 8.0, 27.0, 64.0, 125.0];
    let d = trend_chart(cubes, TrendLine::Polynomial, TrendOptions { name: Some("Прогноз".into()), order: 3, equation: true, r_squared: true, ..Default::default() });
    let t = texts(&d).join(" | ");
    assert!(t.contains("Прогноз"), "{t}");
    assert!(t.contains("R² = 1"), "{t}");
    assert!(t.contains("x³"), "{t}");
    // Без галочек подписи нет.
    let plain = texts(&trend_chart(cubes, TrendLine::Polynomial, TrendOptions::default())).join(" | ");
    assert!(!plain.contains("R²") && !plain.contains("y ="), "{plain}");
    // Прямая: уравнение с запятой, как у Keynote в русской версии.
    let t = texts(&trend_chart([3.0, 5.0, 7.0, 9.0, 11.0], TrendLine::Linear, TrendOptions { equation: true, ..Default::default() })).join(" | ");
    assert!(t.contains("y = 2x + 1"), "{t}");
}

#[test]
fn moving_average_period_shortens_the_line() {
    let curve = |period| {
        let d = trend_chart([1.0, 4.0, 2.0, 6.0, 3.0], TrendLine::MovingAverage, TrendOptions { period, ..Default::default() });
        fn walk(nodes: &[Node], out: &mut Vec<usize>) {
            for n in nodes {
                match n {
                    Node::Group(g) => walk(&g.children, out),
                    Node::Path(p) if p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| s.color == RED && s.width == 2.0) => out.push(p.path.0.len()),
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&scene(&d).nodes, &mut out);
        out
    };
    // Среднее по двум точкам — 4 точки линии, по четырём — 2.
    assert_eq!(curve(2), [4]);
    assert_eq!(curve(4), [2]);
}

/// Длина вертикальной черты погрешности у первой точки серии «А» (у столбцов — самая длинная черта цвета текста).
fn error_span(c: &ChartObject) -> f32 {
    fn walk(nodes: &[Node], out: &mut Vec<f32>) {
        for n in nodes {
            match n {
                Node::Group(g) => walk(&g.children, out),
                Node::Path(p) if p.fill.is_none() => {
                    if let [PathEl::MoveTo(x1, y1), PathEl::LineTo(x2, y2)] = p.path.0.as_slice() {
                        if (x1 - x2).abs() < 0.01 && (y1 - y2).abs() > 0.5 {
                            out.push((y1 - y2).abs());
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&scene(&doc(c.clone())).nodes, &mut out);
    out.into_iter().fold(0.0, f32::max)
}

#[test]
fn error_bar_size_follows_keynote_use_and_range() {
    let mut c = chart(ChartKind::Column);
    c.legend = false;
    c.axes.value.gridlines = false;
    c.axes.category.axis_line = false;
    c.axes.value.axis_line = false;
    // Шкала с запасом: планки не упираются в край.
    c.axes.value.max = Some(200.0);
    c.series[1].values = vec![None, None];
    c.series[0].error_bars = Some(ErrorBars::Both);
    // «Общее значение» 10 у точек 100 и 50: ±10 у обеих.
    let fixed = error_span(&c);
    c.series[0].error_options.amount = 20.0;
    assert!((error_span(&c) / fixed - 2.0).abs() < 0.05, "диапазон 20 — вдвое длиннее");
    // «Проценты» 10: у точки 100 — ±10, то есть как общее значение 10.
    c.series[0].error_options = ErrorOptions { amount_from: ErrorAmount::Percent, amount: 10.0, autofit: true };
    assert!((error_span(&c) / fixed - 1.0).abs() < 0.05);
    // «Стандартное отклон.» 1 у значений 100 и 50: σ = 25 (по генеральной совокупности).
    c.series[0].error_options = ErrorOptions { amount_from: ErrorAmount::StandardDeviation, amount: 1.0, autofit: true };
    assert!((error_span(&c) / fixed - 2.5).abs() < 0.1, "{} {}", error_span(&c), fixed);
    // «Стандартная ошибка»: σ/√n = 25/√2.
    c.series[0].error_options = ErrorOptions { amount_from: ErrorAmount::StandardError, amount: 1.0, autofit: true };
    assert!((error_span(&c) / fixed - 25.0 / 2f32.sqrt() / 10.0).abs() < 0.1);
}

#[test]
fn scatter_puts_points_by_x_and_y() {
    // X 0–80 по ширине рамки 800, Y 0–100 по высоте 500: красные точки (0;100) и (80;50), синяя (50;25).
    let mut c = chart(ChartKind::Scatter);
    c.legend = false;
    c.series[0].x = vec![Some(0.0), Some(80.0)];
    c.series[1].x = vec![Some(50.0)];
    let d = doc(c);
    let img = png(&d);
    let (red, blue) = (bounds(&img, RED), bounds(&img, BLUE));
    assert!((red.0 as i32 - 100).abs() <= 8 && (red.2 as i32 - 900).abs() <= 8, "красные по X: {red:?}");
    assert!((red.1 as i32 - 100).abs() <= 8 && (red.3 as i32 - 350).abs() <= 8, "красные по Y: {red:?}");
    let (bx, by) = ((blue.0 + blue.2) / 2, (blue.1 + blue.3) / 2);
    assert!((bx as i32 - 600).abs() <= 4 && (by as i32 - 475).abs() <= 4, "синяя: {blue:?}");
    // Точки без линий между ними.
    assert!(count(&img, RED) < 600, "красного {}", count(&img, RED));
    // Под осью — числа X, а не категории.
    let t = texts(&d);
    assert!(t.iter().any(|s| s == "60") && !t.iter().any(|s| s == "Зима"), "{t:?}");
}

#[test]
fn scatter_symbols_connecting_lines_and_x_error_bars() {
    // Как у Keynote: «Тип символа» и размер, «Соедин. линии», «Погрешности оси X».
    let mut c = chart(ChartKind::Scatter);
    c.legend = false;
    c.series[0].x = vec![Some(20.0), Some(60.0)];
    c.series[1].values = vec![];
    let with = |f: &dyn Fn(&mut ChartSeries)| {
        let mut c = c.clone();
        f(&mut c.series[0]);
        png(&doc(c))
    };
    // «Авто» — кружок поперечником 13, как у Keynote.
    let auto = with(&|_| {});
    let dot = bounds(&with(&|s| s.values = vec![Some(50.0), None]), RED);
    assert!(((dot.2 - dot.0) as i32 - 13).abs() <= 2 && ((dot.3 - dot.1) as i32 - 13).abs() <= 2, "кружок «Авто»: {dot:?}");
    let circle = count(&auto, RED);
    // Другие символы того же размера — другой рисунок, «Нет» — ничего.
    for shape in [DataSymbol::Square, DataSymbol::Diamond, DataSymbol::Triangle, DataSymbol::TriangleDown, DataSymbol::Cross, DataSymbol::Plus] {
        let n = count(&with(&|s| s.symbol = Some(shape)), RED);
        assert!(n > circle / 4 && n != circle, "{shape:?}: {n} / {circle}");
    }
    assert_eq!(count(&with(&|s| s.symbol = Some(DataSymbol::None)), RED), 0);
    // Размер 30 — точки крупнее.
    assert!(count(&with(&|s| s.symbol_size = Some(30.0)), RED) > circle * 4);
    // Прямая между точками: красного намного больше; кривая — тоже линия.
    let straight = count(&with(&|s| s.connect = Some(ConnectLine::Straight)), RED);
    assert!(straight > circle + 400, "прямая: {straight} / {circle}");
    assert!(count(&with(&|s| s.connect = Some(ConnectLine::Curved)), RED) > circle + 400);
    // Погрешности оси X — у каждой из двух точек черта и две засечки.
    let mut errs = c.clone();
    let before = strokes(&doc(errs.clone())).len();
    errs.series[0].x_error_bars = Some(ErrorBars::Both);
    errs.series[0].x_error_options = ErrorOptions { amount_from: ErrorAmount::Fixed, amount: 10.0, ..Default::default() };
    assert!(strokes(&doc(errs)).len() >= before + 6);
}

#[test]
fn bubble_radius_follows_size_by_area() {
    // Самый большой пузырь — в четверть меньшей стороны поля (500 → поперечник 125);
    // площадь пузыря растёт как размер: размер 1 при наибольшем 4 — поперечник вдвое меньше.
    let mut c = chart(ChartKind::Bubble);
    c.legend = false;
    c.series[0].x = vec![Some(20.0), Some(60.0)];
    c.series[0].sizes = vec![Some(4.0), Some(4.0)];
    c.series[1].x = vec![Some(40.0)];
    let d = doc(c);
    let img = png(&d);
    let blue = bounds(&img, BLUE);
    let w = blue.2 as i32 - blue.0 as i32;
    assert!((w - 62).abs() <= 4, "синий пузырь размера 1: {blue:?}");
    let red = count(&img, RED);
    assert!(red > 15_000, "красных пузырей мало: {red}");
}

#[test]
fn bubbles_at_the_edge_stay_inside_the_plot() {
    // Как у Keynote: у шкал X и Y пузырьковой есть запас — крайний большой пузырь не вылезает за поле (100–900 × 100–600).
    let mut c = chart(ChartKind::Bubble);
    c.legend = false;
    c.series[0].x = vec![Some(20.0), Some(60.0)];
    c.series[0].sizes = vec![Some(1.0), Some(4.0)];
    c.series[1].values = vec![];
    let red = bounds(&png(&doc(c)), RED);
    assert!(red.2 <= 902 && red.1 >= 98, "красный пузырь за полем: {red:?}");
}

#[test]
fn mixed_draws_columns_and_lines_together() {
    let mut c = chart(ChartKind::Mixed);
    c.legend = false;
    c.series[1].values = vec![Some(25.0), Some(75.0)];
    c.series[0].kind = Some(SeriesKind::Column);
    let with = |kind: ChartKind, series_kind: Option<SeriesKind>| {
        let mut c = c.clone();
        c.kind = kind;
        c.series[1].kind = series_kind.or(Some(SeriesKind::Line));
        png(&doc(c))
    };
    let (mixed, column, line) = (with(ChartKind::Mixed, None), with(ChartKind::Column, None), with(ChartKind::Line, None));
    // Красная серия — единственные столбцы: шире, чем рядом с синими.
    assert!(count(&mixed, RED) as f64 > count(&column, RED) as f64 * 1.4, "{} / {}", count(&mixed, RED), count(&column, RED));
    // Синяя — линия той же толщины, что у линейной (5,5, как у Keynote); у линейной она длиннее — от края до края.
    let (b, l) = (count(&mixed, BLUE) as f64, count(&line, BLUE) as f64);
    assert!(b > l * 0.4 && b < l, "синяя линия {b} / {l}");
    // «Тип серии» — область: синего намного больше.
    assert!(count(&with(ChartKind::Mixed, Some(SeriesKind::Area)), BLUE) as f64 > l * 3.0);
}

#[test]
fn two_axis_scales_secondary_series_on_its_own_axis() {
    let mut c = chart(ChartKind::TwoAxis);
    c.legend = false;
    c.series[1].values = vec![Some(10.0), Some(20.0)];
    let mut mixed = c.clone();
    mixed.kind = ChartKind::Mixed;
    let (two, one) = (png(&doc(c.clone())), png(&doc(mixed)));
    // На своей оси 0–20 синяя линия поднимается к верху поля, на общей 0–100 — у низа.
    let (top_two, top_one) = (bounds(&two, BLUE).1, bounds(&one, BLUE).1);
    assert!(top_two + 200 < top_one, "верх синей: {top_two} / {top_one}");
    // Справа подписи второй оси.
    let t = texts(&doc(c));
    assert!(t.iter().any(|s| s == "15") && t.iter().any(|s| s == "75"), "{t:?}");
}

#[test]
fn two_axis_secondary_ticks_lie_on_the_primary_grid_like_keynote() {
    let mut c = chart(ChartKind::TwoAxis);
    c.legend = false;
    c.series[1].values = vec![Some(10.0), Some(30.0)];
    // Левая ось 0–100 в 4 деления; правая — тоже 4 деления от нуля круглым шагом: 0, 10, 20, 30, 40.
    let t = texts(&doc(c));
    assert!(t.iter().any(|s| s == "40"), "{t:?}");
    assert!(t.iter().any(|s| s == "75"), "{t:?}");
}

#[test]
fn mixed_two_axis_and_plain_lines_share_keynote_width() {
    let width_of = |kind: ChartKind| {
        let mut c = chart(kind);
        c.legend = false;
        strokes(&doc(c)).iter().map(|s| s.width).fold(0.0f32, f32::max)
    };
    assert!(width_of(ChartKind::Mixed) >= 5.0, "смешанная");
    assert!(width_of(ChartKind::TwoAxis) >= 5.0, "двухосная");
    // У Keynote линейная такой же толщины (замер s43: ~6 точек экрана).
    assert!(width_of(ChartKind::Line) >= 5.0, "линейная");
}

/// Пузырьковая из прошлых тестов: синий пузырь размера 1 при наибольшем 4.
fn bubbles() -> ChartObject {
    let mut c = chart(ChartKind::Bubble);
    c.legend = false;
    c.series[0].x = vec![Some(20.0), Some(60.0)];
    c.series[0].sizes = vec![Some(4.0), Some(4.0)];
    c.series[1].x = vec![Some(40.0)];
    c
}

#[test]
fn bubble_size_by_diameter_shrinks_small_bubbles() {
    let mut c = bubbles();
    c.look.bubble_size = BubbleSize::Diameter;
    // Поперечник в долю размера: 1 из 4 — четверть от 125.
    let blue = bounds(&png(&doc(c)), BLUE);
    let w = blue.2 as i32 - blue.0 as i32;
    assert!((w - 31).abs() <= 4, "синий пузырь по диаметру: {blue:?}");
}

#[test]
fn negative_bubbles_show_only_when_asked() {
    let mut c = bubbles();
    c.series[1].sizes = vec![Some(-4.0)];
    assert_eq!(count(&png(&doc(c.clone())), BLUE), 0, "отрицательный пузырь по умолчанию не виден");
    c.look.negative_bubbles = true;
    assert!(count(&png(&doc(c)), BLUE) > 200, "отрицательный пузырь — контуром");
}

#[test]
fn bubble_labels_write_sizes_and_series_names() {
    let mut c = bubbles();
    c.series[1].sizes = vec![Some(7.0)];
    c.series[1].values = vec![Some(33.0)];
    c.series[1].labels = Some(ValueLabelPosition::Center);
    let t = texts(&doc(c.clone()));
    assert!(t.iter().any(|s| s == "7") && !t.iter().any(|s| s == "33"), "метки пузырей — размеры: {t:?}");
    c.series[1].name_labels = true;
    let t = texts(&doc(c));
    assert!(t.iter().any(|s| s.contains("Б") && s.contains('7')), "имя серии и размер: {t:?}");
}

#[test]
fn scatter_labels_write_series_names_without_values() {
    let mut c = chart(ChartKind::Scatter);
    c.legend = false;
    c.series[1].values = vec![Some(33.0)];
    c.series[1].name_labels = true;
    let t = texts(&doc(c));
    assert!(t.iter().any(|s| s == "Б"), "{t:?}");
    assert!(!t.iter().any(|s| s == "33"), "{t:?}");
}

#[test]
fn axis_labels_are_as_large_as_keynote_and_sit_off_the_plot() {
    // Замер s37: «Апрель» и цифры оси у Keynote — как наш кегль 34; подписи значений отстоят
    // от области построения на 24, категории опущены ещё на 16.
    fn glyphs(d: &Document) -> Vec<(String, f32, f32, f32)> {
        fn walk(nodes: &[Node], out: &mut Vec<(String, f32, f32, f32)>) {
            for n in nodes {
                match n {
                    Node::Group(g) => walk(&g.children, out),
                    Node::Glyphs(r) => {
                        let last = r.glyphs.last().unwrap();
                        out.push((r.text.clone(), r.size, last.x + last.advance, last.y));
                    }
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&scene(d).nodes, &mut out);
        out
    }
    let g = glyphs(&look(|_| {}));
    assert!(g.iter().all(|(_, s, _, _)| (*s - 34.0).abs() < 0.01), "{g:?}");
    let zero = g.iter().find(|(t, ..)| t == "0").expect("подпись 0");
    // Координаты внутри рамки диаграммы: область построения 0..800 × 0..500.
    assert!(zero.2 <= -20.0, "правый край подписи 0 левее области на зазор: {zero:?}");
    let cat = g.iter().find(|(t, ..)| t == "Зима").expect("категория");
    assert!(cat.3 >= 545.0, "базовая линия категории ниже рамки: {cat:?}");
}

/// Строки текста сцены: (текст, левый край, правый край, базовая линия) в координатах рамки диаграммы.
fn runs(d: &Document) -> Vec<(String, f32, f32, f32)> {
    fn walk(nodes: &[Node], out: &mut Vec<(String, f32, f32, f32)>) {
        for n in nodes {
            match n {
                Node::Group(g) => walk(&g.children, out),
                Node::Glyphs(r) => {
                    let (first, last) = (r.glyphs.first().unwrap(), r.glyphs.last().unwrap());
                    out.push((r.text.clone(), first.x, last.x + last.advance, last.y));
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&scene(d).nodes, &mut out);
    out
}

#[test]
fn legend_items_do_not_overlap_and_sit_where_keynote_puts_them() {
    // Замер s42/s43: легенда новой диаграммы Keynote (рамка 1647 шириной) — над рамкой, базовая линия
    // имён на 105 выше рамки; квадратик 32 и 20 до имени; пункты с равными промежутками не меньше 105,
    // вся строка не уже половины рамки, середина на 41 левее середины рамки.
    let mut c = chart(ChartKind::Column);
    c.series[0].name = "Область 1".into();
    c.series[1].name = "Область 2".into();
    let mut d = doc(c);
    Arc::make_mut(&mut d.presentation.slides[0]).objects[0].frame = Frame { x: 178.0, y: 352.0, width: 1647.0, height: 456.0, rotation: 0.0 };
    let r = runs(&d);
    let a = r.iter().find(|x| x.0 == "Область 1").expect("имя первой серии");
    let b = r.iter().find(|x| x.0 == "Область 2").expect("имя второй серии");
    assert!((a.3 + 105.0).abs() < 3.0 && (b.3 + 105.0).abs() < 3.0, "базовая линия на 105 выше рамки: {a:?} {b:?}");
    assert!(b.1 - a.2 >= 105.0 + 52.0 - 1.0, "между пунктами промежуток, а не нахлёст: {a:?} {b:?}");
    let (start, end) = (a.1 - 52.0, b.2);
    assert!(end - start >= 1647.0 / 2.0 - 2.0, "строка не уже половины рамки: {start} {end}");
    assert!(((start + end) / 2.0 - (1647.0 / 2.0 - 41.0)).abs() < 3.0, "середина на 41 левее середины рамки: {start} {end}");
}

/// Документ с диаграммой в рамке шириной `w`.
fn doc_wide(c: ChartObject, w: f64) -> Document {
    let mut d = doc(c);
    Arc::make_mut(&mut d.presentation.slides[0]).objects[0].frame = Frame { x: 100.0, y: 300.0, width: w, height: 400.0, rotation: 0.0 };
    d
}

#[test]
fn legend_stays_within_a_narrow_frame_by_wrapping_items() {
    // Шесть пунктов круговой в рамке 400: строки не шире рамки, пункты переносятся на новые строки над рамкой.
    let mut c = chart(ChartKind::Pie);
    c.categories = (1..=6).map(|i| format!("Категория {i}")).collect();
    c.series[0].values = vec![Some(35.0), Some(29.0), Some(11.0), Some(10.0), Some(8.0), Some(7.0)];
    c.colors = Vec::new();
    let r = runs(&doc_wide(c, 400.0));
    let names: Vec<_> = r.iter().filter(|x| x.0.starts_with("Категория")).collect();
    assert_eq!(names.len(), 6, "{r:?}");
    for n in &names {
        assert!(n.1 >= 0.0 && n.2 <= 400.0 + 1.0, "имя в ширине рамки: {n:?}");
        assert!(n.3 < 0.0, "легенда над рамкой: {n:?}");
    }
    let rows: std::collections::BTreeSet<i32> = names.iter().map(|n| n.3.round() as i32).collect();
    assert!(rows.len() > 1, "пункты в несколько строк: {names:?}");
}

#[test]
fn legend_sizes_follow_font_and_its_shift_follows_frame_width() {
    // Квадратик, отступ до имени и промежутки — в долях кегля подписей (крупнее шрифт — крупнее легенда);
    // сдвиг влево от середины — доля ширины рамки (41 при 1647).
    let mut c = chart(ChartKind::Column);
    c.series[0].name = "Область 1".into();
    c.series[1].name = "Область 2".into();
    let mid = |c: &ChartObject, w: f64| {
        let r = runs(&doc_wide(c.clone(), w));
        let a = r.iter().find(|x| x.0 == "Область 1").unwrap().clone();
        let b = r.iter().find(|x| x.0 == "Область 2").unwrap().clone();
        (a, b)
    };
    let (a, b) = mid(&c, 823.5);
    let (start, end) = (a.1 - 52.0, b.2);
    assert!(((start + end) / 2.0 - (823.5 / 2.0 - 20.5)).abs() < 3.0, "сдвиг вдвое меньше на рамке вдвое уже: {start} {end}");
    c.look.font_scale = 2.0;
    let (a2, b2) = mid(&c, 1647.0);
    assert!((a2.3 - 2.0 * a.3).abs() < 6.0, "базовая линия вдвое выше при вдвое крупном шрифте: {a:?} {a2:?}");
    assert!(b2.1 - a2.2 >= 2.0 * (105.0 + 52.0) - 2.0, "промежуток вдвое шире: {a2:?} {b2:?}");
}

/// Подписи текстом: (текст, кегль, цвет, базовая линия).
fn glyph_runs(d: &Document) -> Vec<(String, f32, Color, f32)> {
    fn walk(nodes: &[Node], out: &mut Vec<(String, f32, Color, f32)>) {
        for n in nodes {
            match n {
                Node::Group(g) => walk(&g.children, out),
                Node::Glyphs(r) => out.push((r.text.clone(), r.size, r.color, r.glyphs[0].y)),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&scene(d).nodes, &mut out);
    out
}

#[test]
fn value_labels_sit_where_keynote_puts_them() {
    // Замер s43: «Место: Сверху» — белые цифры внутри у верха столбца, верх цифр на 15 ниже его края;
    // цифры в 1,48 раза крупнее подписей осей. «По середине» и «Снизу» — тоже белые, «Снаружи» — над столбцом цветом текста.
    let at = |pos: ValueLabelPosition| {
        let mut c = chart(ChartKind::Column);
        c.legend = false;
        c.axes.value.labels = false;
        c.series[0].labels = Some(pos);
        let d = doc(c);
        let runs = glyph_runs(&d);
        let label = runs.iter().find(|r| r.0 == "100").cloned().unwrap_or_else(|| panic!("{runs:?}"));
        let axis = runs.iter().find(|r| r.0 == "Зима").cloned().unwrap();
        // Буквы — в координатах рамки (она с 100, 100), пиксели — слайда.
        let r = bounds(&png(&d), RED);
        (label, axis, (r.0 - 100, r.1 - 100, r.2 - 100, r.3 - 100))
    };
    let white = Color::rgb(255, 255, 255);
    let (top, axis, red) = at(ValueLabelPosition::Inside);
    assert!((top.1 / axis.1 - 1.48).abs() < 0.05, "кегль {} у осей {}", top.1, axis.1);
    assert_eq!(top.2, white);
    let digits = top.1 * 0.69;
    let cap = top.3 - digits;
    assert!((cap - red.1 as f32 - 15.0).abs() < 5.0, "верх цифр {cap}, верх столбца {}", red.1);
    let (mid, _, _) = at(ValueLabelPosition::Center);
    let (bottom, _, _) = at(ValueLabelPosition::Bottom);
    let (outside, _, _) = at(ValueLabelPosition::Outside);
    assert_eq!((mid.2, bottom.2), (white, white));
    assert_ne!(outside.2, white);
    let middle = (red.1 + red.3) as f32 / 2.0;
    assert!((mid.3 - digits / 2.0 - middle).abs() < 5.0, "середина цифр {} у середины столбца {middle}", mid.3 - digits / 2.0);
    assert!(bottom.3 < red.3 as f32 && red.3 as f32 - bottom.3 < 25.0, "«Снизу» у основания: {} при низе {}", bottom.3, red.3);
    assert!(outside.3 < red.1 as f32, "«Снаружи» над столбцом: {} при верхе {}", outside.3, red.1);
}

#[test]
fn value_label_autofit_shrinks_numbers_wider_than_the_bar() {
    let size = |autofit: bool| {
        let mut c = chart(ChartKind::Column);
        c.legend = false;
        c.axes.value.labels = false;
        c.series[0].values = vec![Some(123456789.0), Some(50.0)];
        c.series[0].labels = Some(ValueLabelPosition::Inside);
        c.series[0].label_number.autofit = autofit;
        glyph_runs(&doc(c)).into_iter().find(|r| r.0.starts_with("123")).unwrap().1
    };
    assert!(size(true) < size(false) * 0.9, "автоподбор {} без него {}", size(true), size(false));
}

/// Залитые фигуры цвета `c` (без обводки).
fn fills(d: &Document, c: Color) -> usize {
    fn walk(nodes: &[Node], c: Color, out: &mut usize) {
        for n in nodes {
            match n {
                Node::Group(g) => walk(&g.children, c, out),
                Node::Path(p) if p.fill == Some(Paint::Solid(c)) => *out += 1,
                _ => {}
            }
        }
    }
    let mut out = 0;
    walk(&scene(d).nodes, c, &mut out);
    out
}

#[test]
fn line_runs_edge_to_edge_thick_and_without_dots_like_keynote() {
    // Замер s42: у линейной Keynote первая и последняя точки — на краях рамки, подписи категорий под ними
    // и выходят за рамку наполовину. Линия толщиной 5,5, «Символы данных» — «Нет».
    let mut c = chart(ChartKind::Line);
    c.legend = false;
    c.series[1].values = vec![Some(25.0), Some(30.0)];
    let d = doc(c.clone());
    let red = bounds(&png(&d), RED);
    assert!(red.0 < 100 + 6, "линия от левого края рамки: {red:?}");
    let runs = runs(&d);
    let centre = |name: &str| runs.iter().find(|r| r.0 == name).map(|r| (r.1 + r.2) / 2.0).unwrap_or_else(|| panic!("{runs:?}"));
    let (first, last) = (centre("Зима"), centre("Лето"));
    assert!(first.abs() < 3.0, "«Зима» под левым краем: {first}");
    assert!((last - 800.0).abs() < 3.0, "«Лето» под правым краем рамки: {last}");
    assert!(red.2 as f32 > 100.0 + 800.0 - 6.0, "линия до правого края рамки: {red:?}");
    assert!(strokes(&d).iter().any(|p| p.color == RED && p.width == 5.5), "линия 5,5");
    assert_eq!(fills(&d, RED), 0, "без точек");
}

#[test]
fn area_runs_edge_to_edge_with_first_series_on_top_like_keynote() {
    // Замер s42: у площадной Keynote первая серия лежит поверх второй, области — от края до края.
    let mut c = chart(ChartKind::Area);
    c.legend = false;
    c.series[1].values = vec![Some(150.0), Some(10.0)];
    let d = doc(c);
    let img = png(&d);
    // Точки берём в долях рамки: у левого края, почти у дна и на 30 % высоты.
    let f = d.presentation.slides[0].objects[0].frame;
    let k = img.width() as f64 / d.presentation.slide_size.width;
    let px = |fx: f64, fy: f64| (((f.x + f.width * fx) * k) as u32, ((f.y + f.height * fy) * k) as u32);
    let (lx, low) = px(0.005, 0.98);
    let (_, high) = px(0.005, 0.3);
    assert!(near(at(&img, lx, low), RED), "внизу у левого края — первая серия: {:?}", at(&img, lx, low));
    assert!(near(at(&img, lx, high), BLUE), "выше неё — вторая: {:?}", at(&img, lx, high));
}

/// Есть ли у линии цвета `c` изгибы (кривые Безье).
fn curved_stroke(d: &Document, c: Color) -> bool {
    fn walk(nodes: &[Node], c: Color) -> bool {
        nodes.iter().any(|n| match n {
            Node::Group(g) => walk(&g.children, c),
            Node::Path(p) => p.fill.is_none() && p.stroke.as_ref().is_some_and(|s| s.color == c) && p.path.0.iter().any(|e| matches!(e, PathEl::CubicTo(..))),
            _ => false,
        })
    }
    walk(&scene(d).nodes, c)
}

#[test]
fn line_and_area_take_data_symbols_and_line_takes_curved_connection_like_keynote() {
    // У Keynote в «Сериях» линейной — «Символы данных» (по умолчанию «Нет») и «Соединит. линии» (по умолчанию «Прямая»),
    // у площадной — только «Символы данных».
    let mut line = chart(ChartKind::Line);
    line.legend = false;
    assert!(!curved_stroke(&doc(line.clone()), RED), "по умолчанию прямая");
    line.series[0].symbol = Some(DataSymbol::Square);
    line.series[0].connect = Some(ConnectLine::Curved);
    let d = doc(line);
    assert_eq!(hollow_symbols(&d, RED).len(), 2, "квадрат на каждой точке");
    assert!(curved_stroke(&d, RED), "кривая");
    let mut area = chart(ChartKind::Area);
    area.legend = false;
    area.series[0].symbol = Some(DataSymbol::Circle);
    assert_eq!(hollow_symbols(&doc(area), RED).len(), 2, "кружки на точках области");
}

/// Полые символы цвета `c`: белая середина, обводка цветом серии. Для каждого — (ширина по внешнему краю, толщина обводки).
fn hollow_symbols(d: &Document, c: Color) -> Vec<(f32, f32)> {
    fn walk(nodes: &[Node], c: Color, out: &mut Vec<(f32, f32)>) {
        for n in nodes {
            match n {
                Node::Group(g) => walk(&g.children, c, out),
                Node::Path(p) if p.fill == Some(Paint::Solid(Color::rgb(255, 255, 255))) && p.stroke.as_ref().is_some_and(|s| s.color == c) => {
                    let xs: Vec<f32> = p.path.0.iter().flat_map(|e| match *e {
                        PathEl::MoveTo(x, _) | PathEl::LineTo(x, _) => vec![x],
                        PathEl::CubicTo(a, _, b, _, x, _) => vec![a, b, x],
                        _ => vec![],
                    }).collect();
                    let w = p.stroke.as_ref().unwrap().width;
                    let span = xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min);
                    out.push((span + w, w));
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&scene(d).nodes, c, &mut out);
    out
}

#[test]
fn line_symbols_are_hollow_and_sized_like_keynote() {
    // Замер s46: квадрат «Авто» у линии Keynote — полый, около 21 пт по внешнему краю, обводка толщиной с линию.
    let mut line = chart(ChartKind::Line);
    line.legend = false;
    line.series[0].symbol = Some(DataSymbol::Square);
    let syms = hollow_symbols(&doc(line.clone()), RED);
    assert_eq!(syms.len(), 2);
    let (outer, width) = syms[0];
    assert!((outer - 21.0).abs() < 1.5, "внешний край {outer}");
    assert!((width - 5.5).abs() < 0.01, "обводка как линия: {width}");
    line.series[0].symbol_size = Some(40.0);
    let (big, _) = hollow_symbols(&doc(line), RED)[0];
    assert!((big - 40.0).abs() < 1.5, "заданный размер — по внешнему краю: {big}");
}

/// Подписи с цветом и кеглем: (текст, левый край, правый край, базовая линия, цвет, кегль).
fn colored_runs(d: &Document) -> Vec<(String, f32, f32, f32, Color, f32)> {
    fn walk(nodes: &[Node], out: &mut Vec<(String, f32, f32, f32, Color, f32)>) {
        for n in nodes {
            match n {
                Node::Group(g) => walk(&g.children, out),
                Node::Glyphs(r) => {
                    let (first, last) = (r.glyphs.first().unwrap(), r.glyphs.last().unwrap());
                    out.push((r.text.clone(), first.x, last.x + last.advance, last.y, r.color, r.size));
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&scene(d).nodes, &mut out);
    out
}

fn pie_doc(c: ChartObject) -> Document {
    let mut d = doc(c);
    Arc::make_mut(&mut d.presentation.slides[0]).objects[0].frame = Frame { x: 689.0, y: 324.0, width: 542.0, height: 542.0, rotation: 0.0 };
    d
}

#[test]
fn pie_writes_white_percent_labels_inside_slices_like_keynote() {
    // Замер s48: «35 %» первой доли — белое, кегль как у меток столбцов, середина на 67 % радиуса по середине доли
    // (доля 35 % — 126°, середина в 63° от 12 часов по часовой).
    let r = colored_runs(&pie_doc(ChartObject::sample(ChartKind::Pie)));
    let labels: Vec<_> = r.iter().filter(|x| x.0.ends_with('%')).collect();
    assert_eq!(labels.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["35\u{a0}%", "29\u{a0}%", "11\u{a0}%", "10\u{a0}%", "8\u{a0}%", "7\u{a0}%"], "{r:?}");
    let first = labels[0];
    assert_eq!(first.4, Color::rgb(255, 255, 255));
    assert!((first.5 - 50.0).abs() < 0.5, "кегль {}", first.5);
    let (a, d) = (63f32.to_radians(), 0.67 * 271.0);
    let (want_x, want_y) = (271.0 + d * a.sin(), 271.0 - d * a.cos());
    let mid = (first.1 + first.2) / 2.0;
    assert!((mid - want_x).abs() < 12.0, "середина {mid}, ждали {want_x}");
    // Базовая линия ниже середины метки на половину высоты цифр.
    assert!(first.3 > want_y && first.3 < want_y + 30.0, "базовая {} при середине {want_y}", first.3);
}

#[test]
fn pie_segments_names_distance_and_old_pies_without_labels() {
    let mut c = ChartObject::sample(ChartKind::Pie);
    let s = c.segments.as_mut().unwrap();
    s.names = true;
    s.label_distance = 30.0;
    let r = colored_runs(&pie_doc(c.clone()));
    let name = r.iter().find(|x| x.0 == "Апрель").expect("имя доли");
    let value = r.iter().find(|x| x.0 == "35\u{a0}%").unwrap();
    assert!(name.3 < value.3, "имя над числом: {name:?} {value:?}");
    // Ближе к центру — меньше смещение от середины рамки.
    let near = ((name.1 + name.2) / 2.0 - 271.0).abs();
    assert!(near < 0.3 * 271.0 * 63f32.to_radians().sin() + 12.0, "середина {near}");
    // Без своих «Сегментов» — как раньше, без меток.
    c.segments = None;
    assert!(!colored_runs(&pie_doc(c)).iter().any(|x| x.0.ends_with('%')));
}

/// Обводки без заливки: (точки контура, цвет, толщина).
fn stroked_paths(d: &Document) -> Vec<(Vec<(f32, f32)>, Color, f32)> {
    fn walk(nodes: &[Node], out: &mut Vec<(Vec<(f32, f32)>, Color, f32)>) {
        for n in nodes {
            match n {
                Node::Group(g) => walk(&g.children, out),
                Node::Path(p) if p.fill.is_none() => {
                    if let Some(s) = &p.stroke {
                        let pts = p.path.0.iter().filter_map(|e| match *e {
                            PathEl::MoveTo(x, y) | PathEl::LineTo(x, y) => Some((x, y)),
                            _ => None,
                        });
                        out.push((pts.collect(), s.color, s.width));
                    }
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    walk(&scene(d).nodes, &mut out);
    out
}

/// Середина подписи `text` и расстояние от неё до середины круговой (рамка 542 × 542).
fn pie_label_at(r: &[(String, f32, f32, f32, Color, f32)], text: &str) -> (f32, f32, f32, Color) {
    let x = r.iter().find(|x| x.0 == text).unwrap_or_else(|| panic!("нет «{text}»: {r:?}"));
    let (mx, my) = ((x.1 + x.2) / 2.0, x.3 - x.5 * 0.35);
    (mx, my, (mx - 271.0).hypot(my - 271.0), x.4)
}

#[test]
fn pie_small_slice_label_moves_out_of_its_neighbour_like_keynote() {
    // Замер s48: «7 %» последней доли у Keynote не на 67 %, а на ~78 % радиуса — отодвинута от «8 %» вдоль своей доли.
    let r = colored_runs(&pie_doc(ChartObject::sample(ChartKind::Pie)));
    let (x7, y7, d7, c7) = pie_label_at(&r, "7\u{a0}%");
    let (x8, y8, d8, _) = pie_label_at(&r, "8\u{a0}%");
    assert_eq!(c7, Color::rgb(255, 255, 255), "внутри доли — белая");
    assert!((d8 / 271.0 - 0.67).abs() < 0.03, "«8 %» на месте: {}", d8 / 271.0);
    assert!(d7 / 271.0 > 0.72 && d7 / 271.0 < 0.84, "«7 %» на {} радиуса", d7 / 271.0);
    assert!((x7 - x8).abs() > 50.0 || (y7 - y8).abs() > 55.0, "метки не налезают: {x7},{y7} и {x8},{y8}");
}

#[test]
fn pie_labels_go_out_only_when_pushed_past_the_rim_like_keynote() {
    // Замер s54 (названия долей, углы поворота): метки по порядку долей отходят от налезших соседей по биссектрисе;
    // середина осталась в круге — метка внутри (у края обрезана), вышла — за краем.
    let white = Color::rgb(255, 255, 255);
    let at = |rot: f64| {
        let mut c = ChartObject::sample(ChartKind::Pie);
        let s = c.segments.as_mut().unwrap();
        (s.names, s.rotation) = (true, rot);
        colored_runs(&pie_doc(c))
    };
    let outside = |r: &[(String, f32, f32, f32, Color, f32)], name: &str| pie_label_at(r, name).3 != white;
    // Какие метки Keynote вынес за край при каждом угле поворота (снимки KP54-rot*).
    let keynote: [(f64, &[&str]); 8] =
        [(0.0, &["Сентябрь"]), (45.0, &[]), (90.0, &["Август"]), (135.0, &["Август"]), (180.0, &["Сентябрь"]), (225.0, &[]), (270.0, &["Август"]), (315.0, &["Август"])];
    for (rot, out) in keynote {
        let r = at(rot);
        let ours: Vec<&str> = ["Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь"].into_iter().filter(|n| outside(&r, n)).collect();
        assert_eq!(ours, out, "{rot}°");
    }
}

#[test]
fn pie_label_distance_from_old_files_is_kept_within_keynote_limits() {
    // Старый файл с расстоянием 0 % рисуется как 30 % — нижний предел Keynote (s56).
    let at = |d: f64| {
        let mut c = ChartObject::sample(ChartKind::Pie);
        c.segments.as_mut().unwrap().label_distance = d;
        colored_runs(&pie_doc(c)).into_iter().map(|r| (r.0, r.1, r.3)).collect::<Vec<_>>()
    };
    assert_eq!(at(0.0), at(30.0));
    assert_eq!(at(500.0), at(200.0));
}

#[test]
fn pie_inside_labels_are_clipped_to_the_circle_like_keynote() {
    // Keynote обрезает метки внутри долей по краю круга (s48, s54: «Апрель», «Август» у края срезаны).
    fn clipped(nodes: &[Node], under: bool, out: &mut Vec<(String, bool)>) {
        for n in nodes {
            match n {
                Node::Group(g) => clipped(&g.children, under || g.clip.is_some(), out),
                Node::Glyphs(r) => out.push((r.text.clone(), under)),
                _ => {}
            }
        }
    }
    let mut c = ChartObject::sample(ChartKind::Pie);
    c.segments.as_mut().unwrap().names = true;
    let mut runs = Vec::new();
    clipped(&scene(&pie_doc(c)).nodes, false, &mut runs);
    let under = |t: &str| runs.iter().find(|x| x.0 == t).unwrap_or_else(|| panic!("{t}: {runs:?}")).1;
    assert!(under("Апрель") && under("Август"), "{runs:?}");
    assert!(!under("Сентябрь"), "снаружи не обрезается: {runs:?}");
}

#[test]
fn pie_labels_that_do_not_fit_go_outside_in_text_color_with_leader_lines() {
    // Замер s48: с именами «Сентябрь 7 %» уходит за край круга чёрным, вплотную — линии не видно.
    let mut c = ChartObject::sample(ChartKind::Pie);
    c.segments.as_mut().unwrap().names = true;
    let d = pie_doc(c.clone());
    let r = colored_runs(&d);
    let (_, _, dist, color) = pie_label_at(&r, "Сентябрь");
    assert!(dist > 271.0, "за краем: {dist}");
    assert_eq!(color, Color::rgb(0, 0, 0));
    assert_eq!(pie_label_at(&r, "Апрель").3, Color::rgb(255, 255, 255), "крупная доля — внутри");
    // Метки дальше края (KP54-out130): линия чёрная 0,5 пт с зазором ~14 пт от края доли и от метки;
    // где зазор меньше двух отступов («35 %», «10 %», «11 %» сбоку), линии нет. Без галочки — линий нет.
    let s = c.segments.as_mut().unwrap();
    (s.names, s.label_distance) = (false, 130.0);
    let lines: Vec<_> = stroked_paths(&pie_doc(c.clone())).into_iter().filter(|p| p.2 == 0.5).collect();
    assert_eq!(lines.len(), 3, "у Keynote линии только у «7 %», «8 %» и «29 %»: {lines:?}");
    let labels = colored_runs(&pie_doc(c.clone()));
    for (pts, color, _) in &lines {
        assert_eq!(*color, Color::rgb(0, 0, 0));
        let (a, b) = (pts[0], *pts.last().unwrap());
        let from_rim = (a.0 - 271.0).hypot(a.1 - 271.0) - 271.0;
        assert!((10.0..18.0).contains(&from_rim), "начало с отступом от края: {from_rim}");
        // До строки метки (середина по ширине, базовая линия) — не вплотную, как у Keynote.
        let near = labels.iter().map(|l| ((l.1 + l.2) / 2.0 - b.0).hypot(l.3 - b.1)).fold(f32::MAX, f32::min);
        assert!(near > 8.0, "конец не вплотную к метке: {near}");
    }
    let (_, _, far, outside) = pie_label_at(&colored_runs(&pie_doc(c.clone())), "35\u{a0}%");
    assert_eq!(outside, Color::rgb(0, 0, 0));
    assert!(far > 271.0 * 1.2, "на 130 %: {far}");
    // «Косая» — излом: три точки, последний отрезок горизонтальный.
    c.segments.as_mut().unwrap().leader.kind = LeaderKind::Angled;
    let bent: Vec<_> = stroked_paths(&pie_doc(c.clone())).into_iter().filter(|p| p.2 == 0.5).collect();
    assert!(bent.iter().all(|p| p.0.len() == 3 && (p.0[1].1 - p.0[2].1).abs() < 0.01), "{bent:?}");
    c.segments.as_mut().unwrap().leader.show = false;
    assert!(!stroked_paths(&pie_doc(c)).iter().any(|p| p.2 == 0.5));
}

#[test]
fn chart_labels_keep_theme_font_weight_when_look_does_not_override() {
    fn glyph_weights(s: &Scene) -> Vec<(String, u16)> {
        fn walk(nodes: &[Node], s: &Scene, out: &mut Vec<(String, u16)>) {
            for n in nodes {
                match n {
                    Node::Group(g) => walk(&g.children, s, out),
                    Node::Glyphs(r) => out.push((r.text.clone(), s.fonts[r.font].weight)),
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&s.nodes, s, &mut out);
        out
    }

    let c = chart(ChartKind::Column);
    let mut d = doc(c.clone());
    // 700: у встроенного Inter есть такое начертание (500 набралось бы ближайшим 400).
    std::sync::Arc::make_mut(&mut d.presentation.theme).text_styles.body.char_style.font_weight = Some(700);
    let w_theme = glyph_weights(&scene(&d));
    assert!(!w_theme.is_empty());
    assert!(
        w_theme.iter().all(|(_, w)| *w == 700),
        "подписи диаграммы без look.font_weight должны наследовать вес темы 700: {w_theme:?}"
    );

    let mut c_override = c;
    c_override.look.font_weight = Some(400);
    let mut d2 = doc(c_override);
    std::sync::Arc::make_mut(&mut d2.presentation.theme).text_styles.body.char_style.font_weight = Some(700);
    let w_file = glyph_weights(&scene(&d2));
    assert!(
        w_file.iter().all(|(_, w)| *w == 400),
        "явный look.font_weight=400 из файла должен перекрывать вес темы: {w_file:?}"
    );
}

#[test]
fn pie_label_font_scale_does_not_shrink_legend() {
    fn run_sizes(s: &Scene) -> Vec<(String, f32)> {
        fn walk(nodes: &[Node], out: &mut Vec<(String, f32)>) {
            for n in nodes {
                match n {
                    Node::Group(g) => walk(&g.children, out),
                    Node::Glyphs(r) => out.push((r.text.clone(), r.size)),
                    _ => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&s.nodes, &mut out);
        out
    }

    let mut c = ChartObject::sample(ChartKind::Pie);
    c.legend = true;
    c.look.font_scale = 18.0 / 34.0;
    c.segments.as_mut().unwrap().label_font_scale = Some(18.0 / 50.0);
    let sizes = run_sizes(&scene(&pie_doc(c)));
    let legend_sz = sizes.iter().find(|(t, _)| t == "Апрель").expect("легенда «Апрель»").1;
    let slice_sz = sizes.iter().find(|(t, _)| t == "35\u{a0}%").expect("доля «35 %»").1;
    assert!((legend_sz - 18.0).abs() < 0.2, "легенда должна оставаться 18 pt, получили {legend_sz}");
    assert!((slice_sz - 18.0).abs() < 0.2, "подпись доли должна быть 18 pt, получили {slice_sz}");
}
