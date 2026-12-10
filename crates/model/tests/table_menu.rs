//! Пункты меню стрелки у буквы столбца и номера строки, как в Keynote: «Очистить все»,
//! «Переносить по словам», «Вырезать / Скопировать / Вставить (в текущем стиле)»,
//! «Подогнать ширину / высоту под размер содержимого», строки заголовков.
use mk_model::{Fill, TableCell, TableObject, TableRow};

fn filled(rows: usize, cols: usize) -> TableObject {
    let rows = (0..rows).map(|r| TableRow { height: 40.0, cells: (0..cols).map(|c| TableCell::like_keynote(&format!("{r},{c}"))).collect() }).collect();
    TableObject::new(vec![100.0; cols], rows)
}

fn texts(t: &TableObject) -> Vec<Vec<String>> {
    t.rows.iter().map(|r| r.cells.iter().map(|c| c.raw_text()).collect()).collect()
}

const RED: Fill = Fill::Solid { color: mk_model::Color { r: 255, g: 0, b: 0, a: 255 } };

#[test]
fn clear_all_empties_text_and_look_of_the_range() {
    let mut t = filled(3, 3);
    t.rows[0].cells[1].fill = RED;
    t.rows[0].cells[1].no_wrap = true;
    assert!(t.has_content(0, 1, 2, 1));
    t.clear_cells(0, 1, 2, 1);
    assert_eq!(texts(&t)[0], vec!["0,0", "", "0,2"]);
    assert_eq!(texts(&t)[2], vec!["2,0", "", "2,2"]);
    assert_eq!(t.rows[0].cells[1], TableCell::like_keynote(""));
    assert!(!t.has_content(0, 1, 2, 1), "пустой столбец — «Очистить все» серое");
}

#[test]
fn wrap_words_switches_for_the_range() {
    let mut t = filled(2, 2);
    t.set_wrap(0, 1, 1, 1, false);
    assert_eq!(t.rows.iter().map(|r| (r.cells[0].no_wrap, r.cells[1].no_wrap)).collect::<Vec<_>>(), vec![(false, true), (false, true)]);
    t.set_wrap(0, 0, 1, 1, true);
    assert!(t.rows.iter().all(|r| r.cells.iter().all(|c| !c.no_wrap)));
}

#[test]
fn copy_pastes_cells_with_their_look_and_cut_clears_the_source() {
    let mut t = filled(3, 3);
    t.rows[0].cells[0].fill = RED;
    t.copy_cells((0, 0, 1, 0), (0, 2), false, false);
    assert_eq!(texts(&t).iter().map(|r| r[2].clone()).collect::<Vec<_>>(), vec!["0,0", "1,0", "2,2"]);
    assert_eq!(t.rows[0].cells[2].fill, RED, "«Вставить» переносит вид ячейки");
    t.copy_cells((0, 1, 0, 1), (2, 0), true, false);
    assert_eq!(texts(&t)[0][1], "", "«Вырезать» очищает откуда взяли");
    assert_eq!(texts(&t)[2][0], "0,1");
}

#[test]
fn paste_matching_style_keeps_the_look_of_target_cells() {
    let mut t = filled(2, 2);
    t.rows[0].cells[0].fill = RED;
    t.copy_cells((0, 0, 0, 0), (1, 1), false, true);
    assert_eq!(texts(&t)[1][1], "0,0");
    assert_eq!(t.rows[1].cells[1].fill, TableCell::like_keynote("").fill, "«Вставить в текущем стиле» — вид остаётся у ячейки, куда вставили");
}

#[test]
fn paste_past_the_edge_adds_rows_and_columns() {
    let mut t = filled(2, 2);
    t.copy_cells((0, 0, 1, 1), (1, 1), false, false);
    assert_eq!((t.rows.len(), t.columns.len()), (3, 3));
    assert_eq!(texts(&t)[2], vec!["", "1,0", "1,1"]);
}

