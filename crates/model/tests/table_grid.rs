//! Объединённые ячейки: сетка, объединение и разъединение, строки и столбцы рядом с ними.
use mk_model::{TableCell, TableObject, TableRow};

/// Таблица 3×3, в каждой ячейке текст «r,c».
fn filled() -> TableObject {
    let rows = (0..3).map(|r| TableRow { height: 40.0, cells: (0..3).map(|c| TableCell::like_keynote(&format!("{r},{c}"))).collect() }).collect();
    TableObject::new(vec![100.0; 3], rows)
}

/// У каждой клетки сетки — текст ячейки, которой она принадлежит.
fn grid(t: &TableObject) -> Vec<Vec<String>> {
    let layout = t.layout();
    layout.owner.iter().map(|row| row.iter().map(|o| o.map(|i| { let p = layout.places[i]; t.rows[p.r].cells[p.index].raw_text() }).unwrap_or_default()).collect()).collect()
}

const M: &str = "0,0\t0,1\n1,0\t1,1";

fn merged() -> TableObject {
    let mut t = filled();
    t.merge_cells(0, 0, 1, 1);
    t
}

#[test]
fn merge_keeps_text_and_drops_covered_cells() {
    let t = merged();
    assert_eq!(t.rows.iter().map(|r| r.cells.len()).collect::<Vec<_>>(), vec![2, 1, 3]);
    assert_eq!(grid(&t), vec![vec![M, M, "0,2"], vec![M, M, "1,2"], vec!["2,0", "2,1", "2,2"]]);
    assert_eq!(t.cell_index_at(1, 2), Some(0));
    assert_eq!(t.cell_index_at(1, 1), None);
}

#[test]
fn merge_widens_to_whole_merged_cells() {
    let mut t = merged();
    t.merge_cells(1, 1, 1, 2);
    assert_eq!(grid(&t)[0], vec![format!("{M}\t0,2\n1,2"); 3], "следующая ячейка строки продолжает последний абзац");
}

#[test]
fn unmerge_leaves_text_in_top_left() {
    let mut t = merged();
    t.unmerge_cells(1, 1, 1, 1);
    assert_eq!(grid(&t), vec![vec![M, "", "0,2"], vec!["", "", "1,2"], vec!["2,0", "2,1", "2,2"]]);
    assert!(t.rows.iter().all(|r| r.cells.len() == 3));
}

#[test]
fn rows_and_columns_next_to_merged_cells() {
    let mut t = merged();
    t.insert_column(1);
    assert_eq!(grid(&t)[0], vec![M, M, M, "0,2"]);
    assert_eq!(grid(&t)[2], vec!["2,0", "", "2,1", "2,2"]);

    let mut t = merged();
    t.insert_row(1);
    assert_eq!(grid(&t).iter().map(|r| r[2].clone()).collect::<Vec<_>>(), vec!["0,2", "", "1,2", "2,2"]);
    assert_eq!(grid(&t)[1][0], M);

    let mut t = merged();
    t.delete_column(0);
    assert_eq!(grid(&t), vec![vec![M, "0,2"], vec![M, "1,2"], vec!["2,1", "2,2"]]);

    let mut t = merged();
    t.delete_row(0);
    assert_eq!(grid(&t), vec![vec![M, M, "1,2"], vec!["2,0", "2,1", "2,2"]]);
}

/// Таблица из одного столбца с текстами; первая строка — заголовок, последняя — итог.
fn column(texts: &[&str]) -> TableObject {
    let rows = texts.iter().enumerate().map(|(i, s)| TableRow { height: 40.0 + i as f64, cells: vec![TableCell::like_keynote(s), TableCell::like_keynote(&i.to_string())] }).collect();
    let mut t = TableObject::new(vec![100.0; 2], rows);
    t.header_rows = 1;
    t.footer_rows = 1;
    t
}

fn texts(t: &TableObject) -> Vec<String> {
    t.rows.iter().map(|r| r.cells[0].raw_text()).collect()
}

#[test]
fn sort_orders_body_rows_numbers_then_text_blanks_last() {
    let mut t = column(&["Имя", "яблоко", "10", "", "2", "Банан", "Итого"]);
    assert!(t.sort_rows(0, false));
    assert_eq!(texts(&t), vec!["Имя", "2", "10", "Банан", "яблоко", "", "Итого"]);
    // Строка едет целиком: вторая ячейка и высота.
    assert_eq!(t.rows[1].cells[1].raw_text(), "4");
    assert_eq!(t.rows[1].height, 44.0);
    assert!(t.sort_rows(0, true));
    assert_eq!(texts(&t), vec!["Имя", "яблоко", "Банан", "10", "2", "", "Итого"]);
}

