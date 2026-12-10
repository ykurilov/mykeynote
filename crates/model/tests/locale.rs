//! «Язык и регион» документа: числа, даты и сортировка в таблицах и диаграммах.
use mk_model::*;

fn lang(language: &str, region: Option<&str>) -> DocumentLocale {
    DocumentLocale { language: Some(language.into()), region: region.map(Into::into) }
}

fn number_cell(raw: &str, format: CellFormat) -> String {
    match format.display(raw) {
        CellValue::Text(s) => s,
        other => panic!("{other:?}"),
    }
}

const GROUPED: CellFormat = CellFormat::Number { decimals: Some(2), thousands: true };

#[test]
fn outside_a_document_numbers_and_dates_stay_russian() {
    assert_eq!(number_cell("1234,56", GROUPED), "1\u{a0}234,56");
    assert_eq!(show_date_time("2014-01-05", DateStyle::Full, TimeStyle::None).unwrap(), "воскресенье, 5 января 2014 г.");
}

#[test]
fn russian_document_in_russia_looks_like_keynote() {
    // Замер Keynote, ru-RU: «05.01.2014 07:08:09   1 234,56   4 567,89 ₽».
    lang("ru", Some("RU")).run(|| {
        assert_eq!(number_cell("1234,56", GROUPED), "1\u{a0}234,56");
        assert_eq!(show_date_time("2014-01-05 07:08:09", DateStyle::Short, TimeStyle::Medium).unwrap(), "05.01.2014 07:08:09");
    });
}

#[test]
fn numbers_follow_the_document_language_and_region() {
    lang("en", Some("US")).run(|| {
        assert_eq!(number_cell("1234,56", GROUPED), "1,234.56");
        assert_eq!(number_cell("-0,5", CellFormat::Number { decimals: None, thousands: false }), "-0.5");
        assert_eq!(number_cell("1234,5", CellFormat::Currency { symbol: "$".into(), decimals: 2, thousands: true }), "$1,234.50", "в английском знак до числа, как в macOS");
    });
    lang("de", Some("DE")).run(|| assert_eq!(number_cell("1234,56", GROUPED), "1.234,56"));
    lang("fr", Some("FR")).run(|| assert_eq!(number_cell("1234,56", GROUPED), "1\u{202f}234,56"));
}

#[test]
fn dates_follow_the_document_language() {
    lang("en", Some("US")).run(|| {
        let d = |s| show_date_time("2014-01-05", s, TimeStyle::None).unwrap();
        assert_eq!(d(DateStyle::Short), "1/5/14");
        assert_eq!(d(DateStyle::Numeric), "1/5/2014");
        assert_eq!(d(DateStyle::Medium), "Jan 5, 2014");
        assert_eq!(d(DateStyle::Long), "January 5, 2014");
        assert_eq!(d(DateStyle::Full), "Sunday, January 5, 2014");
        assert_eq!(show_date_time("2014-01-05 07:08:09", DateStyle::Short, TimeStyle::Medium).unwrap(), "1/5/14 7:08:09\u{202f}AM");
        assert_eq!(show_date_time("19:08", DateStyle::Short, TimeStyle::Short).unwrap(), "7:08\u{202f}PM");
    });
    lang("de", Some("DE")).run(|| {
        assert_eq!(show_date_time("2014-01-05", DateStyle::Long, TimeStyle::None).unwrap(), "5. Januar 2014");
        assert_eq!(show_date_time("2014-01-05", DateStyle::Full, TimeStyle::None).unwrap(), "Sonntag, 5. Januar 2014");
    });
}

#[test]
fn chart_axis_numbers_follow_the_document_language() {
    let axis = ValueAxis { decimals: Some(2), thousands: true, ..ValueAxis::default() };
    assert_eq!(axis.format(1234.5), "1\u{a0}234,50");
    lang("en", None).run(|| assert_eq!(axis.format(1234.5), "1,234.50"));
}

fn column(cells: &[&str]) -> TableObject {
    let mut t = TableObject::new(vec![100.0], cells.iter().map(|s| TableRow { height: 40.0, cells: vec![TableCell::like_keynote(s)] }).collect());
    t.header_rows = 1;
    t.footer_rows = 1;
    t
}

fn sorted(locale: DocumentLocale) -> Vec<String> {
    let mut t = column(&["Имя", "ö", "z", "o", "Итого"]);
    assert!(locale.run(|| t.sort_rows(0, false)));
    t.rows[1..4].iter().map(|r| r.cells[0].raw_text()).collect()
}

#[test]
fn sorting_follows_the_document_language() {
    // По-шведски «ö» — последняя буква алфавита, по-немецки — рядом с «o».
    assert_eq!(sorted(lang("sv", None)), ["o", "z", "ö"]);
    assert_eq!(sorted(lang("de", None)), ["o", "ö", "z"]);
}

