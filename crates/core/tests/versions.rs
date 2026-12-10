//! Версии файла, как «Файл › Вернуть к версии» у Keynote: каждое сохранение и
//! каждое открытие оставляют версию файла; к любой можно вернуться, и нынешнее
//! состояние при этом тоже становится версией — ничего не теряется.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mk_core::*;
use mk_model::Fill;

fn workspace(versions: &Path) -> Arc<Workspace> {
    let ws = Workspace::new();
    ws.set_versions_folder(Some(versions.to_path_buf()));
    ws
}

fn set_title(ws: &Workspace, doc: &DocId, title: &str) {
    ws.execute(doc, Command::SetTitle { title: title.into() }, &ExecOptions::new(Origin::User)).unwrap();
}

fn title(ws: &Workspace, doc: &DocId) -> String {
    ws.read(doc, |s| s.presentation().title.clone()).unwrap()
}

/// Сохранённый документ «План» в `dir`.
fn saved(ws: &Workspace, dir: &Path, name: &str) -> (DocId, PathBuf) {
    let doc = ws.create_document(None);
    set_title(ws, &doc, name);
    let path = ws.save(&doc, Some(dir.join(format!("{name}.mykey"))), Origin::User).unwrap();
    (doc, path)
}

#[test]
fn every_save_with_changes_leaves_a_version_newest_first() {
    let (dir, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ws = workspace(store.path());
    let (doc, _) = saved(&ws, dir.path(), "План");
    assert_eq!(ws.versions(&doc).unwrap().len(), 1, "первое сохранение — первая версия");
    ws.save(&doc, None, Origin::User).unwrap();
    assert_eq!(ws.versions(&doc).unwrap().len(), 1, "то же содержимое — новой версии нет");
    set_title(&ws, &doc, "План 2");
    ws.save(&doc, None, Origin::User).unwrap();
    let versions = ws.versions(&doc).unwrap();
    assert_eq!(versions.len(), 2);
    assert!(versions[0].saved_at >= versions[1].saved_at, "новые первыми");
    assert_eq!(ws.version_document(&doc, &versions[1].id).unwrap().presentation.title, "План");
    assert_eq!(ws.version_document(&doc, &versions[0].id).unwrap().presentation.title, "План 2");
}

#[test]
fn opening_a_file_keeps_it_as_last_opened_version() {
    let (dir, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let path = {
        let ws = Workspace::new();
        let (doc, path) = saved(&ws, dir.path(), "Отчёт");
        ws.close(&doc).unwrap();
        path
    };
    let ws = workspace(store.path());
    let doc = ws.open_file(&path, Origin::User).unwrap();
    let versions = ws.versions(&doc).unwrap();
    assert_eq!(versions.len(), 1, "открытый файл — версия «Последнее открытое»");
    assert_eq!(ws.version_document(&doc, &versions[0].id).unwrap().presentation.title, "Отчёт");
}

#[test]
fn restoring_a_version_brings_it_back_into_the_file_and_keeps_the_current_state() {
    let (dir, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ws = workspace(store.path());
    let (doc, path) = saved(&ws, dir.path(), "Первая");
    let first = ws.versions(&doc).unwrap()[0].id.clone();
    set_title(&ws, &doc, "Вторая");
    ws.save(&doc, None, Origin::User).unwrap();
    set_title(&ws, &doc, "Несохранённая");

    ws.restore_version(&doc, &first, Origin::User).unwrap();
    assert_eq!(title(&ws, &doc), "Первая");
    assert!(ws.wait_file_idle(&doc, std::time::Duration::from_secs(5)));
    let on_disk = Workspace::new();
    let file = on_disk.open_file(&path, Origin::User).unwrap();
    assert_eq!(title(&on_disk, &file), "Первая", "версия легла в файл");
    assert!(!ws.summary(&doc).unwrap().dirty, "файл и документ совпадают");

    let titles: Vec<String> = ws.versions(&doc).unwrap().iter().map(|v| ws.version_document(&doc, &v.id).unwrap().presentation.title).collect();
    assert!(titles.contains(&"Несохранённая".to_string()), "несохранённые правки остались версией: {titles:?}");
    assert!(titles.contains(&"Вторая".to_string()));

    ws.undo(&doc, Origin::User).unwrap();
    assert_eq!(title(&ws, &doc), "Несохранённая", "возврат к версии отменяется, как правка");
}

#[test]
fn restoring_brings_back_pictures_the_current_state_no_longer_has() {
    let (dir, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ws = workspace(store.path());
    let (doc, path) = saved(&ws, dir.path(), "С картинкой");
    let png = {
        let mut out = Vec::new();
        image::DynamicImage::new_rgba8(2, 2).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
        out
    };
    let media = ws.add_media(&doc, png).unwrap();
    let slide = ws.read(&doc, |s| s.presentation().slides[0].id.clone()).unwrap();
    let background = |fill: Option<Fill>| Command::SetSlideBackground { slide: slide.clone(), background: fill };
    let picture = Fill::Image { media: media.id.clone(), fit: Default::default(), scale: None, tint: None };
    ws.execute(&doc, background(Some(picture)), &ExecOptions::new(Origin::User)).unwrap();
    ws.save(&doc, None, Origin::User).unwrap();
    let with_picture = ws.versions(&doc).unwrap()[0].id.clone();
    ws.execute(&doc, background(None), &ExecOptions::new(Origin::User)).unwrap();
    ws.save(&doc, None, Origin::User).unwrap();
    ws.close(&doc).unwrap();

    // Файл без картинки открыт заново: в нём её уже нет, а в версии — есть.
    let doc = ws.open_file(&path, Origin::User).unwrap();
    assert!(!ws.read(&doc, |s| s.document().media.contains(&media.id)).unwrap());
    ws.restore_version(&doc, &with_picture, Origin::User).unwrap();
    assert!(ws.read(&doc, |s| s.document().media.contains(&media.id)).unwrap());
}

#[test]
fn versions_follow_the_file_when_it_is_renamed() {
    let (dir, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ws = workspace(store.path());
    let (doc, _) = saved(&ws, dir.path(), "Черновой план");
    ws.rename_file(&doc, "Итоговый план", Origin::User).unwrap();
    assert_eq!(ws.versions(&doc).unwrap().len(), 1, "переименование версии не теряет");
}

#[test]
fn drafts_and_unsaved_documents_have_no_versions() {
    let (drafts, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ws = workspace(store.path());
    ws.set_drafts_folder(Some(drafts.path().to_path_buf()));
    let draft = ws.create_document(None);
    assert!(ws.versions(&draft).unwrap().is_empty());
    let unknown = ws.version_document(&draft, "нет-такой");
    assert!(unknown.is_err());
}

#[test]
fn without_a_versions_folder_nothing_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let (doc, _) = saved(&ws, dir.path(), "План");
    assert!(ws.versions(&doc).unwrap().is_empty());
}

#[test]
fn version_preview_is_a_hidden_read_only_document() {
    let (dir, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ws = workspace(store.path());
    let (doc, _) = saved(&ws, dir.path(), "Первая");
    let first = ws.versions(&doc).unwrap()[0].id.clone();
    set_title(&ws, &doc, "Вторая");

    let preview = ws.open_version_preview(&doc, &first).unwrap();
    assert_eq!(title(&ws, &preview), "Первая", "в предпросмотре — содержимое версии");
    let summary = ws.summary(&preview).unwrap();
    assert!(summary.preview && summary.path.is_none() && !summary.draft);
    assert!(!ws.documents().iter().any(|d| d.id == preview), "в списке документов предпросмотра нет");
    let edit = ws.execute(&preview, Command::SetTitle { title: "Правка".into() }, &ExecOptions::new(Origin::Agent));
    assert!(edit.is_err(), "версию в окне версий не правят");
    ws.close(&preview).unwrap();
    assert_eq!(title(&ws, &doc), "Вторая", "сам документ не тронут");
}

#[test]
fn version_preview_is_never_written_moved_or_protected() {
    let (dir, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ws = workspace(store.path());
    let (doc, _) = saved(&ws, dir.path(), "План");
    let first = ws.versions(&doc).unwrap()[0].id.clone();
    let preview = ws.open_version_preview(&doc, &first).unwrap();
    let read_only = |r: Result<(), CoreError>| matches!(r, Err(CoreError::Invalid(m)) if m == "версия открыта только для просмотра");

    let target = dir.path().join("Копия.mykey");
    assert!(read_only(ws.save(&preview, Some(target.clone()), Origin::Agent).map(drop)), "сохранить версию в файл нельзя");
    let (tx, rx) = std::sync::mpsc::channel();
    ws.start_save(&preview, Some(target.clone()), Origin::Agent, move |r| tx.send(r.map(drop)).unwrap());
    assert!(read_only(rx.recv().unwrap()), "и в фоне тоже");
    assert!(read_only(ws.place_file(&preview, &target, Origin::Agent).map(drop)));
    assert!(!target.exists(), "файла не появилось");
    assert!(read_only(ws.move_file(&preview, &dir.path().join("Туда"), Origin::Agent).map(drop)), "переносить нечего и нельзя");
    assert!(read_only(ws.set_password(&preview, None, Some(("секрет", None)), Origin::Agent)), "пароль версии не ставят");
    assert!(!ws.summary(&preview).unwrap().protected);
    assert!(read_only(ws.add_media(&preview, vec![1, 2, 3]).map(drop)));
}

#[test]
fn closing_the_document_closes_its_version_previews() {
    let (dir, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let ws = workspace(store.path());
    let (doc, _) = saved(&ws, dir.path(), "План");
    let (other, _) = saved(&ws, dir.path(), "Отчёт");
    let first = ws.versions(&doc).unwrap()[0].id.clone();
    let preview = ws.open_version_preview(&doc, &first).unwrap();
    let other_preview = ws.open_version_preview(&other, &ws.versions(&other).unwrap()[0].id).unwrap();

    ws.close(&doc).unwrap();
    assert!(matches!(ws.summary(&preview), Err(CoreError::DocumentNotFound(_))), "версия закрылась вместе с документом");
    assert!(ws.summary(&other_preview).is_ok(), "версии других документов открыты");
}
