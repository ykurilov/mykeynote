//! Запись, которая висит (диск не отвечает или macOS ждёт ответа на вопрос
//! о доступе): сохранение возвращает понятную ошибку через отведённое время,
//! документ работает, а запись заканчивается сама, когда диск ответит.
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mk_core::*;

/// Писатель, который ждёт разрешения из теста, а потом пишет как обычно.
fn gated_writer(ws: &Workspace) -> mpsc::Sender<()> {
    let (open, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    ws.set_file_writer(move |doc, path, protection, kind| {
        let _ = gate.lock().unwrap().recv();
        mk_format::save_to_path_as(doc, path, protection, kind)
    });
    open
}

fn saved_events(ws: &Workspace) -> Arc<Mutex<Vec<String>>> {
    let saved = Arc::new(Mutex::new(Vec::new()));
    let sink = saved.clone();
    ws.subscribe(move |e| {
        if let WorkspaceEvent::DocumentSaved { path, .. } = e {
            sink.lock().unwrap().push(path.clone());
        }
    });
    saved
}

fn wait_for(limit: Duration, mut ok: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < limit {
        if ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn stuck_save_reports_a_clear_error_and_finishes_by_itself() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("Доклад.mykey");
    let ws = Workspace::new();
    ws.set_save_timeout(Duration::from_millis(300));
    let doc = ws.create_document(None);
    ws.execute(&doc, Command::SetTitle { title: "До записи".into() }, &ExecOptions::new(Origin::User)).unwrap();
    let saved = saved_events(&ws);
    let open = gated_writer(&ws);

    let started = Instant::now();
    let err = ws.save(&doc, Some(target.clone()), Origin::Agent).expect_err("запись висит");
    assert!(started.elapsed() < Duration::from_secs(3), "ошибка пришла через отведённое время");
    assert_eq!(err.code(), "saveStalled", "{err}");
    assert!(err.to_string().contains("разрешения"), "ошибка подсказывает про вопрос macOS: {err}");

    // Пока запись висит: документ отвечает и правится, второе сохранение и
    // перенос файла получают понятный отказ, а не встают в очередь.
    assert!(ws.summary(&doc).unwrap().dirty);
    ws.execute(&doc, Command::SetTitle { title: "Во время записи".into() }, &ExecOptions::new(Origin::User)).unwrap();
    let again = ws.save(&doc, Some(target.clone()), Origin::Agent).expect_err("первая запись ещё идёт");
    assert_eq!(again.code(), "saveInProgress", "{again}");

    // Диск ответил: запись закончилась, путь документа обновлён, событие пришло.
    open.send(()).unwrap();
    assert!(wait_for(Duration::from_secs(20), || !saved.lock().unwrap().is_empty()), "сохранение закончилось само");
    assert!(ws.wait_file_idle(&doc, Duration::from_secs(20)), "файл освободился после записи");
    let summary = ws.summary(&doc).unwrap();
    assert_eq!(summary.path.as_deref().map(std::path::Path::new).and_then(|p| p.file_name()).and_then(|n| n.to_str()), Some("Доклад.mykey"));
    // В файле — состояние на момент нажатия «Сохранить»; правка во время
    // записи в него не попала, поэтому документ остаётся изменённым.
    assert!(summary.dirty, "правка во время записи не потеряна как «сохранённая»");
    let on_disk = mk_format::load_from_path(&target).unwrap();
    assert_eq!(on_disk.presentation.title, "До записи");

    // Отмена правки возвращает документ к записанному — снова «сохранено».
    ws.undo(&doc, Origin::User).unwrap();
    assert!(!ws.summary(&doc).unwrap().dirty);

    // И следующая запись проходит обычным порядком. Короткий срок нужен был
    // только висящей записи: под нагрузкой настоящая запись дольше 300 мс.
    ws.set_save_timeout(Duration::from_secs(30));
    open.send(()).unwrap();
    ws.save(&doc, None, Origin::Agent).expect("новая запись");
}

#[test]
fn move_waits_for_no_one_while_a_save_hangs() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("Доклад.mykey");
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    ws.save(&doc, Some(target.clone()), Origin::Agent).unwrap();
    ws.set_save_timeout(Duration::from_millis(200));
    let open = gated_writer(&ws);
    assert_eq!(ws.save(&doc, None, Origin::Agent).unwrap_err().code(), "saveStalled");

    let started = Instant::now();
    let err = ws.move_file(&doc, &dir.path().join("Другое"), Origin::Agent).expect_err("файл занят записью");
    assert_eq!(err.code(), "saveInProgress", "{err}");
    assert!(started.elapsed() < Duration::from_secs(1));
    open.send(()).unwrap();
}

#[test]
fn closing_during_a_save_leaves_no_ghost_draft_and_no_late_event() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    ws.set_drafts_folder(Some(dir.path().to_path_buf()));
    let doc = ws.create_document(None);
    let draft = std::path::PathBuf::from(ws.summary(&doc).unwrap().path.expect("черновик лежит файлом"));
    assert!(draft.is_file());
    let saved = saved_events(&ws);
    let open = gated_writer(&ws);

    let (tx, finished) = mpsc::channel();
    ws.start_save(&doc, None, Origin::User, move |r| {
        let _ = tx.send(r.map_err(|e| e.code()));
    });
    ws.close(&doc).unwrap();
    assert!(!draft.exists(), "закрытый черновик удалён сразу");

    open.send(()).unwrap();
    finished.recv_timeout(Duration::from_secs(20)).expect("запись закончилась").expect("запись прошла");
    assert!(!draft.exists(), "запись не вернула удалённый черновик");
    assert!(saved.lock().unwrap().is_empty(), "о закрытом документе событий нет");
    let left: Vec<_> = std::fs::read_dir(dir.path()).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name()).collect();
    assert!(left.is_empty(), "в папке черновиков ничего не осталось: {left:?}");
}

#[test]
fn start_save_returns_at_once_and_reports_by_callback() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("Доклад.mykey");
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    let saved = saved_events(&ws);
    let open = gated_writer(&ws);

    let (tx, finished) = mpsc::channel();
    let started = Instant::now();
    ws.start_save(&doc, Some(target.clone()), Origin::User, move |r| {
        let _ = tx.send(r.map_err(|e| e.code()));
    });
    assert!(started.elapsed() < Duration::from_secs(2), "запуск не ждёт диск: запись заперта, любой возврат — без ожидания");
    assert!(ws.file_busy(&doc));

    // Пока запись идёт, перенос через панель заголовка — сразу понятный отказ.
    let (tx2, refused) = mpsc::channel();
    ws.start_place_file(&doc, &dir.path().join("Другое"), Origin::User, move |r| {
        let _ = tx2.send(r.map_err(|e| e.code()));
    });
    assert_eq!(refused.recv_timeout(Duration::from_secs(1)).unwrap(), Err("saveInProgress"));

    open.send(()).unwrap();
    let path = finished.recv_timeout(Duration::from_secs(20)).unwrap().expect("сохранено");
    assert_eq!(path.file_name().and_then(|n| n.to_str()), Some("Доклад.mykey"));
    assert!(ws.wait_file_idle(&doc, Duration::from_secs(20)));
    assert_eq!(saved.lock().unwrap().len(), 1);
    assert!(!ws.summary(&doc).unwrap().dirty);
}
