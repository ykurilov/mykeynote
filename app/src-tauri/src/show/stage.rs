//! Сцена полноэкранного показа, как у Keynote 14.5 (запись экрана g3 05.12): не полный экран macOS
//! со своим пространством, а окно без рамки ровно по экрану, над обычными окнами (уровень 9),
//! строка меню и Dock спрятаны, пока программа впереди. Нет ни раздувания окна, ни сдвига
//! рабочих столов. Другая программа впереди — сцена уходит с экрана и возвращается с нашей;
//! строку меню и Dock macOS возвращает сама и при выходе, и при падении программы.

use tauri::{AppHandle, Manager, Monitor, Runtime, WebviewWindow, WebviewWindowBuilder};

/// Уровень окон показа Keynote 14.5 (замер): над обычными и плавающими окнами, под строкой меню.
const STAGE_LEVEL: isize = 9;

/// Режимы программы на время показа: Dock и строка меню спрятаны (NSApplicationPresentationHideDock | HideMenuBar).
const HIDE_DOCK: usize = 1 << 1;
const HIDE_MENU_BAR: usize = 1 << 3;
pub(super) const SHOW_PRESENTATION: usize = HIDE_DOCK | HIDE_MENU_BAR;

/// Метка окна сцены: только окно показа «во весь экран», не «В окне».
static STAGE: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);

/// Место экрана в точках от левого верхнего угла главного экрана: сцена занимает его целиком.
pub(super) fn screen_rect(m: &Monitor) -> (f64, f64, f64, f64) {
    let scale = m.scale_factor();
    let pos = m.position().to_logical::<f64>(scale);
    let size = m.size().to_logical::<f64>(scale);
    (pos.x, pos.y, size.width, size.height)
}

/// Место `rect` (точки от левого верхнего угла главного экрана) в счёте AppKit — от левого нижнего
/// угла главного экрана высотой `primary_height`: (x, y низа, ширина, высота).
pub(super) fn appkit_frame((x, y, w, h): (f64, f64, f64, f64), primary_height: f64) -> (f64, f64, f64, f64) {
    (x, primary_height - y - h, w, h)
}

/// Прозрачность сцены и пропускает ли она щелчки: прозрачная, пока шторка закрывает экран, —
/// щелчок в это время не листает показ, которого ещё не видно.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn stage_look(opaque: bool) -> (f64, bool) {
    if opaque { (1.0, false) } else { (0.0, true) }
}

/// Окно показа на весь экран `m` (без него — на главный): без рамки, без тени, без смены размера.
/// Создаётся спрятанным: [`prepare`] ставит его на место прозрачным, [`enter`] делает видимым.
pub(super) fn build<'a, R: Runtime, M: Manager<R>>(b: WebviewWindowBuilder<'a, R, M>, m: Option<&Monitor>) -> WebviewWindowBuilder<'a, R, M> {
    let b = b.visible(false).decorations(false).shadow(false).resizable(false).maximizable(false).minimizable(false);
    match m.map(screen_rect) {
        Some((x, y, w, h)) => b.position(x, y).inner_size(w, h),
        None => b.maximized(true),
    }
}

/// Поставить сцену на экран `m` прозрачной, пока шторка закрывает экран: показ рисует первый слайд
/// заранее, и после шторки он сразу готов (у Keynote между затемнением и проявлением ≈50 мс).
pub(super) fn prepare<R: Runtime>(w: &WebviewWindow<R>, m: Option<&Monitor>) {
    platform::make_stage(w, m.map(screen_rect));
    platform::set_opaque(w, false);
    // После make_stage в очереди главной нити: окно появляется сразу ровно по экрану, без раздувания.
    let _ = w.show();
}

/// Сделать готовое окно сценой: уровень Keynote, ровно по экрану, уходит с экрана вместе с программой;
/// строка меню и Dock прячутся.
pub(super) fn enter<R: Runtime>(app: &AppHandle<R>, w: &WebviewWindow<R>, m: Option<&Monitor>) {
    *STAGE.lock() = Some(w.label().to_string());
    set_presentation(app, SHOW_PRESENTATION);
    // Сцену закрыли в обход остановки показа — строка меню и Dock всё равно возвращаются.
    let (app2, label) = (app.clone(), w.label().to_string());
    w.on_window_event(move |e| {
        if matches!(e, tauri::WindowEvent::Destroyed) {
            leave_stage(&app2, &label);
        }
    });
    platform::make_stage(w, m.map(screen_rect));
    platform::set_opaque(w, true);
    let _ = w.show();
}

/// Перенести сцену на экран `m` (X при двух экранах).
pub(super) fn move_to<R: Runtime>(w: &WebviewWindow<R>, m: &Monitor) {
    platform::make_stage(w, Some(screen_rect(m)));
}

/// Показ кончился: строка меню и Dock снова видны.
pub(super) fn leave<R: Runtime>(app: &AppHandle<R>) {
    if STAGE.lock().take().is_some() {
        set_presentation(app, 0);
    }
}

/// Закрыто окно `label`: если это сцена, показ для строки меню и Dock кончился.
fn leave_stage<R: Runtime>(app: &AppHandle<R>, label: &str) {
    let mut stage = STAGE.lock();
    if stage.as_deref() == Some(label) {
        *stage = None;
        drop(stage);
        set_presentation(app, 0);
    }
}

