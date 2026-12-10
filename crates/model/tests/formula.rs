//! Формулы в ячейках таблицы, как в Keynote: текст «=…» считается по другим
//! ячейкам, в ячейке видно значение, формат данных и правила — по значению.
use mk_model::*;

/// Таблица из строк текста: `rows[r][c]` — текст ячейки.
fn table(rows: &[&[&str]]) -> TableObject {
    TableObject::new(
        vec![100.0; rows[0].len()],
        rows.iter().map(|r| TableRow { height: 40.0, cells: r.iter().map(|s| TableCell::new(s)).collect() }).collect(),
    )
}

fn value(rows: &[&[&str]], row: usize, col: usize) -> String {
    table(rows).value_text(row, col)
}

#[test]
fn arithmetic_with_precedence_and_brackets() {
    assert_eq!(value(&[&["=2+3*4"]], 0, 0), "14");
    assert_eq!(value(&[&["=(2+3)*4"]], 0, 0), "20");
    assert_eq!(value(&[&["=2^3-10/4"]], 0, 0), "5,5");
    assert_eq!(value(&[&["=-3+1,5"]], 0, 0), "-1,5");
    assert_eq!(value(&[&["=50%*8"]], 0, 0), "4");
}

#[test]
fn plain_cells_keep_their_text() {
    assert_eq!(value(&[&["груша", "10"]], 0, 0), "груша");
    assert_eq!(value(&[&["груша", "10"]], 0, 1), "10");
}

#[test]
fn references_and_ranges() {
    let rows: &[&[&str]] = &[&["Цена", "Кол-во", "Сумма"], &["10", "3", "=A2*B2"], &["2,5", "4", "=A3*B3"], &["", "", "=SUM(C2:C3)"]];
    assert_eq!(value(rows, 1, 2), "30");
    assert_eq!(value(rows, 3, 2), "40", "сумма по ячейкам, которые сами — формулы");
    assert_eq!(value(&[&["1", "2", "=$A$1+B$1"]], 0, 2), "3", "знак $ не мешает");
    assert_eq!(value(&[&["=b1*2", "7"]], 0, 0), "14", "строчные буквы в ссылке");
}

#[test]
fn functions_in_english_and_russian() {
    let rows: &[&[&str]] = &[&["4", "2", "9", "текст", ""]];
    let f = |src: &str| {
        let mut r: Vec<Vec<&str>> = rows.iter().map(|r| r.to_vec()).collect();
        r[0].push(src);
        let refs: Vec<&[&str]> = r.iter().map(|x| x.as_slice()).collect();
        value(&refs, 0, 5)
    };
    assert_eq!(f("=SUM(A1:E1)"), "15", "текст и пустые в сумме пропускаются");
    assert_eq!(f("=СУММ(A1:C1)"), "15");
    assert_eq!(f("=AVERAGE(A1:E1)"), "5");
    assert_eq!(f("=СРЗНАЧ(A1;B1)"), "3");
    assert_eq!(f("=MIN(A1:C1)"), "2");
    assert_eq!(f("=МАКС(A1:C1)"), "9");
    assert_eq!(f("=COUNT(A1:E1)"), "3");
    assert_eq!(f("=COUNTA(A1:E1)"), "4");
    assert_eq!(f("=PRODUCT(A1:C1)"), "72");
    assert_eq!(f("=ROUND(C1/A1;1)"), "2,3");
    assert_eq!(f("=ОКРУГЛ(C1/A1;0)"), "2");
    assert_eq!(f("=ABS(B1-C1)"), "7");
    assert_eq!(f("=IF(C1>A1;\"больше\";\"меньше\")"), "больше");
    assert_eq!(f("=ЕСЛИ(C1<A1;1;0)"), "0");
    assert_eq!(f("=D1&\" \"&A1"), "текст 4");
}

#[test]
fn errors_show_as_error_text() {
    assert_eq!(value(&[&["=НЕТТАКОЙ(1)"]], 0, 0), FORMULA_ERROR);
    assert_eq!(value(&[&["=1/0"]], 0, 0), FORMULA_ERROR);
    assert_eq!(value(&[&["=2+"]], 0, 0), FORMULA_ERROR);
    assert_eq!(value(&[&["=A1+1"]], 0, 0), FORMULA_ERROR, "ссылка на себя");
    assert_eq!(value(&[&["=B1", "=A1"]], 0, 0), FORMULA_ERROR, "круговые ссылки");
    assert_eq!(value(&[&["=Z99"]], 0, 0), "", "ссылка за таблицу — пустая ячейка");
    assert_eq!(value(&[&["груша", "=A1*2"]], 0, 1), FORMULA_ERROR, "текст в арифметике");
}

#[test]
fn merged_cell_is_read_by_its_top_left_reference() {
    let mut t = table(&[&["5", "", "=A1+B1"], &["", "", ""]]);
    t.merge_cells(0, 0, 1, 1);
    assert_eq!(t.value_text(0, 2), "5", "закрытая клетка B1 пустая");
}

#[test]
fn format_and_highlight_use_the_result() {
    let mut t = table(&[&["10", "=A1*1,5"]]);
    let c = &mut t.rows[0].cells[1];
    c.format = Some(CellFormat::Currency { symbol: "₽".into(), decimals: 2, thousands: true });
    c.highlights = vec![HighlightRule {
        condition: HighlightCondition::GreaterThan { value: 12.0 },
        fill: Some(Color::rgb(255, 0, 0)),
        text_color: None,
        bold: false,
        italic: false,
    }];
    let cell = t.rows[0].cells[1].clone();
    assert_eq!(t.cell_display(&t.values(), 0, 1, &cell), CellValue::Text("15,00\u{a0}₽".into()));
    assert_eq!(t.effective_text(&t.values(), 0, 1, &cell).body.text(), "15,00\u{a0}₽");
    assert_eq!(t.effective_fill(&t.values(), 0, 1, &cell), Fill::solid(Color::rgb(255, 0, 0)), "правило смотрит на результат 15");
}

#[test]
fn formula_without_format_shows_its_value() {
    let t = table(&[&["2", "=A1*3"]]);
    let cell = t.rows[0].cells[1].clone();
    assert_eq!(t.effective_text(&t.values(), 0, 1, &cell).body.text(), "6");
    assert_eq!(cell.raw_text(), "=A1*3", "в файле остаётся формула");
}

#[test]
fn range_past_the_table_is_cut_to_its_size() {
    // Раньше диапазон до AAA999999 перебирал миллиард клеток и вешал приложение.
    assert_eq!(value(&[&["4", "5", "=СУММ(A1:AAA999999)"]], 0, 2), FORMULA_ERROR, "диапазон захватывает саму формулу — круговая ссылка");
    assert_eq!(value(&[&["4", "5"], &["=СУММ(A1:AAA999999)", ""]], 1, 0), FORMULA_ERROR);
    assert_eq!(value(&[&["4", "5"], &["", "=SUM(A1:AAA1)+COUNT(C1:ZZ999999)"]], 1, 1), "9", "клетки за таблицей пустые");
    assert_eq!(value(&[&["4", "=SUM(Z50:AAA999999)"]], 0, 1), "0", "весь диапазон за таблицей");
}

#[test]
fn deep_nesting_is_an_error_not_a_crash() {
    let deep = format!("={}1{}", "(".repeat(50_000), ")".repeat(50_000));
    assert_eq!(value(&[&[deep.as_str()]], 0, 0), FORMULA_ERROR);
    let minus = format!("={}1", "-".repeat(50_000));
    assert_eq!(value(&[&[minus.as_str()]], 0, 0), FORMULA_ERROR);
    let power = format!("=2{}", "^1".repeat(50_000));
    assert_eq!(value(&[&[power.as_str()]], 0, 0), FORMULA_ERROR);
    let calls = format!("={}1{}", "ABS(".repeat(50_000), ")".repeat(50_000));
    assert_eq!(value(&[&[calls.as_str()]], 0, 0), FORMULA_ERROR);
    let fine = format!("={}1{}", "(".repeat(30), ")".repeat(30));
    assert_eq!(value(&[&[fine.as_str()]], 0, 0), "1", "обычная вложенность считается");
}

/// Столбец, где каждая клетка ссылается на соседнюю: `down` — A1=A2+1, иначе A2=A1+1.
fn chain(len: usize, down: bool) -> TableObject {
    let rows: Vec<String> = (0..len)
        .map(|i| match (down, i) {
            (true, i) if i == len - 1 => "1".to_string(),
            (true, i) => format!("=A{}+1", i + 2),
            (false, 0) => "1".to_string(),
            (false, i) => format!("=A{}+1", i),
        })
        .collect();
    let refs: Vec<Vec<&str>> = rows.iter().map(|s| vec![s.as_str()]).collect();
    let rows: Vec<&[&str]> = refs.iter().map(|r| r.as_slice()).collect();
    table(&rows)
}

#[test]
fn long_reference_chains_count_without_overflowing_the_stack() {
    // Раньше каждая ссылка уходила вглубь стека: длинная цепочка роняла приложение.
    assert_eq!(chain(50_000, true).value_text(0, 0), "50000");
    assert_eq!(chain(50_000, false).value_text(49_999, 0), "50000");
    let t = chain(5_000, true);
    let values = t.values();
    assert_eq!(values.text(&t, 0, 0), "5000");
    assert_eq!(values.text(&t, 4_000, 0), "1000");
}

#[test]
fn long_cycle_is_an_error() {
    // A1=A2, A2=A3 … последняя = A1: круг длиннее одного захода счёта.
    let n = 3_000;
    let rows: Vec<String> = (0..n).map(|i| format!("=A{}", (i + 1) % n + 1)).collect();
    let refs: Vec<Vec<&str>> = rows.iter().map(|s| vec![s.as_str()]).collect();
    let rows: Vec<&[&str]> = refs.iter().map(|r| r.as_slice()).collect();
    assert_eq!(table(&rows).value_text(0, 0), FORMULA_ERROR);
}

#[test]
fn table_values_are_counted_once_for_all_cells() {
    let t = table(&[&["Цена", "Кол-во", "Сумма"], &["10", "3", "=A2*B2"], &["2,5", "4", "=A3*B3"], &["", "", "=SUM(C2:C3)"]]);
    let values = t.values();
    assert_eq!(values.text(&t, 3, 2), "40");
    assert_eq!(values.text(&t, 1, 0), "10");
    let cell = t.rows[1].cells[2].clone();
    assert_eq!(t.effective_text(&values, 1, 2, &cell).body.text(), "30");
}

/// Текст ячейки, начинающейся в клетке (`row`, `col`).
fn raw(t: &TableObject, row: usize, col: usize) -> String {
    let i = t.cell_index_at(row, col).expect("ячейка");
    t.rows[row].cells[i].raw_text()
}

#[test]
fn inserted_row_moves_references_below_it() {
    let mut t = table(&[&["1", ""], &["2", ""], &["=A1+A2", "=SUM(A1:A2)"]]);
    t.insert_row(1);
    assert_eq!(raw(&t, 3, 0), "=A1+A3", "ссылка ниже новой строки едет за ячейкой");
    assert_eq!(raw(&t, 3, 1), "=SUM(A1:A3)", "диапазон через новую строку растёт");
    assert_eq!(t.value_text(3, 0), "3");
    t.insert_row(0);
    assert_eq!(raw(&t, 4, 1), "=SUM(A2:A4)", "строка перед диапазоном сдвигает его целиком");
}

#[test]
fn deleted_row_shrinks_ranges_and_breaks_its_own_references() {
    let mut t = table(&[&["1", "", ""], &["2", "", ""], &["3", "", ""], &["", "=SUM(A1:A3)", "=A2*10"]]);
    t.delete_row(1);
    assert_eq!(raw(&t, 2, 1), "=SUM(A1:A2)");
    assert_eq!(t.value_text(2, 1), "4");
    assert_eq!(t.value_text(2, 2), FORMULA_ERROR, "ссылка на удалённую строку — ошибка");
    let mut t = table(&[&["1", "=A3"], &["2", ""], &["5", ""]]);
    t.delete_row(1);
    assert_eq!(raw(&t, 0, 1), "=A2");
    assert_eq!(t.value_text(0, 1), "5");
}

#[test]
fn columns_move_references_the_same_way() {
    let mut t = table(&[&["1", "2", "=A1+B1"]]);
    t.insert_column(1);
    assert_eq!(raw(&t, 0, 3), "=A1+C1");
    t.delete_column(0);
    assert_eq!(raw(&t, 0, 2), "=#REF!+B1");
    assert_eq!(t.value_text(0, 2), FORMULA_ERROR);
}

#[test]
fn references_keep_dollars_strings_and_function_names() {
    let mut t = table(&[&["5"], &["=ЕСЛИ($A$1>1;\"A1\";A$1)&LOG10(A1)"]]);
    t.insert_row(0);
    assert_eq!(raw(&t, 2, 0), "=ЕСЛИ($A$2>1;\"A1\";A$2)&LOG10(A2)");
}

#[test]
fn sorted_rows_keep_formulas_pointing_at_the_same_cells() {
    // Кадр R: после сортировки «=B2*2» показывала «Ошибка» — ссылка не ехала за строкой.
    let mut t = table(&[&["Слово", "Число"], &["ёж", "10"], &["жук", "=B2*2"], &["еда", "7"]]);
    t.header_rows = 1;
    assert!(t.sort_rows(0, false));
    let words: Vec<String> = (1..4).map(|r| raw(&t, r, 0)).collect();
    assert_eq!(words, ["еда", "ёж", "жук"]);
    assert_eq!(raw(&t, 3, 1), "=B3*2", "«ёж» уехал на третью строку — ссылка за ним");
    assert_eq!(t.value_text(3, 1), "20");
}

#[test]
fn column_of_formulas_sorts_by_their_results() {
    // Keynote сортирует столбец формул по значениям, а не по тексту «=…».
    let mut t = table(&[&["Имя", "Итог"], &["а", "=5"], &["б", "=30"], &["в", "=7"], &["г", "=\"яблоко\""], &["д", "=B2+1"]]);
    t.header_rows = 1;
    assert!(t.sort_rows(1, false));
    let names: Vec<String> = (1..6).map(|r| raw(&t, r, 0)).collect();
    assert_eq!(names, ["а", "д", "в", "б", "г"], "5, 6, 7, 30, потом текст");
    assert_eq!(t.value_text(2, 1), "6", "ссылка «д» уехала вместе со строкой «а»");
}

#[test]
fn reference_shift_matches_the_interface_on_shared_cases() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../app/src/editor/logic/fixtures/formulaShiftCases.json")).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let rows: Vec<Vec<String>> = serde_json::from_value(case["rows"].clone()).unwrap();
        let refs: Vec<Vec<&str>> = rows.iter().map(|r| r.iter().map(|s| s.as_str()).collect()).collect();
        let refs: Vec<&[&str]> = refs.iter().map(|r| r.as_slice()).collect();
        let mut t = table(&refs);
        t.header_rows = case["header"].as_u64().unwrap() as u32;
        let (op, arg) = case["op"].as_object().unwrap().iter().next().map(|(k, v)| (k.clone(), v.clone())).unwrap();
        let at = arg.as_u64().unwrap_or(0) as usize;
        // Перенос: [первая, сколько, место перед строкой (столбцом) до переноса].
        let span = || -> [usize; 3] { serde_json::from_value(arg.clone()).unwrap() };
        let before = t.clone();
        let done = match op.as_str() {
            "insertRow" => { t.insert_row(at); true }
            "deleteRow" => { t.delete_row(at); true }
            "insertColumn" => { t.insert_column(at); true }
            "deleteColumn" => { t.delete_column(at); true }
            "sortRows" => t.sort_rows(at, false),
            "moveRows" => { let [from, count, to] = span(); t.move_rows(from, count, to).is_some() }
            "moveColumns" => { let [from, count, to] = span(); t.move_columns(from, count, to).is_some() }
            other => panic!("{other}"),
        };
        if case["expected"].is_null() {
            assert!(!done, "{name}: перенос не должен пройти");
            assert_eq!(t, before, "{name}: таблица не меняется");
            continue;
        }
        assert!(done, "{name}");
        let got: Vec<Vec<String>> = t.rows.iter().map(|r| r.cells.iter().map(|c| c.raw_text()).collect()).collect();
        let expected: Vec<Vec<String>> = serde_json::from_value(case["expected"].clone()).unwrap();
        assert_eq!(got, expected, "{name}");
    }
}

