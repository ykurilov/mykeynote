//! Запись на диск, которая не отвечает, не замораживает документ.
//!
//! Так завис MyKeynote 28.11: агент сохранял на внешний диск, macOS спросила
//! разрешение на доступ к нему, и `open()` ждал ответа, держа замок документа.
//! Окна и другие подключения ждали тот же замок. Здесь вместо вопроса macOS —
//! именованный канал (FIFO) без читателя: `open()` на запись в него тоже не
//! возвращается, пока канал не откроют на чтение.
use std::path::Path;
use std::sync::mpsc;

use std::time::Duration;

use mk_core::*;

fn mkfifo(path: &Path) {
    let ok = std::process::Command::new("mkfifo").arg(path).status().expect("mkfifo").success();
    assert!(ok, "mkfifo {}", path.display());
}

/// Выполнить `f` в своём потоке и дождаться не дольше `limit`.
fn within<T: Send + 'static>(limit: Duration, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(limit).ok()
}

#[test]
fn document_answers_while_a_save_is_stuck_in_open() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("Доклад.mykey");
    // Писатель сначала открывает канал без читателя: open() стоит в ядре так
    // же, как при неотвеченном вопросе macOS о доступе к диску.
    let pipe = dir.path().join("вопрос-macos");
    mkfifo(&pipe);
    let ws = Workspace::new();
    let stuck_pipe = pipe.clone();
    ws.set_file_writer(move |doc, path, protection, kind| {
        drop(std::fs::OpenOptions::new().write(true).open(&stuck_pipe));
        mk_format::save_to_path_as(doc, path, protection, kind)
    });
    ws.set_save_timeout(Duration::from_secs(30));
    let doc = ws.create_document(None);
    let saving = {
        let (ws, doc, target) = (ws.clone(), doc.clone(), target.clone());
        std::thread::spawn(move || ws.save(&doc, Some(target), Origin::Agent))
    };
    std::thread::sleep(Duration::from_millis(300));
    assert!(ws.file_busy(&doc), "запись стоит в open()");

    let (ws2, doc2) = (ws.clone(), doc.clone());
    let answered = within(Duration::from_secs(2), move || {
        let summary = ws2.summary(&doc2).map(|s| s.slide_count);
        let listed = ws2.documents().len();
        (summary, listed)
    });
    let (summary, listed) = answered.expect("сводка и список документов ответили, пока запись висит");
    assert!(summary.is_ok());
    assert_eq!(listed, 1);

    let (ws3, doc3) = (ws.clone(), doc.clone());
    let edited = within(Duration::from_secs(2), move || ws3.execute(&doc3, Command::SetTitle { title: "Новое".into() }, &ExecOptions::new(Origin::User)).is_ok());
    assert_eq!(edited, Some(true), "правка проходит, пока запись висит");

    // «Ответили на вопрос»: читатель открыл канал — запись доделывается.
    drop(std::fs::File::open(&pipe).unwrap());
    let finished = within(Duration::from_secs(20), move || saving.join().unwrap());
    let saved = finished.expect("сохранение вернулось");
    assert!(saved.is_ok(), "{saved:?}");
    assert!(target.is_file());
}

#[test]
fn saving_into_a_named_pipe_is_refused_without_hanging() {
    let dir = tempfile::tempdir().unwrap();
    let pipe = dir.path().join("канал.mykey");
    mkfifo(&pipe);
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let result = {
        let (ws, doc, pipe) = (ws.clone(), doc.clone(), pipe.clone());
        within(Duration::from_secs(5), move || ws.save(&doc, Some(pipe), Origin::Agent).map_err(|e| (e.code(), e.to_string())))
    };
    let err = result.expect("ответ без зависания").expect_err("в канал не сохраняем");
    assert_eq!(err.0, "invalid", "{}", err.1);
    assert!(err.1.contains("не обычный файл"), "{}", err.1);
    let meta = std::fs::symlink_metadata(&pipe).unwrap();
    assert!(!meta.is_file(), "канал остался каналом");
}

#[test]
fn saving_into_a_folder_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("папка.mykey");
    std::fs::create_dir(&folder).unwrap();
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let err = ws.save(&doc, Some(folder.clone()), Origin::Agent).expect_err("в папку не сохраняем");
    assert_eq!(err.code(), "invalid", "{err}");
    assert!(folder.is_dir());
}
