//! Перенос строк и столбцов таблицы, как в Keynote: выбранные строки (столбцы) едут
//! целиком — с высотой (шириной), видом и формулами — на место перед другой строкой.
//! Ссылки формул — в formula.rs и общих случаях fixtures/formulaShiftCases.json.
use mk_model::{TableCell, TableObject, TableRow};

/// Таблица `rows`×`cols`, в ячейке текст «r,c», высота строки r — 40 + r, ширина столбца c — 100 + c.
fn filled(rows: usize, cols: usize) -> TableObject {
    let rows = (0..rows).map(|r| TableRow { height: 40.0 + r as f64, cells: (0..cols).map(|c| TableCell::like_keynote(&format!("{r},{c}"))).collect() }).collect();
    TableObject::new((0..cols).map(|c| 100.0 + c as f64).collect(), rows)
}

/// У каждой клетки сетки — текст ячейки, которой она принадлежит.
fn grid(t: &TableObject) -> Vec<Vec<String>> {
    let layout = t.layout();
    layout.owner.iter().map(|row| row.iter().map(|o| o.map(|i| { let p = layout.places[i]; t.rows[p.r].cells[p.index].raw_text() }).unwrap_or_default()).collect()).collect()
}

fn first_column(t: &TableObject) -> Vec<String> {
    grid(t).into_iter().map(|r| r[0].clone()).collect()
}

#[test]
fn rows_move_whole_with_height_and_answer_where_each_went() {
    let mut t = filled(4, 2);
    let moved = t.move_rows(2, 2, 0).expect("перенос");
    assert_eq!(first_column(&t), ["2,0", "3,0", "0,0", "1,0"]);
    assert_eq!(t.rows.iter().map(|r| r.height).collect::<Vec<_>>(), [42.0, 43.0, 40.0, 41.0]);
    assert_eq!(moved, [2, 3, 0, 1], "moved[старая] = новая");
}

#[test]
fn columns_move_whole_with_width() {
    let mut t = filled(2, 3);
    let moved = t.move_columns(0, 1, 3).expect("перенос");
    assert_eq!(grid(&t)[1], ["1,1", "1,2", "1,0"]);
    assert_eq!(t.columns, [101.0, 102.0, 100.0]);
    assert_eq!(moved, [2, 0, 1]);
}

#[test]
fn merged_cell_inside_the_moved_rows_goes_along() {
    let mut t = filled(4, 2);
    t.merge_cells(2, 0, 3, 0);
    assert!(t.move_rows(2, 2, 0).is_some());
    assert_eq!(first_column(&t)[0], first_column(&t)[1], "объединённая ячейка — снова на двух строках");
    assert_eq!(grid(&t)[2], ["0,0", "0,1"]);
}

#[test]
fn merged_cell_across_the_moved_columns_goes_along() {
    let mut t = filled(2, 4);
    t.merge_cells(0, 1, 1, 2);
    assert!(t.move_columns(1, 2, 4).is_some());
    let g = grid(&t);
    assert_eq!(g[0][0], "0,0");
    assert_eq!(g[0][1], "0,3");
    assert_eq!(g[0][2], g[1][3], "объединённая ячейка 2×2 — в последних двух столбцах");
}

#[test]
fn moves_cutting_a_merged_cell_are_refused() {
    let mut t = filled(4, 3);
    t.merge_cells(1, 0, 2, 0);
    let before = t.clone();
    assert!(t.move_rows(2, 1, 0).is_none(), "объединённая ячейка рвётся по краю переносимой строки");
    assert!(t.move_rows(3, 1, 2).is_none(), "место переноса — внутри объединённой ячейки");
    assert!(!t.can_move_rows(3, 1, 2));
    assert_eq!(t, before);
    assert!(t.move_rows(3, 1, 1).is_some(), "над объединённой ячейкой — можно");
    let mut t = filled(2, 4);
    t.merge_cells(0, 1, 0, 2);
    assert!(t.move_columns(2, 1, 0).is_none());
    assert!(!t.can_move_columns(3, 1, 2));
}