/// Причина ошибки, как её показывает подсказка у значка в ячейке.
fn reason(rows: &[&[&str]], row: usize, col: usize) -> Option<String> {
    let t = table(rows);
    t.values().error(row, col).map(str::to_string)
}

#[test]
fn error_cell_shows_a_sign_with_its_reason_instead_of_text() {
    let t = table(&[&["=1/0", "5"]]);
    let values = t.values();
    let cell = t.rows[0].cells[0].clone();
    assert_eq!(t.cell_display(&values, 0, 0, &cell), CellValue::Error("Невозможно делить числа на ноль.".into()), "как в Keynote");
    assert_eq!(t.effective_text(&values, 0, 0, &cell).body.paragraphs.iter().flat_map(|p| p.runs.iter().map(|r| r.text.clone())).collect::<String>(), "", "в ячейке нет текста — только значок");
    assert_eq!(values.error(0, 1), None);
    assert_eq!(t.value_text(0, 0), FORMULA_ERROR, "агент и правила по-прежнему видят «Ошибка»");
}

#[test]
fn each_error_names_its_own_reason() {
    let r = |rows: &[&[&str]], c| reason(rows, 0, c).unwrap_or_default();
    assert_eq!(r(&[&["=МОД(1)"]], 0), r(&[&["=НЕТТАКОЙ(1)"]], 0), "неизвестная функция");
    let all = [
        r(&[&["=1/0"]], 0),
        r(&[&["=НЕТТАКОЙ(1)"]], 0),
        r(&[&["=2+"]], 0),
        r(&[&["=A1+1"]], 0),
        r(&[&["груша", "=A1*2"]], 1),
        r(&[&["=#REF!+1"]], 0),
        r(&[&["=КОРЕНЬ(-4)"]], 0),
        r(&[&["=ABS(1;2)"]], 0),
    ];
    for (i, a) in all.iter().enumerate() {
        assert!(a.ends_with('.') && a.chars().count() > 8, "причина {i} — фраза: {a:?}");
        for b in &all[i + 1..] {
            assert_ne!(a, b, "у разных ошибок разные причины");
        }
    }
    assert_eq!(r(&[&["=B1", "=A1"]], 0), r(&[&["=A1+1"]], 0), "круг — та же причина, что ссылка на себя");
    assert_eq!(r(&[&["=1/0", "=A1+1"]], 1), r(&[&["=1/0"]], 0), "ошибка в ссылке — её причина");
}

#[test]
fn highlight_rules_do_not_catch_a_formula_error_as_text() {
    let red = Color::rgb(255, 0, 0);
    let rule = HighlightRule { condition: HighlightCondition::TextNotContains { text: "zzz".into() }, fill: Some(red), text_color: Some(red), bold: false, italic: false };
    let mut t = table(&[&["=1/0", "=1+1"]]);
    for c in &mut t.rows[0].cells {
        c.highlights = vec![rule.clone()];
    }
    let values = t.values();
    let (err, ok) = (t.rows[0].cells[0].clone(), t.rows[0].cells[1].clone());
    assert_eq!(t.effective_fill(&values, 0, 1, &ok), Fill::solid(red), "посчитанное значение правило ловит");
    assert_ne!(t.effective_fill(&values, 0, 0, &err), Fill::solid(red), "у ошибки значения нет");
    assert_ne!(t.effective_text(&values, 0, 0, &err).char_style.color, Some(red));
}

#[test]
fn every_function_in_the_inspector_catalog_computes_its_example() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../app/src/editor/logic/fixtures/formulaFunctions.json")).unwrap();
    for f in fixture["functions"].as_array().unwrap() {
        let (formula, expected) = (f["example"][0].as_str().unwrap(), f["example"][1].as_str().unwrap());
        // Пример может считать по таблице данных: формула — в строке под ней, в первом столбце.
        let data: Vec<Vec<&str>> = f["table"].as_array().map_or(Vec::new(), |rows| {
            rows.iter().map(|r| r.as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect()).collect()
        });
        let width = data.iter().map(Vec::len).max().unwrap_or(1);
        let mut rows: Vec<Vec<&str>> = data.into_iter().map(|mut r| (r.resize(width, ""), r).1).collect();
        let mut last = vec![""; width];
        last[0] = formula;
        rows.push(last);
        let refs: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
        assert_eq!(value(&refs, rows.len() - 1, 0), expected, "{}", f["name"]);
    }
}

/// Значение примера справки: строки данных — из «table» функции в каталоге, формула — под ними.
fn example_value(formula: &str, table: &serde_json::Value) -> String {
    let data: Vec<Vec<&str>> = table.as_array().map_or(Vec::new(), |rows| {
        rows.iter().map(|r| r.as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect()).collect()
    });
    let width = data.iter().map(Vec::len).max().unwrap_or(1);
    let mut rows: Vec<Vec<&str>> = data.into_iter().map(|mut r| (r.resize(width, ""), r).1).collect();
    let mut last = vec![""; width];
    last[0] = formula;
    rows.push(last);
    let refs: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
    value(&refs, rows.len() - 1, 0)
}

#[test]
fn every_function_has_notes_and_examples_that_compute_as_written() {
    let catalog: serde_json::Value = serde_json::from_str(include_str!("../../../app/src/editor/logic/fixtures/formulaFunctions.json")).unwrap();
    let help: serde_json::Value = serde_json::from_str(include_str!("../../../app/src/editor/logic/fixtures/formulaFunctionHelp.json")).unwrap();
    let help = help["functions"].as_array().unwrap();
    let mut missing = Vec::new();
    for f in catalog["functions"].as_array().unwrap() {
        let name = f["name"].as_str().unwrap();
        let Some(h) = help.iter().find(|h| h["name"] == name) else {
            missing.push(name);
            continue;
        };
        assert!(!h["notes"].as_array().unwrap().is_empty(), "{name}: нет примечаний");
        let examples = h["examples"].as_array().unwrap();
        assert!(!examples.is_empty(), "{name}: нет примеров");
        for e in examples {
            let (formula, expected) = (e[0].as_str().unwrap(), e[1].as_str().unwrap());
            assert_eq!(example_value(formula, &f["table"]), expected, "{name}: {formula}");
        }
    }
    assert!(help.iter().all(|h| catalog["functions"].as_array().unwrap().iter().any(|f| f["name"] == h["name"])), "в справке функция не из каталога");
    assert!(missing.is_empty(), "нет справки: {} из {}: {missing:?}", missing.len(), catalog["functions"].as_array().unwrap().len());
}

