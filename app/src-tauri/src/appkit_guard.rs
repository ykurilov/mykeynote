//! Ловушка исключений Objective-C на входах в AppKit.
//!
//! Исключение AppKit, которое проходит сквозь кадры Rust, роняет программу:
//! цикл событий tao ловит его как чужое и зовёт `abort`. Поэтому каждый вход
//! из Rust в AppKit — задача на главной нити ([`guarded`]) и метод своего
//! класса, который зовёт AppKit ([`catch`]), — ловит исключение сам. Пойманное
//! исключение не роняет программу, а пишется в журнал
//! `~/Library/Logs/MyKeynote/appkit.log`: место, имя, причина.
//!
//! Что человек запустил сам (окно документа, сохранение, панели), идёт через
//! [`guarded_or_tell`]: кроме журнала он видит сообщение, что не получилось.
//! Тихий [`guarded`] — для оформления (углы, кнопки окна, акцент, панели).
//!
//! [`install`] дополнительно пишет туда каждое брошенное исключение со стеком
//! в момент броска: одинаковое (имя и причина) — со стеком один раз, дальше
//! только счётчик.
//!
//! Не закрыто ловушкой: вызовы Tauri/tao из команд и обработчиков, которые
//! AppKit исполняет внутри tao (`set_size`, `set_focus`, `set_fullscreen` и
//! подобные), — исключение в них бросается в кадрах tao. Для них остаётся
//! только журнал броска.

/// Предел журнала: больше — прежний уходит в `appkit.old.log`.
const LOG_LIMIT: u64 = 512 * 1024;
/// Сколько разных брошенных исключений за запуск помнить (дальше не пишутся).
const THROWN_KINDS: usize = 500;
/// Сколько строк стека в записи о брошенном исключении.
const STACK_LINES: usize = 40;

/// Выполнить `f`, поймав исключение Objective-C. Исключение пишется в журнал
/// с местом `place`, результат тогда — `None`. Паника Rust проходит как есть.
pub fn catch<R>(place: &str, f: impl FnOnce() -> R) -> Option<R> {
    #[cfg(target_os = "macos")]
    {
        match objc2::exception::catch(std::panic::AssertUnwindSafe(f)) {
            Ok(value) => Some(value),
            Err(exception) => {
                let (name, reason) = exception.as_deref().map(|e| macos::describe(e)).unwrap_or_else(|| ("nil".into(), String::new()));
                write(&entry(&now(), "поймано", place, &name, &reason, &[]));
                None
            }
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = place;
        Some(f())
    }
}

/// Задача для `run_on_main_thread` с ловушкой исключений (см. [`catch`]).
/// Только для оформления: человек о пойманном не узнаёт.
pub fn guarded(place: &'static str, f: impl FnOnce() + Send + 'static) -> impl FnOnce() + Send + 'static {
    move || {
        let _ = catch(place, f);
    }
}

/// Задача для `run_on_main_thread` из действия человека: пойманное
/// исключение пишется в журнал, а человек видит, что `what` не получилось.
pub fn guarded_or_tell<R: tauri::Runtime>(app: &tauri::AppHandle<R>, what: &'static str, f: impl FnOnce() + Send + 'static) -> impl FnOnce() + Send + 'static {
    guarded_or_tell_note(app, what, "", f)
}

