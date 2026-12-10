//! Отчёт экспорта в PowerPoint: что в PPTX передаётся упрощённо, как окно «Предупреждения» Keynote.
mod common;

use common::*;
use mk_interop::{export_pptx, export_pptx_with_report};
use mk_model::*;

fn line(start: LineEnd, end: LineEnd) -> SlideObject {
    SlideObject::shape(Frame::new(100.0, 100.0, 400.0, 20.0), ShapeGeometry::line(start, end, None), Fill::None)
}

fn doc_with(slide: Slide) -> (Document, usize) {
    let mut doc = sample_document();
    doc.presentation.slides.push(slide.into());
    let n = doc.presentation.slides.len();
    (doc, n)
}

fn warnings(doc: &Document) -> Vec<String> {
    let (bytes, report) = export_pptx_with_report(doc).unwrap();
    assert_eq!(bytes, export_pptx(doc).unwrap(), "файл тот же, что и без отчёта");
    report.warnings
}

#[test]
fn square_line_ends_become_diamonds_and_the_report_says_so() {
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![line(LineEnd::Square, LineEnd::Arrow), line(LineEnd::None, LineEnd::Square)];
    let (doc, n) = doc_with(slide);
    let w = warnings(&doc);
    let ends: Vec<_> = w.iter().filter(|s| s.contains("Квадрат")).collect();
    assert_eq!(ends.len(), 1, "одна строка на слайд и вид конца: {w:?}");
    assert!(ends[0].starts_with(&format!("Слайд {n}:")) && ends[0].contains("Ромб"), "{w:?}");
    assert!(!w.iter().any(|s| s.contains("«Стрелка»")), "стрелка передаётся точно: {w:?}");
}

#[test]
fn effects_missing_in_powerpoint_are_reported() {
    let mut slide = Slide::new("blank".into());
    let shape = SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 100.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(1, 2, 3)));
    slide.builds = vec![Build {
        id: BuildId::random(),
        object: shape.id.clone(),
        phase: BuildPhase::In,
        effect: BuildEffect::Blur,
        trigger: BuildTrigger::OnClick,
        duration_ms: 1000,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    }];
    slide.objects = vec![shape];
    slide.transition = Some(Transition { effect: TransitionEffect::Swing, duration_ms: 900, trigger: TransitionTrigger::OnClick });
    slide.background = Some(mk_themes::dynamic_backgrounds().into_iter().find(|p| p.id == "greenWaves").unwrap().fill);
    let (doc, n) = doc_with(slide);
    let w = warnings(&doc);
    let on = |needle: &str| w.iter().any(|s| s.starts_with(&format!("Слайд {n}:")) && s.contains(needle));
    assert!(on("«Качели»"), "{w:?}");
    assert!(on("«Размывание»"), "{w:?}");
    assert!(on("Динамический фон"), "{w:?}");
}

fn build_on(object: &SlideObject, effect: BuildEffect) -> Build {
    Build {
        id: BuildId::random(),
        object: object.id.clone(),
        phase: BuildPhase::Action,
        effect,
        trigger: BuildTrigger::OnClick,
        duration_ms: 1000,
        delivery: BuildDelivery::AllAtOnce,
        range: None,
        text_animation: None,
    }
}

fn rect() -> SlideObject {
    SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 100.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(1, 2, 3)))
}

fn slide_warnings(slide: Slide) -> (Vec<String>, usize) {
    let (doc, n) = doc_with(slide);
    (warnings(&doc), n)
}

fn has(w: &[String], n: usize, needle: &str) -> bool {
    w.iter().any(|s| s.starts_with(&format!("Слайд {n}:")) && s.contains(needle))
}