#[test]
fn every_function_of_the_core_is_in_the_inspector_catalog() {
    // Ветви `call()`: «"SUM" | "СУММ" => …» — у каждой хоть одно имя есть в каталоге обзора.
    let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../app/src/editor/logic/fixtures/formulaFunctions.json")).unwrap();
    let catalog: Vec<&str> = fixture["functions"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
    let sources = [
        include_str!("../src/table/formula/numbers.rs"),
        include_str!("../src/table/formula/stats.rs"),
        include_str!("../src/table/formula/distributions.rs"),
        include_str!("../src/table/formula/logic.rs"),
        include_str!("../src/table/formula/text.rs"),
        include_str!("../src/table/formula/dates.rs"),
        include_str!("../src/table/formula/bonds.rs"),
        include_str!("../src/table/formula/units.rs"),
        include_str!("../src/table/formula/trig.rs"),
        include_str!("../src/table/formula/engineering.rs"),
        include_str!("../src/table/formula/finance.rs"),
        include_str!("../src/table/formula/lookup.rs"),
    ];
    // Ветви верхнего уровня `match name` в `call()` каждого раздела — с отступом в 8 пробелов.
    let arms: Vec<Vec<&str>> = sources
        .iter()
        .flat_map(|source| {
            let body = &source[source.find("fn call(").unwrap()..];
            let body = &body[..body.find("\n        _ => ").unwrap()];
            body.lines()
                .filter(|l| l.starts_with("        \"") && l.contains("=>"))
                .map(|l| l[..l.find("=>").unwrap()].split('|').map(|n| n.trim().trim_matches('"')).collect())
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(arms.len() >= 200, "ветви call() не нашлись: {arms:?}");
    for names in &arms {
        assert!(names.iter().any(|n| catalog.contains(n)), "нет в каталоге: {names:?}");
    }
}

/// Объект-таблица на слайде; `title` — заголовок, он же имя таблицы в формулах.
fn on_slide(rows: &[&[&str]], title: Option<&str>) -> SlideObject {
    let mut o = SlideObject::new(Frame { x: 0.0, y: 0.0, width: 300.0, height: 120.0, rotation: 0.0 }, ObjectContent::Table(table(rows)));
    o.title = title.map(ObjectTitle::new);
    o
}

fn slide_value(objects: &[SlideObject], which: usize, row: usize, col: usize) -> String {
    let tables = slide_tables(objects);
    let ObjectContent::Table(t) = &objects[which].content else { panic!() };
    t.values_on_slide(&objects[which].id, &tables).text(t, row, col)
}

#[test]
fn tables_of_a_slide_are_named_by_title_or_by_order() {
    let objects = [on_slide(&[&["1"]], None), on_slide(&[&["2"]], Some("Цены")), on_slide(&[&["3"]], None)];
    let names: Vec<String> = slide_tables(&objects).into_iter().map(|t| t.name).collect();
    assert_eq!(names, ["Таблица 1", "Цены", "Таблица 3"]);
}

#[test]
fn formula_reads_another_table_of_the_slide_by_name() {
    let objects = [
        on_slide(&[&["=Таблица 2::B1*2", "=СУММ(Цены::A1:B2)", "=таблица 2::a2&\"!\""]], None),
        on_slide(&[&["4", "=A1+1"], &["ёж", "10"]], Some("Цены")),
    ];
    // Вторая таблица названа заголовком «Цены», но «Таблица 2» — её место на слайде.
    assert_eq!(slide_value(&objects, 0, 0, 0), "Ошибка", "у таблицы с заголовком имя — заголовок");
    let objects = [objects[0].clone(), on_slide(&[&["4", "=A1+1"], &["ёж", "10"]], None), on_slide(&[&["4", "=A1+1"], &["ёж", "10"]], Some("Цены"))];
    assert_eq!(slide_value(&objects, 0, 0, 0), "10", "B1 второй таблицы — её формула =A1+1");
    assert_eq!(slide_value(&objects, 0, 0, 1), "19", "диапазон в другой таблице");
    assert_eq!(slide_value(&objects, 0, 0, 2), "ёж!", "имя без учёта регистра");
}

#[test]
fn unknown_table_and_cycles_across_tables_are_errors() {
    let objects = [on_slide(&[&["=Нет такой::A1", "=Таблица 2::A1"]], None), on_slide(&[&["=Таблица 1::B1"]], None)];
    let tables = slide_tables(&objects);
    let ObjectContent::Table(t) = &objects[0].content else { panic!() };
    let v = t.values_on_slide(&objects[0].id, &tables);
    assert_eq!(v.error(0, 0), Some("Такой таблицы нет."));
    assert_eq!(v.error(0, 1), Some("Формула ссылается на собственную ячейку."));
}

#[test]
fn own_name_and_plain_refs_mean_the_same_table() {
    let objects = [on_slide(&[&["5", "=Таблица 1::A1+A1"]], None)];
    assert_eq!(slide_value(&objects, 0, 0, 1), "10");
    // Без слайда имён таблиц нет: ссылка по имени — ошибка.
    let ObjectContent::Table(t) = &objects[0].content else { panic!() };
    assert_eq!(t.value_text(0, 1), "Ошибка");
}

#[test]
fn row_inserted_here_does_not_move_references_into_another_table() {
    let mut t = table(&[&["1", "=Таблица 2::B1+A1"], &["2", ""]]);
    t.insert_row(0);
    assert_eq!(raw(&t, 1, 1), "=Таблица 2::B1+A2");
}

#[test]
fn range_in_another_table_does_not_move_either() {
    let mut t = table(&[&["1", "=СУММ(Цены::A1:B2)+A1"], &["2", ""]]);
    t.insert_row(0);
    assert_eq!(raw(&t, 1, 1), "=СУММ(Цены::A1:B2)+A2");
}

/// Значение одной формулы над строками данных: формула — в новой строке, в первом столбце.
fn over(data: &[&[&str]], formula: &str) -> String {
    let width = data.iter().map(|r| r.len()).max().unwrap_or(1);
    let mut rows: Vec<Vec<&str>> = data.iter().map(|r| (0..width).map(|i| r.get(i).copied().unwrap_or("")).collect()).collect();
    let mut last = vec![""; width];
    last[0] = formula;
    rows.push(last);
    let refs: Vec<&[&str]> = rows.iter().map(Vec::as_slice).collect();
    value(&refs, rows.len() - 1, 0)
}

fn calc(formula: &str) -> String {
    value(&[&[formula]], 0, 0)
}

#[test]
fn keynote_sections_numbers() {
    assert_eq!(calc("=ОКРУГЛВВЕРХ(-2,31;1)"), "-2,4", "вверх — от нуля");
    assert_eq!(calc("=ОКРУГЛВНИЗ(1234,5;-2)"), "1200");
    assert_eq!(calc("=ОКРВВЕРХ(7;5)"), "10");
    assert_eq!(calc("=ОКРВНИЗ(-7;5)"), FORMULA_ERROR, "у числа и кратного разные знаки");
    assert_eq!(calc("=ЧЁТН(-1,5)"), "-2");
    assert_eq!(calc("=НЕЧЁТ(2)"), "3");
    assert_eq!(calc("=ОСТАТ(-7;3)"), "2", "остаток со знаком делителя");
    assert_eq!(calc("=ЧАСТНОЕ(-7;2)"), "-3");
    assert_eq!(calc("=НОД(24;36;60)"), "12");
    assert_eq!(calc("=НОК(4;6)"), "12");
    assert_eq!(calc("=ЧИСЛКОМБ(5;2)"), "10");
    assert_eq!(calc("=ФАКТР(5)"), "120");
    assert_eq!(calc("=ДВФАКТР(7)"), "105");
    assert_eq!(calc("=LOG(8;2)"), "3");
    assert_eq!(calc("=LN(0)"), FORMULA_ERROR);
    assert_eq!(calc("=РИМСКОЕ(1994)"), "MCMXCIV");
    assert_eq!(calc("=ПОДЫТОГ(9;1;2;3)"), "6");
    assert_eq!(calc("=ПОДЫТОГ(1;1;2;3)"), "2");
    let sales: &[&[&str]] = &[&["яблоко", "10", "север"], &["груша", "5", "юг"], &["яблоко", "7", "юг"], &["слива", "", "юг"]];
    assert_eq!(over(sales, "=СУММЕСЛИ(A1:A4;\"яблоко\";B1:B4)"), "17");
    assert_eq!(over(sales, "=СУММЕСЛИ(B1:B4;\">6\")"), "17");
    assert_eq!(over(sales, "=СУММЕСЛИМН(B1:B4;A1:A4;\"яблоко\";C1:C4;\"юг\")"), "7");
    assert_eq!(over(sales, "=СУММЕСЛИ(A1:A4;\"г*\";B1:B4)"), "5", "звёздочка — любые знаки");
    assert_eq!(over(&[&["1", "2"], &["3", "4"]], "=СУММПРОИЗВ(A1:A2;B1:B2)"), "14");
    assert_eq!(over(&[&["1", "2"], &["3", "4"]], "=СУММКВРАЗН(A1:A2;B1:B2)"), "2");
}

#[test]
fn keynote_sections_statistics() {
    let d: &[&[&str]] = &[&["2"], &["4"], &["4"], &["4"], &["5"], &["5"], &["7"], &["9"]];
    assert_eq!(over(d, "=СТАНДОТКЛОНП(A1:A8)"), "2");
    assert_eq!(over(d, "=ДИСПР(A1:A8)"), "4");
    assert_eq!(over(d, "=МОДА(A1:A8)"), "4");
    assert_eq!(over(d, "=НАИБОЛЬШИЙ(A1:A8;2)"), "7");
    assert_eq!(over(d, "=НАИМЕНЬШИЙ(A1:A8;1)"), "2");
    assert_eq!(over(d, "=КВАРТИЛЬ(A1:A8;2)"), "4,5");
    assert_eq!(over(d, "=ПЕРСЕНТИЛЬ(A1:A8;0,5)"), "4,5");
    assert_eq!(over(d, "=РАНГ(7;A1:A8)"), "2");
    assert_eq!(over(d, "=РАНГ(4;A1:A8;1)"), "2");
    assert_eq!(over(d, "=СЧЕТЕСЛИ(A1:A8;\"<>4\")"), "5");
    assert_eq!(over(d, "=СРЕСЛИ(A1:A8;\">4\")"), "6,5");
    assert_eq!(over(d, "=МАКС.ЕСЛИМН(A1:A8;A1:A8;\"<6\")"), "5");
    assert_eq!(over(&[&["1", ""], &["", "x"]], "=СЧИТАТЬПУСТОТЫ(A1:B2)"), "2");
    let xy: &[&[&str]] = &[&["1", "3"], &["2", "5"], &["3", "7"]];
    assert_eq!(over(xy, "=НАКЛОН(B1:B3;A1:A3)"), "2");
    assert_eq!(over(xy, "=ОТРЕЗОК(B1:B3;A1:A3)"), "1");
    assert_eq!(over(xy, "=ПРЕДСКАЗ(4;B1:B3;A1:A3)"), "9");
    assert_eq!(over(xy, "=КОРРЕЛ(A1:A3;B1:B3)"), "1");
    assert_eq!(calc("=ОКРУГЛ(НОРМСТРАСП(1,96);4)"), "0,975");
    assert_eq!(calc("=ОКРУГЛ(БИНОМРАСП(2;4;0,5;ЛОЖЬ);4)"), "0,375");
    assert_eq!(calc("=БИНОМРАСП(10^15+1;10^15;0,5;ИСТИНА)"), FORMULA_ERROR, "успехов больше испытаний — ошибка сразу, без суммы");
    assert_eq!(calc("=ПЕРЕСТ(5;2)"), "20");
    assert_eq!(calc("=СЧЕТ(1;2)"), "2", "имя без «ё», как в Keynote");
    assert_eq!(calc("=ОКРУГЛ(НОРМСТОБР(0,975);4)"), "1,96");
    assert_eq!(calc("=ОКРУГЛ(НОРМОБР(0,5;10;2);6)"), "10");
    assert_eq!(calc("=ОКРУГЛ(ХИ2РАСП(3,84;1);3)"), "0,05");
    assert_eq!(calc("=ОКРУГЛ(ХИ2ОБР(0,05;1);2)"), "3,84");
    assert_eq!(calc("=ОКРУГЛ(СТЬЮДРАСП(2,228;10;2);3)"), "0,05");
    assert_eq!(calc("=ОКРУГЛ(СТЬЮДРАСПОБР(0,05;10);3)"), "2,228");
    assert_eq!(calc("=ОКРУГЛ(FРАСП(4,96;1;10);3)"), "0,05");
    assert_eq!(calc("=ОКРУГЛ(FРАСПОБР(0,05;1;10);2)"), "4,96");
    assert_eq!(calc("=ОКРУГЛ(БЕТАРАСП(0,5;2;2);6)"), "0,5");
    assert_eq!(calc("=ОКРУГЛ(БЕТАОБР(0,5;2;2);6)"), "0,5");
    assert_eq!(calc("=ОКРУГЛ(ГАММАРАСП(2;1;1;ИСТИНА);6)"), "0,864665");
    assert_eq!(calc("=ОКРУГЛ(ГАММАОБР(0,864665;1;1);4)"), "2");
    assert_eq!(calc("=ОКРУГЛ(ГАММАНЛОГ(5);6)"), "3,178054", "ln(4!)");
    assert_eq!(calc("=ОКРУГЛ(ДОВЕРИТ(0,05;2;100);4)"), "0,392");
    assert_eq!(calc("=КРИТБИНОМ(6;0,5;0,75)"), "4");
    assert_eq!(calc("=ОКРУГЛ(ОТРБИНОМРАСП(2;3;0,5);6)"), "0,1875");
    assert_eq!(calc("=ОКРУГЛ(ВЕЙБУЛЛ(1;1;1;ИСТИНА);6)"), "0,632121");
    assert_eq!(calc("=ОКРУГЛ(ЛОГНОРМРАСП(1;0;1);6)"), "0,5");
    assert_eq!(calc("=ОКРУГЛ(ЛОГНОРМОБР(0,5;0;1);6)"), "1");
    assert_eq!(over(&[&["1", "0,2"], &["2", "0,5"], &["3", "0,3"]], "=ВЕРОЯТНОСТЬ(A1:A3;B1:B3;2;3)"), "0,8");
    let two: &[&[&str]] = &[&["1", "2"], &["2", "4"], &["3", "6"], &["4", "8"]];
    assert_eq!(over(two, "=ОКРУГЛ(ТТЕСТ(A1:A4;B1:B4;2;1);4)"), "0,0305");
    assert_eq!(over(&[&["10", "12"], &["20", "18"]], "=ОКРУГЛ(ХИ2ТЕСТ(A1:B1;A2:B2);4)"), "0,0082");
    assert_eq!(calc("=СЧЁТ(1;2)"), "2", "и с «ё» тоже");
}

#[test]
fn keynote_sections_logic() {
    assert_eq!(calc("=ЕСЛИОШИБКА(1/0;\"нет\")"), "нет");
    assert_eq!(calc("=ЕСЛИОШИБКА(5;\"нет\")"), "5");
    assert_eq!(calc("=ЕОШИБКА(КОРЕНЬ(-1))"), "ИСТИНА");
    assert_eq!(calc("=ЕСЛИОШИБКА(1/;0)"), FORMULA_ERROR, "синтаксическая ошибка не ловится");
    assert_eq!(calc("=ЕСЛИМН(1>2;\"а\";2>1;\"б\")"), "б");
    assert_eq!(calc("=ЕСЛИМН(1>2;\"а\")"), FORMULA_ERROR);
    assert_eq!(calc("=ПЕРЕКЛЮЧ(2;1;\"один\";2;\"два\";\"много\")"), "два");
    assert_eq!(calc("=ПЕРЕКЛЮЧ(9;1;\"один\";\"много\")"), "много");
    assert_eq!(calc("=ИСТИНА()"), "ИСТИНА");
    assert_eq!(over(&[&["", "текст", "3"]], "=ЕПУСТО(A1)"), "ИСТИНА");
    assert_eq!(over(&[&["", "текст", "3"]], "=ЕТЕКСТ(B1)"), "ИСТИНА");
    assert_eq!(over(&[&["", "текст", "3"]], "=ЕЧИСЛО(C1)"), "ИСТИНА");
    assert_eq!(over(&[&["29.11.2026"]], "=ЕДАТА(A1)"), "ИСТИНА");
    assert_eq!(calc("=ЕЧЁТН(4)"), "ИСТИНА");
    assert_eq!(calc("=ЕНЕЧЁТ(4)"), "ЛОЖЬ");
}

#[test]
fn keynote_sections_text() {
    assert_eq!(calc("=ЛЕВСИМВ(\"Привет\";3)"), "При");
    assert_eq!(calc("=ПРАВСИМВ(\"Привет\")"), "т");
    assert_eq!(calc("=ПСТР(\"Привет\";2;3)"), "рив");
    assert_eq!(calc("=ДЛСТР(\"ёлка\")"), "4");
    assert_eq!(calc("=НАЙТИ(\"в\";\"Привет\")"), "4");
    assert_eq!(calc("=НАЙТИ(\"В\";\"Привет\")"), FORMULA_ERROR, "НАЙТИ различает регистр");
    assert_eq!(calc("=ПОИСК(\"В\";\"Привет\")"), "4");
    assert_eq!(calc("=ПОИСК(\"и?е\";\"Привет\")"), "3");
    assert_eq!(calc("=ПОДСТАВИТЬ(\"а-а-а\";\"а\";\"б\";2)"), "а-б-а");
    assert_eq!(calc("=ЗАМЕНИТЬ(\"абвгд\";2;3;\"Х\")"), "аХд");
    assert_eq!(calc("=ПРОПНАЧ(\"иван петров-водкин\")"), "Иван Петров-Водкин");
    assert_eq!(calc("=СЖПРОБЕЛЫ(\"  два   слова \")"), "два слова");
    assert_eq!(calc("=СОЕДТЕКСТ(\", \";ИСТИНА;\"а\";\"\";\"б\")"), "а, б");
    assert_eq!(calc("=ТЕКСТПЕРЕД(\"имя@почта.рф\";\"@\")"), "имя");
    assert_eq!(calc("=ТЕКСТПОСЛЕ(\"a.b.c\";\".\";-1)"), "c");
    assert_eq!(calc("=ТЕКСТМЕЖДУ(\"[ключ]\";\"[\";\"]\")"), "ключ");
    assert_eq!(calc("=ФИКСИРОВАННЫЙ(1234,567;1)"), "1\u{a0}234,6");
    assert_eq!(calc("=ФИКСИРОВАННЫЙ(1234,567;1;ИСТИНА)"), "1234,6");
    assert_eq!(calc("=РУБЛЬ(1234,5)"), "1\u{a0}234,50\u{a0}₽");
    assert_eq!(calc("=ЗНАЧЕН(\"12,5\")+1"), "13,5");
    assert_eq!(calc("=КОДСИМВ(\"A\")"), "65");
    assert_eq!(calc("=СИМВОЛ(1071)"), "Я");
    assert_eq!(calc("=ПОВТОР(\"ab\";3)"), "ababab");
    assert_eq!(calc("=СОВПАД(\"а\";\"А\")"), "ЛОЖЬ");
}

#[test]
fn keynote_sections_dates_and_durations() {
    assert_eq!(calc("=ДАТА(2026;11;29)"), "29.11.2026");
    assert_eq!(calc("=ДАТА(2026;13;1)"), "01.01.2027", "лишний месяц переносится");
    assert_eq!(calc("=ДАТА(2026;11;29)+3"), "02.12.2026");
    assert_eq!(calc("=ДАТА(2026;12;1)-ДАТА(2026;11;29)"), "2д", "разница дат — длительность");
    assert_eq!(calc("=ДЛИТ.В.ДНИ(ДАТА(2026;12;1)-ДАТА(2026;11;29))"), "2");
    assert_eq!(calc("=ДЕНЬ(\"29.11.2026\")"), "29");
    assert_eq!(calc("=МЕСЯЦ(ДАТА(2026;11;29))"), "11");
    assert_eq!(calc("=ГОД(ДАТА(2026;11;29))"), "2026");
    assert_eq!(calc("=ДЕНЬНЕД(ДАТА(2026;11;29))"), "1", "воскресенье — первый день");
    assert_eq!(calc("=ДЕНЬНЕД(ДАТА(2026;11;29);2)"), "7");
    assert_eq!(calc("=ИМЯДНЯ(ДАТА(2026;11;30))"), "понедельник");
    assert_eq!(calc("=ИМЯМЕСЯЦ(3)"), "март");
    assert_eq!(calc("=ДАТАМЕС(ДАТА(2026;1;31);1)"), "28.02.2026");
    assert_eq!(calc("=КОНМЕСЯЦА(ДАТА(2024;2;10);0)"), "29.02.2024");
    assert_eq!(calc("=РАЗНДАТ(ДАТА(2020;5;15);ДАТА(2026;11;29);\"Y\")"), "6");
    assert_eq!(calc("=РАЗНДАТ(ДАТА(2026;1;31);ДАТА(2026;3;1);\"M\")"), "1");
    assert_eq!(calc("=РАЗНДАТ(ДАТА(2026;1;1);ДАТА(2026;3;1);\"D\")"), "59");
    assert_eq!(calc("=НОМНЕДЕЛISO(ДАТА(2027;1;1))"), "53");
    assert_eq!(calc("=НОМНЕДЕЛИ(ДАТА(2026;1;4))"), "2");
    assert_eq!(calc("=ЧИСТРАБДНИ(ДАТА(2026;11;23);ДАТА(2026;11;29))"), "5");
    assert_eq!(calc("=РАБДЕНЬ(ДАТА(2026;11;27);1)"), "30.11.2026");
    assert_eq!(calc("=ВРЕМЯ(14;30;0)"), "14:30");
    assert_eq!(over(&[&["29.11.2026 14:30"]], "=ЧАС(A1)"), "14");
    assert_eq!(over(&[&["29.11.2026 14:30"]], "=МИНУТЫ(A1)"), "30");
    assert_eq!(over(&[&["29.11.2026 14:30"]], "=A1+1"), "30.11.2026 14:30");
    assert_eq!(calc("=ВРЕМЗНАЧ(\"12:00\")"), "0,5");
    assert_eq!(calc("=ДЛИТ(1;2;3)"), "1нед 2д 3ч");
    assert_eq!(calc("=ДЛИТ.В.ЧАС(ДЛИТ(0;1;12))"), "36");
    assert_eq!(calc("=ДЛИТ(0;0;1)*3"), "3ч");
    assert_eq!(calc("=ДЛИТ(0;0;6)/ДЛИТ(0;0;2)"), "3");
    assert_eq!(over(&[&["1ч 30м"]], "=ДЛИТ.В.МИН(A1)"), "90");
    assert_eq!(calc("=УДАЛДЛИТИЗЧИСЕЛ(ДЛИТ(0;1;12))"), "1,5");
    assert_eq!(calc("=ДЛИТ.В.ДНИ(5)"), FORMULA_ERROR, "число — не длительность");
}

#[test]
fn keynote_sections_trigonometry_and_engineering() {
    assert_eq!(calc("=ОКРУГЛ(SIN(ПИ()/6);10)"), "0,5");
    assert_eq!(calc("=ГРАДУСЫ(ПИ())"), "180");
    assert_eq!(calc("=ОКРУГЛ(РАДИАНЫ(180);6)"), "3,141593");
    assert_eq!(calc("=ASIN(2)"), FORMULA_ERROR);
    assert_eq!(calc("=ОКРУГЛ(ATAN2(1;1);6)"), "0,785398");
    assert_eq!(calc("=ДВ.В.ДЕС(1011)"), "11");
    assert_eq!(calc("=ДЕС.В.ДВ(5;8)"), "00000101");
    assert_eq!(calc("=ДЕС.В.ШЕСТН(255)"), "FF");
    assert_eq!(calc("=ШЕСТН.В.ДЕС(\"ff\")"), "255");
    assert_eq!(calc("=ВОСЬМ.В.ДВ(7)"), "111");
    assert_eq!(calc("=ДВ.В.ДЕС(102)"), FORMULA_ERROR, "двойки нет в двоичной записи");
    assert_eq!(calc("=ИЗ.ДЕСЯТИЧН.СЧ.В.ДРУГУЮ(35;36)"), "Z");
    assert_eq!(calc("=ИЗ.ДРУГОЙ.СЧ.В.ДЕСЯТИЧН.(\"z\";36)"), "35");
    assert_eq!(calc("=БИТИ(12;10)"), "8");
    assert_eq!(calc("=БИТИЛИ(12;10)"), "14");
    assert_eq!(calc("=БИТИСКЛИЛИ(12;10)"), "6");
    assert_eq!(calc("=БИТСДВИГЛ(1;4)"), "16");
    assert_eq!(calc("=БИТСДВИГПР(16;4)"), "1");
    assert_eq!(calc("=ДЕЛЬТА(3;3)"), "1");
    assert_eq!(calc("=ПОРОГ(2;3)"), "0");
    assert_eq!(calc("=ОКРУГЛ(ФОШ(1);6)"), "0,842701");
    assert_eq!(calc("=ОКРУГЛ(ДФОШ(1);6)"), "0,157299");
}

#[test]
fn keynote_sections_finance() {
    assert_eq!(calc("=ОКРУГЛ(ППЛАТ(0,01;12;10000);2)"), "-888,49");
    assert_eq!(calc("=ОКРУГЛ(ПС(0,01;12;-888,49);0)"), "10000");
    assert_eq!(calc("=ОКРУГЛ(БС(0,05;10;-100);2)"), "1257,79");
    assert_eq!(calc("=ОКРУГЛ(КПЕР(0,01;-888,49;10000);1)"), "12");
    assert_eq!(calc("=ОКРУГЛ(СТАВКА(12;-888,49;10000);4)"), "0,01");
    assert_eq!(calc("=ОКРУГЛ(ПЛПРОЦ(0,01;1;12;10000);2)"), "-100");
    assert_eq!(calc("=ОКРУГЛ(ОСПЛТ(0,01;1;12;10000);2)"), "-788,49");
    assert_eq!(calc("=ОКРУГЛ(ОБЩПЛАТ(0,01;12;10000;1;12;0);2)"), "-661,85");
    assert_eq!(calc("=ОКРУГЛ(ОБЩДОХОД(0,01;12;10000;1;12;0);0)"), "-10000");
    assert_eq!(calc("=ПРОЦПЛАТ(0,1;1;4;1000)"), "-75");
    assert_eq!(calc("=ОКРУГЛ(ЧПС(0,1;-1000;600;600);2)"), "37,57");
    assert_eq!(over(&[&["-1000"], &["600"], &["600"]], "=ОКРУГЛ(ВНДОХ(A1:A3);4)"), "0,1307");
    assert_eq!(over(&[&["-1000"], &["600"], &["600"]], "=ОКРУГЛ(МВСД(A1:A3;0,1;0,1);4)"), "0,1225");
    assert_eq!(over(&[&["1000"], &["1000"]], "=ВНДОХ(A1:A2)"), FORMULA_ERROR, "нет смены знака");
    assert_eq!(calc("=ОКРУГЛ(ЭФФЕКТ(0,12;12);4)"), "0,1268");
    assert_eq!(calc("=ОКРУГЛ(НОМИНАЛ(0,1268;12);3)"), "0,12");
    assert_eq!(calc("=АПЛ(10000;1000;5)"), "1800");
    assert_eq!(calc("=АСЧ(10000;1000;5;1)"), "3000");
    assert_eq!(calc("=ДДОБ(10000;1000;5;1)"), "4000");
    assert_eq!(calc("=ДОБ(10000;1000;5;1)"), "3690");
    assert_eq!(calc("=ПУО(10000;1000;5;0;1)"), "4000");
    let flows: &[&[&str]] = &[&["-1000", "01.01.2026"], &["1100", "01.01.2027"]];
    assert_eq!(over(flows, "=ОКРУГЛ(НЕРЕГ.ВНДОХ(A1:A2;B1:B2);4)"), "0,1");
    assert_eq!(over(flows, "=ОКРУГЛ(НЕРЕГ.ЧПС(0,1;A1:A2;B1:B2);2)"), "0");
}

#[test]
fn keynote_sections_references() {
    let t: &[&[&str]] = &[&["Имя", "Цена", "Остаток"], &["груша", "40", "3"], &["яблоко", "25", "10"], &["слива", "60", "0"]];
    assert_eq!(over(t, "=ВПР(\"яблоко\";A2:C4;2;ЛОЖЬ)"), "25");
    assert_eq!(over(t, "=ВПР(\"ЯБЛ*\";A2:C4;3;ЛОЖЬ)"), "10", "образец и регистр");
    assert_eq!(over(t, "=ВПР(\"киви\";A2:C4;2;ЛОЖЬ)"), FORMULA_ERROR);
    assert_eq!(over(t, "=ГПР(\"Цена\";A1:C4;3;ЛОЖЬ)"), "25");
    assert_eq!(over(t, "=ПОИСКПОЗ(\"слива\";A1:A4;0)"), "4");
    assert_eq!(over(t, "=ИНДЕКС(A1:C4;3;2)"), "25");
    assert_eq!(over(t, "=ИНДЕКС(B1:B4;2)"), "40");
    assert_eq!(over(t, "=ЧСТРОК(A1:C4)"), "4");
    assert_eq!(over(t, "=ЧИСЛСТОЛБ(A1:C4)"), "3");
    assert_eq!(over(t, "=ПОИСКВСТРОКЕ(\"слива\";A2:A4;B2:B4)"), "60");
    assert_eq!(over(t, "=ПОИСКВСТРОКЕ(\"киви\";A2:A4;B2:B4;\"нет\")"), "нет");
    assert_eq!(over(t, "=МЕСТОВСТРОКЕ(30;B2:B4;1)"), "1", "ближайшее большее — 40");
    assert_eq!(over(t, "=МЕСТОВСТРОКЕ(30;B2:B4;-1)"), "2", "ближайшее меньшее — 25");
    let steps: &[&[&str]] = &[&["0", "плохо"], &["50", "средне"], &["80", "хорошо"]];
    assert_eq!(over(steps, "=ВПР(65;A1:B3;2)"), "средне", "приблизительный поиск по возрастанию");
    assert_eq!(over(steps, "=ПРОСМОТР(85;A1:A3;B1:B3)"), "хорошо");
    assert_eq!(over(steps, "=ПОИСКПОЗ(65;A1:A3)"), "2");
    assert_eq!(calc("=ВЫБОР(2;\"а\";\"б\";\"в\")"), "б");
    assert_eq!(calc("=АДРЕС(3;28)"), "$AB$3");
    assert_eq!(calc("=АДРЕС(3;2;4)"), "B3");
    assert_eq!(calc("=ГИПЕРССЫЛКА(\"https://example.com\";\"сайт\")"), "сайт");
    assert_eq!(over(&[&["", ""], &["", "=СТРОКА()"]], "=B2"), "2");
    assert_eq!(over(&[&["5", "=A1*2"]], "=ТЕКСТФОРМУЛЫ(B1)"), "=A1*2");
    assert_eq!(over(&[&["5"]], "=СТОЛБЕЦ(C7)"), "3");
}

#[test]
fn huge_arguments_answer_at_once_instead_of_hanging() {
    // Огромное число из ячейки не должно запускать цикл на столько шагов или бесконечную рекурсию.
    let started = std::time::Instant::now();
    for f in [
        "=ФАКТР(10^15)",
        "=ДВФАКТР(10^15)",
        "=ПУАССОН(10^15;5;ИСТИНА)",
        "=БИНОМРАСП(10^15;10^15;0,5;ИСТИНА)",
        "=ПЕРЕСТ(10^15;10^15)",
        "=КРИТБИНОМ(10^15;0,000000001;0,9)",
        "=НОД(10^999;2)",
        "=НОД(СТЕПЕНЬ(10;400);2)",
        "=НОК(10^999;2)",
        "=ЧИСТРАБДНИ(0;10^15)",
        "=РАБДЕНЬ(0;10^15)",
        "=ДАТА(10^300;1;1)",
        "=ДАТАМЕС(0;10^300)",
        "=КОНМЕСЯЦА(0;10^300)",
        "=ГОД(10^300)",
        "=ДАТА(2026;1;1)+10^300",
        "=ОБЩПЛАТ(0,01;10^15;1000;1;10^15;0)",
        "=ДОБ(1000;100;10^15;10^15)",
        "=ДДОБ(1000;100;10^15;10^15)",
        "=ПУО(1000;100;10^15;0;10^15)",
    ] {
        assert_eq!(calc(f), "Ошибка", "{f}");
    }
    // Число из ячейки за пределами f64 и огромное, но конечное.
    for cell in ["1e999", "1e300", "1000000000000000"] {
        for f in ["=ФАКТР(A1)", "=ПУАССОН(A1;5;ИСТИНА)", "=ЧИСТРАБДНИ(0;A1)", "=ГОД(A1)", "=ДАТАМЕС(0;A1)"] {
            assert_eq!(over(&[&[cell]], f), "Ошибка", "{f} при A1 = {cell}");
        }
    }
    assert!(started.elapsed().as_secs_f64() < 2.0, "{:?}", started.elapsed());
    assert_eq!(over(&[&["1e999"]], "=НОД(A1;2)"), "Ошибка");
    assert_eq!(over(&[&["1e300"]], "=НОД(A1;2)"), "2", "огромное, но конечное — считается");
    // Большие, но посильные значения считаются.
    assert_eq!(calc("=ФАКТР(170)>10^306"), "ИСТИНА");
    assert_eq!(calc("=ЧИСЛКОМБ(10^15;10^15-1)=10^15"), "ИСТИНА");
    assert_eq!(calc("=ОКРУГЛ(ЧИСЛКОМБ(1000;500)/ЧИСЛКОМБ(1000;499);6)"), "1,002");
    assert_eq!(calc("=ОКРУГЛ(ПУАССОН(2000;2000;ИСТИНА);4)"), "0,5059");
    assert_eq!(calc("=ОКРУГЛ(БИНОМРАСП(5000;10000;0,5;ИСТИНА);4)"), "0,504");
    assert_eq!(calc("=ОКРУГЛ(ОТРБИНОМРАСП(5000;5000;0,5)*1000;4)"), "3,9893");
    assert_eq!(calc("=КРИТБИНОМ(10000;0,5;0,5)"), "5000");
}

#[test]
fn workday_with_holidays_and_a_million_days_answers_at_once() {
    // A1 — понедельник 3.01.2000; B — праздники: среда 5.01, вторник 11.01, суббота 8.01, далёкий день.
    let grid: &[&[&str]] = &[&["36528", "36530"], &["", "36536"], &["", "36533"], &["", "400000"]];
    assert_eq!(over(grid, "=РАБДЕНЬ(A1;2;B1:B4)=A1+3"), "ИСТИНА");
    assert_eq!(over(grid, "=РАБДЕНЬ(A1;10;B1:B4)=A1+16"), "ИСТИНА");
    assert_eq!(over(grid, "=РАБДЕНЬ(A1;-3;B1:B4)=A1-5"), "ИСТИНА");
    let started = std::time::Instant::now();
    for _ in 0..20 {
        assert_eq!(over(grid, "=ЧИСТРАБДНИ(A1;РАБДЕНЬ(A1;10^6;B1:B4);B1:B4)=10^6+1"), "ИСТИНА");
        assert_eq!(over(grid, "=ЧИСТРАБДНИ(РАБДЕНЬ(A1;-5*10^5;B1:B4);A1;B1:B4)=5*10^5+1"), "ИСТИНА");
        assert_ne!(calc("=ОБЩПЛАТ(0,0001;10^6;1000;1;10^6;0)"), "Ошибка");
    }
    assert!(started.elapsed().as_secs_f64() < 1.0, "{:?}", started.elapsed());
}

#[test]
fn cumulative_interest_and_principal_equal_period_sums() {
    for due in [0, 1] {
        for (from, to) in [(1, 12), (3, 7), (1, 1), (2, 2), (12, 12)] {
            let sum = |f: &str| (from..=to).map(|p| format!("{f}(0,01;{p};12;10000;0;{due})")).collect::<Vec<_>>().join("+");
            for (cum, part) in [("ОБЩПЛАТ", "ПЛПРОЦ"), ("ОБЩДОХОД", "ОСПЛТ")] {
                let f = format!("=ОКРУГЛ({cum}(0,01;12;10000;{from};{to};{due})-({});9)", sum(part));
                assert_eq!(calc(&f), "0", "{f}");
            }
        }
    }
}

#[test]
fn today_and_now_come_from_the_moment_the_document_was_opened() {
    with_formula_moment(FormulaMoment::at(2026, 11, 29, 14, 30, 7, 1), || {
        assert_eq!(value(&[&["=СЕГОДНЯ()"]], 0, 0), "29.11.2026");
        assert_eq!(value(&[&["=TODAY()"]], 0, 0), "29.11.2026");
        assert_eq!(value(&[&["=ТДАТА()"]], 0, 0), "29.11.2026 14:30:07");
        assert_eq!(value(&[&["=ЧАС(NOW())"]], 0, 0), "14");
        assert_eq!(value(&[&["=СЕГОДНЯ()+1"]], 0, 0), "30.11.2026");
        assert_eq!(value(&[&["=СЕГОДНЯ(1)"]], 0, 0), FORMULA_ERROR);
    });
}

#[test]
fn random_numbers_hold_until_reopened_and_differ_between_cells() {
    let grid = |f: &str| -> Vec<String> {
        let row: Vec<&str> = vec![f; 40];
        let t = table(&[&row]);
        (0..40).map(|c| t.value_text(0, c)).collect()
    };
    let first = with_formula_moment(FormulaMoment::at(2026, 11, 29, 9, 0, 0, 7), || grid("=СЛЧИС()"));
    let again = with_formula_moment(FormulaMoment::at(2026, 11, 29, 9, 0, 0, 7), || grid("=СЛЧИС()"));
    let reopened = with_formula_moment(FormulaMoment::at(2026, 11, 29, 9, 0, 0, 8), || grid("=СЛЧИС()"));
    assert_eq!(first, again, "до нового открытия числа те же");
    assert_ne!(first, reopened, "новое открытие — новые числа");
    let numbers: Vec<f64> = first.iter().map(|s| s.replace(',', ".").parse().unwrap()).collect();
    assert!(numbers.iter().all(|x| (0.0..1.0).contains(x)), "{numbers:?}");
    assert!(numbers.windows(2).any(|w| w[0] != w[1]), "у каждой ячейки своё число");
    // Два СЛЧИС в одной формуле — разные числа.
    with_formula_moment(FormulaMoment::at(2026, 11, 29, 9, 0, 0, 7), || {
        assert_eq!(value(&[&["=СЛЧИС()=СЛЧИС()"]], 0, 0), "ЛОЖЬ");
        assert_eq!(value(&[&["=RAND(1)"]], 0, 0), FORMULA_ERROR);
        let dice = grid("=СЛУЧМЕЖДУ(1;6)");
        let mut seen: Vec<&str> = dice.iter().map(String::as_str).collect();
        seen.sort();
        seen.dedup();
        assert!(seen.len() >= 4 && seen.iter().all(|d| ["1", "2", "3", "4", "5", "6"].contains(d)), "{dice:?}");
        assert_eq!(value(&[&["=СЛУЧМЕЖДУ(5;5)"]], 0, 0), "5");
        assert_eq!(value(&[&["=RANDBETWEEN(1,5;2,5)"]], 0, 0), "2");
        assert_eq!(value(&[&["=СЛУЧМЕЖДУ(6;1)"]], 0, 0), FORMULA_ERROR);
    });
}

#[test]
fn opening_a_document_draws_new_random_numbers() {
    let t = table(&[&["=СЛЧИС()"]]);
    let before = t.value_text(0, 0);
    refresh_formula_moment();
    assert_ne!(before, t.value_text(0, 0));
}

#[test]
fn days360_counts_thirty_day_months_by_american_or_european_rule() {
    let v = |f: &str| value(&[&[f]], 0, 0);
    assert_eq!(v("=ДНЕЙ360(\"30.01.2026\";\"28.02.2026\")"), "28");
    assert_eq!(v("=ДНЕЙ360(\"31.01.2026\";\"01.03.2026\")"), "31");
    assert_eq!(v("=ДНЕЙ360(\"01.01.2026\";\"31.12.2026\")"), "360");
    assert_eq!(v("=ДНЕЙ360(\"01.01.2026\";\"31.12.2026\";ИСТИНА)"), "359");
    // Американское правило: последний день февраля в начале — как 30-е.
    assert_eq!(v("=DAYS360(\"28.02.2026\";\"31.03.2026\")"), "30");
    assert_eq!(v("=ДНЕЙ360(\"28.02.2026\";\"31.03.2026\";1)"), "32");
    assert_eq!(v("=ДНЕЙ360(\"01.03.2026\";\"01.01.2026\")"), "-60");
    assert_eq!(v("=ДНЕЙ360(\"груша\";\"01.01.2026\")"), FORMULA_ERROR);
}

#[test]
fn yearfrac_by_five_ways_of_counting_days() {
    let v = |f: &str| value(&[&[f]], 0, 0);
    assert_eq!(v("=ДОЛЯГОДА(\"01.01.2026\";\"01.07.2026\")"), "0,5");
    assert_eq!(v("=ОКРУГЛ(ДОЛЯГОДА(\"01.01.2026\";\"01.07.2026\";1);6)"), "0,49589");
    assert_eq!(v("=ОКРУГЛ(ДОЛЯГОДА(\"01.01.2026\";\"01.07.2026\";2);6)"), "0,502778");
    assert_eq!(v("=ОКРУГЛ(ДОЛЯГОДА(\"01.01.2026\";\"01.07.2026\";3);6)"), "0,49589");
    assert_eq!(v("=ОКРУГЛ(ДОЛЯГОДА(\"01.01.2026\";\"31.12.2026\";4);6)"), "0,997222");
    // Фактический счёт через несколько лет — по средней длине этих лет.
    assert_eq!(v("=ОКРУГЛ(YEARFRAC(\"01.01.2024\";\"01.01.2026\";1);6)"), "2,000912");
    // Внутри високосного года — из 366 дней.
    assert_eq!(v("=ОКРУГЛ(ДОЛЯГОДА(\"01.01.2024\";\"01.07.2024\";1);6)"), "0,497268");
    // Порядок дат не важен.
    assert_eq!(v("=ДОЛЯГОДА(\"01.07.2026\";\"01.01.2026\")"), "0,5");
    assert_eq!(v("=ДОЛЯГОДА(\"01.01.2026\";\"01.07.2026\";5)"), FORMULA_ERROR);
}

#[test]
fn offset_indirect_and_transpose_build_ranges_on_the_fly() {
    let v = |f: &str| value(&[&["1", "2", "3"], &["4", "5", "6"], &[f, "", ""]], 2, 0);
    assert_eq!(v("=СМЕЩ(A1;1;2)"), "6");
    assert_eq!(v("=OFFSET(B2;-1;-1)"), "1");
    assert_eq!(v("=СУММ(СМЕЩ(A1;1;1;1;2))"), "11");
    // Без высоты и ширины — размер исходного диапазона.
    assert_eq!(v("=СУММ(СМЕЩ(A1:B2;0;1))"), "16");
    assert_eq!(v("=СМЕЩ(A1;-1;0)"), FORMULA_ERROR);
    assert_eq!(v("=СМЕЩ(A1;0;5)"), FORMULA_ERROR);
    assert_eq!(v("=СМЕЩ(5;0;0)"), FORMULA_ERROR);
    assert_eq!(v("=ДВССЫЛ(\"B1\")"), "2");
    assert_eq!(v("=ДВССЫЛ(\"A\"&2)"), "4");
    assert_eq!(v("=СУММ(INDIRECT(\"A1:C1\"))"), "6");
    assert_eq!(v("=ДВССЫЛ(\"груша\")"), FORMULA_ERROR);
    assert_eq!(v("=ДВССЫЛ(\"A3\")"), FORMULA_ERROR, "ссылка на свою ячейку — круг");
    assert_eq!(v("=ИНДЕКС(ТРАНСП(A1:C2);3;2)"), "6");
    assert_eq!(v("=ЧСТРОК(TRANSPOSE(A1:C2))"), "3");
    assert_eq!(v("=ТРАНСП(B1)"), "2");
    assert_eq!(v("=ТРАНСП(A1:C2)"), FORMULA_ERROR, "диапазон в одной ячейке не показать");
}

#[test]
fn indirect_reaches_another_table_of_the_slide_by_name() {
    let id = ObjectId::from;
    let own = table(&[&["=ДВССЫЛ(\"Цены::B1\")*2"]]);
    let prices = table(&[&["груша", "40"]]);
    let tables = [SlideTable { id: id("a"), name: "Таблица 1".into(), table: &own }, SlideTable { id: id("b"), name: "Цены".into(), table: &prices }];
    assert_eq!(own.values_on_slide(&id("a"), &tables).text(&own, 0, 0), "80");
}

#[test]
fn regular_expressions_count_and_extract_matches() {
    let v = |f: &str| value(&[&[f]], 0, 0);
    // Простой текст ищется без учёта регистра, РЕГВЫРАЖЕН — с учётом, если не сказано иначе.
    assert_eq!(v("=СЧЕТСООТВ(\"кот и котёнок, КОТ\";\"кот\")"), "3");
    assert_eq!(v("=СЧЁТСООТВ(\"кот и котёнок, КОТ\";РЕГВЫРАЖЕН(\"кот\"))"), "2");
    assert_eq!(v("=СЧЕТСООТВ(\"кот и котёнок, КОТ\";РЕГВЫРАЖЕН(\"кот\";ЛОЖЬ))"), "3");
    assert_eq!(v("=COUNTMATCHES(\"a1b22c333\";REGEX(\"[0-9]+\"))"), "3");
    assert_eq!(v("=СЧЕТСООТВ(\"1+1\";\"+\")"), "1", "знаки простого текста — сами по себе");
    assert_eq!(v("=РЕГВЫРАЖЕН.ИЗВЛЕЧ(\"заказ 125, сумма 3400\";\"[0-9]+\")"), "125");
    assert_eq!(v("=РЕГВЫРАЖЕН.ИЗВЛЕЧ(\"заказ 125, сумма 3400\";\"[0-9]+\";2)"), "3400");
    assert_eq!(v("=РЕГВЫРАЖЕН.ИЗВЛЕЧ(\"заказ 125, сумма 3400\";\"[0-9]+\";-1)"), "3400");
    assert_eq!(v("=REGEX.EXTRACT(\"ivan@mail.ru\";\"(\\w+)@(\\w+)\";1;2)"), "mail");
    assert_eq!(v("=РЕГВЫРАЖЕН.ИЗВЛЕЧ(\"Груша\";РЕГВЫРАЖЕН(\"груша\";ЛОЖЬ))"), "Груша");
    assert_eq!(v("=РЕГВЫРАЖЕН.ИЗВЛЕЧ(\"груша\";\"[0-9]+\")"), FORMULA_ERROR);
    assert_eq!(v("=РЕГВЫРАЖЕН.ИЗВЛЕЧ(\"заказ 125\";\"[0-9]+\";3)"), FORMULA_ERROR);
    assert_eq!(v("=РЕГВЫРАЖЕН(\"(\")"), FORMULA_ERROR);
    assert_eq!(v("=РЕГВЫРАЖЕН(\"[0-9]+\")"), "[0-9]+");
    assert_eq!(v("=ДЛСТР(РЕГВЫРАЖЕН(\"ab\"))"), "2");
}

#[test]
fn bessel_functions_of_integer_order_like_keynote() {
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(1,9;2);6)"), "0,329926");
    assert_eq!(calc("=ОКРУГЛ(BESSELJ(0;0);6)"), "1");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(-3;1);6)"), "-0,339059", "J₁ нечётная");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(10;3,9);6)"), "0,058379", "дробный порядок отбрасывается до 3");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.Y(2,5;1);6)"), "0,145918");
    assert_eq!(calc("=ОКРУГЛ(BESSELY(1;0);6)"), "0,088257");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.Y(4;3);6)"), "-0,182022");
    assert_eq!(calc("=БЕССЕЛЬ.J(1;-1)"), FORMULA_ERROR, "отрицательный порядок");
    assert_eq!(calc("=БЕССЕЛЬ.Y(0;1)"), FORMULA_ERROR, "у Y x только положительный");
}

