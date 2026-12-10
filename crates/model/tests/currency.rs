//! Валюта по региону документа, как у Keynote: формат «Валюта», оси и подписи диаграмм,
//! ВАЛЮТАКОД() без аргумента и РУБЛЬ берут знак, код и число знаков региона.
use mk_model::*;

fn locale(region: &str) -> DocumentLocale {
    DocumentLocale { language: Some("ru".into()), region: Some(region.into()) }
}

fn calc(formula: &str) -> String {
    TableObject::new(vec![100.0], vec![TableRow { height: 40.0, cells: vec![TableCell::new(formula)] }]).value_text(0, 0)
}

#[test]
fn region_gives_symbol_code_and_digits() {
    assert_eq!(document_currency(&locale("RU")), Currency { symbol: "₽", code: "RUB", digits: 2 });
    // Как у Keynote на Mac с регионом Индонезия: IDR, без копеек.
    assert_eq!(document_currency(&locale("ID")), Currency { symbol: "Rp", code: "IDR", digits: 0 });
    assert_eq!(document_currency(&locale("JP")).code, "JPY");
    assert_eq!(document_currency(&locale("CN")).code, "CNY");
    assert_eq!(document_currency(&locale("US")).symbol, "$");
}

#[test]
fn outside_a_document_the_currency_is_the_ruble() {
    assert_eq!(current_currency().code, "RUB");
    assert_eq!(locale("ID").run(current_currency).code, "IDR");
    assert_eq!(current_currency().code, "RUB", "после показа документа — снова рубль");
}

#[test]
fn currency_code_without_argument_follows_the_document_region() {
    assert_eq!(calc("=ВАЛЮТАКОД()"), "RUB");
    assert_eq!(locale("ID").run(|| calc("=ВАЛЮТАКОД()")), "IDR");
    assert_eq!(locale("ID").run(|| calc("=ВАЛЮТАКОД(5)")), "IDR");
    assert_eq!(locale("ID").run(|| calc("=ВАЛЮТАКОД(\"€6\")")), "EUR", "явная валюта в значении не меняется");
}

#[test]
fn dollar_function_writes_the_region_sign() {
    assert!(calc("=РУБЛЬ(1234,5)").ends_with("\u{a0}₽"));
    let id = locale("ID").run(|| calc("=РУБЛЬ(1234,5)"));
    assert!(id.ends_with("\u{a0}Rp"), "{id}");
}

#[test]
fn chart_currency_axis_uses_the_region_sign_and_digits() {
    let axis = ValueAxis { number_format: NumberFormat::Currency, ..ValueAxis::default() };
    assert_eq!(axis.format(5.0), "5,00\u{a0}₽");
    assert_eq!(locale("ID").run(|| axis.format(5.0)), "5\u{a0}Rp");
}

#[test]
fn cell_with_chosen_currency_keeps_it() {
    let f = CellFormat::Currency { symbol: "€".into(), decimals: 2, thousands: true };
    let mut cell = TableCell::new("5");
    cell.format = Some(f);
    let shown = locale("ID").run(|| cell.display());
    assert!(matches!(&shown, CellValue::Text(t) if t.contains('€') && !t.contains("Rp")), "{shown:?}");
}