#[test]
fn emphasis_effects_shown_as_pulse_in_powerpoint_are_reported() {
    let shape = rect();
    let mut slide = Slide::new("blank".into());
    slide.builds = [Emphasis::Bounce, Emphasis::Flip, Emphasis::Pop, Emphasis::Pulse, Emphasis::Blink, Emphasis::Jiggle]
        .into_iter()
        .map(|kind| build_on(&shape, BuildEffect::Emphasis { kind }))
        .collect();
    slide.objects = vec![shape];
    let (w, n) = slide_warnings(slide);
    for name in ["«Отскок»", "«Зеркально»", "«Расширение»"] {
        assert!(has(&w, n, name) && w.iter().any(|s| s.contains(name) && s.contains("«Пульсацией»")), "{name}: {w:?}");
    }
    for exact in ["«Импульсный»", "«Мигание»", "«Сдвиг»"] {
        assert!(!w.iter().any(|s| s.contains(exact)), "{exact} передаётся тем же движением: {w:?}");
    }
}

#[test]
fn drop_transition_becomes_cover_from_top() {
    let mut slide = Slide::new("blank".into());
    slide.transition = Some(Transition { effect: TransitionEffect::Drop, duration_ms: 900, trigger: TransitionTrigger::OnClick });
    let (w, n) = slide_warnings(slide);
    assert!(has(&w, n, "Переход «Сброс»"), "{w:?}");
}

#[test]
fn fade_through_color_is_reported_only_when_the_color_is_not_black() {
    let through = |color: Color| {
        let mut slide = Slide::new("blank".into());
        slide.transition = Some(Transition { effect: TransitionEffect::FadeThroughColor { color }, duration_ms: 900, trigger: TransitionTrigger::OnClick });
        slide_warnings(slide)
    };
    let (w, n) = through(Color::rgb(255, 255, 255));
    assert!(has(&w, n, "Переход «Наплыв цветом»") && has(&w, n, "чёрный"), "{w:?}");
    let (w, _) = through(Color::rgb(0, 0, 0));
    assert!(!w.iter().any(|s| s.contains("Наплыв цветом")), "через чёрный — точно: {w:?}");
}

fn at_least(text: &mut TextContent) {
    for p in &mut text.body.paragraphs {
        p.style.line_spacing_rule = Some(LineSpacingRule::AtLeast);
    }
}

#[test]
fn line_spacing_at_least_is_reported_in_text_and_in_table_cells() {
    let mut text = SlideObject::text(Frame::new(0.0, 0.0, 300.0, 100.0), TextContent::new(TextRole::Body, "Абзац"));
    if let ObjectContent::Text(t) = &mut text.content {
        at_least(&mut t.text);
    }
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![text];
    let (w, n) = slide_warnings(slide);
    assert!(has(&w, n, "«Не менее»"), "текст: {w:?}");

    let mut cell = TableCell::new("Ячейка");
    at_least(&mut cell.text);
    let table = TableObject::new(vec![100.0], vec![TableRow { height: 30.0, cells: vec![cell] }]);
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 100.0, 30.0), ObjectContent::Table(table))];
    let (w, n) = slide_warnings(slide);
    assert!(has(&w, n, "«Не менее»"), "таблица: {w:?}");
}

#[test]
fn triangle_down_chart_symbol_is_reported() {
    let chart = |symbol: DataSymbol| ChartObject {
        kind: ChartKind::Line,
        categories: vec!["А".into(), "Б".into()],
        series: vec![ChartSeries { name: "Ряд".into(), values: vec![Some(1.0), Some(2.0)], symbol: Some(symbol), ..Default::default() }],
        colors: Vec::new(),
        legend: false,
        look: ChartLook::default(),
        axes: Default::default(),
        data_orientation: Default::default(),
        segments: None,
    };
    let on_slide = |c: ChartObject| {
        let mut slide = Slide::new("blank".into());
        slide.objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 400.0, 300.0), ObjectContent::Chart(c))];
        slide_warnings(slide)
    };
    let (w, n) = on_slide(chart(DataSymbol::TriangleDown));
    assert!(has(&w, n, "«Треугольник вниз»"), "{w:?}");
    let (w, _) = on_slide(chart(DataSymbol::Triangle));
    assert!(!w.iter().any(|s| s.contains("Треугольник")), "{w:?}");
}