/// Огромный x не вешает пересчёт: формула в файле считается при каждом открытии.
/// Эталоны — mpmath с 30 знаками.
#[test]
fn bessel_functions_of_huge_x_are_quick_and_exact() {
    let start = std::time::Instant::now();
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(10^9;0)*10^5;4)"), "2,4687");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.Y(10^9;0)*10^6;4)"), "-5,2104");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(10^15;0)*10^9;4)"), "6,1566");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.Y(10^15;0)*10^8;4)"), "2,4469");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.Y(20000;3);6)"), "0,005566");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(20000;1000);6)"), "0,005407", "большой порядок при большом x");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(10001;2);6)"), "0,006902");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.Y(12345,5;5);6)"), "0,001234");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(0-10^9;1)*10^5;4)"), calc("=ОКРУГЛ(-БЕССЕЛЬ.J(10^9;1)*10^5;4)"), "J₁ нечётная и при огромном x");
    calc("=БЕССЕЛЬ.J(10^300;1)");
    calc("=БЕССЕЛЬ.Y(10^300;1000)");
    assert_eq!(calc("=БЕССЕЛЬ.Y(10^(-9);1000)"), FORMULA_ERROR, "Y огромна у нуля при большом порядке");
    assert!(start.elapsed().as_secs_f64() < 2.0, "считалось {:?}", start.elapsed());
}

