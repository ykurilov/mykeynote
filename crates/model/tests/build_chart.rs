//! Появление диаграммы по частям, как в Keynote (замер s58): у осевых — «Сначала фон», «По сериям»,
//! «По наборам», «По элементу в серии», «По элементу в наборе»; у круговой — «По сегментам».
//! Ключи частей: `bg` — фон (оси, сетка, подписи, легенда), `sNcK` — элемент серии N в наборе K,
//! `sN-` — то, что у серии без набора (линия, область, линия тренда), идёт с первым элементом серии.
use mk_model::*;

fn build(delivery: BuildDelivery) -> Build {
    Build {
        id: BuildId::random(),
        object: "o".into(),
        phase: BuildPhase::In,
        effect: BuildEffect::Dissolve,
        trigger: BuildTrigger::OnClick,
        duration_ms: 500,
        delivery,
        range: None,
        text_animation: None,
    }
}

fn steps(delivery: BuildDelivery, c: &ChartObject) -> Vec<Vec<String>> {
    build(delivery).chart_steps(c)
}

fn keys(v: &[&[&str]]) -> Vec<Vec<String>> {
    v.iter().map(|s| s.iter().map(|k| k.to_string()).collect()).collect()
}

#[test]
fn column_chart_builds_background_first_then_series_sets_or_elements() {
    // Образец: 2 серии × 4 набора.
    let c = ChartObject::sample(ChartKind::Column);
    assert!(steps(BuildDelivery::AllAtOnce, &c).is_empty(), "целиком — без шагов");
    let s0 = ["s0c0", "s0-", "s0c1", "s0c2", "s0c3"];
    let s1 = ["s1c0", "s1-", "s1c1", "s1c2", "s1c3"];
    let both: Vec<&str> = s0.iter().chain(&s1).copied().collect();
    assert_eq!(steps(BuildDelivery::BackgroundFirst, &c), keys(&[&["bg"], &both]));
    assert_eq!(steps(BuildDelivery::BySeries, &c), keys(&[&["bg"], &s0, &s1]));
    assert_eq!(steps(BuildDelivery::ByCategory, &c), keys(&[&["bg"], &["s0c0", "s0-", "s1c0", "s1-"], &["s0c1", "s1c1"], &["s0c2", "s1c2"], &["s0c3", "s1c3"]]));
    let by_series = steps(BuildDelivery::BySeriesElement, &c);
    assert_eq!(by_series.len(), 1 + 8);
    assert_eq!(by_series[1..3], keys(&[&["s0c0", "s0-"], &["s0c1"]])[..]);
    assert_eq!(by_series[5], keys(&[&["s1c0", "s1-"]])[0]);
    let by_set = steps(BuildDelivery::ByCategoryElement, &c);
    assert_eq!(by_set[1..4], keys(&[&["s0c0", "s0-"], &["s1c0", "s1-"], &["s0c1"]])[..]);
}

#[test]
fn empty_values_have_no_element() {
    let mut c = ChartObject::sample(ChartKind::Column);
    c.series[1].values[2] = None;
    let by_series = steps(BuildDelivery::BySeriesElement, &c);
    assert_eq!(by_series.len(), 1 + 7);
    assert!(!by_series.iter().flatten().any(|k| k == "s1c2"));
    assert_eq!(steps(BuildDelivery::ByCategory, &c)[3], keys(&[&["s0c2"]])[0]);
}

#[test]
fn pie_builds_by_segment_with_background_on_the_first() {
    let c = ChartObject::sample(ChartKind::Pie);
    let s = steps(BuildDelivery::BySegment, &c);
    let sets = c.categories.len();
    assert_eq!(s.len(), sets);
    assert_eq!(s[0], keys(&[&["bg", "s0c0", "s0-"]])[0]);
    assert_eq!(s[1], keys(&[&["s0c1"]])[0]);
    // Подача осевых у круговой не действует, и наоборот.
    assert!(steps(BuildDelivery::BySeries, &c).is_empty());
    assert!(steps(BuildDelivery::BySegment, &ChartObject::sample(ChartKind::Column)).is_empty());
}

