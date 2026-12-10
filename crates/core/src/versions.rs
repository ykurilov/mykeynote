//! Хранилище версий файлов — для «Файл › Вернуть к версии», как у Keynote.
//!
//! У каждого файла своя папка (имя — отпечаток пути); версия — копия файла
//! `<мс от 1970>.mykey`, имя и есть её номер. Подряд одинаковые версии не
//! копятся. Переименовали файл у нас — папка переезжает следом ([`VersionStore::moved`]).
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use parking_lot::{Condvar, Mutex};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::workspace::path_key;

/// Сколько хранить: версий у одного файла, байт у одного файла, байт у всех
/// файлов вместе. Сверх — удаляются самые старые; последняя версия файла
/// остаётся всегда.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Limits {
    pub count: usize,
    pub bytes_per_file: u64,
    pub bytes_total: u64,
}

const LIMITS: Limits = Limits { count: 200, bytes_per_file: 1 << 30, bytes_total: 5 << 30 };
const EXTENSION: &str = "mykey";
/// Рядом с версией — отпечаток её содержимого: сравнивать новую запись с
/// последней версией, не читая ту целиком.
const HASH_EXTENSION: &str = "sha256";

/// Версия файла.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VersionInfo {
    pub id: String,
    /// Когда сохранена: миллисекунды от 1970 года.
    #[ts(type = "number")]
    pub saved_at: u64,
}

/// Общая папка версий приложения и команды `mykeynote`: служебная, в «Где» её
/// не видно (черновики лежат отдельно, в `Application Support/MyKeynote`).
pub fn default_versions_folder() -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    Some(PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/cloud.kurilov.mykeynote/Versions"))
}

pub(crate) struct VersionStore {
    root: PathBuf,
    limits: Limits,
    /// Записи версий идут по одной: проверка «совпало с последней» и выбор
    /// имени не пересекаются.
    writing: Mutex<()>,
    /// Сколько фоновых записей ещё идёт у каждого файла (ключ — папка его версий).
    pending: Mutex<HashMap<PathBuf, usize>>,
    idle: Condvar,
    /// Куда сообщать о сбоях, которые не прерывают запись (уборка старых версий).
    report: Box<dyn Fn(&str) + Send + Sync>,
}

impl VersionStore {
    pub(crate) fn new(root: PathBuf) -> Self {
        Self::with_limits(root, LIMITS)
    }

    pub(crate) fn with_limits(root: PathBuf, limits: Limits) -> Self {
        Self { root, limits, writing: Mutex::new(()), pending: Mutex::new(HashMap::new()), idle: Condvar::new(), report: Box::new(|problem| eprintln!("версии: {problem}")) }
    }

    pub(crate) fn reporting(mut self, report: impl Fn(&str) + Send + Sync + 'static) -> Self {
        self.report = Box::new(report);
        self
    }

    /// Оставить нынешнее содержимое `file` версией.
    pub(crate) fn record(&self, file: &Path) -> io::Result<Option<VersionInfo>> {
        self.record_with(file, |to| copy_as_one_file(file, to))
    }

    /// То же в фоне: открытие и сохранение копию не ждут. Итог — в `done`.
    pub(crate) fn record_later(self: &Arc<Self>, file: PathBuf, done: impl FnOnce(io::Result<Option<VersionInfo>>) + Send + 'static) {
        let source = file.clone();
        self.record_later_with(file, move |to| copy_as_one_file(&source, to), done);
    }

    fn record_later_with(
        self: &Arc<Self>,
        file: PathBuf,
        write: impl FnOnce(&Path) -> io::Result<()> + Send + 'static,
        done: impl FnOnce(io::Result<Option<VersionInfo>>) + Send + 'static,
    ) {
        let key = self.folder(&file);
        *self.pending.lock().entry(key.clone()).or_default() += 1;
        let store = self.clone();
        std::thread::spawn(move || {
            let result = store.record_with(&file, write);
            done(result);
            let mut pending = store.pending.lock();
            if let Some(n) = pending.get_mut(&key) {
                *n -= 1;
                if *n == 0 {
                    pending.remove(&key);
                }
            }
            store.idle.notify_all();
        });
    }