/// Порядок — до 2^31 − 1, как у Keynote. Числа — замер Keynote; эталоны — mpmath.
#[test]
fn bessel_order_goes_up_to_2_31_like_keynote_and_stays_quick() {
    let start = std::time::Instant::now();
    assert_eq!(calc("=БЕССЕЛЬ.J(1;10^4)"), "0", "при n ≫ x значение меньше самого малого числа");
    assert_eq!(calc("=БЕССЕЛЬ.J(1;10^9)"), "0");
    assert_eq!(calc("=БЕССЕЛЬ.J(1;2^31-1)"), "0", "верхняя граница порядка");
    assert_eq!(calc("=БЕССЕЛЬ.J(1;2^31)"), FORMULA_ERROR, "за границей — ошибка, как у Keynote");
    assert_eq!(calc("=БЕССЕЛЬ.J(1;10^15)"), FORMULA_ERROR);
    assert_eq!(calc("=БЕССЕЛЬ.Y(1;1001)"), FORMULA_ERROR, "Y переполняется");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.Y(10^4;2000);9)"), "0,006118953");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(20000;5000);6)"), "0,005656");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(100;200)*10^41;6)"), "2,059442", "крошечное значение при n > x");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.Y(100;200)/10^37;6)"), "-8,923665");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(3000;2500)*10^3;6)"), "2,050187");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(1000;1200)*10^39;6)"), "8,350878");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(1;50)*10^80;6)"), "2,906005");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.J(-1;51)/БЕССЕЛЬ.J(1;51);6)"), "-1", "нечётный порядок меняет знак");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.Y(1000;1100)/10^11;6)"), "-2,863243");
    assert_eq!(calc("=ОКРУГЛ(БЕССЕЛЬ.Y(5000;3000);6)"), "-0,012606");
    for f in ["=БЕССЕЛЬ.Y(10^6;10^5)", "=БЕССЕЛЬ.J(10^9;12*10^8)", "=БЕССЕЛЬ.Y(10^9;2^31-1)", "=БЕССЕЛЬ.J(9999;2^31-1)", "=БЕССЕЛЬ.Y(9999;2^31-1)"] {
        calc(f);
    }
    assert!(start.elapsed().as_secs_f64() < 2.0, "считалось {:?}", start.elapsed());
}

/// У Keynote ПЛПРОЦ — проценты в платеже аннуитета (IPMT), ПРОЦПЛАТ — проценты
/// при равных выплатах долга (ISPMT). Числа — примеры справки Keynote.
#[test]
fn interest_functions_have_keynote_names() {
    assert_eq!(calc("=ОКРУГЛ(ПЛПРОЦ(0,06/12;25;10*12;200000;-100000;0);2)"), "-922,41");
    assert_eq!(calc("=ОКРУГЛ(ОСПЛТ(0,06/12;25;10*12;200000;-100000;0);2)"), "-687,8");
    assert_eq!(calc("=ОКРУГЛ(ПРОЦПЛАТ(0,06/12;25;10*12;200000);9)"), "-791,666666667");
    assert_eq!(calc("=IPMT(0,06/12;25;10*12;200000;-100000;0)"), calc("=ПЛПРОЦ(0,06/12;25;10*12;200000;-100000;0)"));
    assert_eq!(calc("=ISPMT(0,06/12;25;10*12;200000)"), calc("=ПРОЦПЛАТ(0,06/12;25;10*12;200000)"));
}

