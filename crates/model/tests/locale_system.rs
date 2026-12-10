//! «Система» в листе «Язык и регион»: язык и регион компьютера. Отдельный файл — отдельный
//! процесс: язык компьютера общий для всех тестов процесса.
use mk_model::*;

fn lang(language: &str, region: Option<&str>) -> DocumentLocale {
    DocumentLocale { language: Some(language.into()), region: region.map(Into::into) }
}

const GROUPED: CellFormat = CellFormat::Number { decimals: Some(2), thousands: true };

fn number_cell(raw: &str, format: CellFormat) -> String {
    match format.display(raw) {
        CellValue::Text(s) => s,
        other => panic!("{other:?}"),
    }
}

#[test]
fn system_locale_is_the_computers_and_ignores_region() {
    set_system_locale("en-US");
    let system = DocumentLocale { language: None, region: Some("DE".into()) };
    assert!(system.is_system());
    assert_eq!(system.tag(), "en-US");
    system.run(|| assert_eq!(number_cell("1234,56", GROUPED), "1,234.56"));
    // Как у Keynote: язык, выбранный вместо «Системы», получает регион компьютера.
    assert_eq!(locale_sheet_info(&lang("de", None)).region.as_deref(), Some("US"));
    // «Система» на компьютере в Индонезии: образец по региону компьютера, как у Keynote.
    set_system_locale("ru-ID");
    let info = locale_sheet_info(&DocumentLocale::default());
    assert_eq!(info.region, None);
    assert_eq!(info.sample[1], "05/01/14 07:08:09   1.234,56   4.568\u{a0}Rp");
    set_system_locale("en-US");
}
