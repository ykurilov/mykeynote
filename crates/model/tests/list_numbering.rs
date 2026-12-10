//! Номера списков как у Keynote: общие случаи с редактором лежат в
//! app/src/editor/logic/listNumbering.cases.json.
use mk_model::{Bullet, ListCounter};
use serde::Deserialize;

#[derive(Deserialize)]
struct Para {
    level: u8,
    bullet: Bullet,
}

#[derive(Deserialize)]
struct Case {
    name: String,
    paragraphs: Vec<Para>,
    labels: Vec<Option<String>>,
}

#[derive(Deserialize)]
struct Cases {
    cases: Vec<Case>,
}

#[test]
fn list_labels_match_keynote_cases_shared_with_the_editor() {
    let cases: Cases = serde_json::from_str(include_str!("../../../app/src/editor/logic/listNumbering.cases.json")).unwrap();
    assert!(cases.cases.len() >= 8);
    for case in cases.cases {
        let mut counter = ListCounter::default();
        let got: Vec<Option<String>> = case.paragraphs.iter().map(|p| counter.label(&p.bullet, p.level as usize)).collect();
        assert_eq!(got, case.labels, "{}", case.name);
    }
}

#[test]
fn old_numbered_bullet_without_format_reads_as_decimal_with_dot() {
    let b: Bullet = serde_json::from_str(r#"{"type":"numbered","start":1}"#).unwrap();
    let mut counter = ListCounter::default();
    assert_eq!(counter.label(&b, 0).as_deref(), Some("1."));
}
