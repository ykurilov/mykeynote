//! Полоса заголовка macOS у окна документа в полноэкранном режиме.
//!
//! В полном экране система уносит строку заголовка окна (кнопки окна и имя
//! файла) вместе с системной панелью в отдельное окно над страницей. Когда
//! человек подводит указатель к верху экрана, меню выезжает, а эта полоса
//! опускается под ним — поверх нашей шапки и ленты слайдов. У Keynote в этой
//! полосе его собственная шапка, поэтому она уезжает вниз вместе с ней. Наша
//! шапка — часть страницы, и сама о полосе не знает.
//!
//! Поэтому окно само следит, на сколько точек полоса закрывает верх окна
//! ([`titlebar_cover`]), и шлёт это странице событием [`COVER_EVENT`]: шапка
//! и лента опускаются вместе с полосой. Пустую системную панель (она нужна
//! только для имени по центру в обычном окне, см. `document_title`) в полном
//! экране прячем: иначе полоса выходит на ~52 точки выше и пустой.

/// Событие окну документа: сколько точек сверху закрывает системная полоса заголовка.
pub const COVER_EVENT: &str = "window-titlebar-cover";

/// Сколько точек сверху окна закрывает полоса заголовка. `window_top` — верх
/// окна, `titlebar_bottom` — низ полосы, оба в координатах экрана (y вверх);
/// `None` — полоса внутри самого окна (обычное окно), она ничего не закрывает.
pub fn titlebar_cover(window_top: f64, window_height: f64, titlebar_bottom: Option<f64>) -> f64 {
    match titlebar_bottom {
        Some(bottom) if bottom.is_finite() && window_top.is_finite() => (window_top - bottom).clamp(0.0, window_height.max(0.0)).round(),
        _ => 0.0,
    }
}

/// Что уже отправлено окнам: шлём только перемены. Окно, чья страница
/// подписалась заново, забывается — ему уйдёт и прежнее значение; закрытые
/// окна выпадают при следующем пересчёте.
#[derive(Default)]
pub struct SentCovers(std::collections::HashMap<String, f64>);

impl SentCovers {
    /// Отправить ли окну `label` значение `cover` (и запомнить его).
    pub fn should_send(&mut self, label: &str, cover: f64) -> bool {
        if self.0.get(label) == Some(&cover) {
            return false;
        }
        self.0.insert(label.to_string(), cover);
        true
    }

    pub fn forget(&mut self, label: &str) {
        self.0.remove(label);
    }

    /// Оставить только живые окна.
    pub fn retain_open<'a>(&mut self, open: impl IntoIterator<Item = &'a str>) {
        let open: std::collections::HashSet<&str> = open.into_iter().collect();
        self.0.retain(|label, _| open.contains(label.as_str()));
    }
}