#[test]
fn bond_functions_follow_the_coupon_calendar() {
    let r = |f: &str, d: u32| calc(&format!("=ОКРУГЛ({f};{d})"));
    assert_eq!(calc("=ДНЕЙКУПОНДО(ДАТА(2011;1;25);ДАТА(2011;11;15);2;1)"), "71");
    assert_eq!(calc("=ДНЕЙКУПОН(ДАТА(2011;1;25);ДАТА(2011;11;15);2;1)"), "181");
    assert_eq!(calc("=ДНЕЙКУПОНПОСЛЕ(ДАТА(2011;1;25);ДАТА(2011;11;15);2;1)"), "110");
    assert_eq!(calc("=ЧИСЛКУПОН(ДАТА(2007;1;25);ДАТА(2008;11;15);2;1)"), "4");
    assert_eq!(r("ЦЕНА(ДАТА(2008;2;15);ДАТА(2017;11;15);0,0575;0,065;100;2;0)", 8), "94,63436162");
    assert_eq!(r("ДОХОД(ДАТА(2008;2;15);ДАТА(2016;11;15);0,0575;95,04287;100;2;0)", 6), "0,065");
    assert_eq!(r("ДЛИТОБЛИГ(ДАТА(2018;7;1);ДАТА(2048;1;1);0,08;0,09;2;1)", 7), "10,9191453");
    assert_eq!(r("МДЛИТОБЛИГ(ДАТА(2008;1;1);ДАТА(2016;1;1);0,08;0,09;2;1)", 5), "5,73567");
    assert_eq!(r("НАКОПДОХОД(ДАТА(2008;3;1);ДАТА(2008;8;31);ДАТА(2008;5;1);0,1;1000;2;0)", 6), "16,666667");
    assert_eq!(r("НАКОПДОХОДПОГАШ(ДАТА(2008;4;1);ДАТА(2008;6;15);0,1;1000;3)", 8), "20,54794521");
    assert_eq!(r("ИНОРМА(ДАТА(2008;2;15);ДАТА(2008;5;15);1000000;1014420;2)", 5), "0,05768");
    assert_eq!(r("ПОЛУЧЕНО(ДАТА(2008;2;15);ДАТА(2008;5;15);1000000;0,0575;2)", 3), "1014584,654");
    assert_eq!(r("СКИДКА(ДАТА(2018;1;7);ДАТА(2048;1;1);97,975;100;1)", 6), "0,000675");
    assert_eq!(r("ЦЕНАСКИДКА(ДАТА(2008;2;16);ДАТА(2008;3;1);0,0525;100;2)", 5), "99,79583");
    assert_eq!(r("ДОХОДСКИДКА(ДАТА(2008;2;16);ДАТА(2008;3;1);99,795;100;2)", 6), "0,052823");
    assert_eq!(r("ЦЕНАПОГАШ(ДАТА(2008;2;15);ДАТА(2008;4;13);ДАТА(2007;11;11);0,061;0,061;0)", 8), "99,98449888");
    assert_eq!(r("ДОХОДПОГАШ(ДАТА(2008;3;15);ДАТА(2008;11;3);ДАТА(2007;11;8);0,0625;100,0123;0)", 6), "0,060954");
    // Ошибки: расчёт не раньше погашения, частота не 1/2/4, базис вне 0..4.
    for f in ["ЦЕНА(ДАТА(2018;1;1);ДАТА(2017;1;1);0,05;0,05;100;2)", "ЧИСЛКУПОН(ДАТА(2017;1;1);ДАТА(2018;1;1);3)", "ДНЕЙКУПОН(ДАТА(2017;1;1);ДАТА(2018;1;1);2;5)"] {
        assert_eq!(calc(&format!("={f}")), FORMULA_ERROR, "{f}");
    }
}

#[test]
fn convert_translates_units_of_one_kind() {
    let r = |f: &str, d: u32| calc(&format!("=ОКРУГЛ({f};{d})"));
    assert_eq!(r("ПРЕОБР(9;\"lbm\";\"kg\")", 8), "4,08233133");
    assert_eq!(r("ПРЕОБР(26,2;\"mi\";\"m\")", 4), "42164,8128");
    assert_eq!(r("ПРЕОБР(1;\"tsp\";\"ml\")", 9), "4,928921594");
    assert_eq!(r("ПРЕОБР(100;\"C\";\"F\")", 9), "212");
    assert_eq!(r("ПРЕОБР(0;\"F\";\"K\")", 6), "255,372222");
    assert_eq!(calc("=ПРЕОБР(1;\"Gibyte\";\"bit\")"), "8589934592");
    assert_eq!(calc("=ПРЕОБР(1;\"kbyte\";\"bit\")"), "8000");
    assert_eq!(calc("=ПРЕОБР(1;\"ha\";\"m2\")"), "10000");
    // Другая величина, неизвестная единица, приставка там, где её нет, регистр.
    for f in ["ПРЕОБР(1;\"m\";\"kg\")", "ПРЕОБР(1;\"zz\";\"m\")", "ПРЕОБР(1;\"kmi\";\"m\")", "ПРЕОБР(1;\"M\";\"m\")", "ПРЕОБР(1;\"Gim\";\"m\")"] {
        assert_eq!(calc(&format!("={f}")), FORMULA_ERROR, "{f}");
    }
}

#[test]
fn linest_and_frequency_give_arrays_read_by_index() {
    let rows: &[&[&str]] = &[&["0", "-1", "1"], &["8", "10", "2"], &["9", "12", "3"], &["4", "5", "7"], &["1", "3", "9"]];
    let at = |f: &str| {
        let mut r: Vec<Vec<&str>> = rows.iter().map(|r| r.to_vec()).collect();
        r[0].push(f);
        for row in r.iter_mut().skip(1) {
            row.push("");
        }
        let refs: Vec<&[&str]> = r.iter().map(Vec::as_slice).collect();
        table(&refs).value_text(0, 3)
    };
    let l = |i: u32, j: u32| at(&format!("=ОКРУГЛ(ИНДЕКС(ЛИНЕЙН(A1:A5;B1:B5;1;1);{i};{j});9)"));
    assert_eq!(l(1, 1), "0,752707581");
    assert_eq!(l(1, 2), "0,034296029");
    assert_eq!(l(2, 1), "0,085398967");
    assert_eq!(l(2, 2), "0,637925137");
    assert_eq!(l(3, 1), "0,962819207");
    assert_eq!(l(3, 2), "0,898923008");
    assert_eq!(l(4, 1), "77,686820551");
    assert_eq!(l(4, 2), "3");
    assert_eq!(l(5, 1), "62,775812274");
    assert_eq!(l(5, 2), "2,424187726");
    assert_eq!(at("=ЧИСЛСТОЛБ(ЛИНЕЙН(A1:A5;B1:C5))"), "3");
    assert_eq!(at("=ЧСТРОК(ЛИНЕЙН(A1:A5;B1:B5;ИСТИНА;ИСТИНА))"), "5");
    // Без x — x = 1, 2, 3…; b = 0 — прямая через начало координат.
    assert_eq!(at("=ОКРУГЛ(ИНДЕКС(ЛИНЕЙН(A1:A5);1);6)"), "-0,2");
    assert_eq!(at("=ИНДЕКС(ЛИНЕЙН(C1:C5;C1:C5;ЛОЖЬ);2)"), "0");
    assert_eq!(at("=ИНДЕКС(ЛИНЕЙН(A1:A5;B1:B4);1)"), FORMULA_ERROR);
    // ЧАСТОТА: не больше 1, (1; 2], больше 2.
    assert_eq!(at("=ЧСТРОК(ЧАСТОТА(A1:A5;C1:C2))"), "3");
    assert_eq!(at("=ИНДЕКС(ЧАСТОТА(A1:B5;C1:C2);1)"), "3");
    assert_eq!(at("=ИНДЕКС(ЧАСТОТА(A1:B5;C1:C2);2)"), "0");
    assert_eq!(at("=ИНДЕКС(ЧАСТОТА(A1:B5;C1:C2);3)"), "7");
}

#[test]
fn ranges_are_counted_intersected_and_merged() {
    assert_eq!(calc("=ОБЛАСТИ(A1:F8)"), "1");
    assert_eq!(calc("=ОБЛАСТИ((A1:F8;A10:F18))"), "2");
    assert_eq!(calc("=ОБЛАСТИ((A1:C1; A3:C3; A5:C5))"), "3");
    let t = table(&[&["1", "2", "3", ""], &["4", "5", "6", "=ПЕРЕСЕЧ.ДИАПАЗОН(A1:C3;C2;B2:C3)"], &["7", "8", "9", "=ЕОШИБКА(ПЕРЕСЕЧ.ДИАПАЗОН(A1;B2))"], &["", "", "", ""]]);
    assert_eq!(t.value_text(1, 3), "6");
    assert_eq!(t.value_text(2, 3), "ИСТИНА");
    let merged = |f: &str| table(&[&["1", "2", "", ""], &["3", "4", "", ""], &["", "", "", "5"], &["", "", "", f]]).value_text(3, 3);
    assert_eq!(merged("=ЧИСЛСТОЛБ(СЛИЯНИЕ.ДИАПАЗОНОВ(ЛОЖЬ;A1:B2;D3))"), "5");
    assert_eq!(merged("=ЧСТРОК(СЛИЯНИЕ.ДИАПАЗОНОВ(ЛОЖЬ;A1;B2))"), "2");
    assert_eq!(merged("=ЧИСЛСТОЛБ(СЛИЯНИЕ.ДИАПАЗОНОВ(ИСТИНА;A1;B2))"), "2");
    assert_eq!(merged("=ИНДЕКС(СЛИЯНИЕ.ДИАПАЗОНОВ(ЛОЖЬ;A1;B2);2;1)"), "4");
    assert_eq!(merged("=ЧСТРОК(СЛИЯНИЕ.ДИАПАЗОНОВ(ИСТИНА;A1:B2;C3:D3))"), "1");
    assert_eq!(merged("=ИНДЕКС(СЛИЯНИЕ.ДИАПАЗОНОВ(ИСТИНА;A1:B2);1;2)"), "2");
    // Пустая ячейка в объединении — 0.
    assert_eq!(merged("=СУММ(СЛИЯНИЕ.ДИАПАЗОНОВ(ЛОЖЬ;A1:C1))"), "3");
}

#[test]
fn reference_name_uses_headers_or_a1() {
    let mut t = table(&[&["", "Дек", "Янв"], &["Продажи", "1", "=ИМЯССЫЛКИ(B2)"], &["Расходы", "=ИМЯССЫЛКИ(B2;1;1)", "=ИМЯССЫЛКИ(B2:C3;0;1)"], &["=ИМЯССЫЛКИ()", "=ИМЯССЫЛКИ(C3;1)", "=ИМЯССЫЛКИ(B1)"]]);
    t.header_rows = 1;
    t.header_columns = 1;
    assert_eq!(t.value_text(1, 2), "Дек Продажи");
    assert_eq!(t.value_text(2, 1), "Таблица 1::B2");
    assert_eq!(t.value_text(2, 2), "B2:C3");
    assert_eq!(t.value_text(3, 1), "Таблица 1::Янв Расходы");
    // В заголовке — всегда A1; без заголовков — A1.
    assert_eq!(t.value_text(3, 0), "A4");
    assert_eq!(table(&[&["1", "=ИМЯССЫЛКИ(A1)"]]).value_text(0, 1), "A1");
}

#[test]
fn plain_text_currency_and_pivot_functions() {
    assert_eq!(calc("=ПРОСТОЙ ТЕКСТ(42)"), "42");
    assert_eq!(calc("=простой  текст(\"ab\")&\"|\""), "ab|");
    assert_eq!(calc("=PLAINTEXT(1,5)"), "1,5");
    assert_eq!(calc("=ВАЛЮТАКОД(\"12 €\")"), "EUR");
    assert_eq!(calc("=ВАЛЮТАКОД()"), "RUB");
    assert_eq!(calc("=ВАЛЮТАКОД(5)"), "RUB", "число без знака — валюта по умолчанию");
    assert_eq!(calc("=ВАЛЮТАКОД(\"5 USD\")"), FORMULA_ERROR, "код словом — не валюта, как у Keynote");
    assert_eq!(calc("=ВАЛЮТАКОД(\"eur 5\")"), FORMULA_ERROR);
    assert_eq!(calc("=ВАЛЮТАКОД(\"BUSDAY\")"), FORMULA_ERROR, "код внутри слова — не валюта");
    assert_eq!(calc("=ВАЛЮТАКОД(\"RUBLE\")"), FORMULA_ERROR);
    for f in ["ВАЛЮТА(\"USD\";\"EUR\")", "ВАЛЮТАКОНВ(10;\"EUR\")", "ВАЛЮТАП(\"USD\";\"EUR\";0;ДАТА(2026;1;5))", "ПОЛУЧСВОДДАНН(\"Сумма\";A1)", "ВАЛЮТА(\"USD\")"] {
        assert_eq!(calc(&format!("={f}")), FORMULA_ERROR, "{f}");
    }
}

/// Очередь просьб о котировках общая: тесты, которые её разбирают, идут по одному.
static QUOTE_ASKS: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn stock_quote_is_asked_from_the_internet_then_shown() {
    let _one = QUOTE_ASKS.lock().unwrap_or_else(|e| e.into_inner());
    // Котировки нет — ячейка с ошибкой «загружается», а приложение получает просьбу.
    let t = table(&[&["=АКЦИЯ(\"zzq1\")", "=STOCKH(\"ZZQ1\";0;ДАТА(2026;11;27))"]]);
    assert_eq!(t.value_text(0, 0), FORMULA_ERROR);
    assert!(t.values().error(0, 0).unwrap_or_default().contains("загружается"));
    let asks = take_quote_asks(std::time::Duration::ZERO);
    assert!(asks.contains(&QuoteAsk::Latest("ZZQ1".into())), "{asks:?}");
    assert!(asks.contains(&QuoteAsk::Day("ZZQ1".into(), 46353)), "{asks:?}");
    put_stock_quote("ZZQ1", Ok(StockQuote { symbol: "ZZQ1".into(), name: "Зю Инк.".into(), currency: "USD".into(), close: 350.86, previous_close: 354.0, open: 350.9, high: 351.7, low: 348.5, volume: 1e6, ..Default::default() }));
    put_stock_day("ZZQ1", 46353, Ok(StockDay { currency: "USD".into(), close: 354.0, open: 359.05, high: 359.44, low: 352.11, volume: 62214900.0 }));
    assert_eq!(calc("=АКЦИЯ(\"zzq1\";1)"), "Зю Инк.");
    // Как у Keynote (замер 02.12): цены — деньги в валюте акции с копейками, изменение — процент,
    // объём — с разделителем тысяч; номера сведений — как у Keynote.
    let digits = |s: String| s.chars().filter(char::is_ascii_digit).collect::<String>();
    assert_eq!(calc("=АКЦИЯ(\"ZZQ1\")"), "350,86\u{a0}$");
    assert_eq!(calc("=АКЦИЯ(\"ZZQ1\";24)"), "350,86\u{a0}$");
    assert_eq!(calc("=АКЦИЯ(\"ZZQ1\";2)"), "-3,14\u{a0}$");
    assert_eq!(calc("=АКЦИЯ(\"ZZQ1\";3)"), "-0,89\u{a0}%");
    assert_eq!(calc("=АКЦИЯ(\"ZZQ1\";3)*1000"), calc("=(350,86-354)/354*1000"), "процент — доля, как у Keynote");
    let volume = calc("=АКЦИЯ(\"ZZQ1\";8)");
    assert!(volume.len() > 7 && digits(volume.clone()) == "1000000", "{volume}");
    assert_eq!(calc("=АКЦИЯ(\"ZZQ1\";8)+1"), "1000001");
    assert_eq!((calc("=АКЦИЯ(\"ZZQ1\";19)"), calc("=АКЦИЯ(\"ZZQ1\";25)")), ("USD".into(), "ZZQ1".into()));
    assert_eq!(calc("=АКЦИЯП(\"ZZQ1\";1;ДАТА(2026;11;27))"), "359,05\u{a0}$");
    assert_eq!(digits(calc("=АКЦИЯП(\"ZZQ1\";4;ДАТА(2026;11;27))")), "62214900");
    // Объём — разделителем тысяч региона документа: в «русский, Индонезия» у Keynote «62.214.900» (k94).
    let id = mk_model::DocumentLocale { language: Some("ru".into()), region: Some("ID".into()) };
    assert_eq!(id.run(|| calc("=АКЦИЯП(\"ZZQ1\";4;ДАТА(2026;11;27))")), "62.214.900");
    // Нет в открытых данных — ошибка с причиной; номера, где и Keynote даёт ошибку, — ошибка значения.
    let t = table(&[&["=АКЦИЯ(\"ZZQ1\";7)", "=АКЦИЯ(\"ZZQ1\";13)", "=АКЦИЯ(\"ZZQ1\";26)", "=АКЦИЯП(\"ZZQ1\";5;ДАТА(2026;11;27))"]]);
    assert!(t.values().error(0, 0).unwrap_or_default().contains("открытом источнике"));
    for c in 1..4 {
        assert!(t.values().error(0, c).unwrap_or_default().contains("вне допустимых"), "{c}");
    }
    assert!(take_quote_asks(std::time::Duration::ZERO).iter().all(|a| !matches!(a, QuoteAsk::Latest(t) if t == "ZZQ1")), "загруженное заново не просится");
}