/// Мерка: каждая буква — 10 пт; текст переносится по словам на ширине `w`.
fn measure(text: &mk_model::TextContent, w: f64) -> f64 {
    let lines: usize = text
        .body
        .text()
        .split('\n')
        .map(|p| {
            let mut lines = 1;
            let mut used = 0.0;
            for word in p.split(' ') {
                let need = word.chars().count() as f64 * 10.0;
                if used > 0.0 && used + 10.0 + need > w {
                    lines += 1;
                    used = need;
                } else {
                    used += if used > 0.0 { 10.0 } else { 0.0 } + need;
                }
            }
            lines
        })
        .sum();
    lines as f64 * 20.0
}

#[test]
fn fit_column_width_to_the_widest_text() {
    let mut t = filled(2, 2);
    t.cell_at_mut(1, 0).unwrap().text = TableCell::like_keynote("один два три").text;
    let ins = t.rows[0].cells[0].text.insets.left + t.rows[0].cells[0].text.insets.right;
    t.fit_columns(&[0], measure);
    assert_eq!(t.columns, vec![120.0 + ins, 100.0]);
}

#[test]
fn fit_row_height_to_the_tallest_text() {
    let mut t = filled(2, 2);
    t.cell_at_mut(0, 1).unwrap().text = TableCell::like_keynote("а\nб\nв").text;
    let ins = t.rows[0].cells[1].text.insets.top + t.rows[0].cells[1].text.insets.bottom;
    t.rows[1].height = 200.0;
    t.fit_rows(&[0, 1], measure);
    assert_eq!(t.rows.iter().map(|r| r.height).collect::<Vec<_>>(), vec![60.0 + ins, 20.0 + ins], "строка сжимается до текста, как в Keynote");
}

fn first_column(t: &TableObject) -> Vec<String> {
    texts(t).into_iter().map(|r| r[0].clone()).collect()
}

#[test]
fn header_row_items_belong_to_the_first_body_row_and_to_header_rows() {
    let t = { let mut t = filled(5, 2); t.header_rows = 1; t };
    assert_eq!((0..3).map(|r| t.can_add_header_row_above(r)).collect::<Vec<_>>(), vec![false, true, false]);
    assert_eq!((0..3).map(|r| t.can_convert_to_header_row(r)).collect::<Vec<_>>(), vec![false, true, false]);
    assert_eq!((0..3).map(|r| t.can_add_header_row_below(r)).collect::<Vec<_>>(), vec![true, false, false]);
}

#[test]
fn edge_rows_leave_one_body_row_like_keynote() {
    // Те же случаи — в тесте окна «те же значения, что у max_edge_rows модели» (tableLook.test.ts).
    for (rows, other, max) in [(5, 0, 4), (5, 1, 3), (4, 1, 2), (1, 0, 0), (10, 0, 5), (2, 3, 0), (7, 5, 1)] {
        assert_eq!(mk_model::max_edge_rows(rows, other), max, "{rows} строк, {other} с другого края");
    }
    let mut t = filled(5, 2);
    t.header_rows = 1;
    t.footer_rows = 2;
    assert_eq!((t.max_header_rows(), t.max_footer_rows()), (2, 3));
    // Последнюю строку тела в заголовок не превратить: тело опустело бы.
    t.header_rows = 2;
    assert!(!t.can_convert_to_header_row(2));
    assert!(t.can_add_header_row_above(2), "новая строка заголовков тело не трогает");
}

#[test]
fn deleting_the_last_body_row_takes_a_header_row_like_keynote() {
    // Замер Keynote 02.12: заголовок 1 и одна строка тела — удалили её, осталась одна строка тела без заголовка.
    let mut t = filled(2, 1);
    t.header_rows = 1;
    t.delete_row(1);
    assert_eq!((t.rows.len(), t.header_rows), (1, 0));
    let mut t = filled(4, 1);
    t.header_rows = 2;
    t.footer_rows = 1;
    t.delete_row(2);
    assert_eq!((t.rows.len(), t.header_rows, t.footer_rows), (3, 1, 1));
    let mut t = filled(2, 1);
    t.footer_rows = 1;
    t.delete_row(0);
    assert_eq!((t.rows.len(), t.footer_rows), (1, 0), "без заголовков тело остаётся за счёт итогов");
}