    /// Дождаться фоновых записей версий `file` не дольше `limit`; `false` — не дождались.
    /// Записи других файлов не ждутся.
    pub(crate) fn wait_idle(&self, file: &Path, limit: Duration) -> bool {
        let key = self.folder(file);
        self.wait_until(limit, |pending| !pending.contains_key(&key))
    }

    /// Дождаться всех фоновых записей (выход из программы).
    pub(crate) fn wait_all_idle(&self, limit: Duration) -> bool {
        self.wait_until(limit, |pending| pending.is_empty())
    }

    fn wait_until(&self, limit: Duration, done: impl Fn(&HashMap<PathBuf, usize>) -> bool) -> bool {
        let mut pending = self.pending.lock();
        let deadline = Instant::now() + limit;
        while !done(&pending) {
            if self.idle.wait_until(&mut pending, deadline).timed_out() {
                return done(&pending);
            }
        }
        true
    }

    /// Оставить версией то, что `write` запишет в данный ей путь (например,
    /// несохранённое состояние документа). Совпало с последней версией — не копится.
    pub(crate) fn record_with(&self, file: &Path, write: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<Option<VersionInfo>> {
        let folder = self.folder(file);
        std::fs::create_dir_all(&folder)?;
        let fresh = Scratch::new(&folder);
        write(&fresh.0)?;
        let (size, hash) = fingerprint(&fresh.0)?;
        let _writing = self.writing.lock();
        let newest = self.list(file).into_iter().next();
        if let Some(newest) = &newest {
            let path = folder.join(file_name(&newest.id));
            if std::fs::metadata(&path)?.len() == size && stored_hash(&path)? == hash {
                return Ok(None);
            }
        }
        // Номер новой версии больше номера последней: иначе в ту же миллисекунду
        // она взяла бы имя, освобождённое уборкой, и оказалась бы «самой старой».
        let mut saved_at = now_ms().max(newest.map_or(0, |v| v.saved_at + 1));
        let target = loop {
            let target = folder.join(file_name(&saved_at.to_string()));
            // Имя занимается сразу: другая программа (команда `mykeynote`)
            // в ту же миллисекунду его уже не возьмёт.
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&target) {
                Ok(_) => break target,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => saved_at += 1,
                Err(e) => return Err(e),
            }
        };
        if let Err(e) = std::fs::write(target.with_extension(HASH_EXTENSION), &hash).and_then(|()| std::fs::rename(&fresh.0, &target)) {
            let _ = remove_version(&target);
            return Err(e);
        }
        std::fs::write(folder.join("файл.txt"), file.to_string_lossy().as_bytes())?;
        // Версия уже записана: сбой уборки старых её не отменяет.
        if let Err(e) = self.prune(&folder) {
            (self.report)(&format!("не удалось убрать старые версии «{}»: {e}", file.display()));
        }
        Ok(Some(VersionInfo { id: saved_at.to_string(), saved_at }))
    }

    /// Убрать версии сверх числа и объёма: у этого файла, потом у всех вместе.
    fn prune(&self, folder: &Path) -> io::Result<()> {
        let mut used = 0u64;
        for (index, (path, len)) in versions_in(folder).into_iter().enumerate() {
            used += len;
            if index > 0 && (index >= self.limits.count || used > self.limits.bytes_per_file) {
                remove_version(&path)?;
            }
        }
        let mut older = Vec::new();
        let mut total = 0u64;
        for entry in std::fs::read_dir(&self.root)?.filter_map(Result::ok) {
            let list = versions_in(&entry.path());
            total += list.iter().map(|(_, len)| len).sum::<u64>();
            older.extend(list.into_iter().skip(1));
        }
        // Самые старые первыми: имя версии — время её записи.
        older.sort_by_key(|(path, _)| path.file_stem().and_then(|n| n.to_str()).and_then(|n| n.parse::<u64>().ok()));
        for (path, len) in older {
            if total <= self.limits.bytes_total {
                break;
            }
            remove_version(&path)?;
            total -= len;
        }
        Ok(())
    }

