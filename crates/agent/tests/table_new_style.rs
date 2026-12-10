//! addTable: новая таблица агента получает стиль таблицы темы, как плитка «Таблица»
//! в Keynote, — с толстой линией под строкой заголовков; `preset` выбирает другой стиль сетки.
use std::sync::Arc;

use serde_json::{json, Value};

use mk_agent::{Console, ToolCall};
use mk_core::Workspace;
use mk_model::{ObjectContent, TableEdge, TableObject, TableStyle};
use mk_render::FontLibrary;

fn console() -> Console {
    let c = Console::new(Workspace::new(), Arc::new(FontLibrary::bundled_only()));
    let out = c.call(&ToolCall::new("new_document", json!({})));
    assert!(!out.is_error, "{}", out.text());
    c
}

fn edit(c: &Console, ops: Value) -> Result<String, String> {
    let out = c.call(&ToolCall::new("edit", json!({ "ops": ops })));
    if out.is_error { Err(out.text()) } else { Ok(out.text()) }
}

fn doc(c: &Console) -> mk_core::DocId {
    c.workspace().documents().last().unwrap().id.clone()
}

fn last_table(c: &Console) -> TableObject {
    c.workspace()
        .read(&doc(c), |s| match &s.presentation().slides.last().unwrap().objects.last().unwrap().content {
            ObjectContent::Table(t) => t.clone(),
            _ => panic!("не таблица"),
        })
        .unwrap()
}

fn theme_styles(c: &Console) -> Vec<TableStyle> {
    c.workspace().read(&doc(c), |s| s.presentation().theme.table_styles.clone()).unwrap()
}

fn width(t: &TableObject, edge: TableEdge) -> f64 {
    t.edge_stroke(&t.layout(), edge).map_or(0.0, |s| s.width)
}

#[test]
fn new_table_takes_the_first_theme_style_with_a_thick_line_under_the_header() {
    let c = console();
    edit(&c, json!([{ "op": "addSlide", "layout": "blank", "ref": "s" }, { "op": "addTable", "slide": "$s", "rows": [["Год", "План"], ["2025", "10"], ["2026", "15"]], "header": 1 }])).unwrap();
    let t = last_table(&c);
    let first = &theme_styles(&c)[0];
    assert_eq!(t.look.as_ref(), Some(&first.look), "оформление частей — из первого стиля темы");
    assert_eq!((t.border.clone(), t.outline.clone()), (first.grid.clone(), first.outline.clone()));
    let under_header = width(&t, TableEdge::Horizontal { row: 1, col: 0 });
    let in_body = width(&t, TableEdge::Horizontal { row: 2, col: 0 });
    assert!(under_header > in_body, "под заголовком линия толще, чем в теле: {under_header} и {in_body}");
}

#[test]
fn preset_picks_another_theme_style_and_out_of_range_is_an_error() {
    let c = console();
    edit(&c, json!([{ "op": "addSlide", "layout": "blank", "ref": "s" }, { "op": "addTable", "slide": "$s", "rows": [["a", "b"], ["1", "2"]], "header": 1, "preset": 3 }])).unwrap();
    assert_eq!(last_table(&c).look.as_ref(), Some(&theme_styles(&c)[2].look));
    let n = theme_styles(&c).len();
    let err = edit(&c, json!([{ "op": "addTable", "slide": 2, "rows": [["a"]], "preset": n + 1 }])).unwrap_err();
    assert!(err.contains("preset"), "{err}");
}