/// [`guarded_or_tell`] с пояснением `note` в тексте сообщения (заголовок короткий).
pub fn guarded_or_tell_note<R: tauri::Runtime>(app: &tauri::AppHandle<R>, what: &'static str, note: &'static str, f: impl FnOnce() + Send + 'static) -> impl FnOnce() + Send + 'static {
    let app = app.clone();
    move || {
        if catch(what, f).is_none() {
            crate::windows::tell_failure(&app, what, note);
        }
    }
}

/// Где журнал — для сообщения человеку.
pub fn log_place() -> String {
    log_path().map(|p| p.display().to_string()).unwrap_or_else(|| "~/Library/Logs/MyKeynote/appkit.log".into())
}

/// Писать в журнал каждое брошенное исключение Objective-C со стеком броска.
/// Зовётся один раз при запуске.
pub fn install() {
    #[cfg(target_os = "macos")]
    macos::install();
}

/// Строка журнала.
fn entry(when: &str, kind: &str, place: &str, name: &str, reason: &str, stack: &[String]) -> String {
    let mut line = format!("{when} {kind} [{place}] {name}: {reason}\n");
    for frame in stack {
        line.push_str("    ");
        line.push_str(frame);
        line.push('\n');
    }
    line
}

/// Нужно ли перед записью убрать прежний журнал в запасной.
fn should_rotate(size: u64, limit: u64) -> bool {
    size > limit
}

fn now() -> String {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    format!("{}.{:03}", since.as_secs(), since.subsec_millis())
}

/// Журнал: `MYKEYNOTE_APPKIT_LOG`, иначе `~/Library/Logs/MyKeynote/appkit.log`
/// (в тестах — во временной папке, настоящий журнал не трогаем).
fn log_path() -> Option<std::path::PathBuf> {
    if let Some(path) = std::env::var_os("MYKEYNOTE_APPKIT_LOG") {
        return Some(path.into());
    }
    if cfg!(test) {
        return Some(std::env::temp_dir().join(format!("mykeynote-appkit-test-{}.log", std::process::id())));
    }
    std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join("Library/Logs/MyKeynote/appkit.log"))
}

/// Писать ли повтор одинакового исключения: на 2-м, 4-м, 8-м… разе.
fn note_repeat(times: u64) -> bool {
    times >= 2 && times.is_power_of_two()
}

