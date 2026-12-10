//! Журнал записи и переноса файлов: время, действие, откуда → куда, итог.
//! Без содержимого документов; размер файла журнала ограничен.
use std::path::Path;

use mk_core::*;

fn log_text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

#[test]
fn saves_and_moves_are_logged_with_paths_and_results() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("Logs/MyKeynote/files.log");
    let ws = Workspace::new();
    let file_log = FileLog::new(log.clone(), 64 * 1024);
    ws.set_file_log(Some(file_log.clone()));
    let doc = ws.create_document(None);
    ws.execute(&doc, Command::SetTitle { title: "СекретноеСодержимое".into() }, &ExecOptions::new(Origin::User)).unwrap();

    let first = dir.path().join("Доклад.mykey");
    ws.save(&doc, Some(first.clone()), Origin::User).unwrap();
    let folder = dir.path().join("Папка");
    std::fs::create_dir(&folder).unwrap();
    let moved = ws.move_file(&doc, &folder.join("Доклад"), Origin::Agent).unwrap();
    std::fs::write(dir.path().join("Занято.mykey"), b"x").unwrap();
    let err = ws.move_file(&doc, &dir.path().join("Занято"), Origin::User).unwrap_err();
    assert_eq!(err.code(), "fileExists");

    file_log.wait_written();
    let text = log_text(&log);
    let lines: Vec<&str> = text.lines().collect();
    let save = lines.iter().find(|l| l.contains("сохранение") && l.contains("готово")).unwrap_or_else(|| panic!("{text}"));
    assert!(save.contains(&first.display().to_string()), "{save}");
    let mv = lines.iter().find(|l| l.contains("перенос") && l.contains("готово")).unwrap_or_else(|| panic!("{text}"));
    assert!(mv.contains(&first.display().to_string()) && mv.contains(&moved.display().to_string()), "откуда и куда: {mv}");
    assert!(lines.iter().any(|l| l.contains("перенос") && l.contains("fileExists")), "отказ тоже в журнале: {text}");
    assert!(lines.iter().all(|l| l.as_bytes().get(4) == Some(&b'-') && l.as_bytes().get(10) == Some(&b' ')), "строки начинаются датой: {text}");
    assert!(text.contains("агент") && text.contains("человек"), "кто начал: {text}");
    assert!(!text.contains("СекретноеСодержимое"), "содержимого документа в журнале нет");
}

#[test]
fn log_size_is_limited() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("files.log");
    let ws = Workspace::new();
    let file_log = FileLog::new(log.clone(), 1000);
    ws.set_file_log(Some(file_log.clone()));
    let doc = ws.create_document(None);
    let target = dir.path().join("Доклад.mykey");
    for _ in 0..40 {
        ws.save(&doc, Some(target.clone()), Origin::User).unwrap();
    }
    file_log.wait_written();
    let size = std::fs::metadata(&log).unwrap().len();
    assert!(size <= 1000 + 400, "журнал не растёт без конца: {size}");
    let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("files.log")).collect();
    assert!(names.len() <= 2, "кроме журнала — одна прежняя часть: {names:?}");
    assert!(log_text(&log).lines().last().unwrap().contains("готово"), "последняя запись — в текущем журнале");
}

#[test]
fn without_a_log_nothing_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let ws = Workspace::new();
    let doc = ws.create_document(None);
    ws.save(&doc, Some(dir.path().join("Доклад.mykey")), Origin::User).unwrap();
    let names: Vec<_> = std::fs::read_dir(dir.path()).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
}

/// Журнал пишет свой поток: ни сохранение, ни его ранняя ошибка не ждут диск
/// журнала. Журнал здесь — канал без читателя: открыть его на запись значит
/// зависнуть навсегда, так что любая запись в вызывающей нити повесила бы тест.
#[cfg(unix)]
#[test]
fn saving_never_waits_for_the_log_disk() {
    use std::sync::mpsc::channel;
    use std::time::Duration;
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("files.log");
    let c = std::ffi::CString::new(log.to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let ws = Workspace::new();
    ws.set_file_log(Some(FileLog::new(log, 1 << 20)));
    let doc = ws.create_document(None);
    let (tx, rx) = channel();
    let target = dir.path().join("Доклад.mykey");
    let caller = std::thread::spawn(move || {
        let (done_tx, done_rx) = channel();
        ws.start_save(&doc, Some(target.clone()), Origin::User, move |r| done_tx.send(r.is_ok()).unwrap());
        let _ = tx.send("вернулся");
        let saved = done_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        // Ранняя ошибка: второе сохранение во время первого или в закрытый документ.
        let (err_tx, err_rx) = channel();
        ws.close(&doc).unwrap();
        ws.start_save(&doc, Some(target), Origin::User, move |r| err_tx.send(r.is_err()).unwrap());
        let failed = err_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        let _ = tx.send(if saved && failed { "готово" } else { "не то" });
    });
    assert_eq!(rx.recv_timeout(Duration::from_secs(10)), Ok("вернулся"), "start_save вернулся, не дожидаясь журнала");
    assert_eq!(rx.recv_timeout(Duration::from_secs(20)), Ok("готово"), "итог и ранняя ошибка пришли, журнал их не задержал");
    drop(caller);
}

#[test]
fn waiting_for_the_log_on_exit_is_limited() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("files.log");
    let file_log = FileLog::new(log.clone(), 1 << 20);
    let ws = Workspace::new();
    ws.set_file_log(Some(file_log.clone()));
    let doc = ws.create_document(None);
    ws.save(&doc, Some(dir.path().join("Доклад.mykey")), Origin::User).unwrap();
    assert!(file_log.wait_written_for(std::time::Duration::from_secs(5)), "обычный диск — успевает");
    assert!(log_text(&log).contains("готово"));
    let started = std::time::Instant::now();
    ws.flush_file_log(std::time::Duration::from_secs(1));
    assert!(started.elapsed() < std::time::Duration::from_secs(2));
}

#[cfg(unix)]
#[test]
fn stuck_log_disk_does_not_hold_the_exit() {
    let dir = tempfile::tempdir().unwrap();
    let fifo = dir.path().join("files.log");
    let c = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let file_log = FileLog::new(fifo, 1 << 20);
    let ws = Workspace::new();
    ws.set_file_log(Some(file_log.clone()));
    let doc = ws.create_document(None);
    // Больше, чем вмещает очередь: строки сверх неё отбрасываются, а не ждут.
    let started = std::time::Instant::now();
    for _ in 0..1500 {
        let _ = ws.save(&doc, Some(dir.path().join("Доклад.mykey")), Origin::User);
    }
    let wrote = started.elapsed();
    let exit = std::time::Instant::now();
    assert!(!file_log.wait_written_for(std::time::Duration::from_millis(500)), "диск журнала стоит — не записано");
    assert!(exit.elapsed() < std::time::Duration::from_secs(2), "выход ждёт не дольше предела: {:?}", exit.elapsed());
    assert!(wrote < std::time::Duration::from_secs(60), "сохранения не ждали журнал: {wrote:?}");
}