#[test]
fn add_header_row_above_puts_an_empty_row_at_the_end_of_the_headers() {
    let mut t = filled(4, 2);
    t.header_rows = 1;
    assert!(!t.add_header_row_above(2), "только у первой строки тела");
    assert!(t.add_header_row_above(1));
    assert_eq!((t.header_rows, first_column(&t)), (2, vec!["0,0".into(), "".into(), "1,0".into(), "2,0".into(), "3,0".into()]));
    t.header_rows = 5;
    assert!(!t.add_header_row_above(5), "больше пяти заголовков нельзя");
}

#[test]
fn add_header_row_below_puts_an_empty_header_row_under_the_row() {
    let mut t = filled(4, 2);
    t.header_rows = 2;
    assert!(!t.add_header_row_below(2), "только у строк заголовков");
    assert!(t.add_header_row_below(0));
    assert_eq!((t.header_rows, first_column(&t)), (3, vec!["0,0".into(), "".into(), "1,0".into(), "2,0".into(), "3,0".into()]));
}

#[test]
fn convert_to_header_row_keeps_the_first_body_row_in_place() {
    let mut t = filled(4, 2);
    t.header_rows = 1;
    assert!(!t.convert_to_header_row(0), "строка уже заголовок");
    assert!(!t.convert_to_header_row(3), "только первая строка тела");
    assert!(t.convert_to_header_row(1));
    assert_eq!((t.header_rows, first_column(&t)), (2, vec!["0,0".into(), "1,0".into(), "2,0".into(), "3,0".into()]));
    let mut f = filled(2, 2);
    f.header_rows = 1;
    f.footer_rows = 1;
    assert!(!f.convert_to_header_row(1), "строку итогов нельзя");
}

#[test]
fn new_header_row_keeps_the_table_height_as_in_keynote() {
    let mut t = filled(5, 2);
    t.rows.iter_mut().for_each(|r| r.height = 130.0);
    t.header_rows = 1;
    assert!(t.add_header_row_above(1));
    t.keep_height(1, 650.0, measure);
    let ins = t.rows[1].cells[0].text.insets.top + t.rows[1].cells[0].text.insets.bottom;
    let k = 650.0 / (650.0 + 20.0 + ins);
    let h: Vec<f64> = t.rows.iter().map(|r| r.height).collect();
    assert!((h[1] - (20.0 + ins) * k).abs() < 1e-9, "новая строка тоже ужимается: {h:?}");
    for i in [0, 2, 3, 4, 5] {
        assert!((h[i] - 130.0 * k).abs() < 1e-9, "все строки ужимаются в одной пропорции: {h:?}");
    }
    assert!((h.iter().sum::<f64>() - 650.0).abs() < 1e-9, "общая высота та же: {h:?}");
}

#[test]
fn new_table_cells_have_keynote_4_pt_insets_and_old_cells_keep_theirs() {
    assert_eq!(mk_model::TableCell::like_keynote("").text.insets, mk_model::Insets::uniform(4.0), "поле текста ячейки новой таблицы Keynote — 4 пт");
    // Старая ячейка без записанных полей открывается как была — 8 пт.
    let mut v = serde_json::to_value(mk_model::TableCell::new("А")).unwrap();
    v["text"].as_object_mut().unwrap().remove("insets");
    let old: mk_model::TableCell = serde_json::from_value(v).unwrap();
    assert_eq!(old.text.insets, mk_model::Insets::uniform(8.0));
}

#[test]
fn empty_slot_in_an_old_table_takes_the_insets_of_its_row() {
    let old = |text: &str| {
        let mut c = TableCell::new(text);
        c.text.insets = mk_model::Insets::uniform(8.0);
        c
    };
    // Во второй строке одна ячейка на два столбца: пустая клетка заполняется при правке сетки.
    let mut t = TableObject::new(vec![100.0, 100.0], vec![TableRow { height: 30.0, cells: vec![old("А"), old("Б")] }, TableRow { height: 30.0, cells: vec![old("В")] }]);
    t.insert_row(2);
    assert_eq!(t.rows[1].cells.len(), 2);
    assert_eq!(t.rows[1].cells[1].text.insets, mk_model::Insets::uniform(8.0), "поля как у соседней ячейки, а не 4 пт новой таблицы");
}
