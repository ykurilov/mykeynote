//! Автозаполнение ячеек (жёлтая точка Keynote): общие случаи с редактором.
use mk_model::{Fill, TableCell, TableObject, TableRow};

fn table(rows: &[Vec<String>]) -> TableObject {
    let ncols = rows[0].len();
    TableObject::new(vec![100.0; ncols], rows.iter().map(|r| TableRow { height: 40.0, cells: r.iter().map(|s| TableCell::like_keynote(s)).collect() }).collect())
}

fn texts(t: &TableObject) -> Vec<Vec<String>> {
    t.rows.iter().map(|r| r.cells.iter().map(|c| c.raw_text()).collect()).collect()
}

#[test]
fn same_cases_as_editor() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../app/src/editor/logic/fixtures/tableAutofillCases.json")).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let rows: Vec<Vec<String>> = serde_json::from_value(case["grid"].clone()).unwrap();
        let from: Vec<usize> = serde_json::from_value(case["from"].clone()).unwrap();
        let mut t = table(&rows);
        t.autofill((from[0], from[1], from[2], from[3]), case["dir"] == "down", case["count"].as_u64().unwrap() as usize);
        let expected: Vec<Vec<String>> = serde_json::from_value(case["expect"].clone()).unwrap();
        assert_eq!(texts(&t), expected, "{}", case["name"]);
    }
}

#[test]
fn look_travels_with_text() {
    let mut t = table(&[vec!["Пункт 1".into()], vec![String::new()]]);
    let red: Fill = serde_json::from_value(serde_json::json!({ "type": "solid", "color": "#ff0000" })).unwrap();
    t.rows[0].cells[0].fill = red.clone();
    assert!(t.autofill((0, 0, 0, 0), true, 1));
    assert_eq!(t.rows[1].cells[0].fill, red);
    assert_eq!(t.rows[1].height, 40.0);
}

#[test]
fn merged_cells_on_the_way_refuse() {
    let mut t = table(&[vec!["1".into(), "2".into()], vec![String::new(), String::new()], vec![String::new(), String::new()]]);
    t.merge_cells(1, 0, 1, 1);
    let before = texts(&t);
    assert!(!t.autofill((0, 0, 0, 1), true, 2));
    assert_eq!(texts(&t), before);
}