#[test]
fn presentation_without_locale_uses_system_and_keeps_the_choice() {
    assert_eq!(serde_json::to_string(&DocumentLocale::default()).unwrap(), "{}");
    let chosen = lang("de", Some("AT"));
    let json = serde_json::to_string(&chosen).unwrap();
    assert_eq!(json, r#"{"language":"de","region":"AT"}"#);
    assert_eq!(serde_json::from_str::<DocumentLocale>(&json).unwrap(), chosen);
}

#[test]
fn sheet_sample_shows_date_time_number_and_money() {
    let [full, rest] = locale_sample(&lang("en", Some("US")), "US");
    assert_eq!(full, "Sunday, January 5, 2014");
    assert_eq!(rest, "1/5/14 7:08:09\u{202f}AM   1,234.56   4,567.89\u{a0}$");
}

#[test]
fn every_sheet_language_has_number_and_date_data() {
    for (code, name) in LOCALE_LANGUAGES {
        let [full, rest] = locale_sample(&lang(code, None), "");
        assert!(!full.is_empty() && !rest.is_empty(), "{code} {name}");
        if *code != "ru" {
            assert_ne!(full, "воскресенье, 5 января 2014 г.", "{code} {name}: нет своих данных");
        }
    }
}

#[test]
fn sheet_lists_regions_of_the_language_with_the_default_first() {
    let info = locale_sheet_info(&lang("en", None));
    assert_eq!(info.region.as_deref(), Some("US"));
    assert!(info.regions.iter().any(|r| r.code == "US" && r.name == "Соединенные Штаты Америки"));
    assert!(info.regions.iter().any(|r| r.code == "GB" && r.name == "Великобритания"));
    let parts: Vec<&str> = info.world.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(parts, ["Азия", "Америка", "Африка", "Европа", "Океания"]);
    assert!(info.world[0].regions.iter().any(|r| r.code == "ID" && r.name == "Индонезия"));
    assert!(info.sample[1].ends_with("4,567.89\u{a0}$"), "{:?}", info.sample);
    let de = locale_sheet_info(&lang("de", Some("AT")));
    assert_eq!(de.region.as_deref(), Some("AT"));
    assert!(de.sample[1].ends_with("\u{a0}€"));
    for (code, name) in LOCALE_LANGUAGES {
        assert!(!language_regions(code).is_empty(), "{code} {name}: нет регионов");
        for r in language_regions(code) {
            assert_ne!(region_name(r), *r, "{code}: нет названия {r}");
            assert_ne!(region_currency(r), "¤", "{code}: нет валюты {r}");
        }
    }
    for group in &locale_sheet_info(&DocumentLocale::default()).world {
        for r in &group.regions {
            assert_ne!(region_currency(&r.code), "¤", "нет валюты {}", r.code);
        }
    }
    let system = locale_sheet_info(&DocumentLocale::default());
    assert!(system.regions.is_empty() && system.region.is_none());
    assert_eq!(system.languages.len(), LOCALE_LANGUAGES.len());
}

#[test]
fn short_date_time_and_number_signs_follow_the_region_like_keynote() {
    // Замер Keynote: русский и немецкий в Индонезии — «05/01/14 07:08:09   1.234,56   4.568 Rp».
    let [full, rest] = locale_sample(&lang("ru", Some("ID")), "ID");
    assert_eq!(full, "воскресенье, 5 января 2014 г.");
    assert_eq!(rest, "05/01/14 07:08:09   1.234,56   4.568\u{a0}Rp");
    let [full, rest] = locale_sample(&lang("de", Some("ID")), "ID");
    assert_eq!(full, "Sonntag, 5. Januar 2014");
    assert_eq!(rest, "05/01/14 07:08:09   1.234,56   4.568\u{a0}Rp");
    lang("en", Some("ID")).run(|| assert_eq!(show_date_time("2014-01-05 19:08", DateStyle::Numeric, TimeStyle::Short).unwrap(), "05/01/2014 19.08"));
    lang("en", Some("US")).run(|| assert_eq!(show_date_time("19:08:09", DateStyle::None, TimeStyle::Medium).unwrap(), "7:08:09\u{202f}PM"));
}


#[test]
fn panic_inside_a_document_does_not_leave_its_language_on_the_thread() {
    let hit = std::panic::catch_unwind(|| lang("en", Some("US")).run(|| panic!("сбой показа")));
    assert!(hit.is_err());
    assert_eq!(number_cell("1234,56", GROUPED), "1\u{a0}234,56");
}

#[test]
fn number_to_text_and_back_in_formulas_works_in_every_language() {
    // «&» делает из числа текст, VALUE читает его обратно: язык показа не должен это ломать.
    let t = TableObject::new(vec![100.0; 2], vec![TableRow { height: 40.0, cells: vec![TableCell::new("1234,5"), TableCell::new("=IF(VALUE(A1&\"\")=A1;\"да\";\"нет\")")] }]);
    for locale in [lang("ar", None), lang("ar", Some("EG")), lang("en", Some("US")), lang("de", Some("CH")), lang("fr", Some("FR")), lang("hi", Some("IN"))] {
        assert_eq!(locale.run(|| t.value_text(0, 1)), "да", "{locale:?}");
    }
}

#[test]
fn sample_matches_keynote_in_russia_and_germany() {
    assert_eq!(locale_sample(&lang("ru", Some("RU")), "RU")[1], "05.01.2014 07:08:09   1\u{a0}234,56   4\u{a0}567,89\u{a0}₽");
    assert_eq!(locale_sample(&lang("de", Some("DE")), "DE")[1], "05.01.14 07:08:09   1.234,56   4.567,89\u{a0}€");
    assert_eq!(locale_sample(&lang("ru", Some("DE")), "DE")[1], "05.01.14 07:08:09   1.234,56   4.567,89\u{a0}€");
}
