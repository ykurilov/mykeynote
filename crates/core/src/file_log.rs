//! Журнал записи и переноса файлов документов (`~/Library/Logs/MyKeynote`):
//! время, действие, кто начал, откуда → куда, итог или ошибка. Содержимого
//! документов в нём нет. Файл больше предела уходит в `<имя>.1` (прежняя
//! часть заменяется), и журнал начинается заново.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, sync_channel, SyncSender, TrySendError};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::{CoreError, DocId, Origin};

/// Пишет отдельный поток журнала: ни одна нить, в том числе главная, не
/// ждёт диск. Очередь ограничена: если диск встал и она полна, новые строки
/// отбрасываются (и их число пишется, когда запись пойдёт). Копии `FileLog`
/// пишут в тот же журнал.
#[derive(Clone)]
pub struct FileLog {
    tx: SyncSender<Message>,
    dropped: Arc<AtomicU64>,
}

/// Сколько строк журнала ждут записи, не больше.
const QUEUE: usize = 1024;

enum Message {
    Line(SystemTime, String),
    Written(std::sync::mpsc::Sender<()>),
}

impl FileLog {
    pub fn new(path: PathBuf, max_bytes: u64) -> Self {
        let (tx, rx) = sync_channel::<Message>(QUEUE);
        let dropped = Arc::new(AtomicU64::new(0));
        let lost = dropped.clone();
        let spawned = std::thread::Builder::new().name("mykeynote-file-log".into()).spawn(move || {
            for message in rx {
                match message {
                    Message::Line(at, line) => {
                        let n = lost.swap(0, Ordering::Relaxed);
                        if n > 0 {
                            append(&path, max_bytes, &format!("{} журнал: пропущено строк — {n} (запись не успевала)", local_time(at)));
                        }
                        append(&path, max_bytes, &format!("{} {line}", local_time(at)))
                    }
                    Message::Written(reply) => {
                        let _ = reply.send(());
                    }
                }
            }
        });
        if let Err(e) = spawned {
            eprintln!("журнал файлов не запущен: {e}");
        }
        Self { tx, dropped }
    }

    /// Дождаться, пока всё отправленное раньше записано (для тестов).
    pub fn wait_written(&self) {
        let (reply, done) = channel();
        if self.tx.send(Message::Written(reply)).is_ok() {
            let _ = done.recv();
        }
    }

    /// То же, но не дольше `limit` (выход из приложения); `true` — записано.
    pub fn wait_written_for(&self, limit: Duration) -> bool {
        let (reply, done) = channel();
        let deadline = Instant::now() + limit;
        let mut message = Message::Written(reply);
        loop {
            match self.tx.try_send(message) {
                Ok(()) => break,
                Err(TrySendError::Full(m)) if Instant::now() < deadline => {
                    message = m;
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => return false,
            }
        }
        done.recv_timeout(deadline.saturating_duration_since(Instant::now())).is_ok()
    }

    /// Время берётся сейчас, а пишется и переводится в местное — в потоке журнала.
    fn write(&self, line: &str) {
        if let Err(TrySendError::Full(_)) = self.tx.try_send(Message::Line(SystemTime::now(), line.to_string())) {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Отдельная строка о сбое, который не прерывает действие.
    pub(crate) fn note(&self, line: &str) {
        self.write(line);
    }

    /// Запись о начале действия; возвращённое `finish` пишет итог.
    pub(crate) fn begin(&self, action: &'static str, doc: &DocId, origin: Origin, from: Option<&Path>, to: Option<&Path>) -> Entry {
        let who = match origin {
            Origin::User => "человек",
            Origin::Agent => "агент",
            Origin::System => "приложение",
        };
        let path = |p: Option<&Path>| p.map_or_else(|| "—".to_string(), |p| format!("«{}»", p.display()));
        let from = path(from);
        self.write(&format!("{action} {doc} ({who}) начато: {from} → {}", path(to)));
        Entry { action, doc: doc.clone(), from, started: Instant::now() }
    }

    pub(crate) fn finish(&self, entry: &Entry, result: &Result<PathBuf, CoreError>) {
        let took = entry.started.elapsed().as_secs_f64();
        let outcome = match result {
            Ok(p) => format!("готово {} → «{}»", entry.from, p.display()),
            Err(e) => format!("{} — ошибка {}: {e}", entry.from, e.code()),
        };
        self.write(&format!("{} {}: {outcome} ({took:.1} с)", entry.action, entry.doc));
    }
}

pub(crate) struct Entry {
    action: &'static str,
    doc: DocId,
    from: String,
    started: Instant,
}

/// Дописать строку; файл больше предела уходит в `<имя>.1`. Ошибки самого
/// журнала не мешают работе с документом.
fn append(path: &Path, max_bytes: u64, line: &str) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(path).is_ok_and(|m| m.len() >= max_bytes) {
        let mut old = path.to_path_buf().into_os_string();
        old.push(".1");
        let _ = std::fs::rename(path, old);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

/// Местное время «ГГГГ-ММ-ДД ЧЧ:ММ:СС».
fn local_time(at: SystemTime) -> String {
    let secs = at.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: localtime_r пишет только в переданную структуру.
    if unsafe { libc::localtime_r(&secs, &mut tm) }.is_null() {
        return format!("@{secs}");
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
}
