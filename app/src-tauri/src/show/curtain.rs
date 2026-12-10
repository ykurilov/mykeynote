//! Чёрная шторка на старте и выходе полноэкранного показа, как у Keynote 14.5 (запись экрана g3 05.12):
//! Keynote кладёт поверх экрана чёрное окно, за 0,25 с гасит экран, под ним открывает показ
//! и за 0,3 с проявляет его; на выходе так же. Под шторкой открывается сцена показа и уходит
//! окно документа: зритель эфира не видит ни раздувания окон, ни мелькания других окон документа.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Monitor, Runtime, WebviewWindow};

/// За сколько шторка закрывает экран.
const CLOSE_TIME: Duration = Duration::from_millis(250);
/// За сколько шторка растворяется.
const OPEN_TIME: Duration = Duration::from_millis(300);
/// Шаг анимации шторки.
const FRAME: Duration = Duration::from_millis(16);
/// Как часто проверять готовность: каждый кадр, чтобы экран не стоял чёрным лишнего.
const POLL: Duration = FRAME;
/// Дольше этого шторка не держится, даже если готовности не дождались.
const WAIT_LIMIT: Duration = Duration::from_millis(2500);

/// Номер последней анимации: новая останавливает недоигранную прежнюю.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Прозрачность шторки на доле `t` пути от `from` к `to`. Ровно, без разгона: у Keynote
/// шторка за каждые 40 мс прибавляет одно и то же (0,17 → 0,30 → 0,50 → 0,64 → 0,77 → 0,90).
fn alpha_at(from: f64, to: f64, t: f64) -> f64 {
    from + (to - from) * t.clamp(0.0, 1.0)
}

/// Место экрана `monitor` в точках, от левого верхнего угла главного экрана.
fn monitor_rect(m: &Monitor) -> (f64, f64, f64, f64) {
    let scale = m.scale_factor();
    let pos = m.position().to_logical::<f64>(scale);
    let size = m.size().to_logical::<f64>(scale);
    (pos.x, pos.y, size.width, size.height)
}

/// Закрыть экран шторкой, затем выполнить `then` на главной нити.
pub(super) fn close<R: Runtime>(app: &AppHandle<R>, monitor: Option<&Monitor>, place: &'static str, then: impl FnOnce() + Send + 'static) {
    let rect = monitor.map(monitor_rect);
    let _ = app.run_on_main_thread(crate::appkit_guard::guarded("show/curtain: поставить шторку", move || platform::put(rect)));
    animate(app, 0.0, 1.0, CLOSE_TIME, place, Box::new(then));
}

/// Раствориться и убрать шторку.
pub(super) fn open<R: Runtime>(app: &AppHandle<R>) {
    animate(app, 1.0, 0.0, OPEN_TIME, "show/curtain: убрать шторку", Box::new(platform::remove));
}

/// Раствориться, когда `ready` (проверка на главной нити) скажет, что под шторкой всё готово:
/// сцена показа на месте с нарисованным слайдом или окно документа вернулось на экран. Дольше [`WAIT_LIMIT`] не ждём.
pub(super) fn open_when<R: Runtime>(app: &AppHandle<R>, ready: impl Fn() -> bool + Send + Sync + 'static) {
    open_when_then(app, ready, || ());
}

/// Как [`open_when`], а `after` выполнить на главной нити, когда шторка уже начала растворяться:
/// всё, что не нужно зрителю в первый кадр, не держит экран чёрным.
pub(super) fn open_when_then<R: Runtime>(app: &AppHandle<R>, ready: impl Fn() -> bool + Send + Sync + 'static, after: impl FnOnce() + Send + 'static) {
    let app = app.clone();
    let generation = GENERATION.load(Ordering::SeqCst);
    let ready = Arc::new(ready);
    std::thread::spawn(move || {
        let start = Instant::now();
        while start.elapsed() < WAIT_LIMIT {
            if GENERATION.load(Ordering::SeqCst) != generation {
                return;
            }
            let (tx, rx) = std::sync::mpsc::channel();
            let check = ready.clone();
            let _ = app.run_on_main_thread(move || {
                let _ = tx.send(crate::appkit_guard::catch("show/curtain: готово ли под шторкой", || check()).unwrap_or(false));
            });
            if rx.recv_timeout(Duration::from_secs(1)).unwrap_or(false) {
                break;
            }
            std::thread::sleep(POLL);
        }
        if GENERATION.load(Ordering::SeqCst) == generation {
            open(&app);
        }
        // Первый шаг растворения уже в очереди главной нити: `after` идёт за ним.
        let _ = app.run_on_main_thread(crate::appkit_guard::guarded("show/curtain: после начала растворения", after));
    });
}