#[test]
fn value_label_places_powerpoint_lacks_are_reported() {
    // У линии в PPTX нет «Сверху» (только над и под точкой), у областей места нет совсем,
    // у столбцов с накоплением нет «Снаружи».
    let chart = |kind: ChartKind, pos: ValueLabelPosition| ChartObject {
        kind,
        categories: vec!["А".into(), "Б".into()],
        series: vec![ChartSeries { name: "Ряд".into(), values: vec![Some(1.0), Some(2.0)], labels: Some(pos), ..Default::default() }],
        colors: Vec::new(),
        legend: false,
        look: ChartLook::default(),
        axes: Default::default(),
        data_orientation: Default::default(),
        segments: None,
    };
    let on_slide = |c: ChartObject| {
        let mut slide = Slide::new("blank".into());
        slide.objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 400.0, 300.0), ObjectContent::Chart(c))];
        slide_warnings(slide)
    };
    for (kind, pos) in [(ChartKind::Line, ValueLabelPosition::Inside), (ChartKind::Area, ValueLabelPosition::Outside), (ChartKind::StackedColumn, ValueLabelPosition::Outside)] {
        let (w, n) = on_slide(chart(kind, pos));
        assert!(has(&w, n, "Место меток"), "{kind:?} {pos:?}: {w:?}");
    }
    for (kind, pos) in [(ChartKind::Line, ValueLabelPosition::Outside), (ChartKind::Column, ValueLabelPosition::Inside), (ChartKind::StackedColumn, ValueLabelPosition::Center)] {
        let (w, _) = on_slide(chart(kind, pos));
        assert!(!w.iter().any(|s| s.contains("Место меток")), "{kind:?} {pos:?}: {w:?}");
    }
}

#[test]
fn exact_content_gives_no_warnings() {
    let shape = rect();
    let mut slide = Slide::new("blank".into());
    slide.builds = vec![build_on(&shape, BuildEffect::Emphasis { kind: Emphasis::Pulse })];
    slide.objects = vec![shape, line(LineEnd::Arrow, LineEnd::Circle), SlideObject::text(Frame::new(0.0, 0.0, 300.0, 100.0), TextContent::new(TextRole::Body, "Абзац"))];
    slide.transition = Some(Transition { effect: TransitionEffect::Dissolve, duration_ms: 900, trigger: TransitionTrigger::OnClick });
    let mut doc = sample_document();
    doc.presentation.slides = vec![slide.into(), Slide::new("blank".into()).into()];
    assert_eq!(warnings(&doc), Vec::<String>::new());
}

#[test]
fn dynamic_background_is_called_a_still_picture() {
    let mut slide = Slide::new("blank".into());
    slide.background = Some(mk_themes::dynamic_backgrounds().into_iter().next().unwrap().fill);
    let (w, n) = slide_warnings(slide);
    assert!(has(&w, n, "неподвижная картинка"), "{w:?}");
}