#[test]
fn region_currency_sign_gives_region_code() {
    // Замер Keynote, регион «Китай континентальный»: ВАЛЮТАКОД("¥5") — CNY.
    assert_eq!(locale("CN").run(|| calc(r#"=ВАЛЮТАКОД("¥5")"#)), "CNY");
    assert_eq!(locale("JP").run(|| calc(r#"=ВАЛЮТАКОД("¥5")"#)), "JPY");
    assert_eq!(locale("RU").run(|| calc(r#"=ВАЛЮТАКОД("¥5")"#)), "JPY");
    assert_eq!(locale("ID").run(|| calc(r#"=ВАЛЮТАКОД("Rp 4.568")"#)), "IDR");
    // Замер Keynote 30.11, регион Китай: «$5» и «CNY5» — ошибка.
    assert_eq!(locale("CN").run(|| calc(r#"=ЕОШИБКА(ВАЛЮТАКОД("CNY5"))"#)), "ИСТИНА");
    assert_eq!(locale("CN").run(|| calc(r#"=ЕОШИБКА(ВАЛЮТАКОД("$5"))"#)), "ИСТИНА");
}

#[test]
fn signs_and_code_words_follow_the_document_language_like_keynote() {
    // Замер Keynote 01.12, язык «китайский (упрощённый)», регион «Китай континентальный».
    let zh = DocumentLocale { language: Some("zh-Hans".into()), region: Some("CN".into()) };
    for (text, code) in [("US$5", Some("USD")), ("JPY5", None), ("JP¥5", Some("JPY")), ("IDR5", Some("IDR")), ("€5", Some("EUR")), ("EUR5", None), ("RUB 5", Some("RUB")), ("₽5", None), ("RUB5", Some("RUB"))] {
        let got = zh.run(|| calc(&format!("=ВАЛЮТАКОД(\"{text}\")")));
        match code {
            Some(c) => assert_eq!(got, c, "{text}"),
            None => assert_eq!(zh.run(|| calc(&format!("=ЕОШИБКА(ВАЛЮТАКОД(\"{text}\"))"))), "ИСТИНА", "{text}"),
        }
    }
    // Замер Keynote 01.12, русский язык, регион Россия: «RUB5» — ошибка (у рубля знак «₽»).
    assert_eq!(locale("RU").run(|| calc(r#"=ЕОШИБКА(ВАЛЮТАКОД("RUB5"))"#)), "ИСТИНА");
}

#[test]
fn russian_signs_follow_macos_like_keynote() {
    // Замер Keynote 01.12, русский язык, регион Россия.
    for (text, code) in [("€5", Some("EUR")), ("EUR5", None), ("¥5", Some("JPY")), ("$5", Some("USD")), ("IDR5", Some("IDR")), ("CN¥5", Some("CNY")), ("US$5", None), ("5 ₽", Some("RUB"))] {
        match code {
            Some(c) => assert_eq!(locale("RU").run(|| calc(&format!("=ВАЛЮТАКОД(\"{text}\")"))), c, "{text}"),
            None => assert_eq!(locale("RU").run(|| calc(&format!("=ЕОШИБКА(ВАЛЮТАКОД(\"{text}\"))"))), "ИСТИНА", "{text}"),
        }
    }
}

/// Знак с точкой или пробелом внутри — целиком: «kr.» у кроны в датском, «F CFA» у франка КФА
/// (в таблице — с узким неразрывным пробелом, в тексте — с обычным).
#[test]
fn signs_with_dots_and_spaces_are_whole() {
    let in_region = |language: &str, region: &str, text: &str| {
        DocumentLocale { language: Some(language.into()), region: Some(region.into()) }.run(|| calc(&format!("=ВАЛЮТАКОД(\"{text}\")")))
    };
    assert_eq!(in_region("da", "DK", "kr.5"), "DKK");
    assert_eq!(in_region("da", "DK", "5 kr."), "DKK");
    assert_eq!(in_region("ru", "SN", "5 F CFA"), "XOF");
    assert_eq!(in_region("ru", "SN", "F\u{202f}CFA 5"), "XOF");
    assert_eq!(in_region("ru", "RU", "-$5"), "USD");
    assert_eq!(in_region("ru", "RU", "+$5"), "USD");
    assert_eq!(in_region("ru", "RU", "$+5"), "USD");
}

/// Что показывают ячейка с введённым `typed`, ВАЛЮТАКОД от неё и она же × 2.
fn typed_in(language: &str, region: &str, typed: &str) -> [String; 3] {
    let at = DocumentLocale { language: Some(language.into()), region: Some(region.into()) };
    at.run(|| {
        let cells = vec![TableCell::new(typed), TableCell::new("=ВАЛЮТАКОД(A1)"), TableCell::new("=A1*2")];
        let t = TableObject::new(vec![100.0; 3], vec![TableRow { height: 40.0, cells }]);
        let values = t.values();
        let shown = |c: usize| match t.cell_display(&values, 0, c, &t.rows[0].cells[c]) {
            CellValue::Text(s) => s.replace('\u{a0}', " "),
            CellValue::Error(_) => "ERR".into(),
            other => format!("{other:?}"),
        };
        [shown(0), shown(1), shown(2)]
    })
}

/// Ввод в ячейку, как у Keynote (замер 01.12: Китай, Россия, Индонезия, Дания, Гватемала): деньги — число со знаком своей валюты,
/// ×2 — деньги той же валюты; не деньги — текст как ввели. Место знака — по языку, как в macOS:
/// в китайском до числа («RUB 5», «US$5»), в русском и датском — после.
#[test]
fn typed_money_is_read_like_keynote_in_each_region() {
    let cases: &[(&str, &str, &str, [&str; 3])] = &[
        ("zh-Hans", "CN", "RUB5", ["RUB 5", "RUB", "RUB 10"]),
        ("zh-Hans", "CN", "5 USD", ["5 USD", "ERR", "ERR"]),
        ("zh-Hans", "CN", "$5", ["$5", "ERR", "ERR"]),
        ("zh-Hans", "CN", "US$5", ["US$5", "USD", "US$10"]),
        ("zh-Hans", "CN", "€5", ["€5", "EUR", "€10"]),
        ("zh-Hans", "CN", "EUR5", ["EUR5", "ERR", "ERR"]),
        ("zh-Hans", "CN", "¥5", ["¥5", "CNY", "¥10"]),
        ("zh-Hans", "CN", "5 ₽", ["5 ₽", "ERR", "ERR"]),
        ("ru", "RU", "RUB5", ["RUB5", "ERR", "ERR"]),
        ("ru", "RU", "5 USD", ["5 USD", "ERR", "ERR"]),
        ("ru", "RU", "$5", ["5 $", "USD", "10 $"]),
        ("ru", "RU", "US$5", ["US$5", "ERR", "ERR"]),
        ("ru", "RU", "€5", ["5 €", "EUR", "10 €"]),
        ("ru", "RU", "EUR5", ["EUR5", "ERR", "ERR"]),
        ("ru", "RU", "¥5", ["5 ¥", "JPY", "10 ¥"]),
        ("ru", "RU", "5 ₽", ["5 ₽", "RUB", "10 ₽"]),
        ("ru", "ID", "RUB5", ["RUB5", "ERR", "ERR"]),
        ("ru", "ID", "5 USD", ["5 USD", "ERR", "ERR"]),
        ("ru", "ID", "$5", ["$5", "ERR", "ERR"]),
        ("ru", "ID", "US$5", ["5 US$", "USD", "10 US$"]),
        ("ru", "ID", "€5", ["5 €", "EUR", "10 €"]),
        ("ru", "ID", "EUR5", ["EUR5", "ERR", "ERR"]),
        ("ru", "ID", "¥5", ["¥5", "ERR", "ERR"]),
        ("ru", "ID", "5 ₽", ["5 ₽", "RUB", "10 ₽"]),
        ("ru", "GT", "Q3", ["3 Q", "GTQ", "6 Q"]),
        ("ru", "GT", "Q 3", ["3 Q", "GTQ", "6 Q"]),
        ("ru", "GT", "3 Q", ["3 Q", "GTQ", "6 Q"]),
        // В Гватемале запятая делит тысячи («1,234.56»): «Q3,5» — не число, текст как ввели.
        ("ru", "GT", "Q3,5", ["Q3,5", "ERR", "ERR"]),
        ("da", "DK", "kr.5", ["5 kr.", "DKK", "10 kr."]),
        ("da", "DK", "5 kr.", ["5 kr.", "DKK", "10 kr."]),
        ("da", "DK", "kr5", ["kr5", "ERR", "ERR"]),
        ("da", "DK", "kr 5", ["kr 5", "ERR", "ERR"]),
    ];
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(l, r, typed, want)| {
            let got = typed_in(l, r, typed);
            (got != want.map(String::from)).then(|| format!("{l}_{r} «{typed}»: у нас {got:?}, в Keynote {want:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Число в деньгах — по разделителям документа: в Индонезии точка делит тысячи.
#[test]
fn typed_money_number_follows_document_separators() {
    assert_eq!(typed_in("ru", "ID", "Rp 4.568")[2], "9136 Rp");
    assert_eq!(typed_in("ru", "RU", "1 234,5 ₽")[2], "2469 ₽");
    assert_eq!(typed_in("ru", "RU", "-$5")[2], "-10 $");
    // Гватемала: «Q3» и «Q 3» — деньги, их сумма — тоже.
    assert_eq!(formulas_in("ru", "GT", &["Q3", "Q 3"], &["=СУММ(A1:B1)"]), ["6 Q"]);
}

/// Строка значений `typed` и формулы под ней; ответ — что показывают ячейки с формулами.
fn formulas_in(language: &str, region: &str, typed: &[&str], formulas: &[&str]) -> Vec<String> {
    let at = DocumentLocale { language: Some(language.into()), region: Some(region.into()) };
    at.run(|| {
        let width = typed.len().max(formulas.len());
        let row = |texts: &[&str]| TableRow { height: 40.0, cells: (0..width).map(|i| TableCell::new(texts.get(i).copied().unwrap_or(""))).collect() };
        let t = TableObject::new(vec![100.0; width], vec![row(typed), row(formulas)]);
        let values = t.values();
        (0..formulas.len())
            .map(|c| match t.cell_display(&values, 1, c, &t.rows[1].cells[c]) {
                CellValue::Text(s) => s.replace('\u{a0}', " "),
                CellValue::Error(_) => "ERR".into(),
                other => format!("{other:?}"),
            })
            .collect()
    })
}

/// Замер Keynote 01.12 (Россия, Китай): деньги одной валюты в итоге — деньги, разные валюты —
/// ошибка, деньги вместе с простым числом — число.
#[test]
fn sums_of_one_currency_stay_money_like_keynote() {
    let ru = formulas_in("ru", "RU", &["$5", "$7", "€3", "4"], &["=СУММ(A1:B1)", "=СРЗНАЧ(A1:B1)", "=МАКС(A1:B1)", "=МЕДИАНА(A1:B1)", "=СУММ(A1:C1)", "=СУММ(A1:D1)", "=A1+C1", "=МИН(B1:C1)", "=СУММ(C1:D1)"]);
    assert_eq!(ru, ["12 $", "6 $", "7 $", "6 $", "ERR", "ERR", "ERR", "ERR", "7"]);
    let cn = formulas_in("zh-Hans", "CN", &["RUB5", "RUB7", "US$3", "4"], &["=СУММ(A1:B1)", "=СРЗНАЧ(A1:B1)", "=МАКС(A1:B1)", "=СУММ(A1:C1)", "=СУММ(A1:D1)", "=A1+C1", "=A1*2", "=C1*2"]);
    assert_eq!(cn, ["RUB 12", "RUB 6", "RUB 7", "ERR", "ERR", "ERR", "RUB 10", "US$6"]);
}

/// Замер Keynote 01.12 (Россия): ЕЧИСЛО денег — ИСТИНА; СЧЁТ и СЧЁТЕСЛИ считают деньги любых валют;
/// СУММЕСЛИ и СУММЕСЛИМН — деньги с копейками; СУММПРОИЗВ одного диапазона — деньги.
#[test]
fn money_counts_as_a_number_in_count_and_conditions() {
    let ru = formulas_in(
        "ru",
        "RU",
        &["$5", "$7", "€3", "4"],
        &["=ЕЧИСЛО(A1)", "=СЧЁТ(A1:D1)", "=СЧЁТЕСЛИ(A1:D1;\">4\")", "=СУММЕСЛИ(A1:D1;\">4\")", "=СУММПРОИЗВ(A1:B1)", "=СЧЁТЕСЛИ(A1:D1;\"=$5\")", "=СУММЕСЛИМН(A1:D1;A1:D1;\">4\")", "=МЕДИАНА(A1:B1)"],
    );
    assert_eq!(ru, ["ИСТИНА", "4", "2", "12,00 $", "12 $", "1", "12,00 $", "6 $"]);
    // Замер RU6: деньги вместе с простым числом в СУММ, «+», СРЗНАЧ — число; СУММПРОИЗВ двух диапазонов — число.
    // Число Keynote пишет 15 значащими цифрами: «$5»/«$7» — 0,714285714285714, СРЗНАЧ — 5,33333333333333.
    let ru6 = formulas_in("ru", "RU", &["$5", "$7", "4"], &["=СУММ(A1:C1)", "=A1+C1", "=СУММПРОИЗВ(A1:B1;A1:B1)", "=A1/B1", "=СРЗНАЧ(A1:C1)"]);
    assert_eq!(ru6, ["16", "9", "74", "0,714285714285714", "5,33333333333333"]);
    // Замер RU7: деньги на число — деньги, деньги на деньги — доля; деньги − число — число;
    // МАКС даёт само значение; СУММЕСЛИ по одной валюте — без копеек.
    let ru7 = formulas_in(
        "ru",
        "RU",
        &["$5", "$7", "4", "€3"],
        &["=A1*C1", "=A1/B1*7", "=МАКС(A1:C1)", "=СУММЕСЛИ(A1:B1;\">5\")", "=СЧЕТЕСЛИ(A1:B1;\">5\")", "=A1-4", "=ЕЧИСЛО(D1)"],
    );
    assert_eq!(ru7, ["20 $", "5", "7 $", "7 $", "1", "1", "ИСТИНА"]);
    let one = formulas_in("ru", "RU", &["$5", "$7"], &["=СЧЁТ(A1:B1)", "=СЧЁТЕСЛИ(A1:B1;\">5\")", "=СЧЁТЕСЛИ(A1:B1;\"=$5\")"]);
    assert_eq!(one, ["2", "1", "1"]);
}

#[test]
fn money_sorts_and_highlights_by_value() {
    let at = locale("RU");
    at.run(|| {
        let rows = ["$10", "$5", "$7"].iter().map(|v| TableRow { height: 40.0, cells: vec![TableCell::new(*v)] }).collect();
        let mut t = TableObject::new(vec![100.0], rows);
        t.header_rows = 0;
        assert!(t.sort_rows(0, false));
        let order: Vec<String> = t.rows.iter().map(|r| r.cells[0].raw_text()).collect();
        assert_eq!(order, ["$5", "$7", "$10"]);
        assert!(HighlightCondition::GreaterThan { value: 6.0 }.matches("$7"));
        assert!(!HighlightCondition::GreaterThan { value: 6.0 }.matches("$5"));
    });
}

/// Замер Keynote 01.12 (Россия): «$5» в ячейке с форматом «Валюта» (₽) — «5,00 $», валюта из ввода,
/// знаки после запятой из формата, и в формуле × 2 — «10,00 $»; «5» там же — «5,00 ₽»;
/// «$5» в формате «Число» — «5 $», × 2 — «10 $».
#[test]
fn typed_money_in_formatted_cells_like_keynote() {
    DocumentLocale { language: Some("ru".into()), region: Some("RU".into()) }.run(|| {
        let currency = || Some(CellFormat::Currency { symbol: "₽".into(), decimals: 2, thousands: true });
        let mut cells = vec![TableCell::new("$5"), TableCell::new("5"), TableCell::new("$5"), TableCell::new("=A1*2"), TableCell::new("=C1*2")];
        cells[0].format = currency();
        cells[1].format = currency();
        cells[2].format = Some(CellFormat::Number { decimals: None, thousands: false });
        let t = TableObject::new(vec![100.0; 5], vec![TableRow { height: 40.0, cells }]);
        let values = t.values();
        let shown: Vec<String> = (0..5)
            .map(|c| match t.cell_display(&values, 0, c, &t.rows[0].cells[c]) {
                CellValue::Text(s) => s.replace('\u{a0}', " "),
                other => format!("{other:?}"),
            })
            .collect();
        assert_eq!(shown, ["5,00 $", "5,00 ₽", "5 $", "10,00 $", "10 $"]);
    });
}

/// Замер Keynote 01.12 (RU8, Россия; «$5», «$7», 4, «3 €»): СРЕСЛИ одной валюты — деньги;
/// ПРОИЗВЕД денег на деньги — число, денег на число — деньги с копейками; ОКРУГЛ — число;
/// ABS и ПОДЫТОГ(9) — деньги; СУММКВ — число.
#[test]
fn more_functions_over_money_like_keynote() {
    let ru8 = formulas_in(
        "ru",
        "RU",
        &["$5", "$7", "4", "€3"],
        &["=СРЕСЛИ(A1:B1;\">4\")", "=ПРОИЗВЕД(A1:B1)", "=ПРОИЗВЕД(A1;C1)", "=ОКРУГЛ(A1/3;2)", "=ОКРУГЛВВЕРХ(A1/3;0)", "=ABS(A1*-1)", "=ПОДЫТОГ(9;A1:B1)", "=СУММКВ(A1:B1)"],
    );
    assert_eq!(ru8, ["6 $", "35", "20,00 $", "1,67", "2", "5 $", "12 $", "74"]);
    // RU9: деньги / число и −деньги — деньги; разность денег — деньги; ОКРУГЛ — число.
    let ru9 = formulas_in("ru", "RU", &["$5", "$7", "4", "€3"], &["=A1/3", "=-A1", "=A1-B1", "=СРЕСЛИМН(A1:B1;A1:B1;\">4\")", "=ОКРУГЛ(A1;0)", "=ПОДЫТОГ(1;A1:B1)"]);
    assert_eq!(ru9, ["1,66666666666667 $", "-5 $", "-2 $", "6 $", "5", "6 $"]);
}

/// СРЗНАЧЕСЛИ — наше второе имя СРЕСЛИ (в Keynote такого имени нет): в старых файлах считается, как СРЕСЛИ, а не ошибка.
#[test]
fn averageif_second_name_keeps_working_in_old_files() {
    let got = formulas_in("ru", "RU", &["$5", "$7", "4"], &["=СРЗНАЧЕСЛИ(A1:B1;\">4\")", "=СРЕСЛИ(A1:B1;\">4\")", "=СРЗНАЧЕСЛИ(C1;\">0\")"]);
    assert_eq!(got, ["6 $", "6 $", "4"]);
}

/// Замер Keynote 01.12 (Россия): малые числа показываются целиком, ноль — только остаток
/// сложения, малый рядом со слагаемыми, и точный ГАММАНЛОГ(1).
#[test]
fn small_numbers_are_shown_whole_and_only_residue_is_zero_like_keynote() {
    let shown = formulas_in(
        "ru",
        "RU",
        &[],
        &["=1E-14*1", "=1,6E-19", "=СТЕПЕНЬ(10;-15)", "=ГАММАНЛОГ(1)", "=0,1+0,2-0,3", "=1E-14", "=1E-10*1", "=1E+20*1"],
    );
    // Сумма функцией гасит тот же остаток, что и «+», а малое слагаемое не трогает.
    assert_eq!(formulas_in("ru", "RU", &[], &["=СУММ(0,1;0,2;-0,3)", "=СУММ(1E-14;0)"]), ["0", "0,00000000000001"]);
    assert_eq!(
        shown,
        [
            "0,00000000000001",
            "0,00000000000000000016",
            "0,000000000000001",
            "0",
            "0",
            "0,00000000000001",
            "0,0000000001",
            "100000000000000000000",
        ]
    );
}