#[test]
fn deliveries_offered_for_each_chart_kind() {
    use BuildDelivery::*;
    assert_eq!(BuildDelivery::chart_options(ChartKind::Column), [AllAtOnce, BackgroundFirst, BySeries, ByCategory, BySeriesElement, ByCategoryElement]);
    assert_eq!(BuildDelivery::chart_options(ChartKind::Donut), [AllAtOnce, BySegment]);
    assert!(BySeries.is_by_chart() && BySegment.is_by_chart() && !ByRow.is_by_chart() && !AllAtOnce.is_by_chart());
}

#[test]
fn range_keeps_steps_first_to_last() {
    let c = ChartObject::sample(ChartKind::Column);
    let mut b = build(BuildDelivery::BySeries);
    b.range = Some(ParagraphRange { first: 2, last: 3 });
    assert_eq!(b.chart_steps(&c), keys(&[&["s0c0", "s0-", "s0c1", "s0c2", "s0c3"], &["s1c0", "s1-", "s1c1", "s1c2", "s1c3"]]));
}

/// Общие случаи с показом (app/src/show/chartSteps.cases.json): шаги в Rust и TS одни.
#[derive(serde::Deserialize)]
struct Case {
    name: String,
    kind: ChartKind,
    values: Vec<Vec<Option<f64>>>,
    categories: usize,
    delivery: BuildDelivery,
    range: Option<ParagraphRange>,
    steps: Vec<Vec<String>>,
}

#[derive(serde::Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

#[test]
fn chart_steps_match_cases_shared_with_the_show() {
    let cases: Cases = serde_json::from_str(include_str!("../../../app/src/show/chartSteps.cases.json")).unwrap();
    assert!(cases.cases.len() >= 10);
    for case in cases.cases {
        let mut c = ChartObject::sample(case.kind);
        c.categories = (0..case.categories).map(|k| format!("К{k}")).collect();
        c.series = case.values.iter().enumerate().map(|(i, v)| ChartSeries { name: format!("С{i}"), values: v.clone(), ..Default::default() }).collect();
        let mut b = build(case.delivery);
        b.range = case.range;
        assert_eq!(b.chart_steps(&c), case.steps, "{}", case.name);
    }
}

#[test]
fn build_fits_a_changed_chart() {
    // Столбцы → круговая: «По сериям» у круговой нет — подача сбрасывается на «Все сразу» (замечание R2).
    let mut b = build(BuildDelivery::BySeries);
    b.range = Some(ParagraphRange { first: 2, last: 3 });
    b.fit_chart(&ChartObject::sample(ChartKind::Pie));
    assert_eq!((b.delivery, b.range), (BuildDelivery::AllAtOnce, None));
    // Шагов стало меньше — явный диапазон ужимается до допустимого.
    let mut c = ChartObject::sample(ChartKind::Column);
    let mut b = build(BuildDelivery::ByCategory);
    b.range = Some(ParagraphRange { first: 2, last: 5 });
    c.categories.truncate(2);
    for s in &mut c.series {
        s.values.truncate(2);
    }
    b.fit_chart(&c);
    assert_eq!(b.range, Some(ParagraphRange { first: 2, last: 3 }));
    // Совсем за краем — с последнего по последний; весь охват — без диапазона, как у Keynote по умолчанию.
    let mut b = build(BuildDelivery::ByCategory);
    b.range = Some(ParagraphRange { first: 5, last: 5 });
    b.fit_chart(&c);
    assert_eq!(b.range, Some(ParagraphRange { first: 3, last: 3 }));
    let mut b = build(BuildDelivery::ByCategory);
    b.range = Some(ParagraphRange { first: 1, last: 9 });
    b.fit_chart(&c);
    assert_eq!(b.range, None);
    // Допустимое не трогается.
    let mut b = build(BuildDelivery::BySeries);
    b.range = Some(ParagraphRange { first: 2, last: 3 });
    b.fit_chart(&ChartObject::sample(ChartKind::Column));
    assert_eq!((b.delivery, b.range), (BuildDelivery::BySeries, Some(ParagraphRange { first: 2, last: 3 })));
}