/// Окно `w` уже на экране под шторкой: на текущем рабочем столе, видно, непрозрачно
/// (окно документа проявляется после перерисовки) и не в анимации — сцена показа уже ровно по экрану.
/// Закрыто ли окно другими, не смотрим: под непрозрачной шторкой macOS считает закрытым всё.
pub(super) fn on_screen<R: Runtime>(w: &WebviewWindow<R>) -> bool {
    platform::on_screen(w, super::stage::is_stage(w))
}

/// Провести прозрачность шторки от `from` к `to` за `time`, затем выполнить `then` на главной нити.
/// Анимацию, которую перебила новая, не доигрываем, но `then` выполняем: показ всё равно открывается или закрывается.
fn animate<R: Runtime>(app: &AppHandle<R>, from: f64, to: f64, time: Duration, place: &'static str, then: Box<dyn FnOnce() + Send>) {
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    let set_alpha = |app: &AppHandle<R>, alpha: f64| {
        let _ = app.run_on_main_thread(move || platform::set_alpha(alpha));
    };
    // Первый шаг — сразу, уже на кадр от начала, и в очередь главной нити раньше всего, что поставят
    // после: шторка не стоит лишний кадр на месте ни в начале, ни на стыке.
    let start = Instant::now() - FRAME;
    set_alpha(&app, alpha_at(from, to, FRAME.as_secs_f64() / time.as_secs_f64()));
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(FRAME);
            if GENERATION.load(Ordering::SeqCst) != generation {
                break;
            }
            let t = start.elapsed().as_secs_f64() / time.as_secs_f64();
            set_alpha(&app, alpha_at(from, to, t));
            if t >= 1.0 {
                break;
            }
        }
        let current = GENERATION.load(Ordering::SeqCst) == generation;
        // Убирать шторку, которую уже перехватила новая анимация, нельзя: она закрывает экран.
        let then: Box<dyn FnOnce() + Send> = if to == 0.0 && !current { Box::new(|| ()) } else { then };
        let _ = app.run_on_main_thread(crate::appkit_guard::guarded(place, then));
    });
}

#[cfg(target_os = "macos")]
mod platform {
    use std::cell::RefCell;
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use tauri::{Runtime, WebviewWindow};