#[test]
fn stock_quote_is_kept_in_the_document_and_shown_without_internet() {
    let cache = StockCache::default();
    assert!(cache.is_empty());
    put_stock_quote("ZZQ5", Ok(StockQuote { name: "Пять".into(), close: 10.5, previous_close: 10.0, ..Default::default() }));
    put_stock_day("ZZQ5", 46353, Ok(StockDay { close: 9.0, ..Default::default() }));
    assert_eq!(cache.run(|| calc("=АКЦИЯ(\"ZZQ5\")")), "10,5");
    assert_eq!(cache.run(|| calc("=АКЦИЯП(\"ZZQ5\";ДАТА(2026;11;27))")), "9");
    // Файл сохранён и открыт снова без сети.
    let saved: StockCache = serde_json::from_str(&serde_json::to_string(&cache).unwrap()).unwrap();
    put_stock_quote("ZZQ5", Err(QuoteFailure::Offline));
    put_stock_day("ZZQ5", 46353, Err(QuoteFailure::Offline));
    assert_eq!(saved.run(|| calc("=АКЦИЯ(\"ZZQ5\";1)")), "Пять");
    assert_eq!(saved.run(|| calc("=АКЦИЯП(\"ZZQ5\";0;ДАТА(2026;11;27))")), "9");
    assert_eq!(calc("=АКЦИЯ(\"ZZQ5\")"), FORMULA_ERROR, "без сохранённого значения — ошибка");
}

#[test]
fn stock_key_figures_look_like_keynote() {
    // Замер Keynote 02.12 (k94, AAPL): капитализация, средняя цена, дивиденд и прибыль на акцию — деньги
    // с копейками, доходность — процент, средний объём — разрядами, бета и P/E — два знака.
    let figures = StockFigures { market_cap: Some(5144392428000.0), dividend_yield: Some(0.0031), average_price: Some(347.36), average_volume: Some(44019817.0), beta: Some(1.089), dividend: Some(1.06), earnings: Some(8.98), price_earnings: Some(39.5) };
    put_stock_quote("ZZQ6", Ok(StockQuote { currency: "USD".into(), close: 354.0, previous_close: 350.0, figures, ..Default::default() }));
    let shown: Vec<String> = [7, 9, 10, 15, 16, 20, 21, 23].iter().map(|n| calc(&format!("=АКЦИЯ(\"ZZQ6\";{n})"))).collect();
    assert_eq!(shown, ["5144392428000,00\u{a0}$", "0,31\u{a0}%", "347,36\u{a0}$", "44\u{a0}019\u{a0}817", "1,09", "1,06\u{a0}$", "8,98\u{a0}$", "39,50"]);
    assert_eq!(calc("=АКЦИЯ(\"ZZQ6\";16)*1000"), "1089", "бета — число, показ — два знака");
    // Сведений нет (источник не ответил) — ошибка с причиной, как раньше.
    put_stock_quote("ZZQ6", Ok(StockQuote { currency: "USD".into(), close: 354.0, ..Default::default() }));
    let t = table(&[&["=АКЦИЯ(\"ZZQ6\";16)"]]);
    assert!(t.values().error(0, 0).unwrap_or_default().contains("открытом источнике"));
}

#[test]
fn stock_figures_left_unanswered_keep_the_saved_ones_field_by_field() {
    // Документ сохранил сведения; при новом открытии сводка не ответила (или ответила не всё) —
    // цены свежие, а сохранённые сведения не затираются: слияние поле за полем.
    let cache = StockCache::default();
    let full = StockFigures { market_cap: Some(5e12), beta: Some(1.09), ..Default::default() };
    put_stock_quote("ZZQ4", Ok(StockQuote { currency: "USD".into(), close: 350.0, figures: full, ..Default::default() }));
    assert_eq!(cache.run(|| calc("=АКЦИЯ(\"ZZQ4\";16)")), "1,09");
    let saved: StockCache = serde_json::from_str(&serde_json::to_string(&cache).unwrap()).unwrap();
    put_stock_quote("ZZQ4", Ok(StockQuote { currency: "USD".into(), close: 360.0, figures: StockFigures { beta: Some(1.2), ..Default::default() }, ..Default::default() }));
    assert_eq!(saved.run(|| calc("=АКЦИЯ(\"ZZQ4\")")), "360,00\u{a0}$", "цена — свежая");
    assert_eq!(saved.run(|| calc("=АКЦИЯ(\"ZZQ4\";16)")), "1,20", "пришедшее поле — новое");
    assert_eq!(saved.run(|| calc("=АКЦИЯ(\"ZZQ4\";7)")), "5000000000000,00\u{a0}$", "не пришедшее — сохранённое");
    let again: StockCache = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
    put_stock_quote("ZZQ4", Err(QuoteFailure::Offline));
    assert_eq!(again.run(|| calc("=АКЦИЯ(\"ZZQ4\";7)")), "5000000000000,00\u{a0}$", "в файле — слитое");
}

#[test]
fn a_late_summary_adds_figures_to_the_loaded_quote() {
    // Цена пришла без сводки; повтор сводки дописывает сведения, цену не трогая.
    put_stock_quote("ZZQ3F", Ok(StockQuote { currency: "USD".into(), close: 350.0, ..Default::default() }));
    put_stock_figures("ZZQ3F", StockFigures { beta: Some(1.09), ..Default::default() });
    assert_eq!(calc("=АКЦИЯ(\"zzq3f\";16)"), "1,09");
    assert_eq!(calc("=АКЦИЯ(\"ZZQ3F\")"), "350,00\u{a0}$");
    put_stock_figures("ZZQ3F", StockFigures { market_cap: Some(1e9), ..Default::default() });
    assert_eq!(calc("=АКЦИЯ(\"ZZQ3F\";16)"), "1,09", "дописывает, не затирая");
    put_stock_figures("ZZQ2F", StockFigures { beta: Some(1.0), ..Default::default() });
    assert_eq!(calc("=АКЦИЯ(\"ZZQ2F\";16)"), FORMULA_ERROR, "без загруженной цены сводке некуда лечь");
}

#[test]
fn stock_day_outside_1970_2100_is_an_error_without_asking_the_internet() {
    let _one = QUOTE_ASKS.lock().unwrap_or_else(|e| e.into_inner());
    for date in ["1E15", "-5", "ДАТА(1960;1;1)", "ДАТА(2100;1;2)"] {
        let t = table(&[&[&format!("=АКЦИЯП(\"ZZQ7\";0;{date})")]]);
        assert_eq!(t.value_text(0, 0), FORMULA_ERROR, "{date}");
    }
    let asks = take_quote_asks(std::time::Duration::ZERO);
    assert!(!asks.iter().any(|a| matches!(a, QuoteAsk::Day(t, _) if t == "ZZQ7")), "{asks:?}");
}

#[test]
fn passing_quote_failures_are_asked_again_later_lasting_ones_are_not() {
    let _one = QUOTE_ASKS.lock().unwrap_or_else(|e| e.into_inner());
    put_stock_quote("ZZQ8", Err(QuoteFailure::Offline));
    put_stock_quote("ZZQ9", Err(QuoteFailure::UnknownTicker));
    assert_eq!(calc("=АКЦИЯ(\"ZZQ8\")"), FORMULA_ERROR);
    // Пора повторить: временная неудача забыта — формула просит снова; «нет такой акции» остаётся.
    forget_quote_failure(&QuoteAsk::Latest("ZZQ8".into()));
    forget_quote_failure(&QuoteAsk::Latest("ZZQ9".into()));
    let t = table(&[&["=АКЦИЯ(\"ZZQ8\")", "=АКЦИЯ(\"ZZQ9\")"]]);
    assert!(t.values().error(0, 0).unwrap_or_default().contains("загружается"));
    assert!(t.values().error(0, 1).unwrap_or_default().contains("биржевой код"));
    let asks = take_quote_asks(std::time::Duration::ZERO);
    assert!(asks.contains(&QuoteAsk::Latest("ZZQ8".into())), "{asks:?}");
    assert!(!asks.contains(&QuoteAsk::Latest("ZZQ9".into())), "{asks:?}");
}

#[test]
fn stock_quote_failures_say_why() {
    put_stock_quote("ZZQ2", Err(QuoteFailure::Offline));
    put_stock_quote("ZZQ3", Err(QuoteFailure::UnknownTicker));
    let t = table(&[&["=АКЦИЯ(\"ZZQ2\")", "=АКЦИЯ(\"ZZQ3\")"]]);
    assert!(t.values().error(0, 0).unwrap_or_default().contains("Нет связи с интернетом"));
    assert!(t.values().error(0, 1).unwrap_or_default().contains("биржевой код"));
    assert_eq!(calc("=ЕСЛИОШИБКА(АКЦИЯ(\"ZZQ2\");\"нет данных\")"), "нет данных");
}

#[test]
fn negative_numbers_between_minus_one_and_zero_keep_their_minus() {
    assert_eq!(calc("=-0,5"), "-0,5");
    assert_eq!(calc("=0-0,25"), "-0,25");
    assert_eq!(calc("=ОКРУГЛ(-0,3390589;6)"), "-0,339059");
    assert_eq!(calc("=ОКРУГЛ(-0,4;0)"), "0", "минус у нуля не пишется");
    assert_eq!(format_cell_number(-0.004, Some(2), false), "0,00");
}

/// Таблица без формул считается сразу пустой, но ячейки, похожие на формулы, читаются так же,
/// как в таблице с формулами: «  =A1» (пробелы до «=») и «'=» — текст, не формула.
#[test]
fn table_without_formulas_reads_formula_like_text_as_text() {
    let typed = ["  =A1", "'=", "'=A1", "5"];
    let table = |extra: &[&str]| {
        let cells = typed.iter().chain(extra).map(|t| TableCell::new(t)).collect::<Vec<_>>();
        TableObject::new(vec![100.0; cells.len()], vec![TableRow { height: 40.0, cells }])
    };
    let shown = |t: &TableObject| {
        let values = t.values();
        (0..typed.len()).map(|c| format!("{:?}", t.cell_display(&values, 0, c, &t.rows[0].cells[c]))).collect::<Vec<_>>()
    };
    let without = table(&[]);
    let with = table(&["=D1*2"]);
    assert_eq!(shown(&without), shown(&with));
    let values = with.values();
    assert_eq!(format!("{:?}", with.cell_display(&values, 0, 4, &with.rows[0].cells[4])), "Text(\"10\")");
    assert!(shown(&without)[0].contains("=A1"), "«  =A1» — текст: {:?}", shown(&without));
}

fn raw_on(objects: &[SlideObject], which: usize, row: usize, col: usize) -> String {
    let ObjectContent::Table(t) = &objects[which].content else { panic!() };
    raw(t, row, col)
}

/// Слайд: «Таблица 1» ссылается на «Цены» (вторая таблица) и на «Старые Цены» (третья).
fn prices_slide(formulas: &[&str]) -> Vec<SlideObject> {
    let row: Vec<&str> = formulas.to_vec();
    vec![
        on_slide(&[&row], None),
        on_slide(&[&["1", "2"], &["3", "4"], &["5", "6"]], Some("Цены")),
        on_slide(&[&["7", "8"], &["9", "10"]], Some("Старые Цены")),
    ]
}

#[test]
fn row_inserted_in_a_table_moves_references_to_it_from_other_tables() {
    let mut objects = prices_slide(&["=Цены::B2*2", "=СУММ(Цены::A1:B2)", "=цены::b1+A2", "=Старые Цены::B2"]);
    let id = objects[1].id.clone();
    shift_slide_references(&mut objects, &id, &RefShift::InsertRow { at: 1 });
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Цены::B3*2", "ссылка ниже новой строки едет за ячейкой");
    assert_eq!(raw_on(&objects, 0, 0, 1), "=СУММ(Цены::A1:B3)", "диапазон через новую строку растёт");
    assert_eq!(raw_on(&objects, 0, 0, 2), "=цены::B1+A2", "выше новой строки и свои ссылки — на месте");
    assert_eq!(raw_on(&objects, 0, 0, 3), "=Старые Цены::B2", "другая таблица с похожим именем — не та");
}

#[test]
fn deleted_row_or_column_breaks_references_to_it_from_other_tables() {
    let mut objects = prices_slide(&["=Цены::B2", "=Цены::B3+1", "=СУММ(Цены::A1:B3)", "=Цены::A1&\"Цены::B3\""]);
    let id = objects[1].id.clone();
    shift_slide_references(&mut objects, &id, &RefShift::DeleteRow { at: 1 });
    assert_eq!(raw_on(&objects, 0, 0, 0), "=#REF!", "ссылка на удалённую строку — ошибка");
    assert_eq!(raw_on(&objects, 0, 0, 1), "=Цены::B2+1");
    assert_eq!(raw_on(&objects, 0, 0, 2), "=СУММ(Цены::A1:B2)", "диапазон сжимается");
    assert_eq!(raw_on(&objects, 0, 0, 3), "=Цены::A1&\"Цены::B3\"", "текст в кавычках не трогаем");
    shift_slide_references(&mut objects, &id, &RefShift::DeleteColumn { at: 0 });
    assert_eq!(raw_on(&objects, 0, 0, 1), "=Цены::A2+1");
    assert_eq!(raw_on(&objects, 0, 0, 3), "=#REF!&\"Цены::B3\"");
}

#[test]
fn own_name_references_move_like_plain_ones() {
    let mut objects = vec![on_slide(&[&["1", ""], &["2", "=Таблица 1::A2+Таблица 2::A2"]], None), on_slide(&[&["1"], &["2"]], None)];
    let id = objects[0].id.clone();
    shift_slide_references(&mut objects, &id, &RefShift::InsertColumn { at: 0 });
    assert_eq!(raw_on(&objects, 0, 1, 1), "=Таблица 1::B2+Таблица 2::A2");
}

#[test]
fn sorted_table_keeps_references_from_other_tables_on_the_same_cells() {
    let mut objects = prices_slide(&["=Цены::A1", "=СУММ(Цены::A1:A3)"]);
    let id = objects[1].id.clone();
    shift_slide_references(&mut objects, &id, &RefShift::Rows { moved: vec![2, 1, 0] });
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Цены::A3");
    assert_eq!(raw_on(&objects, 0, 0, 1), "=СУММ(Цены::A1:A3)");
}

fn retitle(objects: &mut [SlideObject], which: usize, title: Option<&str>) {
    let before = slide_table_names(objects);
    objects[which].title = title.map(ObjectTitle::new);
    rename_slide_references(objects, &before);
}

#[test]
fn renamed_table_renames_references_to_it() {
    let mut objects = prices_slide(&["=Цены::B2*2", "=СУММ(цены::A1:B2)", "=Старые Цены::B2", "=Цены::A1&\"Цены::B3\""]);
    retitle(&mut objects, 1, Some("Прайс 2026"));
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Прайс 2026::B2*2");
    assert_eq!(raw_on(&objects, 0, 0, 1), "=СУММ(Прайс 2026::A1:B2)", "имя в любом регистре");
    assert_eq!(raw_on(&objects, 0, 0, 2), "=Старые Цены::B2", "таблица с похожим именем — не та");
    assert_eq!(raw_on(&objects, 0, 0, 3), "=Прайс 2026::A1&\"Цены::B3\"", "текст в кавычках не трогаем");
}

