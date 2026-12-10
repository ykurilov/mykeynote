//! Ссылки «Имя::B2» из других таблиц слайда едут за ячейками, когда в той таблице
//! вставили или удалили строку: одной командой вместе с правкой таблицы, один шаг отмены.
use mk_core::*;
use mk_model::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn user() -> ExecOptions {
    ExecOptions::new(Origin::User)
}

fn table(rows: &[&[&str]], title: Option<&str>) -> SlideObject {
    let t = TableObject::new(vec![100.0; rows[0].len()], rows.iter().map(|r| TableRow { height: 40.0, cells: r.iter().map(|s| TableCell::new(s)).collect() }).collect());
    let mut o = SlideObject::new(Frame::new(0.0, 0.0, 200.0, 120.0), ObjectContent::Table(t));
    o.title = title.map(ObjectTitle::new);
    o
}

fn formula(s: &Session, slide: &SlideId, id: &ObjectId) -> String {
    let o = s.presentation().slide(slide).unwrap().objects.iter().find(|o| &o.id == id).unwrap();
    let ObjectContent::Table(t) = &o.content else { panic!() };
    t.rows[0].cells[0].raw_text()
}

#[test]
fn row_inserted_in_a_table_moves_references_from_another_table_in_one_undo_step() {
    let mut s = Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() });
    let slide = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap().result.created_slides[0].clone();
    let (sum, prices) = (table(&[&["=Цены::A2*2"]], None), table(&[&["1"], &["2"]], Some("Цены")));
    let (sum_id, prices_id) = (sum.id.clone(), prices.id.clone());
    s.execute(Command::InsertObjects { slide: slide.clone(), objects: vec![sum, prices.clone()], index: None }, &user()).unwrap();

    let mut grown = prices.clone();
    let ObjectContent::Table(t) = &mut grown.content else { panic!() };
    t.insert_row(0);
    let shift = Command::ShiftTableReferences { slide: slide.clone(), table: prices_id, shifts: vec![RefShift::InsertRow { at: 0 }] };
    let batch = Command::Batch { label: "Добавить строку".into(), commands: vec![Command::UpdateObjects { slide: slide.clone(), objects: vec![grown] }, shift] };
    s.execute(batch, &user()).unwrap();
    assert_eq!(formula(&s, &slide, &sum_id), "=Цены::A3*2");

    s.undo();
    assert_eq!(formula(&s, &slide, &sum_id), "=Цены::A2*2", "отмена возвращает и таблицу, и ссылку");
}

#[test]
fn renamed_table_renames_references_from_another_table_in_one_undo_step() {
    let mut s = Session::new(Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() });
    let slide = s.execute(Command::InsertSlide { index: None, layout: layout_ids::BLANK.into() }, &user()).unwrap().result.created_slides[0].clone();
    let (sum, prices) = (table(&[&["=Цены::A2*2"]], None), table(&[&["1"], &["2"]], Some("Цены")));
    let sum_id = sum.id.clone();
    s.execute(Command::InsertObjects { slide: slide.clone(), objects: vec![sum, prices.clone()], index: None }, &user()).unwrap();

    let mut renamed = prices.clone();
    renamed.title = Some(ObjectTitle::new("Прайс"));
    s.execute(Command::UpdateObjects { slide: slide.clone(), objects: vec![renamed] }, &user()).unwrap();
    assert_eq!(formula(&s, &slide, &sum_id), "=Прайс::A2*2");

    s.undo();
    assert_eq!(formula(&s, &slide, &sum_id), "=Цены::A2*2", "отмена возвращает и заголовок, и ссылку");
}