#[test]
fn area_data_symbols_powerpoint_lacks_are_reported() {
    // В PPTX у площадной нет символов точек (areaChart без c:marker) — их потеря в отчёте; у линейной есть.
    let chart = |kind: ChartKind, symbol: Option<DataSymbol>| ChartObject {
        kind,
        categories: vec!["А".into(), "Б".into()],
        series: vec![ChartSeries { name: "Ряд".into(), values: vec![Some(1.0), Some(2.0)], symbol, ..Default::default() }],
        colors: Vec::new(),
        legend: false,
        look: ChartLook::default(),
        axes: Default::default(),
        data_orientation: Default::default(),
        segments: None,
    };
    let on_slide = |c: ChartObject| {
        let mut slide = Slide::new("blank".into());
        slide.objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 400.0, 300.0), ObjectContent::Chart(c))];
        slide_warnings(slide)
    };
    for kind in [ChartKind::Area, ChartKind::StackedArea] {
        let (w, n) = on_slide(chart(kind, Some(DataSymbol::Square)));
        assert!(has(&w, n, "Символы данных"), "{kind:?}: {w:?}");
    }
    for (kind, symbol) in [(ChartKind::Area, None), (ChartKind::Area, Some(DataSymbol::None)), (ChartKind::Line, Some(DataSymbol::Square))] {
        let (w, _) = on_slide(chart(kind, symbol));
        assert!(!w.iter().any(|s| s.contains("Символы данных")), "{kind:?} {symbol:?}: {w:?}");
    }
}

#[test]
fn table_formulas_go_to_powerpoint_as_values_and_the_report_says_so() {
    use std::io::Read;
    let row = |cells: &[&str]| TableRow { height: 30.0, cells: cells.iter().map(|s| TableCell::new(s)).collect() };
    let table = TableObject::new(vec![100.0; 3], vec![row(&["10", "3", "=A1*B1"]), row(&["", "=1/0", "=СУММ(C1:C1)+1"])]);
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 300.0, 60.0), ObjectContent::Table(table))];
    let (doc, n) = doc_with(slide);
    let (bytes, report) = export_pptx_with_report(&doc).unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name(&format!("ppt/slides/slide{n}.xml")).unwrap().read_to_string(&mut xml).unwrap();
    assert!(xml.contains("<a:t>30</a:t>") && xml.contains("<a:t>31</a:t>"), "в файле результаты");
    assert!(!xml.contains("A1*B1") && !xml.contains("СУММ"), "формул в файле нет");
    assert!(xml.contains("<a:t>⚠</a:t>") && !xml.contains("Ошибка"), "ошибка формулы — знаком, как значок в ячейке");
    assert!(has(&report.warnings, n, "Формулы в ячейках в PowerPoint стали значениями"), "{:?}", report.warnings);

    let (w, _) = slide_warnings({
        let mut s = Slide::new("blank".into());
        let plain = TableObject::new(vec![100.0], vec![row(&["10"])]);
        s.objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 100.0, 30.0), ObjectContent::Table(plain))];
        s
    });
    assert!(!w.iter().any(|s| s.contains("Формулы")), "без формул строки нет: {w:?}");
}

#[test]
fn connection_offset_is_lost_in_powerpoint_and_the_report_says_so() {
    let (a, b) = (rect(), rect());
    let mut l = line(LineEnd::None, LineEnd::None);
    let mut connection = LineConnection::new(a.id.clone(), b.id.clone());
    if let ObjectContent::Shape(s) = &mut l.content {
        s.connection = Some(connection.clone());
    }
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![a.clone(), b.clone(), l.clone()];
    let (w, _) = slide_warnings(slide.clone());
    assert!(!w.iter().any(|s| s.contains("Сдвиг")), "без сдвига строки нет: {w:?}");

    connection.end_offset = 8.0;
    if let ObjectContent::Shape(s) = &mut slide.objects[2].content {
        s.connection = Some(connection);
    }
    let (w, n) = slide_warnings(slide);
    assert!(has(&w, n, "Сдвиг концов соединительной линии"), "{w:?}");
}