#[test]
fn sort_refuses_rows_merged_vertically_in_body() {
    let mut t = column(&["Имя", "b", "a", "c", "Итого"]);
    t.merge_cells(1, 1, 2, 1);
    let before = t.clone();
    assert!(!t.sort_rows(0, false));
    assert_eq!(t, before);
}

/// Мерка: каждый абзац — 60 пт.
fn by_paragraphs(t: &mk_model::TextContent, _w: f64) -> f64 {
    t.body.paragraphs.len() as f64 * 60.0
}

#[test]
fn rows_grow_to_fit_text_like_keynote() {
    // Объединённая 2×2 ячейка с 2 абзацами (120 пт): недостающее — последней закрытой строке.
    let mut t = merged();
    let ins = t.rows[0].cells[0].text.insets;
    assert!(!t.grow_rows_to_text(Some(&[(2, 2)]), |_, _| 5.0), "мерится только названная ячейка");
    assert!(t.grow_rows_to_text(Some(&[(1, 1)]), by_paragraphs));
    assert_eq!(t.rows[0].height, 40.0);
    assert_eq!(t.rows[1].height, (120.0 + ins.top + ins.bottom).ceil() - 40.0);
    assert_eq!(t.rows[2].height, 40.0);
    // Всё помещается — ничего не меняется, строки не сжимаются.
    assert!(!t.grow_rows_to_text(None, |_, _| 5.0));
    assert_eq!(t.rows[2].height, 40.0);
}

#[test]
fn merge_joins_row_cells_with_tabs_and_aligns_left_like_keynote() {
    let t = merged();
    let cell = &t.rows[0].cells[0];
    assert_eq!(cell.text.body.paragraphs.len(), 2);
    assert!(cell.text.body.paragraphs.iter().all(|p| p.style.align == Some(mk_model::TextAlign::Left)));
    // Текст только в одной ячейке — без изменений.
    let mut one = filled();
    for (r, c) in [(0, 1), (1, 0), (1, 1)] {
        one.cell_at_mut(r, c).unwrap().text.body = mk_model::TextBody::default();
    }
    let before = one.rows[0].cells[0].text.body.clone();
    one.merge_cells(0, 0, 1, 1);
    assert_eq!(one.rows[0].cells[0].text.body, before);
}

/// Сортировка в модели совпадает с редактором (`app/src/editor/logic/tableSort.ts`) на общих случаях.
#[test]
fn sort_matches_editor_on_shared_cases() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../app/src/editor/logic/fixtures/tableSortCases.json")).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let rows: Vec<Vec<String>> = serde_json::from_value(case["rows"].clone()).unwrap();
        let ncols = rows[0].len();
        let mut t = TableObject::new(vec![100.0; ncols], rows.iter().map(|r| TableRow { height: 40.0, cells: r.iter().map(|s| TableCell::like_keynote(s)).collect() }).collect());
        t.header_rows = case["header"].as_u64().unwrap() as u32;
        t.footer_rows = case["footer"].as_u64().unwrap() as u32;
        assert!(t.sort_rows(case["col"].as_u64().unwrap() as usize, case["descending"].as_bool().unwrap()));
        let got: Vec<Vec<String>> = t.rows.iter().map(|r| r.cells.iter().map(|c| c.raw_text()).collect()).collect();
        let expected: Vec<Vec<String>> = serde_json::from_value(case["expected"].clone()).unwrap();
        assert_eq!(got, expected, "{}", case["name"]);
    }
}

/// Фальшивая мерка: 10 пт на знак, строка текста — 20 пт.
fn lines(text: &mk_model::TextContent, width: f64) -> f64 {
    (text.body.text().chars().count() as f64 * 10.0 / width).ceil() * 20.0
}

/// Строка дорастает под то, что ячейка показывает: у формулы — под её результат, а не под «=…».
/// Правка значения, от которого формула зависит, растит и её строку.
#[test]
fn rows_grow_to_the_formula_result_not_to_its_source() {
    let long = "длинный текст в узком столбце";
    let rows = vec![
        TableRow { height: 40.0, cells: vec![TableCell::like_keynote("x"), TableCell::like_keynote(long)] },
        TableRow { height: 40.0, cells: vec![TableCell::like_keynote("=B1"), TableCell::like_keynote("y")] },
    ];
    let mut t = TableObject::new(vec![60.0, 600.0], rows);
    assert!(t.grow_rows_to_text(None, lines), "результат «=B1» не влезает в узкий столбец");
    let grown = t.rows[1].height;
    assert!(grown > 100.0, "{grown}");
    assert_eq!(t.rows[0].height, 40.0);
    // B1 стал длиннее: мерится набранная ячейка и все формулы.
    *t.cell_at_mut(0, 1).unwrap() = TableCell::like_keynote(&format!("{long} {long}"));
    assert!(t.grow_rows_to_text(Some(&[(0, 1)]), lines));
    assert!(t.rows[1].height > grown, "{} > {grown}", t.rows[1].height);
}
