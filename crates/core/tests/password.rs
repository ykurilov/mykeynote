//! Пароль на документ: свойство файла, а не правка слайдов.
use std::sync::{Arc, Mutex};

use mk_core::*;

fn collect_events(ws: &Workspace) -> Arc<Mutex<Vec<WorkspaceEvent>>> {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    ws.subscribe(move |e| sink.lock().unwrap().push(e.clone()));
    events
}

fn saved_doc(ws: &Workspace, path: &std::path::Path) -> DocId {
    let doc = ws.create_document(None);
    ws.save(&doc, Some(path.to_path_buf()), Origin::User).unwrap();
    doc
}

#[test]
fn setting_password_marks_dirty_without_undo_step() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let doc = saved_doc(&ws, &dir.path().join("a.mykey"));
    let events = collect_events(&ws);
    ws.set_password(&doc, None, Some(("secret", Some("подсказка".into()))), Origin::User).unwrap();

    let s = ws.summary(&doc).unwrap();
    assert!(s.dirty, "пароль помечает документ изменённым");
    assert!(s.protected);
    assert_eq!(s.password_hint.as_deref(), Some("подсказка"));
    assert!(!s.history.can_undo, "в историю отмены не входит");
    assert!(events.lock().unwrap().iter().any(|e| matches!(e, WorkspaceEvent::DocumentProtectionChanged { doc: d, protected: true, dirty: true } if *d == doc)));
    // Отмена правок слайдов не снимает признак «изменено» от пароля.
    ws.execute(&doc, Command::SetTitle { title: "Б".into() }, &ExecOptions::new(Origin::User)).unwrap();
    ws.undo(&doc, Origin::User).unwrap();
    assert!(ws.summary(&doc).unwrap().dirty);
}

#[test]
fn saved_protected_file_needs_password_to_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("b.mykey");
    let ws = Workspace::new();
    let doc = saved_doc(&ws, &path);
    ws.set_password(&doc, None, Some(("secret", Some("кот".into()))), Origin::User).unwrap();
    ws.save(&doc, None, Origin::User).unwrap();
    assert!(!ws.summary(&doc).unwrap().dirty);
    ws.close(&doc).unwrap();

    let ws = Workspace::new();
    let err = ws.open_file(&path, Origin::User).unwrap_err();
    assert_eq!(err.code(), "passwordRequired");
    let err = ws.open_file_with_password(&path, Some("wrong"), Origin::User).unwrap_err();
    assert_eq!(err.code(), "wrongPassword");
    let doc = ws.open_file_with_password(&path, Some("secret"), Origin::User).unwrap();
    let s = ws.summary(&doc).unwrap();
    assert!(s.protected && !s.dirty);
    assert_eq!(s.password_hint.as_deref(), Some("кот"));

    // Пересохранение сохраняет пароль.
    ws.execute(&doc, Command::SetTitle { title: "Новое".into() }, &ExecOptions::new(Origin::User)).unwrap();
    ws.save(&doc, None, Origin::User).unwrap();
    assert!(mk_format::inspect_path(&path).unwrap().encrypted);
}

#[test]
fn change_and_remove_need_current_password() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("c.mykey");
    let ws = Workspace::new();
    let doc = saved_doc(&ws, &path);
    ws.set_password(&doc, None, Some(("one", None)), Origin::User).unwrap();
    let id = ws.protection(&doc).unwrap().unwrap().keychain_id;

    assert_eq!(ws.set_password(&doc, Some("bad"), Some(("two", None)), Origin::User).unwrap_err().code(), "wrongPassword");
    assert_eq!(ws.set_password(&doc, None, None, Origin::User).unwrap_err().code(), "wrongPassword");
    ws.set_password(&doc, Some("one"), Some(("two", None)), Origin::User).unwrap();
    let p = ws.protection(&doc).unwrap().unwrap();
    assert_eq!(p.password(), "two");
    assert_eq!(p.keychain_id, id, "смена пароля сохраняет запись связки ключей");

    ws.set_password(&doc, Some("two"), None, Origin::User).unwrap();
    assert!(!ws.summary(&doc).unwrap().protected);
    ws.save(&doc, None, Origin::User).unwrap();
    assert!(!mk_format::inspect_path(&path).unwrap().encrypted);
    assert!(Workspace::new().open_file(&path, Origin::User).is_ok());
}

#[test]
fn empty_password_is_invalid() {
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    assert!(ws.set_password(&doc, None, Some(("", None)), Origin::User).is_err());
    assert!(!ws.summary(&doc).unwrap().protected);
}