#[test]
fn tiered_numbers_restart_and_zero_start_are_lost_in_powerpoint_and_the_report_says_so() {
    const NOTE: &str = "Многоуровневая нумерация, «Начать с:» и начало с 0 в PowerPoint не хранятся";
    let list = |bullet: Bullet| {
        let mut t = TextContent::new(TextRole::Body, "Один\nДва");
        t.body.paragraphs[1].style.bullet = Some(bullet);
        let mut s = Slide::new("blank".into());
        s.objects = vec![SlideObject::text(Frame::new(0.0, 0.0, 300.0, 100.0), t)];
        s
    };
    let numbered = Bullet::numbered();
    let (w, n) = slide_warnings(list(numbered.clone()));
    assert!(!has(&w, n, NOTE), "без них строки нет: {w:?}");
    let Bullet::Numbered { format, .. } = numbered else { unreachable!() };
    for bullet in [
        Bullet::Numbered { start: 1, format, tiered: true, restart: false },
        Bullet::Numbered { start: 0, format, tiered: false, restart: false },
    ] {
        let (w, n) = slide_warnings(list(bullet.clone()));
        assert!(has(&w, n, NOTE), "{bullet:?}: {w:?}");
    }
    // «Начать с:» теряется, только когда номера без него другие: посреди списка — да,
    // на каждом абзаце списка из pptx (так его читает Keynote) — нет.
    let numbers = |second_restarts: bool| {
        let mut t = TextContent::new(TextRole::Body, "Один\nДва\nТри");
        for (i, p) in t.body.paragraphs.iter_mut().enumerate() {
            p.style.bullet = Some(Bullet::Numbered { start: if i == 1 && second_restarts { 4 } else { 1 }, format, tiered: false, restart: i == 1 || !second_restarts });
        }
        let mut s = Slide::new("blank".into());
        s.objects = vec![SlideObject::text(Frame::new(0.0, 0.0, 300.0, 100.0), t)];
        slide_warnings(s)
    };
    let (w, n) = numbers(true);
    assert!(has(&w, n, NOTE), "«Начать с: 4» посреди списка: {w:?}");
    let (w, n) = numbers(false);
    assert!(!has(&w, n, NOTE), "список из pptx: {w:?}");
}

#[test]
fn pie_label_distance_powerpoint_lacks_is_reported_only_with_labels() {
    const NOTE: &str = "Расстояние меток долей";
    let on_slide = |c: ChartObject| {
        let mut slide = Slide::new("blank".into());
        slide.objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 400.0, 400.0), ObjectContent::Chart(c))];
        slide_warnings(slide)
    };
    let (w, n) = on_slide(ChartObject::sample(ChartKind::Pie));
    assert!(has(&w, n, NOTE), "{w:?}");
    assert!(has(&w, n, "обрезку по краю круга") && has(&w, n, "отход налезающих меток наружу"), "и места меток: {w:?}");
    let mut old = ChartObject::sample(ChartKind::Pie);
    old.segments = None;
    let mut hidden = ChartObject::sample(ChartKind::Donut);
    hidden.segments.as_mut().unwrap().values = false;
    for c in [old, hidden, ChartObject::sample(ChartKind::Column)] {
        let (w, _) = on_slide(c);
        assert!(!w.iter().any(|s| s.contains(NOTE)), "{w:?}");
    }
}

#[test]
fn angled_or_ended_pie_leader_lines_are_reported_powerpoint_keeps_only_straight() {
    const NOTE: &str = "PowerPoint не хранит: там линии выноски прямые без концов";
    let on_slide = |c: ChartObject| {
        let mut slide = Slide::new("blank".into());
        slide.objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 400.0, 400.0), ObjectContent::Chart(c))];
        slide_warnings(slide).0
    };
    let pie = ChartObject::sample(ChartKind::Pie);
    let with = |f: &dyn Fn(&mut PieSegments)| {
        let mut c = pie.clone();
        f(c.segments.as_mut().unwrap());
        c
    };
    assert!(!on_slide(pie.clone()).iter().any(|s| s.contains(NOTE)), "прямые без концов — строки нет");
    let angled = with(&|s| s.leader.kind = LeaderKind::Angled);
    let ended = with(&|s| s.leader.end = LineEnd::Arrow);
    for c in [angled.clone(), ended] {
        assert!(on_slide(c.clone()).iter().any(|s| s.contains(NOTE)), "{:?}", c.segments);
    }
    // Линии выключены или меток нет — не о чем предупреждать.
    let off = with(&|s| (s.leader.kind, s.leader.show) = (LeaderKind::Angled, false));
    let unlabeled = with(&|s| (s.leader.kind, s.values) = (LeaderKind::Angled, false));
    for c in [off, unlabeled] {
        assert!(!on_slide(c).iter().any(|s| s.contains(NOTE)));
    }
}

