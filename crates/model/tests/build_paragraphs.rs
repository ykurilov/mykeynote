//! Появление текста по пунктам, как в Keynote: «По пункту», «По пункту с группами»
//! и «Анимировать с N по M» — какие абзацы появляются на каком шаге.
use mk_model::*;

fn text(lines: &[(&str, u8)]) -> TextContent {
    let mut t = TextContent::new(TextRole::Body, "");
    t.body.paragraphs = lines
        .iter()
        .map(|(s, level)| {
            let mut p = Paragraph::plain(*s);
            p.level = *level;
            p
        })
        .collect();
    t
}

fn build(delivery: BuildDelivery, range: Option<ParagraphRange>) -> Build {
    Build {
        id: BuildId::random(),
        object: "o".into(),
        phase: BuildPhase::In,
        effect: BuildEffect::Dissolve,
        trigger: BuildTrigger::OnClick,
        duration_ms: 500,
        delivery,
        range,
        text_animation: None,
    }
}

#[test]
fn by_paragraph_steps_skip_empty_lines() {
    let t = text(&[("Один", 0), ("", 0), ("Два", 0), ("Три", 1)]);
    assert_eq!(build(BuildDelivery::ByParagraph, None).paragraph_steps(&t), vec![vec![0], vec![2], vec![3]]);
}

#[test]
fn by_group_keeps_subpoints_with_their_point() {
    let t = text(&[("А", 0), ("а1", 1), ("а2", 2), ("Б", 0), ("б1", 1), ("В", 0)]);
    assert_eq!(build(BuildDelivery::ByParagraphGroup, None).paragraph_steps(&t), vec![vec![0, 1, 2], vec![3, 4], vec![5]]);
}

#[test]
fn range_limits_which_steps_animate() {
    let t = text(&[("1", 0), ("2", 0), ("3", 0), ("4", 0)]);
    let r = Some(ParagraphRange { first: 2, last: 3 });
    assert_eq!(build(BuildDelivery::ByParagraph, r).paragraph_steps(&t), vec![vec![1], vec![2]]);
    // Диапазон шире текста обрезается; перевёрнутый — пусто.
    let wide = Some(ParagraphRange { first: 3, last: 99 });
    assert_eq!(build(BuildDelivery::ByParagraph, wide).paragraph_steps(&t), vec![vec![2], vec![3]]);
    let g = text(&[("А", 0), ("а", 1), ("Б", 0), ("В", 0), ("в", 1)]);
    let r = Some(ParagraphRange { first: 2, last: 3 });
    assert_eq!(build(BuildDelivery::ByParagraphGroup, r).paragraph_steps(&g), vec![vec![2], vec![3, 4]], "в группах диапазон считает группы");
}

#[test]
fn all_at_once_has_no_paragraph_steps() {
    let t = text(&[("1", 0), ("2", 0)]);
    assert!(build(BuildDelivery::AllAtOnce, None).paragraph_steps(&t).is_empty());
}

#[test]
fn range_is_optional_in_json() {
    let b = build(BuildDelivery::ByParagraphGroup, Some(ParagraphRange { first: 1, last: 2 }));
    let json = serde_json::to_value(&b).unwrap();
    assert_eq!(json["delivery"], "byParagraphGroup");
    assert_eq!(json["range"], serde_json::json!({ "first": 1, "last": 2 }));
    let mut old = serde_json::to_value(build(BuildDelivery::ByParagraph, None)).unwrap();
    assert!(old.get("range").is_none(), "без диапазона поле не пишется");
    old.as_object_mut().unwrap().remove("range");
    let back: Build = serde_json::from_value(old).unwrap();
    assert_eq!(back.range, None, "старые файлы читаются");
}

#[test]
fn text_animation_by_word_in_json_and_timing() {
    let mut b = build(BuildDelivery::AllAtOnce, None);
    let old = serde_json::to_value(&b).unwrap();
    assert!(old.get("textAnimation").is_none(), "без анимации текста поле не пишется");
    b.text_animation = Some(TextAnimation { unit: TextUnit::Word, delay_ms: Some(80) });
    let json = serde_json::to_value(&b).unwrap();
    assert_eq!(json["textAnimation"], serde_json::json!({ "unit": "word", "delayMs": 80 }));
    let back: Build = serde_json::from_value(json).unwrap();
    assert_eq!(back, b);

    // С паузой: каждая единица — вся длительность, следующая через паузу.
    let t = TextAnimation { unit: TextUnit::Character, delay_ms: Some(50) };
    assert_eq!(t.timing(400, 5), UnitTiming { stagger_ms: 50, unit_ms: 400, total_ms: 600 });
    // Без паузы: все единицы укладываются в длительность сборки.
    let auto = TextAnimation { unit: TextUnit::Word, delay_ms: None };
    assert_eq!(auto.timing(1000, 6), UnitTiming { stagger_ms: 100, unit_ms: 500, total_ms: 1000 });
    assert_eq!(auto.timing(1000, 1), UnitTiming { stagger_ms: 0, unit_ms: 1000, total_ms: 1000 });
}

/// Таблица 3×3, первая ячейка второй строки объединена на два столбца.
fn table() -> TableObject {
    let row = |n: usize, h: f64| TableRow { height: h, cells: (0..n).map(|i| TableCell::new(&i.to_string())).collect() };
    let mut merged = row(2, 40.0);
    merged.cells[0].col_span = 2;
    TableObject::new(vec![100.0; 3], vec![row(3, 40.0), merged, row(3, 40.0)])
}

#[test]
fn table_steps_by_row_column_and_cell() {
    let t = table();
    let b = |delivery, range| build(delivery, range).table_steps(&t);
    assert_eq!(b(BuildDelivery::ByRow, None), vec![vec![[0, 0], [0, 1], [0, 2]], vec![[1, 0], [1, 2]], vec![[2, 0], [2, 1], [2, 2]]]);
    assert_eq!(b(BuildDelivery::ByColumn, None), vec![vec![[0, 0], [1, 0], [2, 0]], vec![[0, 1], [2, 1]], vec![[0, 2], [1, 2], [2, 2]]], "объединённая ячейка — со своим первым столбцом");
    assert_eq!(b(BuildDelivery::ByCell, None).len(), 8);
    assert_eq!(b(BuildDelivery::ByCell, Some(ParagraphRange { first: 4, last: 5 })), vec![vec![[1, 0]], vec![[1, 2]]]);
    assert!(b(BuildDelivery::AllAtOnce, None).is_empty());
    assert!(b(BuildDelivery::ByParagraph, None).is_empty(), "по пунктам — не для таблиц");
    let text = text(&[("1", 0), ("2", 0)]);
    assert!(build(BuildDelivery::ByRow, None).paragraph_steps(&text).is_empty(), "по строкам — не для текста");
    assert_eq!(serde_json::to_value(BuildDelivery::ByCell).unwrap(), "byCell");
}

#[test]
fn by_highlighted_paragraph_goes_point_by_point_and_keeps_its_name() {
    let t = text(&[("Один", 0), ("Два", 1), ("", 0), ("Три", 0)]);
    let b = build(BuildDelivery::ByHighlightedParagraph, None);
    assert!(b.delivery.is_by_paragraph());
    assert_eq!(b.paragraph_steps(&t), vec![vec![0], vec![1], vec![3]], "каждый пункт — свой шаг, подпункты тоже");
    assert_eq!(serde_json::to_value(&b).unwrap()["delivery"], "byHighlightedParagraph");
}
