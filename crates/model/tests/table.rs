//! Таблица как в Keynote: части таблицы, оформление по стилю, формат данных,
//! выделение по условию.
use mk_model::*;

fn table(rows: usize, cols: usize) -> TableObject {
    TableObject::new(
        vec![100.0; cols],
        (0..rows).map(|r| TableRow { height: 40.0, cells: (0..cols).map(|c| TableCell::new(&format!("{r}{c}"))).collect() }).collect(),
    )
}

fn cell(text: &str, format: CellFormat) -> TableCell {
    let mut c = TableCell::new(text);
    c.format = Some(format);
    c
}

fn shown(text: &str, format: CellFormat) -> CellValue {
    cell(text, format).display()
}

fn t(s: &str) -> CellValue {
    CellValue::Text(s.to_string())
}

#[test]
fn old_tables_read_with_defaults() {
    let json = r#"{"columns":[10],"rows":[{"height":5,"cells":[{"text":{"body":{"paragraphs":[]},"role":"label"},"fill":{"type":"none"}}]}],"headerRows":1}"#;
    let t: TableObject = serde_json::from_str(json).unwrap();
    assert_eq!((t.header_columns, t.footer_rows, t.title_in_outline), (0, 0, false));
    assert_eq!(t.gridlines(), TableGridlines::default());
    assert!(t.gridlines().body_horizontal && t.gridlines().footer_rows, "без поля — все линии видны");
    let c = &t.rows[0].cells[0];
    assert_eq!((c.format.is_none(), c.borders.is_none(), c.highlights.is_empty()), (true, true, true));
    // Пустые новые поля в файл не пишутся.
    let back = serde_json::to_value(&t).unwrap();
    assert!(back.get("gridlines").is_none() && back.get("look").is_none() && back["rows"][0]["cells"][0].get("highlights").is_none());
}

#[test]
fn new_fields_survive_json() {
    let mut tb = table(3, 3);
    tb.header_columns = 1;
    tb.footer_rows = 1;
    tb.gridlines = Some(TableGridlines { body_vertical: false, ..Default::default() });
    tb.outline = Some(Stroke { color: Color::BLACK, width: 2.0, dash: DashStyle::Dash });
    tb.title_in_outline = true;
    tb.alternating_rows = Some(Color::rgb(1, 2, 3));
    tb.look = Some(TableLook { header_row_fill: Fill::solid(Color::rgb(9, 9, 9)), header_text_color: Some(Color::WHITE), ..Default::default() });
    let c = &mut tb.rows[1].cells[1];
    c.format = Some(CellFormat::Currency { symbol: "₽".into(), decimals: 2, thousands: true });
    c.borders = Some(CellBorders { top: Some(Stroke { color: Color::BLACK, width: 0.0, dash: DashStyle::Solid }), ..Default::default() });
    c.highlights = vec![HighlightRule { condition: HighlightCondition::Between { from: 1.0, to: 2.0 }, fill: Some(Color::WHITE), text_color: None, bold: true, italic: false }];
    let back: TableObject = serde_json::from_str(&serde_json::to_string(&tb).unwrap()).unwrap();
    assert_eq!(back, tb);
}

#[test]
fn regions_header_rows_then_footer_then_header_columns() {
    let mut tb = table(5, 3);
    tb.header_rows = 1;
    tb.header_columns = 1;
    tb.footer_rows = 1;
    assert_eq!(tb.region(0, 0), TableRegion::HeaderRow);
    assert_eq!(tb.region(0, 2), TableRegion::HeaderRow);
    assert_eq!(tb.region(4, 0), TableRegion::Footer);
    assert_eq!(tb.region(2, 0), TableRegion::HeaderColumn);
    assert_eq!(tb.region(2, 1), TableRegion::Body);
}