#[test]
fn rows_stay_in_their_part_header_body_footer() {
    let mut t = filled(5, 1);
    t.header_rows = 1;
    t.footer_rows = 1;
    assert!(t.move_rows(4, 1, 1).is_none(), "итоги не уходят в тело");
    assert!(t.move_rows(1, 1, 5).is_none(), "тело не уходит в итоги");
    assert!(t.move_rows(1, 1, 4).is_some(), "в конец тела — можно");
    assert_eq!(first_column(&t), ["0,0", "2,0", "3,0", "1,0", "4,0"]);
    let mut t = filled(1, 4);
    t.header_columns = 2;
    assert!(t.move_columns(1, 1, 0).is_some(), "внутри столбцов заголовка — можно");
    assert!(t.move_columns(3, 1, 1).is_none(), "столбец тела не уходит в заголовок");
}

#[test]
fn moves_out_of_bounds_or_in_place_are_refused() {
    let mut t = filled(3, 3);
    assert!(t.move_rows(1, 1, 1).is_none());
    assert!(t.move_rows(1, 1, 2).is_none(), "место сразу под строкой — она там и стоит");
    assert!(t.move_rows(0, 0, 2).is_none());
    assert!(t.move_rows(2, 2, 0).is_none());
    assert!(t.move_rows(0, 1, 4).is_none());
    assert!(t.move_columns(0, 3, 0).is_none());
}

// Строки (столбцы), вытянутые за таблицу на холст, — новая таблица, как в Keynote (замер 01.12);
// так же — на фронте (app/src/editor/logic/tableExtract.test.ts).

#[test]
fn extracted_rows_leave_whole_and_make_a_table_with_the_same_columns() {
    let mut t = filled(5, 3);
    t.header_rows = 1;
    t.header_columns = 1;
    let piece = t.extract_rows(2, 2).expect("вынос");
    assert_eq!(first_column(&t), ["0,0", "1,0", "4,0"]);
    assert_eq!(t.rows.iter().map(|r| r.height).collect::<Vec<_>>(), [40.0, 41.0, 44.0]);
    assert_eq!(grid(&piece), [["2,0", "2,1", "2,2"], ["3,0", "3,1", "3,2"]]);
    assert_eq!(piece.rows.iter().map(|r| r.height).collect::<Vec<_>>(), [42.0, 43.0]);
    assert_eq!(piece.columns, t.columns);
    assert_eq!((piece.header_rows, piece.footer_rows, piece.header_columns), (0, 0, 1));
    assert_eq!((t.header_rows, t.header_columns), (1, 1));
}

#[test]
fn extracted_header_and_footer_rows_stay_header_and_footer() {
    let mut t = filled(4, 2);
    t.header_rows = 2;
    t.footer_rows = 1;
    let mut a = t.clone();
    let piece = a.extract_rows(1, 1).expect("вынос");
    // Таблица из одной строки — строка тела: хотя бы одна строка тела всегда есть (замер Keynote 02.12).
    assert_eq!((piece.header_rows, a.header_rows), (0, 1));
    let mut two = t.clone();
    let piece = two.extract_rows(0, 2).expect("вынос");
    assert_eq!((piece.header_rows, two.header_rows), (1, 0));
    let mut b = t.clone();
    let piece = b.extract_rows(3, 1).expect("вынос");
    assert_eq!((piece.footer_rows, b.footer_rows), (0, 0));
}

#[test]
fn extracted_columns_leave_whole_with_width() {
    let mut t = filled(2, 4);
    t.header_rows = 1;
    let piece = t.extract_columns(1, 2).expect("вынос");
    assert_eq!(grid(&t), [["0,0", "0,3"], ["1,0", "1,3"]]);
    assert_eq!(t.columns, [100.0, 103.0]);
    assert_eq!(grid(&piece), [["0,1", "0,2"], ["1,1", "1,2"]]);
    assert_eq!(piece.columns, [101.0, 102.0]);
    assert_eq!(piece.header_rows, 1);
}

#[test]
fn extracted_formulas_follow_inside_and_break_across_tables() {
    let mut t = filled(4, 2);
    t.rows[2].cells[1] = TableCell::like_keynote("=A3*2");
    t.rows[3].cells[1] = TableCell::like_keynote("=A1");
    t.rows[0].cells[1] = TableCell::like_keynote("=A3");
    let piece = t.extract_rows(2, 2).expect("вынос");
    assert_eq!(grid(&piece).iter().map(|r| r[1].clone()).collect::<Vec<_>>(), ["=A1*2", "=#REF!"]);
    assert_eq!(grid(&t)[0][1], "=#REF!");
}