/// Страница подписалась на [`COVER_EVENT`]: прислать ей текущее значение,
/// даже если окно его уже получало (страницу могли перезагрузить при выехавшем меню).
#[tauri::command]
pub fn window_titlebar_cover<R: tauri::Runtime>(window: tauri::Window<R>) {
    #[cfg(target_os = "macos")]
    macos::resend(&window);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// Следить за полосой заголовка окон документов (macOS).
pub fn watch<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    #[cfg(target_os = "macos")]
    macos::watch(app.clone());
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

#[cfg(target_os = "macos")]
mod macos {
    use std::ffi::c_void;

    use block2::RcBlock;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};
    use objc2_foundation::{NSRect, NSString};
    use parking_lot::Mutex;
    use tauri::{AppHandle, Emitter, Manager, Runtime};

    use super::{titlebar_cover, SentCovers, COVER_EVENT};

    #[derive(Default)]
    struct Sent(Mutex<SentCovers>);

    /// Уведомления, после которых полоса могла сдвинуться. Выезд меню двигает
    /// окно полосы (`NSWindowDidMove`), вход и выход из полного экрана меняют окно,
    /// при смене пространства (Space) полоса прячется без движения — окно скрывается.
    const MOVED: &[&str] = &[
        "NSWindowDidMoveNotification",
        "NSWindowDidResizeNotification",
        "NSWindowDidEnterFullScreenNotification",
        "NSWindowDidExitFullScreenNotification",
        "NSWindowDidChangeOcclusionStateNotification",
    ];
    /// Смена пространства — уведомление общего центра `NSWorkspace`.
    const SPACE_CHANGED: &str = "NSWorkspaceActiveSpaceDidChangeNotification";

    pub fn resend<R: Runtime>(window: &tauri::Window<R>) {
        let app = window.app_handle().clone();
        app.state::<Sent>().0.lock().forget(window.label());
        let _ = window.run_on_main_thread(crate::appkit_guard::guarded("fullscreen_titlebar::resend", move || send_covers(&app)));
    }

    pub fn watch<R: Runtime>(app: AppHandle<R>) {
        app.manage(Sent::default());
        // SAFETY: подписка на главном потоке (setup), наблюдатели живут до выхода.
        unsafe {
            let local: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
            let spaces: *mut AnyObject = match workspace.as_ref() {
                Some(w) => msg_send![w, notificationCenter],
                None => std::ptr::null_mut(),
            };
            let main: *mut AnyObject = msg_send![class!(NSOperationQueue), mainQueue];
            let Some(local) = local.as_ref() else { return };
            let observe_in = |center: &AnyObject, name: &str, f: RcBlock<dyn Fn(*mut AnyObject)>| {
                let name = NSString::from_str(name);
                let observer: *mut AnyObject = msg_send![center, addObserverForName: &*name, object: std::ptr::null::<AnyObject>(), queue: main, usingBlock: &*f];
                std::mem::forget(observer);
            };
            let observe = |name: &str, f: RcBlock<dyn Fn(*mut AnyObject)>| observe_in(local, name, f);
            // Пустая системная панель — только в обычном окне.
            for (name, visible) in [("NSWindowWillEnterFullScreenNotification", false), ("NSWindowDidExitFullScreenNotification", true)] {
                observe(name, RcBlock::new(move |note: *mut AnyObject| {
                    crate::appkit_guard::catch("fullscreen_titlebar::toolbar", || show_title_toolbar(note, visible));
                }));
            }
            let recount = |app: AppHandle<R>| RcBlock::new(move |_note: *mut AnyObject| {
                crate::appkit_guard::catch("fullscreen_titlebar::cover", || send_covers(&app));
            });
            for name in MOVED {
                observe(name, recount(app.clone()));
            }
            if let Some(spaces) = spaces.as_ref() {
                observe_in(spaces, SPACE_CHANGED, recount(app.clone()));
            }
        }
    }

    /// Показать или спрятать пустую панель заголовка у окна из уведомления.
    unsafe fn show_title_toolbar(note: *mut AnyObject, visible: bool) {
        unsafe {
            let Some(note) = note.as_ref() else { return };
            let window: *mut AnyObject = msg_send![note, object];
            let Some(window) = window.as_ref() else { return };
            let toolbar: *mut AnyObject = msg_send![window, toolbar];
            let Some(toolbar) = toolbar.as_ref() else { return };
            let id: *mut NSString = msg_send![toolbar, identifier];
            if id.as_ref().is_some_and(|id| id.to_string() == super::super::document_title::TITLE_TOOLBAR) {
                let _: () = msg_send![toolbar, setVisible: Bool::new(visible)];
            }
        }
    }

    fn send_covers<R: Runtime>(app: &AppHandle<R>) {
        let sent = app.state::<Sent>();
        let windows = app.webview_windows();
        sent.0.lock().retain_open(windows.keys().map(String::as_str));
        for (label, w) in windows {
            if !label.starts_with(super::super::EDITOR_PREFIX) {
                continue;
            }
            let Ok(ns) = w.ns_window() else { continue };
            // SAFETY: главный поток (наблюдатель на mainQueue), окно живо — оно в списке Tauri.
            let cover = unsafe { cover_of(ns) };
            if sent.0.lock().should_send(&label, cover) {
                let _ = w.emit_to(w.label(), COVER_EVENT, cover);
            }
        }
    }

    /// Сколько точек сверху окна `ns` закрывает полоса заголовка.
    unsafe fn cover_of(ns: *mut c_void) -> f64 {
        unsafe {
            let window = ns as *mut AnyObject;
            let Some(window) = window.as_ref() else { return 0.0 };
            let frame: NSRect = msg_send![window, frame];
            let top = frame.origin.y + frame.size.height;
            // Кнопка «Закрыть» живёт в строке заголовка: её окно — окно полосы.
            let close: *mut AnyObject = msg_send![window, standardWindowButton: 0usize];
            let bottom = close.as_ref().and_then(|close| {
                let bar: *mut AnyObject = msg_send![close, window];
                let bar = bar.as_ref()?;
                let visible: Bool = msg_send![bar, isVisible];
                if std::ptr::eq(bar, window) || !visible.as_bool() {
                    return None;
                }
                // Строка заголовка — вид, в котором лежат кнопки окна.
                let row: *mut AnyObject = msg_send![close, superview];
                let row = row.as_ref()?;
                let bounds: NSRect = msg_send![row, bounds];
                let in_bar: NSRect = msg_send![row, convertRect: bounds, toView: std::ptr::null::<AnyObject>()];
                let on_screen: NSRect = msg_send![bar, convertRectToScreen: in_bar];
                Some(on_screen.origin.y)
            });
            titlebar_cover(top, frame.size.height, bottom)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{titlebar_cover, SentCovers};

    #[test]
    fn sends_only_changes() {
        let mut sent = SentCovers::default();
        assert!(sent.should_send("doc-1", 58.0));
        assert!(!sent.should_send("doc-1", 58.0));
        assert!(sent.should_send("doc-1", 0.0));
    }

    #[test]
    fn resubscribed_page_gets_the_current_value_again() {
        // Страницу перезагрузили при выехавшем меню: прежнее 58 ей нужно снова.
        let mut sent = SentCovers::default();
        assert!(sent.should_send("doc-1", 58.0));
        sent.forget("doc-1");
        assert!(sent.should_send("doc-1", 58.0));
    }

    #[test]
    fn closed_windows_are_dropped() {
        let mut sent = SentCovers::default();
        sent.should_send("doc-1", 58.0);
        sent.should_send("doc-2", 58.0);
        sent.retain_open(["doc-2"]);
        assert!(sent.should_send("doc-1", 58.0));
        assert!(!sent.should_send("doc-2", 58.0));
    }

    #[test]
    fn ordinary_window_titlebar_covers_nothing() {
        assert_eq!(titlebar_cover(1260.0, 1260.0, None), 0.0);
    }

    #[test]
    fn hidden_fullscreen_titlebar_is_above_the_screen() {
        // Меню спрятано: полоса заголовка выше верха экрана.
        assert_eq!(titlebar_cover(1260.0, 1260.0, Some(1262.0)), 0.0);
    }

    #[test]
    fn revealed_menu_pushes_titlebar_over_the_page() {
        // Меню 30 + строка заголовка 28: полоса закрывает 58 точек сверху окна.
        assert_eq!(titlebar_cover(1260.0, 1260.0, Some(1202.0)), 58.0);
        assert_eq!(titlebar_cover(1260.0, 1260.0, Some(1201.6)), 58.0);
    }

    #[test]
    fn cover_never_exceeds_window() {
        assert_eq!(titlebar_cover(1260.0, 1260.0, Some(-5.0)), 1260.0);
        assert_eq!(titlebar_cover(1260.0, 1260.0, Some(f64::NAN)), 0.0);
    }
}