#[test]
fn own_list_styles_lose_their_names_in_powerpoint_and_the_report_says_so() {
    const NOTE: &str = "Свои стили списков в PowerPoint не хранятся";
    let with_name = |name: &str| {
        let mut t = TextContent::new(TextRole::Body, "Один");
        t.paragraph_style.list_style = Some(name.into());
        let mut s = Slide::new("blank".into());
        s.objects = vec![SlideObject::text(Frame::new(0.0, 0.0, 300.0, 100.0), t)];
        let mut doc = sample_document();
        doc.presentation.slides = vec![s.into()];
        doc
    };
    let w = warnings(&with_name("Пункт"));
    assert!(!w.iter().any(|s| s.contains(NOTE)), "без своих строки нет: {w:?}");
    let w = warnings(&with_name("Свой"));
    assert!(w.iter().any(|s| s.starts_with(NOTE)), "у абзаца свой стиль: {w:?}");
    let mut doc = with_name("Пункт");
    let theme = std::sync::Arc::make_mut(&mut doc.presentation.theme);
    theme.list_styles.push(NamedListStyle { name: "Свой".into(), style: ParagraphStyle::default() });
    let w = warnings(&doc);
    assert!(w.iter().any(|s| s.starts_with(NOTE)), "свой стиль в теме: {w:?}");
}

#[test]
fn axis_parts_powerpoint_lacks_are_reported() {
    let chart = |axes: ChartAxes| ChartObject {
        kind: ChartKind::Column,
        categories: vec!["А".into(), "Б".into()],
        series: vec![ChartSeries { name: "Ряд".into(), values: vec![Some(1.0), Some(2.0)], ..Default::default() }],
        colors: Vec::new(),
        legend: false,
        look: ChartLook::default(),
        axes,
        data_orientation: Default::default(),
        segments: None,
    };
    let on_slide = |c: ChartObject| {
        let mut slide = Slide::new("blank".into());
        slide.objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 400.0, 300.0), ObjectContent::Chart(c))];
        slide_warnings(slide)
    };
    let mut axes = ChartAxes::default();
    axes.value.reference_lines.push(ReferenceLine::new(ReferenceKind::Average));
    axes.value.grid.shadow = true;
    axes.value.show_min = false;
    axes.category.series_names = true;
    let (w, n) = on_slide(chart(axes));
    for part in ["«Базовые линии»", "«Тень» линий сетки", "«Показывать минимальное значение»", "«Названия серий»"] {
        assert!(has(&w, n, part), "{part}: {w:?}");
    }
    let mut plain = ChartAxes::default();
    plain.value.title = Some("Выручка".into());
    plain.value.max = Some(10.0);
    let (w, _) = on_slide(chart(plain));
    assert!(!w.iter().any(|s| s.contains("Базовые линии")), "{w:?}");
}

#[test]
fn chart_build_by_parts_is_reported_as_whole_in_powerpoint() {
    let chart = SlideObject::new(Frame::new(0.0, 0.0, 400.0, 300.0), ObjectContent::Chart(ChartObject::sample(ChartKind::Column)));
    let mut by_series = build_on(&chart, BuildEffect::Dissolve);
    by_series.phase = BuildPhase::In;
    by_series.delivery = BuildDelivery::BySeries;
    let whole = Build { delivery: BuildDelivery::AllAtOnce, ..by_series.clone() };
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![chart];
    slide.builds = vec![whole.clone()];
    let (w, n) = slide_warnings(slide.clone());
    assert!(!has(&w, n, "диаграмм"), "{w:?}");
    slide.builds = vec![by_series];
    let (w, n) = slide_warnings(slide);
    assert!(has(&w, n, "«По сериям»"), "{w:?}");
}