#[test]
fn cannot_extract_all_none_outside_or_cutting_a_merged_cell() {
    let t = filled(4, 2);
    assert!(t.clone().extract_rows(0, 4).is_none());
    assert!(t.clone().extract_rows(1, 0).is_none());
    assert!(t.clone().extract_rows(3, 2).is_none());
    assert!(t.clone().extract_columns(0, 2).is_none());
    let mut merged = t.clone();
    merged.merge_cells(1, 0, 2, 0);
    let before = merged.clone();
    assert!(merged.extract_rows(2, 1).is_none());
    assert_eq!(merged, before, "нельзя — таблица та же");
    assert!(merged.extract_rows(1, 2).is_some());
}

#[test]
fn rows_dropped_on_another_table_go_into_it_and_it_grows_to_their_width() {
    let mut target = filled(2, 2);
    let piece = filled(4, 3).extract_rows(1, 1).expect("вынос");
    let shifts = target.insert_lines_from(true, &piece, 1).expect("вставка");
    assert_eq!(grid(&target), [["0,0", "0,1", ""], ["1,0", "1,1", "1,2"], ["1,0", "1,1", ""]]);
    assert_eq!(target.rows.iter().map(|r| r.height).collect::<Vec<_>>(), [40.0, 41.0, 41.0]);
    assert_eq!(target.columns, [100.0, 101.0, 102.0]);
    assert_eq!(shifts, [mk_model::RefShift::InsertColumn { at: 2 }, mk_model::RefShift::InsertRow { at: 1 }]);
    // Узкая строка в широкую таблицу — справа пустые ячейки.
    let mut wide = filled(1, 3);
    wide.insert_lines_from(true, &filled(3, 2).extract_rows(2, 1).unwrap(), 1).unwrap();
    assert_eq!(grid(&wide), [["0,0", "0,1", "0,2"], ["2,0", "2,1", ""]]);
}

#[test]
fn columns_dropped_on_another_table_keep_width_and_it_grows_down() {
    let mut target = filled(2, 2);
    let piece = filled(3, 2).extract_columns(1, 1).expect("вынос");
    target.insert_lines_from(false, &piece, 0).expect("вставка");
    assert_eq!(grid(&target), [["0,1", "0,0", "0,1"], ["1,1", "1,0", "1,1"], ["2,1", "", ""]]);
    assert_eq!(target.columns, [101.0, 100.0, 101.0]);
    assert_eq!(target.rows.iter().map(|r| r.height).collect::<Vec<_>>(), [40.0, 41.0, 42.0]);
}

#[test]
fn dropped_formulas_follow_and_target_formulas_shift() {
    let mut src = filled(3, 2);
    src.rows[1].cells[1] = TableCell::like_keynote("=A2*2");
    let piece = src.extract_rows(1, 1).unwrap();
    let mut target = filled(3, 2);
    target.rows[0].cells[1] = TableCell::like_keynote("=A3");
    target.insert_lines_from(true, &piece, 2).unwrap();
    assert_eq!(grid(&target)[2][1], "=A3*2");
    assert_eq!(grid(&target)[0][1], "=A4");
}

#[test]
fn cannot_drop_into_a_merged_cell_or_past_the_table() {
    let piece = filled(3, 2).extract_rows(1, 1).unwrap();
    let mut merged = filled(3, 2);
    merged.merge_cells(0, 0, 1, 0);
    let before = merged.clone();
    assert!(merged.insert_lines_from(true, &piece, 1).is_none());
    assert!(merged.insert_lines_from(true, &piece, 4).is_none());
    assert_eq!(merged, before);
    assert!(merged.insert_lines_from(true, &piece, 2).is_some());
}

#[test]
fn extracting_header_with_body_and_body_with_footer_keeps_counts_right_in_both_parts() {
    let mut t = filled(6, 2);
    t.header_rows = 2;
    t.footer_rows = 2;
    let mut a = t.clone();
    let head = a.extract_rows(1, 2).unwrap();
    assert_eq!((head.header_rows, head.footer_rows, a.header_rows, a.footer_rows), (1, 0, 1, 2));
    let mut b = t.clone();
    let foot = b.extract_rows(3, 2).unwrap();
    assert_eq!((foot.header_rows, foot.footer_rows, b.header_rows, b.footer_rows), (0, 1, 2, 1));
}