#[test]
fn table_without_title_is_referenced_by_its_number_name() {
    let mut objects = prices_slide(&["=Цены::B2+Таблица 1::A1"]);
    retitle(&mut objects, 1, None);
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Таблица 2::B2+Таблица 1::A1", "заголовок убран — имя «Таблица N»");
    retitle(&mut objects, 0, Some("Итог"));
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Таблица 2::B2+Итог::A1", "свои ссылки по имени — тоже");
}

#[test]
fn two_tables_swapping_names_keep_their_references() {
    let mut objects = prices_slide(&["=Цены::A1-Старые Цены::A1"]);
    let before = slide_table_names(&objects);
    objects[1].title = Some(ObjectTitle::new("Старые Цены"));
    objects[2].title = Some(ObjectTitle::new("Цены"));
    rename_slide_references(&mut objects, &before);
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Старые Цены::A1-Цены::A1");
}

fn names(objects: &[SlideObject]) -> Vec<String> {
    slide_table_names(objects).into_iter().map(|(_, n)| n).collect()
}

#[test]
fn name_taken_by_another_table_gets_a_number_and_references_follow() {
    let mut objects = prices_slide(&["=Цены::A1", "=Старые Цены::A1"]);
    retitle(&mut objects, 2, Some("цены"));
    assert_eq!(names(&objects), ["Таблица 1", "Цены", "цены 2"], "имена таблиц слайда всегда разные");
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Цены::A1", "ссылки на прежнего владельца имени — на месте");
    assert_eq!(raw_on(&objects, 0, 0, 1), "=цены 2::A1", "ссылки едут за переименованной таблицей");
    assert_eq!((slide_value(&objects, 0, 0, 0), slide_value(&objects, 0, 0, 1)), ("1".into(), "7".into()));
}

#[test]
fn title_typed_through_a_taken_name_keeps_references() {
    let mut objects = prices_slide(&["=Цены::A1", "=Старые Цены::A1"]);
    for step in ["Ц", "Цены", "Цены о", "Цены опт"] {
        retitle(&mut objects, 2, Some(step));
        assert_eq!(slide_value(&objects, 0, 0, 1), "7", "на шаге «{step}» ссылка читает ту же таблицу");
        assert_eq!(slide_value(&objects, 0, 0, 0), "1", "на шаге «{step}» чужие ссылки не задеты");
    }
    assert_eq!(raw_on(&objects, 0, 0, 1), "=Цены опт::A1");
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Цены::A1");
}

#[test]
fn earlier_table_taking_a_later_name_numbers_the_later_one() {
    let mut objects = prices_slide(&["=Цены::A1", "=Старые Цены::A1"]);
    retitle(&mut objects, 1, Some("Старые Цены"));
    assert_eq!(names(&objects), ["Таблица 1", "Старые Цены", "Старые Цены 2"], "номер у той, что ниже по порядку");
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Старые Цены::A1");
    assert_eq!(raw_on(&objects, 0, 0, 1), "=Старые Цены 2::A1");
    assert_eq!((slide_value(&objects, 0, 0, 0), slide_value(&objects, 0, 0, 1)), ("1".into(), "7".into()));
}

#[test]
fn number_for_a_taken_name_skips_names_of_other_tables() {
    let mut objects = prices_slide(&["=Цены::A1"]);
    objects.push(on_slide(&[&["11"]], Some("Цены 2")));
    retitle(&mut objects, 2, Some("Цены"));
    assert_eq!(names(&objects), ["Таблица 1", "Цены", "Цены 3", "Цены 2"]);
    objects[3].title = Some(ObjectTitle::new("Таблица 1"));
    assert_eq!(names(&objects), ["Таблица 1", "Цены", "Цены 2", "Таблица 1 2"], "заголовок «Цены 2» ушёл — номер освободился; заголовок, совпавший с «Таблица N», тоже с номером");
}

#[derive(serde::Deserialize)]
struct NameCase {
    name: String,
    titles: Vec<Option<String>>,
    names: Vec<String>,
}

#[test]
fn slide_table_names_match_cases_shared_with_the_editor() {
    #[derive(serde::Deserialize)]
    struct Cases {
        cases: Vec<NameCase>,
    }
    let cases: Cases = serde_json::from_str(include_str!("../../../app/src/editor/logic/fixtures/slideTableNamesCases.json")).unwrap();
    assert!(cases.cases.len() >= 8);
    for case in cases.cases {
        let objects: Vec<SlideObject> = case.titles.iter().map(|t| on_slide(&[&["1"]], t.as_deref())).collect();
        assert_eq!(names(&objects), case.names, "{}", case.name);
    }
}

#[test]
fn deleting_the_upper_of_same_named_tables_breaks_a_typed_numbered_reference() {
    let mut objects = vec![on_slide(&[&["=Цены 2::A1"]], None), on_slide(&[&["1"]], Some("Цены")), on_slide(&[&["7"]], Some("Цены"))];
    assert_eq!(slide_value(&objects, 0, 0, 0), "7");
    objects.remove(1);
    assert_eq!(names(&objects), ["Таблица 1", "Цены"], "номер освободился");
    assert_eq!(slide_value(&objects, 0, 0, 0), "Ошибка", "набранная «Цены 2::A1» ломается — записано в списке отличий");
}

#[test]
fn tables_in_groups_rename_references_too() {
    let inner = prices_slide(&["=Цены::A1"]);
    let mut objects = vec![SlideObject::new(Frame::new(0.0, 0.0, 400.0, 400.0), ObjectContent::Group(GroupObject { objects: inner }))];
    let before = slide_table_names(&objects);
    let ObjectContent::Group(g) = &mut objects[0].content else { panic!() };
    g.objects[1].title = Some(ObjectTitle::new("Прайс"));
    rename_slide_references(&mut objects, &before);
    let ObjectContent::Group(g) = &objects[0].content else { panic!() };
    assert_eq!(raw_on(&g.objects, 0, 0, 0), "=Прайс::A1");
}

#[test]
fn name_with_quotes_or_colons_still_reads_the_same_cell() {
    for name in ["Цены \"опт\"", "Опт::2026", "«Прайс»"] {
        let mut objects = prices_slide(&["=Цены::B2*2", "=\"Цены::B2\""]);
        assert_eq!(slide_value(&objects, 0, 0, 0), "8");
        retitle(&mut objects, 1, Some(name));
        assert_eq!(raw_on(&objects, 0, 0, 0), format!("={name}::B2*2"));
        assert_eq!(slide_value(&objects, 0, 0, 0), "8", "{name}: формула читает ту же ячейку");
        assert_eq!(raw_on(&objects, 0, 0, 1), "=\"Цены::B2\"", "{name}: текст в кавычках — как был");
        // И обратно: из такого имени — в простое.
        retitle(&mut objects, 1, Some("Цены"));
        assert_eq!(raw_on(&objects, 0, 0, 0), "=Цены::B2*2", "{name}");
    }
}

#[test]
fn formatted_or_multi_paragraph_title_names_the_table_by_its_text() {
    let mut objects = prices_slide(&["=Цены::B2*2"]);
    let before = slide_table_names(&objects);
    let mut title = ObjectTitle::new("Прайс");
    let p = &mut title.text.body.paragraphs[0];
    let mut bold = p.runs[0].clone();
    bold.text = " 2026".into();
    bold.style.bold = Some(true);
    p.runs.push(bold);
    objects[1].title = Some(title.clone());
    rename_slide_references(&mut objects, &before);
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Прайс 2026::B2*2", "куски с разным видом — одно имя");
    assert_eq!(slide_value(&objects, 0, 0, 0), "8");

    let before = slide_table_names(&objects);
    let mut second = title.text.body.paragraphs[0].clone();
    second.runs.truncate(1);
    second.runs[0].text = "опт".into();
    title.text.body.paragraphs.push(second);
    objects[1].title = Some(title);
    rename_slide_references(&mut objects, &before);
    assert_eq!(slide_value(&objects, 0, 0, 0), "8", "заголовок в два абзаца — формула читает ту же ячейку");
}

#[test]
fn hiding_and_showing_the_title_switches_between_number_name_and_title() {
    let mut objects = prices_slide(&["=Цены::B2*2"]);
    retitle(&mut objects, 1, None);
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Таблица 2::B2*2");
    assert_eq!(slide_value(&objects, 0, 0, 0), "8");
    retitle(&mut objects, 1, Some("Заголовок"));
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Заголовок::B2*2", "флажок «Заголовок» ставит заголовок по умолчанию");
    assert_eq!(slide_value(&objects, 0, 0, 0), "8");
}

#[test]
fn moved_rows_and_columns_carry_references_to_them_from_other_tables() {
    let mut objects = prices_slide(&["=Цены::B1", "=СУММ(Цены::A1:B2)", "=Цены::A3"]);
    let id = objects[1].id.clone();
    // Строка 1 «Цен» уехала вниз, за строку 3.
    shift_slide_references(&mut objects, &id, &RefShift::MoveRows { from: 0, count: 1, to: 3 });
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Цены::B3", "ссылка едет за ячейкой");
    assert_eq!(raw_on(&objects, 0, 0, 1), "=СУММ(Цены::A1:B1)", "строка ушла из диапазона — он сжался, как при удалении");
    assert_eq!(raw_on(&objects, 0, 0, 2), "=Цены::A2");
    shift_slide_references(&mut objects, &id, &RefShift::MoveColumns { from: 1, count: 1, to: 0 });
    assert_eq!(raw_on(&objects, 0, 0, 0), "=Цены::A3");
    assert_eq!(raw_on(&objects, 0, 0, 2), "=Цены::B2");
}

/// Замер Keynote 01.12 (Россия): порядок числа — только латинская «E» или «e»; русская «Е»
/// и обрывки «2E», «2E+» — ошибка, буква не съедается числом.
#[test]
fn exponent_is_latin_e_only_like_keynote() {
    assert_eq!(calc("=1e-14"), "0,00000000000001");
    assert_eq!(calc("=2E+1"), "20");
    for typed in ["=1Е-14", "=1е-14", "=1Е+2", "=2E", "=2E+"] {
        assert_eq!(calc(typed), FORMULA_ERROR, "{typed}");
    }
    assert_eq!(calc("=ГАММАНЛОГ(3)"), "0,693147180559945");
}

/// Как ячейки слайда дорастают под результаты формул: другая таблица или пришедшая
/// котировка меняют показанное — строки формул растут, рамка таблицы — по строкам.
#[test]
fn formula_rows_grow_when_another_table_or_a_quote_changes_the_result() {
    let lines = |text: &TextContent, width: f64| (text.body.text().chars().count() as f64 * 10.0 / width).ceil() * 20.0;
    let mut objects = vec![on_slide(&[&["=Таблица 2::A1", "=АКЦИЯ(\"ZZQG\";1)"]], None), on_slide(&[&["коротко"]], None)];
    assert!(grow_formula_rows(&objects, lines).is_empty(), "всё влезает, котировки ещё нет");
    let ObjectContent::Table(other) = &mut objects[1].content else { panic!() };
    *other.cell_at_mut(0, 0).unwrap() = TableCell::new("текст подлиннее из другой таблицы");
    let grown = grow_formula_rows(&objects, lines);
    assert_eq!(grown.iter().map(|o| &o.id).collect::<Vec<_>>(), [&objects[0].id]);
    let ObjectContent::Table(t) = &grown[0].content else { panic!() };
    let first = t.rows[0].height;
    assert!(first > 40.0, "{first}");
    assert_eq!(grown[0].frame.height, t.rows.iter().map(|r| r.height).sum::<f64>());
    objects[0] = grown[0].clone();
    assert!(grow_formula_rows(&objects, lines).is_empty(), "уже доросла");
    put_stock_quote("ZZQG", Ok(StockQuote { name: "Очень длинное название компании из котировки, которое не влезает".into(), close: 1.0, ..Default::default() }));
    let quoted = grow_formula_rows(&objects, lines);
    let ObjectContent::Table(t) = &quoted[0].content else { panic!() };
    assert!(t.rows[0].height > first, "{} > {first}", t.rows[0].height);
}

#[test]
fn unchanged_formula_with_nan_in_its_cell_is_not_a_change() {
    let lines = |text: &TextContent, width: f64| (text.body.text().chars().count() as f64 * 10.0 / width).ceil() * 20.0;
    let mut objects = vec![on_slide(&[&["=\"длинный результат формулы, который не влезает в строку\""]], None)];
    let ObjectContent::Table(t) = &mut objects[0].content else { panic!() };
    t.rows[0].height = 10.0;
    t.cell_at_mut(0, 0).unwrap().text.char_style.letter_spacing = Some(f64::NAN);
    let seen = shown_formulas(&objects);
    assert!(grow_formula_rows_since(Some(&seen), &objects, lines).is_empty(), "NaN в ячейке — не изменение");
}

#[test]
fn new_look_of_a_formula_cell_does_not_grow_a_row_set_by_hand() {
    let lines = |text: &TextContent, width: f64| (text.body.text().chars().count() as f64 * 10.0 / width).ceil() * 20.0;
    let mut objects = vec![on_slide(&[&["=\"длинный результат формулы, который не влезает в строку\""]], None)];
    let ObjectContent::Table(t) = &mut objects[0].content else { panic!() };
    t.rows[0].height = 10.0;
    let seen = shown_formulas(&objects);
    let ObjectContent::Table(t) = &mut objects[0].content else { panic!() };
    let cell = t.cell_at_mut(0, 0).unwrap();
    cell.fill = Fill::solid(Color::BLACK);
    cell.text.char_style.color = Some(Color::BLACK);
    cell.highlights.push(HighlightRule { condition: HighlightCondition::Equal { value: 0.0 }, fill: Some(Color::BLACK), text_color: None, bold: false, italic: false });
    assert!(grow_formula_rows_since(Some(&seen), &objects, lines).is_empty(), "заливка, цвет текста и подсветка размер текста не меняют");
    let ObjectContent::Table(t) = &mut objects[0].content else { panic!() };
    t.cell_at_mut(0, 0).unwrap().text.char_style.font_size = Some(40.0);
    assert_eq!(grow_formula_rows_since(Some(&seen), &objects, lines).len(), 1, "кегль меняет — строка растёт");
}

/// Сравнение «что показывали» на большой таблице: 50×50 формул, на каждую правку слайда.
#[test]
fn comparing_shown_formulas_of_a_50_by_50_table_is_fast() {
    let lines = |_: &TextContent, _: f64| 20.0;
    let rows: Vec<Vec<String>> = (0..50).map(|r| (0..50).map(|c| if c == 0 { format!("{r}") } else { format!("=A{}*{c}", r + 1) }).collect()).collect();
    let refs: Vec<Vec<&str>> = rows.iter().map(|r| r.iter().map(String::as_str).collect()).collect();
    let slices: Vec<&[&str]> = refs.iter().map(Vec::as_slice).collect();
    let objects = vec![on_slide(&slices, None)];
    let start = std::time::Instant::now();
    let seen = shown_formulas(&objects);
    let remembered = start.elapsed();
    let start = std::time::Instant::now();
    assert!(grow_formula_rows_since(Some(&seen), &objects, lines).is_empty());
    let compared = start.elapsed();
    eprintln!("50×50 формул: запомнить {remembered:?}, сравнить {compared:?}");
    assert_eq!(seen.len(), 50 * 49);
    assert!(compared < std::time::Duration::from_secs(1), "сравнение {compared:?}");
}