#[test]
fn look_fills_parts_and_alternates_body_rows() {
    let mut tb = table(6, 2);
    tb.header_rows = 1;
    tb.footer_rows = 1;
    let (h, b, f, alt) = (Color::rgb(1, 0, 0), Color::rgb(0, 1, 0), Color::rgb(0, 0, 1), Color::rgb(7, 7, 7));
    tb.look = Some(TableLook { header_row_fill: Fill::solid(h), body_fill: Fill::solid(b), footer_fill: Fill::solid(f), ..Default::default() });
    tb.alternating_rows = Some(alt);
    let fills: Vec<Fill> = (0..6).map(|r| tb.look_fill(r, 1)).collect();
    assert_eq!(fills, vec![Fill::solid(h), Fill::solid(b), Fill::solid(alt), Fill::solid(b), Fill::solid(alt), Fill::solid(f)]);
    // Своя заливка ячейки важнее оформления, правило по условию — важнее всего.
    let mut c = TableCell::new("5");
    c.fill = Fill::solid(Color::WHITE);
    assert_eq!(tb.effective_fill(&tb.values(), 1, 1, &c), Fill::solid(Color::WHITE));
    c.highlights = vec![HighlightRule { condition: HighlightCondition::GreaterThan { value: 3.0 }, fill: Some(Color::BLACK), text_color: None, bold: false, italic: false }];
    assert_eq!(tb.effective_fill(&tb.values(), 1, 1, &c), Fill::solid(Color::BLACK));
}

#[test]
fn headers_and_footer_are_bold_and_take_look_text_colors() {
    let mut tb = table(3, 2);
    tb.header_rows = 1;
    tb.header_columns = 1;
    tb.look = Some(TableLook { header_text_color: Some(Color::WHITE), body_text_color: Some(Color::rgb(5, 5, 5)), ..Default::default() });
    let head = tb.effective_text(&tb.values(), 0, 1, &tb.rows[0].cells[1]);
    assert_eq!((head.char_style.bold, head.char_style.color), (Some(true), Some(Color::WHITE)));
    let side = tb.effective_text(&tb.values(), 1, 0, &tb.rows[1].cells[0]);
    assert_eq!(side.char_style.bold, Some(true));
    let body = tb.effective_text(&tb.values(), 1, 1, &tb.rows[1].cells[1]);
    assert_eq!((body.char_style.bold, body.char_style.color), (None, Some(Color::rgb(5, 5, 5))));
    // Цвет, заданный в самой ячейке, оформление не перекрывает.
    let mut own = tb.rows[1].cells[1].clone();
    own.text.char_style.color = Some(Color::BLACK);
    assert_eq!(tb.effective_text(&tb.values(), 1, 1, &own).char_style.color, Some(Color::BLACK));
}

#[test]
fn applying_a_table_style_sets_look_and_clears_cell_overrides() {
    let mut tb = table(2, 2);
    tb.rows[0].cells[0].fill = Fill::solid(Color::BLACK);
    tb.rows[0].cells[0].borders = Some(CellBorders { left: Some(Stroke { color: Color::BLACK, width: 1.0, dash: DashStyle::Solid }), ..Default::default() });
    tb.rows[0].cells[0].format = Some(CellFormat::Text);
    let style = TableStyle {
        look: TableLook { body_fill: Fill::solid(Color::rgb(1, 1, 1)), ..Default::default() },
        grid: Some(Stroke { color: Color::WHITE, width: 1.0, dash: DashStyle::Solid }),
        gridlines: TableGridlines { header_columns: false, ..Default::default() },
        outline: None,
        alternating_rows: Some(Color::rgb(2, 2, 2)),
    };
    tb.apply_style(&style);
    assert_eq!(tb.look.as_ref(), Some(&style.look));
    assert_eq!(tb.border, style.grid);
    assert_eq!(tb.gridlines, Some(style.gridlines));
    assert_eq!(tb.alternating_rows, style.alternating_rows);
    let c = &tb.rows[0].cells[0];
    assert_eq!((c.fill.clone(), c.borders.clone()), (Fill::None, None));
    assert_eq!(c.format, Some(CellFormat::Text), "формат данных стиль не трогает");
}