#[test]
fn style_shortcuts_are_reported_as_lost() {
    let mut doc = sample_document();
    assert!(!warnings(&doc).iter().any(|s| s.contains("F1–F8")), "без клавиш строки нет");
    std::sync::Arc::make_mut(&mut doc.presentation.theme).style_shortcuts = vec![StyleShortcut { key: 2, kind: StyleKind::List, style: "Пункт".into() }];
    assert!(warnings(&doc).contains(&"Клавиши F1–F8 у стилей в PowerPoint не сохраняются.".to_string()), "{:?}", warnings(&doc));
}

#[test]
fn named_text_styles_are_reported_as_lost() {
    const NOTE: &str = "Стили абзацев и символов в PowerPoint не хранятся";
    let mut doc = sample_document();
    assert!(!warnings(&doc).iter().any(|s| s.contains(NOTE)), "без стилей по имени строки нет: {:?}", warnings(&doc));
    let mut t = TextContent::new(TextRole::TextBox, "Цитата");
    t.paragraph_style.style_name = Some(paragraph_style_names::QUOTE.into());
    std::sync::Arc::make_mut(&mut doc.presentation.slides[0]).objects.push(SlideObject::text(Frame::new(0.0, 0.0, 300.0, 80.0), t));
    assert!(warnings(&doc).iter().any(|s| s.contains(NOTE)), "{:?}", warnings(&doc));
}

#[test]
fn brushes_are_reported_as_solid_lines() {
    let mut slide = Slide::new("blank".into());
    let mut a = line(LineEnd::None, LineEnd::None);
    let mut b = line(LineEnd::None, LineEnd::None);
    for (o, dash) in [(&mut a, DashStyle::Chalk), (&mut b, DashStyle::Pen)] {
        if let ObjectContent::Shape(s) = &mut o.content {
            s.stroke = Some(Stroke { color: Color::BLACK, width: 4.0, dash });
        }
    }
    slide.objects = vec![a, b];
    let (doc, n) = doc_with(slide);
    let w = warnings(&doc);
    let on = |needle: &str| w.iter().any(|s| s.starts_with(&format!("Слайд {n}:")) && s.contains(needle) && s.contains("сплошная линия"));
    assert!(on("«Мел»") && on("«Перо»"), "{w:?}");
}

#[test]
fn several_header_rows_become_one_in_powerpoint_and_the_report_says_so() {
    let row = || TableRow { height: 30.0, cells: vec![TableCell::new("А")] };
    let table_slide = |header_rows: u32| {
        let mut s = Slide::new("blank".into());
        let t = TableObject { header_rows, ..TableObject::new(vec![100.0], vec![row(), row(), row()]) };
        s.objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 100.0, 90.0), ObjectContent::Table(t))];
        s
    };
    let (w, n) = slide_warnings(table_slide(2));
    assert!(has(&w, n, "PowerPoint хранит только одну строку заголовков"), "{w:?}");
    let (w, _) = slide_warnings(table_slide(1));
    assert!(!w.iter().any(|s| s.contains("строку заголовков")), "одна строка заголовков передаётся точно: {w:?}");
}

fn gradient(midpoint: Option<f64>) -> Fill {
    Fill::LinearGradient {
        stops: vec![
            GradientStop { midpoint, offset: 0.0, color: Color::rgb(255, 0, 0) },
            GradientStop { midpoint: None, offset: 1.0, color: Color::rgb(0, 0, 255) },
        ],
        angle: 0.0,
    }
}

