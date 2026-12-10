//! Временный файл записи с занятым именем (остаток оборванной записи того же
//! процесса) не мешает сохранению: берётся следующее имя.
//! Отдельный файл тестов — свой процесс, счётчик имён начинается с 1.
use mk_model::*;

#[test]
fn taken_temp_names_are_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("Доклад.mykey");
    for n in 1..=20 {
        std::fs::write(dir.path().join(format!(".Доклад.mykey.saving-{}-{n}", std::process::id())), "чужое").unwrap();
    }
    let doc = Document { presentation: mk_themes::new_presentation(mk_themes::default_theme()), media: MediaLibrary::default() };
    mk_format::save_to_path(&doc, &target).expect("сохранение не споткнулось о занятые имена");
    assert!(mk_format::load_from_path(&target).is_ok());
    let left = std::fs::read(dir.path().join(format!(".Доклад.mykey.saving-{}-1", std::process::id()))).unwrap();
    assert_eq!(left, "чужое".as_bytes(), "чужой файл не тронут");
}