#[test]
fn number_formats_in_russian_notation() {
    assert_eq!(shown("1234.5", CellFormat::Number { decimals: Some(2), thousands: true }), t("1\u{a0}234,50"));
    assert_eq!(shown("1234,5", CellFormat::Number { decimals: None, thousands: false }), t("1234,5"));
    assert_eq!(shown("-1234567", CellFormat::Number { decimals: Some(0), thousands: true }), t("-1\u{a0}234\u{a0}567"));
    assert_eq!(shown("1500", CellFormat::Currency { symbol: "₽".into(), decimals: 2, thousands: true }), t("1\u{a0}500,00\u{a0}₽"));
    // Как в Keynote: доля 0,14 — 14 %; введённое со знаком «25%» — как есть.
    assert_eq!(shown("25%", CellFormat::Percent { decimals: None }), t("25\u{a0}%"));
    assert_eq!(shown("0,14", CellFormat::Percent { decimals: Some(1) }), t("14,0\u{a0}%"));
    assert_eq!(shown("12345", CellFormat::Scientific { decimals: 2 }), t("1,23E+04"));
    assert_eq!(shown("0.00012", CellFormat::Scientific { decimals: 1 }), t("1,2E-04"));
    assert_eq!(shown("1.5", CellFormat::Fraction { denominator: 4 }), t("1 1/2"));
    assert_eq!(shown("0.333", CellFormat::Fraction { denominator: 9 }), t("1/3"));
    assert_eq!(shown("2.999", CellFormat::Fraction { denominator: 2 }), t("3"));
    // Не число — как ввели.
    assert_eq!(shown("итого", CellFormat::Number { decimals: Some(2), thousands: true }), t("итого"));
    assert_eq!(shown("007", CellFormat::Text), t("007"));
}

#[test]
fn checkbox_and_stars() {
    assert_eq!(shown("да", CellFormat::Checkbox), CellValue::Checkbox(true));
    assert_eq!(shown("1", CellFormat::Checkbox), CellValue::Checkbox(true));
    assert_eq!(shown("", CellFormat::Checkbox), CellValue::Checkbox(false));
    assert_eq!(shown("3", CellFormat::StarRating), CellValue::Stars(3));
    assert_eq!(shown("9", CellFormat::StarRating), CellValue::Stars(5));
    assert_eq!(shown("x", CellFormat::StarRating), CellValue::Stars(0));
}

#[test]
fn slider_and_stepper_show_the_number() {
    let slider = CellFormat::Slider { min: 0.0, max: 100.0, step: 5.0, decimals: Some(1) };
    assert_eq!(shown("42", slider.clone()), t("42,0"));
    let stepper = CellFormat::Stepper { min: 1.0, max: 10.0, step: 1.0, decimals: None };
    assert_eq!(shown("3,5", stepper), t("3,5"));
    // Число за пределами — прижато к краю, как у Keynote; не число — как ввели.
    assert_eq!(shown("250", slider.clone()), t("100,0"));
    assert_eq!(shown("-7", slider.clone()), t("0,0"));
    assert_eq!(shown("много", slider), t("много"));
}

#[test]
fn popup_menu_shows_the_chosen_item() {
    let menu = CellFormat::PopupMenu { items: vec!["Да".into(), "Нет".into()], start_blank: false };
    assert_eq!(shown("Нет", menu.clone()), t("Нет"));
    // Пустая ячейка — первый пункт, если не выбрано «пусто».
    assert_eq!(shown("", menu), t("Да"));
    let blank = CellFormat::PopupMenu { items: vec!["Да".into()], start_blank: true };
    assert_eq!(shown("", blank), t(""));
}

#[test]
fn date_and_time_in_russian() {
    use DateStyle as D;
    use TimeStyle as T;
    let f = |date, time| CellFormat::DateTime { date, time };
    assert_eq!(shown("2026-11-28", f(D::Short, T::None)), t("28.11.26"));
    assert_eq!(shown("28.11.2026", f(D::Numeric, T::None)), t("28.11.2026"));
    assert_eq!(shown("2026-11-28", f(D::Medium, T::None)), t("28 нояб. 2026 г."));
    assert_eq!(shown("2026-11-28", f(D::Long, T::None)), t("28 ноября 2026 г."));
    assert_eq!(shown("2026-11-28", f(D::Full, T::None)), t("суббота, 28 ноября 2026 г."));
    assert_eq!(shown("2026-03-01 9:05", f(D::Numeric, T::Short)), t("01.03.2026 9:05"));
    assert_eq!(shown("2026-03-01T14:30:15", f(D::None, T::Medium)), t("14:30:15"));
    assert_eq!(shown("14:30", f(D::Long, T::Short)), t("14:30"), "только время — дату не выдумываем");
    assert_eq!(shown("2026-02-30", f(D::Long, T::None)), t("2026-02-30"), "несуществующая дата — как ввели");
    assert_eq!(shown("завтра", f(D::Long, T::None)), t("завтра"));
}

