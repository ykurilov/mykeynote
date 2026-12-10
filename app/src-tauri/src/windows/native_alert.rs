//! Предупреждения своим `NSAlert`, как у Keynote: значок приложения, первая
//! кнопка синяя и срабатывает по Return, кнопка отмены — по Esc. С окном —
//! листом на нём, без окна — посреди экрана до ответа.
//!
//! Плагин диалогов Tauri без окна-родителя показывает системное окно
//! уведомлений macOS: со значком «!» и без кнопки по умолчанию.
//!
//! Спрашивать — не из главного потока: он показывает окно и сразу свободен,
//! ответ приходит в поток, который спросил.
use std::ffi::c_void;
use std::sync::mpsc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use parking_lot::Mutex;
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

use super::logic::{alert_key_equivalent, alert_place, alert_pressed, wait_alert_answer, AlertPlace};

/// Вид значка.
#[derive(Clone, Copy)]
pub enum AlertStyle {
    /// Значок приложения.
    Warning,
    /// Жёлтый треугольник со значком приложения.
    Critical,
}

/// Что показать. `cancel` — номер кнопки, которую нажимает Esc.
pub struct Alert<'a> {
    pub title: &'a str,
    pub message: &'a str,
    pub buttons: &'a [&'a str],
    pub cancel: Option<usize>,
    pub style: AlertStyle,
}

/// Показать и ждать ответа. Возвращает текст нажатой кнопки; `None` — окно
/// закрылось без кнопки или окно-родитель закрыли, пока висел лист.
pub fn ask<R: Runtime>(app: &AppHandle<R>, parent: Option<&WebviewWindow<R>>, alert: Alert) -> Option<String> {
    let (tx, rx) = mpsc::channel();
    present(app, parent, &alert, move |response| {
        let _ = tx.send(response);
    });
    let label = parent.map(|w| w.label().to_owned());
    let alive = || label.as_deref().is_none_or(|l| app.get_webview_window(l).is_some());
    let response = wait_alert_answer(&rx, alive, std::time::Duration::from_millis(250))?;
    alert_pressed(response, alert.buttons).map(str::to_owned)
}

/// Показать, не дожидаясь ответа.
pub fn tell<R: Runtime>(app: &AppHandle<R>, parent: Option<&WebviewWindow<R>>, alert: Alert) {
    present(app, parent, &alert, |_| {});
}

fn present<R: Runtime>(app: &AppHandle<R>, parent: Option<&WebviewWindow<R>>, alert: &Alert, done: impl FnOnce(isize) + Send + 'static) {
    let title = alert.title.to_owned();
    let message = alert.message.to_owned();
    let buttons: Vec<(String, &'static str)> = alert.buttons.iter().enumerate().map(|(i, b)| ((*b).to_owned(), alert_key_equivalent(i, alert.cancel))).collect();
    let style = match alert.style {
        AlertStyle::Warning => 0isize,
        AlertStyle::Critical => 2,
    };
    // Окно, а не его указатель: `NSWindow` берётся в главном потоке, где окно
    // не может исчезнуть посреди вызова.
    let parent = parent.cloned();
    let done = std::sync::Arc::new(Mutex::new(Some(done)));
    let answer = std::sync::Arc::clone(&done);
    let finish = move |response: isize| {
        if let Some(done) = answer.lock().take() {
            done(response);
        }
    };
    // Без сообщения человеку: оно само было бы предупреждением.
    let shown = app.run_on_main_thread(move || {
        let presented = crate::appkit_guard::catch("предупреждение", || {
            let ns_window = parent.as_ref().and_then(|w| w.ns_window().ok()).filter(|w| !w.is_null());
            match alert_place(parent.is_some(), ns_window.is_some()) {
                AlertPlace::WindowGone => finish(ABORTED),
                _ => unsafe { show_on_main(&title, &message, &buttons, style, ns_window, finish) },
            }
        });
        // Исключение до ответа: ждущий получает «закрыто без кнопки» сразу.
        if presented.is_none() {
            if let Some(done) = done.lock().take() {
                done(ABORTED);
            }
        }
    });
    if let Err(e) = shown {
        eprintln!("предупреждение «{}» не показано: {e}", alert.title);
    }
}

/// NSModalResponse закрытия без кнопки (NSModalResponseAbort).
const ABORTED: isize = -1001;

/// Только из главного потока; `window` — живой `NSWindow` или `None`.
unsafe fn show_on_main(title: &str, message: &str, buttons: &[(String, &'static str)], style: isize, window: Option<*mut c_void>, finish: impl Fn(isize) + 'static) {
    let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
    let _: () = msg_send![&*alert, setMessageText: &*NSString::from_str(title)];
    let _: () = msg_send![&*alert, setInformativeText: &*NSString::from_str(message)];
    let _: () = msg_send![&*alert, setAlertStyle: style];
    for (label, key) in buttons {
        let button: *mut AnyObject = msg_send![&*alert, addButtonWithTitle: &*NSString::from_str(label)];
        let _: () = msg_send![button, setKeyEquivalent: &*NSString::from_str(key)];
    }
    match window {
        Some(w) => {
            // Лист держит предупреждение до ответа; ссылка в блоке — на всякий случай.
            let keep = alert.clone();
            let handler = RcBlock::new(move |response: isize| {
                let _ = &keep;
                finish(response);
            });
            let _: () = msg_send![&*alert, beginSheetModalForWindow: w as *mut AnyObject, completionHandler: &*handler];
        }
        None => {
            let response: isize = msg_send![&*alert, runModal];
            finish(if response == 0 { ABORTED } else { response });
        }
    }
}