#[test]
fn shifted_gradient_midpoint_is_reported() {
    let shape = |m| SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 100.0), ShapeGeometry::Rectangle, gradient(m));
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![shape(Some(0.3))];
    let (doc, n) = doc_with(slide);
    let w = warnings(&doc);
    assert!(w.contains(&format!("Слайд {n}: Маркер середины градиента записан промежуточными точками.")), "{w:?}");

    let mut slide = Slide::new("blank".into());
    slide.objects = vec![shape(Some(0.5)), shape(None)];
    slide.background = Some(gradient(Some(0.5)));
    let (doc, _) = doc_with(slide);
    assert!(!warnings(&doc).iter().any(|s| s.contains("Маркер середины")), "середина посередине передаётся точно");

    let mut slide = Slide::new("blank".into());
    slide.background = Some(gradient(Some(0.8)));
    let (doc, n) = doc_with(slide);
    assert!(warnings(&doc).iter().any(|s| s.starts_with(&format!("Слайд {n}: Маркер середины"))), "фон слайда тоже");
}

#[test]
fn shifted_gradient_midpoint_in_groups_and_layouts_is_reported() {
    let shape = SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 100.0), ShapeGeometry::Rectangle, gradient(Some(0.3)));
    let group = SlideObject::new(Frame::new(0.0, 0.0, 100.0, 100.0), ObjectContent::Group(GroupObject { objects: vec![shape] }));
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![group];
    let (doc, n) = doc_with(slide);
    let w = warnings(&doc);
    assert!(w.contains(&format!("Слайд {n}: Маркер середины градиента записан промежуточными точками.")), "фигура в группе: {w:?}");

    let (mut doc, _) = doc_with(Slide::new("blank".into()));
    let layout = &mut std::sync::Arc::make_mut(&mut doc.presentation.theme).layouts[0];
    layout.background = Some(gradient(Some(0.7)));
    let name = layout.name.clone();
    let w = warnings(&doc);
    assert!(w.contains(&format!("Макет «{name}»: Маркер середины градиента записан промежуточными точками.")), "фон макета: {w:?}");
}

#[test]
fn custom_cell_format_goes_to_powerpoint_as_shown_text_and_the_report_says_so() {
    let mut cell = TableCell::new("1234,5");
    cell.format = Some(CellFormat::Custom { name: "Мой".into(), kind: CustomKind::Number, tokens: vec![CustomToken::Integer { thousands: true, digits: 1 }] });
    let table = TableObject::new(vec![100.0], vec![TableRow { height: 30.0, cells: vec![cell] }]);
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 100.0, 30.0), ObjectContent::Table(table))];
    let (w, n) = slide_warnings(slide);
    assert!(has(&w, n, "Пользовательский формат ячеек в PowerPoint стал готовым текстом"), "{w:?}");
}

#[test]
fn line_spacing_at_least_takes_the_natural_line_from_the_document_fonts() {
    use std::io::Read;
    // «Не менее 10» у Inter 48: в PPTX — одинарная строка Inter по шрифтам документа (47 + 12 = 59 пт).
    let mut content = TextContent::new(TextRole::Body, "Абзац");
    content.char_style.font_family = Some("Inter".into());
    content.char_style.font_size = Some(48.0);
    at_least(&mut content);
    for p in &mut content.body.paragraphs {
        p.style.line_spacing = Some(10.0);
    }
    let mut slide = Slide::new("blank".into());
    slide.objects = vec![SlideObject::text(Frame::new(0.0, 0.0, 600.0, 200.0), content)];
    let (doc, n) = doc_with(slide);
    let fonts = mk_render::FontLibrary::bundled_only();
    let (bytes, _) = mk_interop::export_pptx_with_fonts(&doc, &fonts).unwrap();
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name(&format!("ppt/slides/slide{n}.xml")).unwrap().read_to_string(&mut xml).unwrap();
    assert!(xml.contains(r#"<a:lnSpc><a:spcPts val="5900"/></a:lnSpc>"#), "{xml}");
}