#[test]
fn duration_styles_and_units() {
    use DurationStyle as S;
    use DurationUnit as U;
    let auto = |style| CellFormat::Duration { style, largest: None, smallest: None };
    assert_eq!(shown("1:30:00", auto(S::Compact)), t("1:30:00"));
    assert_eq!(shown("1ч 30м", auto(S::Short)), t("1ч 30м"));
    assert_eq!(shown("90 мин", auto(S::Full)), t("1 час 30 минут"));
    assert_eq!(shown("2д 5ч", auto(S::Full)), t("2 дня 5 часов"));
    assert_eq!(shown("1:05", auto(S::Short)), t("1ч 5м"), "«ч:мм»");
    // Голое число — в самых мелких единицах диапазона, без диапазона — минуты.
    assert_eq!(shown("45", auto(S::Short)), t("45м"));
    let hm = |style| CellFormat::Duration { style, largest: Some(U::Hours), smallest: Some(U::Minutes) };
    assert_eq!(shown("2д 3ч 20м 40с", hm(S::Short)), t("51ч 21м"), "дни уходят в часы, секунды округляются");
    assert_eq!(shown("125", hm(S::Compact)), t("2:05"));
    assert_eq!(shown("0", hm(S::Full)), t("0 часов 0 минут"));
    assert_eq!(shown("1нед", auto(S::Full)), t("1 неделя"));
    assert_eq!(shown("долго", auto(S::Full)), t("долго"));
}

#[test]
fn formatted_text_replaces_the_shown_value_only() {
    let mut tb = table(1, 1);
    tb.rows[0].cells[0] = cell("1500", CellFormat::Currency { symbol: "$".into(), decimals: 0, thousands: true });
    let c = &tb.rows[0].cells[0];
    assert_eq!(tb.effective_text(&tb.values(), 0, 0, c).body.text(), "1\u{a0}500\u{a0}$");
    assert_eq!(c.raw_text(), "1500", "в ячейке хранится то, что ввели");
    tb.rows[0].cells[0] = cell("1", CellFormat::Checkbox);
    assert_eq!(tb.effective_text(&tb.values(), 0, 0, &tb.rows[0].cells[0]).body.text(), "", "флажок рисуется значком, не текстом");
}

#[test]
fn highlight_conditions() {
    use HighlightCondition::*;
    let yes = |c: HighlightCondition, v: &str| assert!(c.matches(v), "{c:?} {v:?}");
    let no = |c: HighlightCondition, v: &str| assert!(!c.matches(v), "{c:?} {v:?}");
    yes(GreaterThan { value: 10.0 }, "10,5");
    no(GreaterThan { value: 10.0 }, "10");
    no(GreaterThan { value: 10.0 }, "много");
    yes(GreaterOrEqual { value: 10.0 }, "10");
    yes(LessThan { value: 0.0 }, "-1");
    yes(LessOrEqual { value: 0.0 }, "0");
    yes(Equal { value: 3.0 }, "3.0");
    yes(NotEqual { value: 3.0 }, "4");
    yes(Between { from: 5.0, to: 1.0 }, "3");
    yes(NotBetween { from: 1.0, to: 5.0 }, "7");
    yes(TextIs { text: "Да".into() }, "да");
    yes(TextIsNot { text: "да".into() }, "нет");
    yes(TextStartsWith { text: "при".into() }, "Привет");
    yes(TextEndsWith { text: "вет".into() }, "Привет");
    yes(TextContains { text: "иве".into() }, "Привет");
    yes(TextNotContains { text: "ы".into() }, "Привет");
    yes(Blank, "  ");
    yes(NotBlank, "a");
    let mut c = TableCell::new("7");
    let rule = |cond, fill: u8| HighlightRule { condition: cond, fill: Some(Color::rgb(fill, 0, 0)), text_color: Some(Color::WHITE), bold: true, italic: true };
    c.highlights = vec![rule(LessThan { value: 5.0 }, 1), rule(GreaterThan { value: 5.0 }, 2), rule(NotBlank, 3)];
    assert_eq!(c.highlight().and_then(|h| h.fill), Some(Color::rgb(2, 0, 0)), "первое подошедшее правило");
    let tb = table(1, 1);
    let text = tb.effective_text(&tb.values(), 0, 0, &c);
    assert_eq!((text.char_style.color, text.char_style.bold, text.char_style.italic), (Some(Color::WHITE), Some(true), Some(true)));
}

