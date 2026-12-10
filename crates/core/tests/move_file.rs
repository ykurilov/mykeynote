//! Переименование и перенос файла открытого документа (панель заголовка окна
//! и агент): файл переезжает на диске, документ продолжает работать с новым путём.
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use mk_core::*;

fn saved_doc(ws: &Workspace, dir: &Path, name: &str) -> (DocId, PathBuf) {
    let doc = ws.create_document(None);
    let path = ws.save(&doc, Some(dir.join(name)), Origin::User).unwrap();
    (doc, path)
}

fn events(ws: &Workspace) -> Arc<Mutex<Vec<WorkspaceEvent>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    ws.subscribe(move |e| sink.lock().unwrap().push(e.clone()));
    events
}

#[test]
fn rename_moves_file_and_updates_path() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let (doc, old) = saved_doc(&ws, dir.path(), "Старое.mykey");
    let log = events(&ws);
    let new = ws.rename_file(&doc, "Новое имя", Origin::User).unwrap();
    assert_eq!(new.file_name().unwrap(), "Новое имя.mykey");
    assert_eq!(new.parent().unwrap(), old.parent().unwrap());
    assert!(!old.exists());
    assert!(new.exists());
    assert_eq!(ws.summary(&doc).unwrap().path.as_deref(), Some(new.to_string_lossy().as_ref()));
    let moved = log.lock().unwrap().iter().any(|e| matches!(e, WorkspaceEvent::DocumentMoved { doc: d, path, origin: Origin::User } if *d == doc && *path == new.to_string_lossy()));
    assert!(moved, "событие DocumentMoved");
    // Дальше документ сохраняется уже в новый файл.
    ws.execute(&doc, Command::SetTitle { title: "x".into() }, &ExecOptions::new(Origin::User)).unwrap();
    assert_eq!(ws.save(&doc, None, Origin::User).unwrap(), new);
    assert!(!old.exists());
}

#[test]
fn move_to_another_folder_keeps_unsaved_changes() {
    let dir = tempfile::tempdir().unwrap();
    let other = dir.path().join("Другая папка");
    std::fs::create_dir(&other).unwrap();
    let ws = Workspace::new();
    let (doc, old) = saved_doc(&ws, dir.path(), "Доклад.mykey");
    ws.execute(&doc, Command::SetTitle { title: "правка".into() }, &ExecOptions::new(Origin::User)).unwrap();
    let new = ws.move_file(&doc, &other.join("Доклад"), Origin::Agent).unwrap();
    assert_eq!(new, other.canonicalize().unwrap().join("Доклад.mykey"));
    assert!(!old.exists() && new.exists());
    let s = ws.summary(&doc).unwrap();
    assert!(s.dirty, "перенос не сохраняет правки и не снимает «Изменено»");
    assert!(ws.read(&doc, |s| s.history().can_undo).unwrap(), "история отмены цела");
}

#[test]
fn taken_name_is_refused_and_nothing_changes() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let (doc, old) = saved_doc(&ws, dir.path(), "А.mykey");
    std::fs::write(dir.path().join("Б.mykey"), b"chuzhoy").unwrap();
    let err = ws.rename_file(&doc, "Б", Origin::User).unwrap_err();
    assert_eq!(err.code(), "fileExists");
    assert!(old.exists());
    assert_eq!(std::fs::read(dir.path().join("Б.mykey")).unwrap(), b"chuzhoy");
    assert_eq!(ws.summary(&doc).unwrap().path.as_deref(), Some(old.to_string_lossy().as_ref()));
}

#[test]
fn same_name_is_a_no_op_and_case_change_renames() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let (doc, old) = saved_doc(&ws, dir.path(), "doklad.mykey");
    assert_eq!(ws.rename_file(&doc, "doklad", Origin::User).unwrap(), old);
    let new = ws.rename_file(&doc, "Doklad", Origin::User).unwrap();
    assert_eq!(new.file_name().unwrap(), "Doklad.mykey");
    let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(names, vec![std::ffi::OsString::from("Doklad.mykey")]);
}

#[test]
fn bad_names_and_unsaved_documents_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let (doc, _) = saved_doc(&ws, dir.path(), "А.mykey");
    for bad in ["", "  ", "a/b", ".", "..", ".скрытый"] {
        assert_eq!(ws.rename_file(&doc, bad, Origin::User).unwrap_err().code(), "invalid", "имя {bad:?}");
    }
    let fresh = ws.create_document(None);
    assert_eq!(ws.rename_file(&fresh, "Б", Origin::User).unwrap_err().code(), "noPath");
    assert_eq!(ws.move_file(&fresh, &dir.path().join("Б.mykey"), Origin::User).unwrap_err().code(), "noPath");
}

#[test]
fn missing_folder_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let (doc, old) = saved_doc(&ws, dir.path(), "А.mykey");
    let err = ws.move_file(&doc, &dir.path().join("нет такой").join("А.mykey"), Origin::User).unwrap_err();
    assert_eq!(err.code(), "io");
    assert!(old.exists());
}

#[test]
fn title_panel_saves_a_new_document_where_it_was_placed() {
    // У нового документа системная панель «Имя / Где» вызывает перенос
    // (moveToURL), а не сохранение: файла ещё нет — его нужно создать.
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    ws.execute(&doc, Command::SetTitle { title: "правка".into() }, &ExecOptions::new(Origin::User)).unwrap();
    let path = ws.place_file(&doc, &dir.path().join("Проба N"), Origin::User).unwrap();
    assert_eq!(path, dir.path().canonicalize().unwrap().join("Проба N.mykey"));
    assert!(path.exists());
    let s = ws.summary(&doc).unwrap();
    assert_eq!(s.path.as_deref(), Some(path.to_string_lossy().as_ref()));
    assert!(!s.dirty, "документ сохранён — «Изменено» снято");
    // Занятое имя: новый документ не затирает чужой файл.
    let other = ws.create_document(None);
    assert!(matches!(ws.place_file(&other, &path, Origin::User), Err(CoreError::FileExists(_))));
    assert!(ws.summary(&other).unwrap().path.is_none());
    // У сохранённого документа это обычный перенос.
    let moved = ws.place_file(&doc, &dir.path().join("Проба N2"), Origin::User).unwrap();
    assert!(moved.exists() && !path.exists());
}

#[test]
fn new_document_gets_first_free_untitled_name_like_keynote() {
    let dir = tempfile::tempdir().unwrap();
    let base = "Без названия";
    assert_eq!(untitled_name(base, dir.path(), &[]), "Без названия");
    std::fs::write(dir.path().join("Без названия.mykey"), b"").unwrap();
    std::fs::write(dir.path().join("Без названия 2.mykey"), b"").unwrap();
    // Папка или файл другого типа с тем же именем не мешают: файл будет «.mykey».
    std::fs::create_dir(dir.path().join("Без названия 3")).unwrap();
    assert_eq!(untitled_name(base, dir.path(), &[]), "Без названия 3");
    // Открытые новые документы тоже занимают имя.
    let open = ["Без названия 3".to_string(), "Без названия 4".to_string()];
    assert_eq!(untitled_name(base, dir.path(), &open), "Без названия 5");
}