    /// Версии файла, новые первыми.
    pub(crate) fn list(&self, file: &Path) -> Vec<VersionInfo> {
        let Ok(entries) = std::fs::read_dir(self.folder(file)) else { return Vec::new() };
        let mut out: Vec<VersionInfo> = entries
            .filter_map(|e| {
                let path = e.ok()?.path();
                (path.extension()? == EXTENSION).then_some(())?;
                let saved_at: u64 = path.file_stem()?.to_str()?.parse().ok()?;
                Some(VersionInfo { id: saved_at.to_string(), saved_at })
            })
            .collect();
        out.sort_by(|a, b| b.saved_at.cmp(&a.saved_at));
        out
    }

    /// Путь к файлу версии; `None` — у файла нет такой версии.
    pub(crate) fn path(&self, file: &Path, id: &str) -> Option<PathBuf> {
        id.parse::<u64>().ok()?;
        Some(self.folder(file).join(file_name(id))).filter(|p| p.is_file())
    }

    /// Файл переименован или перенесён: версии переезжают с ним. Если у нового
    /// места были свои версии (там лежал другой файл), они заменяются.
    pub(crate) fn moved(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.wait_idle(from, Duration::from_secs(10));
        let _writing = self.writing.lock();
        let (old, new) = (self.folder(from), self.folder(to));
        if old == new || !old.exists() {
            return Ok(());
        }
        if new.exists() {
            std::fs::remove_dir_all(&new)?;
        }
        std::fs::rename(&old, &new)?;
        std::fs::write(new.join("файл.txt"), to.to_string_lossy().as_bytes())
    }

    fn folder(&self, file: &Path) -> PathBuf {
        self.root.join(format!("{:016x}", fnv1a(path_key(file).to_string_lossy().as_bytes())))
    }
}

/// Версия — всегда один файл: пакет складывается в него как есть, без пароля
/// и без разбора содержимого.
fn copy_as_one_file(file: &Path, to: &Path) -> io::Result<()> {
    mk_format::copy_as_single_file(file, to).map_err(|e| io::Error::other(e.to_string()))
}

/// Свой временный файл у каждой записи: две записи сразу друг другу не мешают.
/// Не дошла до конца — файл убирается.
struct Scratch(PathBuf);

impl Scratch {
    fn new(folder: &Path) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Self(folder.join(format!(".запись-{}-{n}.tmp", std::process::id())))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Версии в папке файла с размерами, новые первыми.
fn versions_in(folder: &Path) -> Vec<(PathBuf, u64)> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut out: Vec<(u64, PathBuf, u64)> = entries
        .filter_map(|e| {
            let e = e.ok()?;
            let path = e.path();
            (path.extension()? == EXTENSION).then_some(())?;
            let saved_at: u64 = path.file_stem()?.to_str()?.parse().ok()?;
            Some((saved_at, path, e.metadata().ok()?.len()))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out.into_iter().map(|(_, path, len)| (path, len)).collect()
}

/// Удалить версию с её отпечатком. Уже удалённое (другой программой) — не ошибка.
fn remove_version(path: &Path) -> io::Result<()> {
    let gone = |result: io::Result<()>| match result {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    };
    gone(std::fs::remove_file(path.with_extension(HASH_EXTENSION)))?;
    gone(std::fs::remove_file(path))
}

/// Размер и отпечаток файла; файл читается кусками.
fn fingerprint(path: &Path) -> io::Result<(u64, String)> {
    use sha2::Digest;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = sha2::Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut size = 0u64;
    loop {
        let n = io::Read::read(&mut file, &mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        hasher.update(&buf[..n]);
    }
    let hex: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Ok((size, hex))
}

/// Отпечаток версии: из файла рядом, а у версии без него — посчитанный и записанный.
fn stored_hash(version: &Path) -> io::Result<String> {
    let side = version.with_extension(HASH_EXTENSION);
    if let Ok(hash) = std::fs::read_to_string(&side) {
        return Ok(hash);
    }
    let (_, hash) = fingerprint(version)?;
    std::fs::write(side, &hash)?;
    Ok(hash)
}

fn file_name(id: &str) -> String {
    format!("{id}.{EXTENSION}")
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Отпечаток пути, одинаковый в любой сборке (у `DefaultHasher` это не обещано).
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(root: &Path, limits: Limits) -> VersionStore {
        VersionStore::with_limits(root.to_path_buf(), limits)
    }

    fn record(store: &VersionStore, file: &Path, bytes: &[u8]) -> Option<VersionInfo> {
        store.record_with(file, |to| std::fs::write(to, bytes)).unwrap()
    }

    fn leftovers(store: &VersionStore, file: &Path) -> Vec<String> {
        std::fs::read_dir(store.folder(file))
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| n.ends_with(".tmp"))
            .collect()
    }

    const ROOMY: Limits = Limits { count: 200, bytes_per_file: 1 << 30, bytes_total: 1 << 30 };

    #[test]
    fn same_size_but_other_content_is_a_new_version() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path(), ROOMY);
        let file = dir.path().join("План.mykey");
        assert!(record(&s, &file, b"aaaa").is_some());
        assert!(record(&s, &file, b"aaaa").is_none(), "то же содержимое не копится");
        assert!(record(&s, &file, b"bbbb").is_some(), "размер тот же, содержимое другое");
        assert_eq!(s.list(&file).len(), 2);
    }