/// Дописать запись в журнал и в stderr. Ошибки записи молча пропускаются:
/// журнал не должен ронять то, что он сторожит.
fn write(text: &str) {
    use std::io::Write;
    eprint!("AppKit: {text}");
    let Some(path) = log_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if std::fs::metadata(&path).is_ok_and(|m| should_rotate(m.len(), LOG_LIMIT)) {
        let _ = std::fs::rename(&path, path.with_file_name("appkit.old.log"));
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = file.write_all(text.as_bytes());
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;

    type Preprocessor = unsafe extern "C" fn(*mut AnyObject) -> *mut AnyObject;

    unsafe extern "C" {
        /// libobjc: зовётся при каждом `objc_exception_throw` до раскрутки стека.
        fn objc_setExceptionPreprocessor(f: Preprocessor) -> Option<Preprocessor>;
    }

    static PREVIOUS: OnceLock<Option<Preprocessor>> = OnceLock::new();
    /// Сколько раз брошено исключение с этими именем и причиной.
    static THROWN: Mutex<Option<HashMap<(String, String), u64>>> = Mutex::new(None);

    thread_local! {
        /// Запись уже идёт на этой нити: исключение внутри записи не пишем.
        static WRITING: Cell<bool> = const { Cell::new(false) };
    }

    pub(super) fn install() {
        PREVIOUS.get_or_init(|| {
            // SAFETY: функция libobjc, ставит обработчик для всей программы.
            unsafe { objc_setExceptionPreprocessor(on_throw) }
        });
    }

    fn text(s: *mut AnyObject) -> String {
        // SAFETY: `s` — NSString или nil.
        unsafe { (s as *const NSString).as_ref() }.map(|s| s.to_string()).unwrap_or_default()
    }

    /// Имя и причина исключения (для объекта не NSException — имя класса).
    pub(super) fn describe(exception: &AnyObject) -> (String, String) {
        // SAFETY: isKindOfClass: есть у любого NSObject; name и reason — у NSException.
        unsafe {
            let is: Bool = msg_send![exception, isKindOfClass: class!(NSException)];
            if !is.as_bool() {
                return (exception.class().name().to_string_lossy().into_owned(), String::new());
            }
            let name: *mut AnyObject = msg_send![exception, name];
            let reason: *mut AnyObject = msg_send![exception, reason];
            (text(name), text(reason))
        }
    }

    fn stack() -> Vec<String> {
        // SAFETY: +[NSThread callStackSymbols] — NSArray<NSString *>; индексы в пределах count.
        unsafe {
            let symbols: *mut AnyObject = msg_send![class!(NSThread), callStackSymbols];
            if symbols.is_null() {
                return Vec::new();
            }
            let count: usize = msg_send![symbols, count];
            // Первые кадры — сама запись и бросок, их пропускаем.
            (2..count.min(super::STACK_LINES + 2))
                .map(|i| {
                    let s: *mut AnyObject = msg_send![symbols, objectAtIndex: i];
                    text(s)
                })
                .collect()
        }
    }

    /// Сколько раз уже брошено такое исключение, считая этот (0 — не помним).
    fn count(name: &str, reason: &str) -> u64 {
        let Ok(mut thrown) = THROWN.lock() else { return 0 };
        let thrown = thrown.get_or_insert_with(HashMap::new);
        let key = (name.to_owned(), reason.to_owned());
        if let Some(times) = thrown.get_mut(&key) {
            *times += 1;
            return *times;
        }
        if thrown.len() >= super::THROWN_KINDS {
            return 0;
        }
        thrown.insert(key, 1);
        1
    }

    /// Строка о пределе разных исключений уже записана.
    static LIMIT_NOTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    pub(super) fn record(exception: *mut AnyObject) {
        if exception.is_null() {
            return;
        }
        // SAFETY: брошенный объект жив, пока идёт бросок.
        let (name, reason) = describe(unsafe { &*exception });
        match count(&name, &reason) {
            0 if !LIMIT_NOTED.swap(true, std::sync::atomic::Ordering::Relaxed) => {
                let note = format!("больше {} разных исключений за запуск, новые не пишутся", super::THROWN_KINDS);
                super::write(&super::entry(&super::now(), "предел", "стек броска", &name, &note, &[]));
            }
            1 => super::write(&super::entry(&super::now(), "брошено", "стек броска", &name, &reason, &stack())),
            times if super::note_repeat(times) => super::write(&super::entry(&super::now(), &format!("брошено снова ({times}-й раз)"), "стек броска", &name, &reason, &[])),
            _ => {}
        }
    }

    #[cfg(test)]
    pub(super) fn times_thrown(name: &str, reason: &str) -> u64 {
        THROWN.lock().ok().and_then(|t| t.as_ref()?.get(&(name.to_owned(), reason.to_owned())).copied()).unwrap_or(0)
    }

    #[cfg(test)]
    pub(super) fn with_writing<T>(f: impl FnOnce() -> T) -> T {
        WRITING.with(|w| w.set(true));
        let value = f();
        WRITING.with(|w| w.set(false));
        value
    }

    pub(super) unsafe extern "C" fn on_throw(exception: *mut AnyObject) -> *mut AnyObject {
        if !WRITING.with(|w| w.replace(true)) {
            // Ни исключение, ни паника из записи не должны уйти в libobjc.
            let record_it = std::panic::AssertUnwindSafe(|| record(exception));
            let _ = std::panic::catch_unwind(|| objc2::exception::catch(record_it));
            WRITING.with(|w| w.set(false));
        }
        match PREVIOUS.get().copied().flatten() {
            // SAFETY: прежний обработчик libobjc с той же сигнатурой.
            Some(previous) => unsafe { previous(exception) },
            None => exception,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_names_place_exception_and_reason() {
        let line = entry("1.000", "поймано", "окно показа: пропорции", "NSInvalidArgumentException", "bad aspect", &[]);
        assert_eq!(line, "1.000 поймано [окно показа: пропорции] NSInvalidArgumentException: bad aspect\n");
    }

    #[test]
    fn entry_lists_stack_frames_indented() {
        let line = entry("1.000", "брошено", "стек броска", "X", "y", &["a".into(), "b".into()]);
        assert_eq!(line, "1.000 брошено [стек броска] X: y\n    a\n    b\n");
    }

    #[test]
    fn journal_rotates_only_past_limit() {
        assert!(!should_rotate(LOG_LIMIT, LOG_LIMIT));
        assert!(should_rotate(LOG_LIMIT + 1, LOG_LIMIT));
    }

    #[test]
    fn repeats_are_noted_on_powers_of_two() {
        let noted: Vec<u64> = (1..=20).filter(|&n| note_repeat(n)).collect();
        assert_eq!(noted, vec![2, 4, 8, 16]);
    }

    #[test]
    fn tests_write_to_temporary_journal() {
        let path = log_path().expect("путь журнала");
        assert!(path.starts_with(std::env::temp_dir()), "{}", path.display());
    }

    #[test]
    fn catch_returns_value_without_exception() {
        assert_eq!(catch("тест", || 7), Some(7));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn catch_stops_appkit_exception() {
        // -[NSArray objectAtIndex:] за пределами — NSRangeException.
        let caught = catch("тест: индекс за пределами", || unsafe {
            let empty: *mut objc2::runtime::AnyObject = objc2::msg_send![objc2::class!(NSArray), array];
            let _: *mut objc2::runtime::AnyObject = objc2::msg_send![empty, objectAtIndex: 3usize];
        });
        assert_eq!(caught, None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn describe_reads_name_and_reason() {
        let mut seen = None;
        let _ = objc2::exception::catch(|| unsafe {
            let empty: *mut objc2::runtime::AnyObject = objc2::msg_send![objc2::class!(NSArray), array];
            let _: *mut objc2::runtime::AnyObject = objc2::msg_send![empty, objectAtIndex: 3usize];
        })
        .map_err(|e| seen = e.as_deref().map(|e| macos::describe(e)));
        let (name, reason) = seen.expect("исключение поймано");
        assert_eq!(name, "NSRangeException");
        assert!(reason.contains("index 3"), "{reason}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn guarded_task_survives_exception() {
        let task = guarded("тест: задача", || unsafe {
            let empty: *mut objc2::runtime::AnyObject = objc2::msg_send![objc2::class!(NSArray), array];
            let _: *mut objc2::runtime::AnyObject = objc2::msg_send![empty, objectAtIndex: 3usize];
        });
        task();
    }

    #[cfg(target_os = "macos")]
    fn new_exception(name: &str, reason: &str) -> *mut objc2::runtime::AnyObject {
        use objc2_foundation::NSString;
        unsafe {
            objc2::msg_send![objc2::class!(NSException), exceptionWithName: &*NSString::from_str(name), reason: &*NSString::from_str(reason), userInfo: std::ptr::null_mut::<objc2::runtime::AnyObject>()]
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn installed_twice_catch_still_catches_and_records_throw() {
        install();
        install();
        let reason = format!("проверка установки {}", std::process::id());
        let caught = catch("тест: после install", || unsafe {
            let e = new_exception("MKTestInstall", &reason);
            let _: () = objc2::msg_send![e, raise];
        });
        assert_eq!(caught, None);
        assert_eq!(macos::times_thrown("MKTestInstall", &reason), 1);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn throw_inside_journal_writing_is_not_recorded_again() {
        let e = new_exception("MKTestNested", "внутри записи");
        let back = macos::with_writing(|| unsafe { macos::on_throw(e) });
        assert_eq!(back, e);
        assert_eq!(macos::times_thrown("MKTestNested", "внутри записи"), 0);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn same_exception_counted_not_restacked() {
        let e = new_exception("MKTestRepeat", "одно и то же");
        for _ in 0..3 {
            macos::record(e);
        }
        assert_eq!(macos::times_thrown("MKTestRepeat", "одно и то же"), 3);
    }

    /// На этом держится отпускание блока системы в `saveToURL`/`moveToURL`:
    /// исключение после передачи блока в `Waiting` раскручивает кадры Rust,
    /// и `Waiting::drop` отпускает блок и документ.
    #[cfg(target_os = "macos")]
    #[test]
    fn values_are_dropped_when_exception_unwinds() {
        struct Flag<'a>(&'a std::cell::Cell<bool>);
        impl Drop for Flag<'_> {
            fn drop(&mut self) {
                self.0.set(true);
            }
        }
        let dropped = std::cell::Cell::new(false);
        let caught = catch("тест: раскрутка", || {
            let held = Flag(&dropped);
            unsafe {
                let e = new_exception("MKTestUnwind", "раскрутка");
                let _: () = objc2::msg_send![e, raise];
            }
            drop(held);
        });
        assert_eq!(caught, None);
        assert!(dropped.get(), "значение не отпущено при раскрутке исключения");
    }
}