fn stroke(color: Color, width: f64) -> Stroke {
    Stroke { color, width, dash: DashStyle::Solid }
}

#[test]
fn layout_places_merged_cells() {
    let mut t = table(2, 3);
    t.rows[0].cells[0].col_span = 2;
    t.rows[0].cells.remove(1);
    let l = t.layout();
    assert_eq!(l.places[0], CellPlace { r: 0, index: 0, c: 0, r_end: 1, c_end: 2 });
    assert_eq!(l.places[1], CellPlace { r: 0, index: 1, c: 2, r_end: 1, c_end: 3 });
    assert_eq!(l.owner[0], vec![Some(0), Some(0), Some(1)]);
}

#[test]
fn edge_strokes_follow_borders_separator_and_toggles() {
    let grid = stroke(Color::BLACK, 1.0);
    let red = stroke(Color::rgb(255, 0, 0), 3.0);
    let mut t = table(4, 3);
    t.border = Some(grid.clone());
    t.header_rows = 1;
    t.footer_rows = 1;
    t.header_columns = 1;
    let l = t.layout();
    let h = |t: &TableObject, row, col| t.edge_stroke(&l, TableEdge::Horizontal { row, col });
    let v = |t: &TableObject, col, row| t.edge_stroke(&l, TableEdge::Vertical { col, row });
    assert_eq!(h(&t, 2, 1), Some(grid.clone()), "все линии по умолчанию");
    t.gridlines = Some(TableGridlines { body_horizontal: false, ..Default::default() });
    assert_eq!(h(&t, 2, 1), None, "горизонталь тела выключена");
    assert_eq!(h(&t, 1, 1), Some(grid.clone()), "под заголовком — линия заголовка");
    assert_eq!(h(&t, 3, 1), Some(grid.clone()), "над итогами — линия итогов");
    assert_eq!(h(&t, 2, 0), Some(grid.clone()), "в столбце-заголовке — его линия");
    t.look = Some(TableLook { separator: Some(red.clone()), ..Default::default() });
    assert_eq!(h(&t, 1, 2), Some(red.clone()), "разделитель под заголовком");
    assert_eq!(v(&t, 1, 2), Some(red.clone()), "разделитель справа от столбца-заголовка");
    assert_eq!(v(&t, 1, 0), Some(grid.clone()), "в строке заголовка разделителя столбца нет");
    t.rows[2].cells[2].borders = Some(CellBorders { top: Some(stroke(Color::WHITE, 0.0)), ..Default::default() });
    assert_eq!(h(&t, 2, 2).map(|s| s.width), Some(0.0), "своя рамка ячейки важнее всего");
    t.rows[1].cells[2].borders = Some(CellBorders { bottom: Some(red.clone()), ..Default::default() });
    assert_eq!(h(&t, 2, 2).map(|s| s.width), Some(0.0), "нижняя ячейка важнее верхней");
}

#[test]
fn вставить_стиль_ячейки_как_у_keynote() {
    let mut from = TableCell::new("Apple");
    from.fill = Fill::Solid { color: Color::rgb(9, 0, 0) };
    from.text.body.paragraphs[0].runs[0].style.bold = Some(true);
    from.text.body.paragraphs[0].style.align = Some(TextAlign::Right);
    let mut to = TableCell::new("12");
    to.text.body.paragraphs[0].runs[0].style.underline = Some(true);
    to.paste_style_from(&from);
    assert_eq!(to.raw_text(), "12", "текст свой");
    assert_eq!(to.fill, Fill::Solid { color: Color::rgb(9, 0, 0) });
    let run = &to.text.body.paragraphs[0].runs[0].style;
    let style = to.text.char_style.merged(run);
    assert_eq!((style.bold, style.underline), (Some(true), None));
    assert_eq!(to.text.paragraph_style.merged(&to.text.body.paragraphs[0].style).align, Some(TextAlign::Right));
}