    #[test]
    fn version_without_a_stored_hash_is_compared_by_its_content() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path(), ROOMY);
        let file = dir.path().join("План.mykey");
        let first = record(&s, &file, b"old").unwrap();
        // Версия из прежней сборки: отпечатка рядом нет.
        std::fs::remove_file(s.folder(&file).join(format!("{}.{HASH_EXTENSION}", first.id))).unwrap();
        assert!(record(&s, &file, b"old").is_none());
        assert!(record(&s, &file, b"new").is_some());
    }

    #[test]
    fn keeps_within_the_size_of_one_file_and_of_all_files() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path(), Limits { count: 200, bytes_per_file: 25, bytes_total: 35 });
        let (a, b) = (dir.path().join("А.mykey"), dir.path().join("Б.mykey"));
        for n in 0..5u8 {
            record(&s, &a, &[n; 10]);
        }
        assert_eq!(s.list(&a).len(), 2, "у файла не больше 25 байт версий");
        for n in 0..3u8 {
            record(&s, &b, &[n; 10]);
        }
        let total: u64 = [&a, &b].iter().flat_map(|f| versions_in(&s.folder(f))).map(|(_, len)| len).sum();
        assert!(total <= 35, "у всех файлов не больше 35 байт: {total}");
        assert!(!s.list(&a).is_empty() && !s.list(&b).is_empty(), "последняя версия файла остаётся всегда");
        let kept = s.list(&a)[0].id.clone();
        assert!(std::fs::read(s.path(&a, &kept).unwrap()).unwrap() == [4u8; 10], "у «А» осталась последняя");
    }

    #[test]
    fn new_version_is_numbered_after_the_newest_even_if_the_clock_is_behind() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path(), Limits { count: 2, ..ROOMY });
        let file = dir.path().join("План.mykey");
        record(&s, &file, &[1]);
        let ahead = now_ms() + 3_600_000;
        let folder = s.folder(&file);
        std::fs::rename(folder.join(file_name(&s.list(&file)[0].id)), folder.join(file_name(&ahead.to_string()))).unwrap();
        record(&s, &file, &[2]);
        record(&s, &file, &[3]);
        let newest = &s.list(&file)[0];
        assert!(newest.saved_at > ahead + 1, "номер новой версии после последней");
        assert!(std::fs::read(s.path(&file, &newest.id).unwrap()).unwrap() == [3], "уборка оставила самую новую");
    }

    #[test]
    fn newest_version_stays_even_if_bigger_than_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path(), Limits { count: 200, bytes_per_file: 5, bytes_total: 5 });
        let file = dir.path().join("Большой.mykey");
        record(&s, &file, &[1; 50]);
        record(&s, &file, &[2; 50]);
        assert_eq!(s.list(&file).len(), 1);
    }

    #[test]
    fn keeps_no_more_than_the_count() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path(), Limits { count: 3, ..ROOMY });
        let file = dir.path().join("План.mykey");
        for n in 0..6u8 {
            record(&s, &file, &[n]);
        }
        assert_eq!(s.list(&file).len(), 3);
        let hashes = std::fs::read_dir(s.folder(&file)).unwrap().filter(|e| e.as_ref().unwrap().path().extension() == Some(HASH_EXTENSION.as_ref())).count();
        assert_eq!(hashes, 3, "отпечатки удалённых версий тоже убраны");
    }

    #[test]
    fn records_at_the_same_time_do_not_collide() {
        let dir = tempfile::tempdir().unwrap();
        let s = Arc::new(store(dir.path(), ROOMY));
        let file = dir.path().join("План.mykey");
        let threads: Vec<_> = (0..8u8)
            .map(|n| {
                let (s, file) = (s.clone(), file.clone());
                std::thread::spawn(move || s.record_with(&file, |to| std::fs::write(to, [n; 1000])))
            })
            .collect();
        for t in threads {
            t.join().unwrap().expect("запись версии без ошибки");
        }
        assert_eq!(s.list(&file).len(), 8, "каждая запись — своя версия");
        assert!(leftovers(&s, &file).is_empty());
    }

    #[test]
    fn failed_write_leaves_no_temporary_file_and_reports_the_error() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(dir.path(), ROOMY);
        let file = dir.path().join("План.mykey");
        let err = s.record_with(&file, |to| {
            std::fs::write(to, b"half")?;
            Err(io::Error::other("диск отказал"))
        });
        assert!(err.is_err());
        assert!(leftovers(&s, &file).is_empty());
        assert!(s.list(&file).is_empty());
    }

    #[test]
    fn background_record_is_waited_for() {
        let dir = tempfile::tempdir().unwrap();
        let s = Arc::new(store(dir.path(), ROOMY));
        let file = dir.path().join("План.mykey");
        std::fs::write(&file, b"open").unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        s.record_later(file.clone(), move |r| tx.send(r.map(|v| v.is_some()).map_err(|e| e.to_string())).unwrap());
        assert!(s.wait_idle(&file, Duration::from_secs(20)));
        assert_eq!(s.list(&file).len(), 1);
        assert_eq!(rx.recv().unwrap(), Ok(true));
    }

    #[test]
    fn waiting_for_one_file_does_not_wait_for_another() {
        let dir = tempfile::tempdir().unwrap();
        let s = Arc::new(store(dir.path(), ROOMY));
        let (slow, quick) = (dir.path().join("Большой.mykey"), dir.path().join("План.mykey"));
        let (open, gate) = std::sync::mpsc::channel::<()>();
        s.record_later_with(slow.clone(), move |to| {
            let _ = gate.recv();
            std::fs::write(to, b"slow")
        }, |_| {});
        std::fs::write(&quick, b"quick").unwrap();
        s.record_later(quick.clone(), |_| {});
        assert!(s.wait_idle(&quick, Duration::from_secs(20)), "копия другого файла не задерживает");
        assert!(!s.wait_idle(&slow, Duration::from_millis(50)), "свой файл ещё пишется");
        assert!(!s.wait_all_idle(Duration::from_millis(50)));
        open.send(()).unwrap();
        assert!(s.wait_idle(&slow, Duration::from_secs(20)));
        assert!(s.wait_all_idle(Duration::from_secs(20)));
    }

    #[test]
    fn failed_cleanup_does_not_fail_the_record_and_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let problems = Arc::new(Mutex::new(Vec::<String>::new()));
        let sink = problems.clone();
        let s = store(dir.path(), Limits { count: 1, ..ROOMY }).reporting(move |p| sink.lock().push(p.to_string()));
        let file = dir.path().join("План.mykey");
        record(&s, &file, b"first");
        // На месте старой версии — папка: удалить её как файл нельзя.
        std::fs::create_dir(s.folder(&file).join("1.mykey")).unwrap();
        let recorded = s.record_with(&file, |to| std::fs::write(to, b"second")).expect("запись версии прошла");
        assert!(recorded.is_some());
        assert_eq!(problems.lock().len(), 1, "сбой уборки в журнале: {:?}", problems.lock());
    }

    #[test]
    fn removing_an_already_removed_version_is_fine() {
        let dir = tempfile::tempdir().unwrap();
        remove_version(&dir.path().join("1.mykey")).expect("нечего удалять — не ошибка");
    }
}
