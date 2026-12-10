//! «Файл › Дополнения › Изменить тип файла»: один файл или пакет — свойство
//! файла, как пароль: со следующего сохранения, без шага отмены.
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
fn package_takes_effect_on_save_and_reopens_as_package() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Доклад.mykey");
    let ws = Workspace::new();
    let doc = saved_doc(&ws, &path);
    assert!(!ws.summary(&doc).unwrap().package, "новый файл — один файл");
    let events = collect_events(&ws);

    ws.set_file_kind(&doc, FileKind::Package, Origin::User).unwrap();
    let s = ws.summary(&doc).unwrap();
    assert!(s.package && s.dirty, "пакет — со следующего сохранения, документ изменён");
    assert!(!s.history.can_undo, "в историю отмены не входит");
    assert!(path.is_file(), "до сохранения файл прежний");
    assert!(events.lock().unwrap().iter().any(|e| matches!(e, WorkspaceEvent::DocumentFileKindChanged { doc: d, package: true, dirty: true } if *d == doc)));

    ws.save(&doc, None, Origin::User).unwrap();
    assert!(path.is_dir(), "сохранён пакетом");
    assert!(!ws.summary(&doc).unwrap().dirty);
    ws.close(&doc).unwrap();

    let ws = Workspace::new();
    let doc = ws.open_file(&path, Origin::User).unwrap();
    let s = ws.summary(&doc).unwrap();
    assert!(s.package && !s.dirty, "пакет открывается пакетом");
    ws.execute(&doc, Command::SetTitle { title: "Б".into() }, &ExecOptions::new(Origin::User)).unwrap();
    ws.save(&doc, None, Origin::User).unwrap();
    assert!(path.is_dir(), "пересохранение оставляет пакет");
}

#[test]
fn choosing_the_saved_kind_again_clears_edited() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let doc = saved_doc(&ws, &dir.path().join("a.mykey"));
    ws.set_file_kind(&doc, FileKind::Package, Origin::User).unwrap();
    ws.set_file_kind(&doc, FileKind::SingleFile, Origin::User).unwrap();
    assert!(!ws.summary(&doc).unwrap().dirty, "тот же тип, что на диске, — не изменён");
    let events = collect_events(&ws);
    ws.set_file_kind(&doc, FileKind::SingleFile, Origin::User).unwrap();
    assert!(events.lock().unwrap().is_empty(), "тот же тип — ни события, ни пометки");
}

#[test]
fn package_turns_back_into_one_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mykey");
    let ws = Workspace::new();
    let doc = saved_doc(&ws, &path);
    ws.set_file_kind(&doc, FileKind::Package, Origin::User).unwrap();
    ws.save(&doc, None, Origin::User).unwrap();
    ws.set_file_kind(&doc, FileKind::SingleFile, Origin::User).unwrap();
    ws.save(&doc, None, Origin::User).unwrap();
    assert!(path.is_file());
    let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["a.mykey"], "ни временных, ни отложенных копий");
}

#[test]
fn package_with_password_saves_and_opens() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mykey");
    let ws = Workspace::new();
    let doc = saved_doc(&ws, &path);
    ws.set_password(&doc, None, Some(("secret", None)), Origin::User).unwrap();
    ws.set_file_kind(&doc, FileKind::Package, Origin::User).unwrap();
    ws.save(&doc, None, Origin::User).unwrap();
    ws.close(&doc).unwrap();
    let ws = Workspace::new();
    assert_eq!(ws.open_file(&path, Origin::User).unwrap_err().code(), "passwordRequired");
    let doc = ws.open_file_with_password(&path, Some("secret"), Origin::User).unwrap();
    let s = ws.summary(&doc).unwrap();
    assert!(s.package && s.protected);
}

#[test]
fn package_draft_is_removed_on_close() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    ws.set_drafts_folder(Some(dir.path().to_path_buf()));
    let doc = ws.create_document(None);
    ws.set_file_kind(&doc, FileKind::Package, Origin::User).unwrap();
    ws.save(&doc, None, Origin::User).unwrap();
    let path = std::path::PathBuf::from(ws.summary(&doc).unwrap().path.unwrap());
    assert!(path.is_dir(), "черновик записан пакетом");
    ws.close(&doc).unwrap();
    assert!(!path.exists(), "черновик-пакет убран при закрытии");
}

#[test]
fn package_is_renamed_and_keeps_versions() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mykey");
    let ws = Workspace::new();
    ws.set_versions_folder(Some(dir.path().join("versions")));
    let doc = saved_doc(&ws, &path);
    ws.set_file_kind(&doc, FileKind::Package, Origin::User).unwrap();
    ws.save(&doc, None, Origin::User).unwrap();
    ws.execute(&doc, Command::SetTitle { title: "Второе".into() }, &ExecOptions::new(Origin::User)).unwrap();
    ws.save(&doc, None, Origin::User).unwrap();
    let versions = ws.versions(&doc).unwrap();
    assert!(versions.len() >= 2, "у пакета есть версии: {versions:?}");
    let older = ws.version_document(&doc, &versions[1].id).unwrap();
    assert_ne!(older.presentation.title, "Второе", "старая версия читается");

    let moved = ws.rename_file(&doc, "b", Origin::User).unwrap();
    assert!(moved.is_dir() && !path.exists(), "пакет переименован целиком");
    assert!(ws.summary(&doc).unwrap().package);
}

#[test]
fn foreign_folder_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("Папка.mykey");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("моё.txt"), "важное").unwrap();
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    ws.set_file_kind(&doc, FileKind::Package, Origin::User).unwrap();
    assert!(ws.save(&doc, Some(folder.clone()), Origin::User).is_err());
    assert_eq!(std::fs::read_to_string(folder.join("моё.txt")).unwrap(), "важное");
}

#[test]
fn package_left_aside_by_a_crash_opens_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.mykey");
    let ws = Workspace::new();
    let doc = saved_doc(&ws, &path);
    ws.set_file_kind(&doc, FileKind::Package, Origin::User).unwrap();
    ws.save(&doc, None, Origin::User).unwrap();
    ws.close(&doc).unwrap();
    std::fs::rename(&path, dir.path().join(".a.mykey.replaced-77-1")).unwrap();
    let ws = Workspace::new();
    let doc = ws.open_file(&path, Origin::User).unwrap();
    assert!(ws.summary(&doc).unwrap().package && path.is_dir());
}