fn set_presentation<R: Runtime>(app: &AppHandle<R>, options: usize) {
    let _ = app.run_on_main_thread(crate::appkit_guard::guarded("show/stage: строка меню и Dock", move || platform::set_presentation(options)));
}

/// Окно — сцена идущего полноэкранного показа.
pub(super) fn is_stage<R: Runtime>(w: &WebviewWindow<R>) -> bool {
    STAGE.lock().as_deref() == Some(w.label())
}

/// Сцена идущего полноэкранного показа, если она на экране.
pub(super) fn current<R: Runtime>(app: &AppHandle<R>) -> Option<WebviewWindow<R>> {
    let label = STAGE.lock().clone()?;
    app.get_webview_window(&label).filter(|w| w.is_visible().unwrap_or(false))
}

#[cfg(target_os = "macos")]
mod platform {
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use tauri::{Runtime, WebviewWindow};

    /// Не уходит в полный экран macOS и не попадает в ⌘`.
    const BEHAVIOR: usize = (1 << 6) | (1 << 9);

    pub fn set_presentation(options: usize) {
        // SAFETY: NSApp живёт всю программу; вызов на главной нити.
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            if let Some(app) = app.as_ref() {
                let _: () = msg_send![app, setPresentationOptions: options];
            }
        }
    }

    /// Прозрачная сцена стоит на экране и рисует, но не видна и не ловит щелчки.
    pub fn set_opaque<R: Runtime>(w: &WebviewWindow<R>, opaque: bool) {
        let (alpha, ignores_mouse) = super::stage_look(opaque);
        crate::show::window_mode::with_ns_window(w, "сцена показа: прозрачность", move |ns| {
            // SAFETY: живое NSWindow окна показа, главная нить.
            unsafe {
                let _: () = msg_send![ns, setIgnoresMouseEvents: Bool::new(ignores_mouse)];
                let _: () = msg_send![ns, setAlphaValue: alpha];
            }
        });
    }

    pub fn make_stage<R: Runtime>(w: &WebviewWindow<R>, rect: Option<(f64, f64, f64, f64)>) {
        crate::show::window_mode::with_ns_window(w, "сцена показа", move |ns| {
            // SAFETY: живое NSWindow окна показа, главная нить.
            unsafe {
                let _: () = msg_send![ns, setLevel: super::STAGE_LEVEL];
                let _: () = msg_send![ns, setCollectionBehavior: BEHAVIOR];
                let _: () = msg_send![ns, setHidesOnDeactivate: Bool::YES];
                let _: () = msg_send![ns, setAnimationBehavior: 2isize];
                let screens: *mut AnyObject = msg_send![class!(NSScreen), screens];
                let primary: *mut AnyObject = msg_send![screens, firstObject];
                let Some(primary) = primary.as_ref() else { return };
                let primary_frame: NSRect = msg_send![primary, frame];
                let frame = match rect {
                    Some(rect) => {
                        let (x, y, w, h) = super::appkit_frame(rect, primary_frame.size.height);
                        NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
                    }
                    None => primary_frame,
                };
                let _: () = msg_send![ns, setFrame: frame, display: true];
            }
        });
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use tauri::{Runtime, WebviewWindow};

    pub fn set_presentation(_options: usize) {}
    pub fn set_opaque<R: Runtime>(_w: &WebviewWindow<R>, _opaque: bool) {}
    pub fn make_stage<R: Runtime>(_w: &WebviewWindow<R>, _rect: Option<(f64, f64, f64, f64)>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn show_hides_dock_and_menu_bar_and_nothing_else() {
        // macOS принимает «спрятать строку меню» только вместе со «спрятать Dock».
        assert_eq!(SHOW_PRESENTATION, 2 | 8);
    }

    #[test]
    fn stage_is_above_ordinary_and_floating_windows_but_below_menu_bar() {
        // NSFloatingWindowLevel 3, NSMainMenuWindowLevel 24.
        const { assert!(STAGE_LEVEL > 3 && STAGE_LEVEL < 24) };
    }

    #[test]
    fn transparent_stage_lets_clicks_through_and_visible_stage_takes_them() {
        assert_eq!(stage_look(false), (0.0, true));
        assert_eq!(stage_look(true), (1.0, false));
    }

    #[test]
    fn stage_covers_whole_screen_on_any_display() {
        // Главный экран 2240×1260.
        assert_eq!(appkit_frame((0.0, 0.0, 2240.0, 1260.0), 1260.0), (0.0, 0.0, 2240.0, 1260.0));
        // Внешний 1920×1080 справа, верхние края вровень.
        assert_eq!(appkit_frame((2240.0, 0.0, 1920.0, 1080.0), 1260.0), (2240.0, 180.0, 1920.0, 1080.0));
        // Внешний слева, ниже главного.
        assert_eq!(appkit_frame((-1920.0, 300.0, 1920.0, 1080.0), 1260.0), (-1920.0, -120.0, 1920.0, 1080.0));
        // Внешний над главным.
        assert_eq!(appkit_frame((0.0, -1080.0, 1920.0, 1080.0), 1260.0), (0.0, 1260.0, 1920.0, 1080.0));
    }
}