    /// Уровень «щита» — выше всех окон, строки меню, Dock и сдвига рабочих столов.
    fn level() -> isize {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGShieldingWindowLevel() -> i32;
        }
        // SAFETY: функция без аргументов и состояния.
        unsafe { CGShieldingWindowLevel() as isize }
    }
    /// На всех рабочих столах и в полноэкранных пространствах, неподвижно, вне ⌘` и Exposé.
    const BEHAVIOR: usize = (1 << 0) | (1 << 4) | (1 << 6) | (1 << 8);

    thread_local! {
        static CURTAIN: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    }

    /// Поставить прозрачную чёрную шторку на экран `rect` (весь главный экран без него).
    pub fn put(rect: Option<(f64, f64, f64, f64)>) {
        // SAFETY: всё на главной нити; окно держит CURTAIN.
        unsafe {
            let screens: *mut AnyObject = msg_send![class!(NSScreen), screens];
            let primary: *mut AnyObject = msg_send![screens, firstObject];
            let Some(primary) = primary.as_ref() else { return };
            let primary_frame: NSRect = msg_send![primary, frame];
            let frame = match rect {
                // AppKit считает от левого нижнего угла главного экрана.
                Some((x, y, w, h)) => NSRect::new(NSPoint::new(x, primary_frame.size.height - y - h), NSSize::new(w, h)),
                None => primary_frame,
            };
            let existing = CURTAIN.with(|c| c.borrow().clone());
            let window = match existing {
                Some(w) => w,
                None => {
                    let alloc: Allocated<AnyObject> = msg_send![class!(NSWindow), alloc];
                    let Some(w): Option<Retained<AnyObject>> = msg_send![alloc, initWithContentRect: frame, styleMask: 0usize, backing: 2usize, defer: false] else { return };
                    let black: *mut AnyObject = msg_send![class!(NSColor), blackColor];
                    let _: () = msg_send![&*w, setReleasedWhenClosed: false];
                    let _: () = msg_send![&*w, setBackgroundColor: black];
                    let _: () = msg_send![&*w, setOpaque: false];
                    let _: () = msg_send![&*w, setHasShadow: false];
                    let _: () = msg_send![&*w, setIgnoresMouseEvents: true];
                    let _: () = msg_send![&*w, setAnimationBehavior: 2isize];
                    let _: () = msg_send![&*w, setLevel: level()];
                    let _: () = msg_send![&*w, setCollectionBehavior: BEHAVIOR];
                    let _: () = msg_send![&*w, setAlphaValue: 0.0f64];
                    CURTAIN.with(|c| *c.borrow_mut() = Some(w.clone()));
                    w
                }
            };
            let _: () = msg_send![&*window, setFrame: frame, display: true];
            let _: () = msg_send![&*window, orderFrontRegardless];
        }
    }

    pub fn set_alpha(alpha: f64) {
        CURTAIN.with(|c| {
            if let Some(w) = c.borrow().as_ref() {
                // SAFETY: живое окно шторки, главная нить.
                unsafe {
                    let _: () = msg_send![&**w, setAlphaValue: alpha];
                }
            }
        });
    }

    pub fn remove() {
        if let Some(w) = CURTAIN.with(|c| c.borrow_mut().take()) {
            // SAFETY: живое окно шторки, главная нить; отпускает его Retained.
            unsafe {
                let _: () = msg_send![&*w, orderOut: std::ptr::null::<AnyObject>()];
                let _: () = msg_send![&*w, close];
            }
        }
    }

    pub fn on_screen<R: Runtime>(w: &WebviewWindow<R>, fills_screen: bool) -> bool {
        let Ok(ns) = w.ns_window() else { return false };
        // SAFETY: живое NSWindow окна, главная нить.
        unsafe {
            let Some(ns) = (ns as *const AnyObject).as_ref() else { return false };
            let on_space: bool = msg_send![ns, isOnActiveSpace];
            let visible: bool = msg_send![ns, isVisible];
            let alpha: f64 = msg_send![ns, alphaValue];
            let in_place = !fills_screen || {
                let frame: NSRect = msg_send![ns, frame];
                let screen: *mut AnyObject = msg_send![ns, screen];
                screen.as_ref().is_some_and(|screen| {
                    let sf: NSRect = msg_send![screen, frame];
                    frame.origin.x == sf.origin.x && frame.origin.y == sf.origin.y && frame.size.width == sf.size.width && frame.size.height == sf.size.height
                })
            };
            on_space && visible && alpha >= 1.0 && in_place
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use tauri::{Runtime, WebviewWindow};

    pub fn put(_rect: Option<(f64, f64, f64, f64)>) {}
    pub fn set_alpha(_alpha: f64) {}
    pub fn remove() {}
    pub fn on_screen<R: Runtime>(w: &WebviewWindow<R>, _fills_screen: bool) -> bool {
        w.is_visible().unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::alpha_at;

    #[test]
    fn curtain_starts_and_ends_exactly_and_never_overshoots() {
        assert_eq!(alpha_at(0.0, 1.0, 0.0), 0.0);
        assert_eq!(alpha_at(0.0, 1.0, 1.0), 1.0);
        assert_eq!(alpha_at(1.0, 0.0, 1.7), 0.0);
        let mut last = 0.0;
        for i in 0..=20 {
            let a = alpha_at(0.0, 1.0, i as f64 / 20.0);
            assert!((0.0..=1.0).contains(&a) && a >= last);
            last = a;
        }
    }

    #[test]
    fn curtain_changes_evenly_like_keynote() {
        assert!((alpha_at(0.0, 1.0, 0.5) - 0.5).abs() < 1e-9);
        assert!((alpha_at(1.0, 0.0, 0.25) - 0.75).abs() < 1e-9);
    }
}