#[test]
fn cell_paragraphs_have_no_spacing_like_keynote() {
    // Абзацы в ячейке Keynote идут вплотную: без отступов до и после (у темы после абзаца 12 пт).
    for cell in [TableCell::new("a"), TableCell::like_keynote("a")] {
        assert_eq!((cell.text.paragraph_style.space_before, cell.text.paragraph_style.space_after), (Some(0.0), Some(0.0)));
    }
}

#[test]
fn custom_number_format_joins_tokens_in_order() {
    use CustomToken as K;
    let num = |tokens: Vec<CustomToken>| CellFormat::Custom { name: "Мой".into(), kind: CustomKind::Number, tokens };
    let int = |thousands, digits| K::Integer { thousands, digits };
    // «Целое» без десятичных округляет, разделитель тысяч — по языку документа.
    assert_eq!(shown("1234,5", num(vec![int(true, 1)])), t("1\u{a0}235"));
    assert_eq!(shown("3,5", num(vec![int(false, 1), K::Decimals { places: 2, zeros: true }])), t("3,50"));
    assert_eq!(shown("3,5", num(vec![int(false, 1), K::Decimals { places: 2, zeros: false }])), t("3,5"));
    assert_eq!(shown("3", num(vec![int(false, 1), K::Decimals { places: 2, zeros: false }])), t("3"));
    assert_eq!(shown("2,996", num(vec![int(false, 1), K::Decimals { places: 2, zeros: true }])), t("3,00"), "перенос при округлении");
    // «Разряд»: число делится на тысячу, миллион…, буква — где стоит плашка.
    assert_eq!(shown("15000", num(vec![int(true, 1), K::Scale { unit: ScaleUnit::Thousands }])), t("15K"));
    assert_eq!(shown("2500000", num(vec![int(false, 1), K::Decimals { places: 1, zeros: true }, K::Space, K::Scale { unit: ScaleUnit::Millions }])), t("2,5\u{a0}M"));
    // Свой текст, ведущие нули, валюта и минус.
    assert_eq!(shown("7", num(vec![K::Literal { text: "№ ".into() }, int(false, 3)])), t("№ 007"));
    assert_eq!(shown("-1500", num(vec![int(true, 1), K::Space, K::Currency { symbol: "₽".into() }])), t("-1\u{a0}500\u{a0}₽"));
    // Не число — как введено.
    assert_eq!(shown("нет данных", num(vec![int(true, 1)])), t("нет данных"));
}

#[test]
fn custom_number_format_edge_cases() {
    use CustomToken as K;
    let num = |tokens: Vec<CustomToken>| CellFormat::Custom { name: "Мой".into(), kind: CustomKind::Number, tokens };
    // Знаков больше 10 не бывает (как в окне): 255 знаков не дают «NaN».
    assert_eq!(shown("1,5", num(vec![K::Integer { thousands: false, digits: 1 }, K::Decimals { places: 255, zeros: true }])), t("1,5000000000"));
    assert_eq!(shown("7", num(vec![K::Integer { thousands: false, digits: 255 }])), t("000000007"));
    // Без «Целого» минус встаёт перед первой числовой плашкой.
    assert_eq!(shown("-0,5", num(vec![K::Decimals { places: 2, zeros: false }])), t("-,5"));
    // Ведущие нули с разделителем тысяч не теряются.
    assert_eq!(shown("42", num(vec![K::Integer { thousands: true, digits: 5 }])), t("00\u{a0}042"));
    // Большое число группируется строкой: цифры не теряются при группировке (точность самого числа — около 15–16 цифр, дальше погрешность f64).
    assert_eq!(shown("12345678901234567890", num(vec![K::Integer { thousands: true, digits: 1 }])), t("12\u{a0}345\u{a0}678\u{a0}901\u{a0}234\u{a0}567\u{a0}168"));
}

#[test]
fn custom_text_format_wraps_the_typed_text() {
    let f = CellFormat::Custom {
        name: "Итог".into(),
        kind: CustomKind::Text,
        tokens: vec![CustomToken::Literal { text: "Итог: ".into() }, CustomToken::CellText],
    };
    assert_eq!(shown("готово", f.clone()), t("Итог: готово"));
    assert_eq!(shown("42", f), t("Итог: 42"), "число в текстовом формате — как текст");
}
