//! Кружок колодца цвета: системная панель «Цвета» с «Непрозрачностью», как в Keynote.
//!
//! Окно открывает панель с цветом колодца; выбор в панели приходит окну, которое
//! открыло её последним, событием [`COLOR_PANEL_EVENT`] со строкой `#rrggbb` или
//! `#rrggbbaa`; панель закрыли — событие [`COLOR_PANEL_CLOSED_EVENT`]. Получатель панели — свой объект, а не цепочка ответчиков: иначе
//! `changeColor:` ушёл бы в поле ввода WebKit.

/// Событие Tauri с выбранным цветом.
pub const COLOR_PANEL_EVENT: &str = "color-panel-change";
/// Событие Tauri: панель закрыли (колодец, который её открыл, больше не отмечен).
pub const COLOR_PANEL_CLOSED_EVENT: &str = "color-panel-closed";

/// Цвет панели (Display P3 — как у Keynote, доли 0..1) в строку модели.
pub fn hex_of(r: f64, g: f64, b: f64, a: f64) -> String {
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let (r, g, b, a) = (byte(r), byte(g), byte(b), byte(a));
    if a == 255 { format!("#{r:02x}{g:02x}{b:02x}") } else { format!("#{r:02x}{g:02x}{b:02x}{a:02x}") }
}

/// Строка модели в доли 0..1; неверная — `None`.
pub fn rgba_of(hex: &str) -> Option<[f64; 4]> {
    let h = hex.strip_prefix('#')?;
    let byte = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok().map(|v| v as f64 / 255.0);
    match h.len() {
        6 => Some([byte(0)?, byte(2)?, byte(4)?, 1.0]),
        8 => Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?]),
        _ => None,
    }
}

/// Где поставить панель при первом открытии: правый край и верх в точках окна (от левого верхнего угла).
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct PanelPlace {
    pub right: f64,
    pub top: f64,
}

/// Заголовок панели: у колодца заливки Keynote пишет название заливки, иначе — «Цвета».
pub fn panel_title(title: Option<String>) -> String {
    title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| "Цвета".to_owned())
}

/// У Keynote панель «Цвета» на столько выше системной: виден лишний ряд образцов (замер Mac).
pub const TALLER_THAN_DEFAULT: f64 = 20.0;

/// Левый верхний угол панели на экране (начало координат экрана снизу слева).
/// `window` — рамка окна на экране: x, y низа, ширина, высота.
pub fn panel_top_left(window: [f64; 4], place: PanelPlace, panel_width: f64) -> (f64, f64) {
    let [x, y, _, h] = window;
    (x + place.right - panel_width, y + h - place.top)
}

/// Рамку можно отдать AppKit: все числа конечны, ширина и высота больше нуля
/// (NaN или пустая рамка в `setFrame:display:` — исключение AppKit).
pub fn usable_frame([x, y, w, h]: [f64; 4]) -> bool {
    [x, y, w, h].iter().all(|v| v.is_finite()) && w > 0.0 && h > 0.0
}

/// Показать панель «Цвета» с цветом колодца окна, которое её открыло. Как у Keynote:
/// впервые — у колодца, левее инспектора; дальше система помнит, куда её передвинули.
#[tauri::command]
pub fn window_color_panel_show<R: tauri::Runtime>(window: tauri::Window<R>, color: String, place: Option<PanelPlace>, title: Option<String>) {
    #[cfg(target_os = "macos")]
    {
        use tauri::Emitter;
        let Some(rgba) = rgba_of(&color) else { return };
        let ns_window = window.ns_window().ok().map(|p| p as usize);
        let target = window.clone();
        let sink: Sink = Box::new(move |change| {
            let _ = match change {
                PanelChange::Color(hex) => target.emit_to(target.label(), COLOR_PANEL_EVENT, hex),
                PanelChange::Closed => target.emit_to(target.label(), COLOR_PANEL_CLOSED_EVENT, ()),
            };
        });
        let title = panel_title(title);
        let _ = window.run_on_main_thread(crate::appkit_guard::guarded("windows/color_panel::window_color_panel_show", move || macos::show(sink, ns_window, rgba, place, &title)));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (window, color, place, title);
}

/// ⇧⌘C, как у Keynote: открытую панель спрятать (колодец, которому она служит, остаётся
/// отмеченным), спрятанную — показать снова, если `reopen`. `false` — панели нет и
/// показывать её снова не просили: окно откроет её само.
#[tauri::command]
pub async fn window_color_panel_toggle<R: tauri::Runtime>(window: tauri::Window<R>, reopen: bool) -> bool {
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        if window.run_on_main_thread(crate::appkit_guard::guarded("windows/color_panel::window_color_panel_toggle", move || {
            let _ = tx.send(macos::toggle(reopen));
        })).is_err() {
            return false;
        }
        tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(false)).await.unwrap_or(false)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, reopen);
        false
    }
}

/// Что панель сообщает окну, которое открыло её последним.
enum PanelChange {
    Color(String),
    Closed,
}

type Sink = Box<dyn Fn(PanelChange) + Send>;

#[cfg(target_os = "macos")]
mod macos {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Mutex, OnceLock};

    use objc2::runtime::{AnyObject, Bool, ClassBuilder, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_foundation::{NSPoint, NSRect, NSString};

    use super::{PanelChange, PanelPlace, Sink};

    /// Под этим ключом AppKit помнит рамку панели «Цвета» (`setFrameAutosaveName`).
    const SAVED_FRAME_KEY: &str = "NSWindow Frame NSColorPanel";

    /// Окно, которое открыло панель последним (`NSWindow` как число), и куда слать ему события.
    static CURRENT: Mutex<Option<(Option<usize>, Sink)>> = Mutex::new(None);
    /// Цвет ставим сами: панель не должна вернуть его окну как правку.
    static SETTING: AtomicBool = AtomicBool::new(false);

    pub fn show(sink: Sink, ns_window: Option<usize>, [r, g, b, a]: [f64; 4], place: Option<PanelPlace>, title: &str) {
        let first_place = ns_window.zip(place);
        let previous = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).replace((ns_window, sink));
        // Панель ушла к другому окну: колодец прежнего окна больше не отмечен.
        if let Some((owner, old)) = previous {
            if owner != ns_window {
                old(PanelChange::Closed);
            }
        }
        // SAFETY: главный поток; общая панель живёт, пока живо приложение.
        unsafe {
            // Смотрим до первого обращения к панели: создаваясь, она сразу записывает свою рамку.
            let fresh = !PANEL_CREATED.swap(true, Ordering::SeqCst) && !frame_saved();
            let first = first_place.filter(|_| fresh);
            let panel: *mut AnyObject = msg_send![class!(NSColorPanel), sharedColorPanel];
            let Some(panel) = panel.as_ref() else { return };
            let _: () = msg_send![panel, setShowsAlpha: Bool::YES];
            let _: () = msg_send![panel, setTitle: &*NSString::from_str(title)];
            let _: () = msg_send![panel, setContinuous: Bool::YES];
            let _: () = msg_send![panel, setTarget: receiver()];
            let _: () = msg_send![panel, setAction: sel!(mkChangeColor:)];
            watch_close(panel);
            // Числа документа — Display P3, как у Keynote: панель показывает тот же цвет, что слайд.
            let color: *mut AnyObject = msg_send![class!(NSColor), colorWithDisplayP3Red: r, green: g, blue: b, alpha: a];
            SETTING.store(true, Ordering::SeqCst);
            let _: () = msg_send![panel, setColor: color];
            SETTING.store(false, Ordering::SeqCst);
            let _: () = msg_send![panel, orderFront: std::ptr::null::<AnyObject>()];
            // После показа: при первом показе система ставит панель на своё место.
            if let Some((ns_window, place)) = first {
                place_first_time(panel, ns_window as *mut AnyObject, place);
            }
        }
    }

    /// Спрятать открытую панель без закрытия (без `willClose`: колодец остаётся отмеченным)
    /// или показать спрятанную снова.
    pub fn toggle(reopen: bool) -> bool {
        if !PANEL_CREATED.load(Ordering::SeqCst) {
            return false;
        }
        // SAFETY: главный поток; общая панель уже создана.
        unsafe {
            let panel: *mut AnyObject = msg_send![class!(NSColorPanel), sharedColorPanel];
            let Some(panel) = panel.as_ref() else { return false };
            let visible: Bool = msg_send![panel, isVisible];
            if visible.as_bool() {
                let _: () = msg_send![panel, orderOut: std::ptr::null::<AnyObject>()];
                return true;
            }
            if reopen {
                let _: () = msg_send![panel, orderFront: std::ptr::null::<AnyObject>()];
                return true;
            }
            false
        }
    }

    /// Панель уже создавалась в этом запуске программы.
    static PANEL_CREATED: AtomicBool = AtomicBool::new(false);

    /// Система помнит рамку панели с прошлых запусков: тогда панель там, куда её унесли.
    unsafe fn frame_saved() -> bool {
        unsafe {
            let defaults: *mut AnyObject = msg_send![class!(NSUserDefaults), standardUserDefaults];
            let key = NSString::from_str(SAVED_FRAME_KEY);
            let saved: *mut AnyObject = msg_send![defaults, objectForKey: &*key];
            !saved.is_null()
        }
    }

    /// Первое место панели — у колодца, левее инспектора, как у Keynote.
    unsafe fn place_first_time(panel: &AnyObject, ns_window: *mut AnyObject, place: PanelPlace) {
        unsafe {
            let Some(window) = ns_window.as_ref() else { return };
            let w: NSRect = msg_send![window, frame];
            let p: NSRect = msg_send![panel, frame];
            let (x, top) = super::panel_top_left([w.origin.x, w.origin.y, w.size.width, w.size.height], place, p.size.width);
            let size = objc2_foundation::NSSize::new(p.size.width, p.size.height + super::TALLER_THAN_DEFAULT);
            if !super::usable_frame([w.origin.x, w.origin.y, w.size.width, w.size.height]) || !super::usable_frame([x, top - size.height, size.width, size.height]) {
                return;
            }
            let mut frame = NSRect::new(NSPoint::new(x, top - size.height), size);
            let screen: *mut AnyObject = msg_send![window, screen];
            if !screen.is_null() {
                frame = msg_send![panel, constrainFrameRect: frame, toScreen: screen];
            }
            if super::usable_frame([frame.origin.x, frame.origin.y, frame.size.width, frame.size.height]) {
                let _: () = msg_send![panel, setFrame: frame, display: Bool::YES];
            }
        }
    }

    /// Один раз подписаться на закрытие панели.
    unsafe fn watch_close(panel: &AnyObject) {
        static WATCHING: AtomicBool = AtomicBool::new(false);
        if WATCHING.swap(true, Ordering::SeqCst) {
            return;
        }
        unsafe {
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            let name = NSString::from_str("NSWindowWillCloseNotification");
            let _: () = msg_send![center, addObserver: receiver(), selector: sel!(mkPanelWillClose:), name: &*name, object: panel];
        }
    }

    fn receiver() -> *mut AnyObject {
        static RECEIVER: OnceLock<usize> = OnceLock::new();
        *RECEIVER.get_or_init(|| {
            let mut b = ClassBuilder::new(c"MKColorPanelReceiver", class!(NSObject)).expect("класс MKColorPanelReceiver");
            // SAFETY: метод с сигнатурой действия AppKit (self, _cmd, sender).
            unsafe {
                b.add_method(sel!(mkChangeColor:), on_change_color as unsafe extern "C-unwind" fn(_, _, _));
                b.add_method(sel!(mkPanelWillClose:), on_panel_will_close as unsafe extern "C-unwind" fn(_, _, _));
                let class = b.register();
                let obj: *mut AnyObject = msg_send![class, new];
                obj as usize
            }
        }) as *mut AnyObject
    }

    unsafe extern "C-unwind" fn on_panel_will_close(_: &AnyObject, _: Sel, _: *mut AnyObject) {
        let _ = crate::appkit_guard::catch("панель «Цвета»: закрывается", panel_will_close);
    }

    fn panel_will_close() {
        if let Some((_, sink)) = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            sink(PanelChange::Closed);
        }
    }

    unsafe extern "C-unwind" fn on_change_color(_: &AnyObject, _: Sel, sender: *mut AnyObject) {
        let _ = crate::appkit_guard::catch("панель «Цвета»: выбран цвет", || unsafe { change_color(sender) });
    }

    unsafe fn change_color(sender: *mut AnyObject) {
        if SETTING.load(Ordering::SeqCst) {
            return;
        }
        unsafe {
            let Some(panel) = sender.as_ref() else { return };
            let color: *mut AnyObject = msg_send![panel, color];
            // Числа в P3 — те же, что увидит слайд; без второго пересчёта.
            let space: *mut AnyObject = msg_send![class!(NSColorSpace), displayP3ColorSpace];
            let p3: *mut AnyObject = msg_send![color, colorUsingColorSpace: space];
            let Some(c) = p3.as_ref() else { return };
            let (r, g, b, a): (f64, f64, f64, f64) = (msg_send![c, redComponent], msg_send![c, greenComponent], msg_send![c, blueComponent], msg_send![c, alphaComponent]);
            if let Some((_, sink)) = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                sink(PanelChange::Color(super::hex_of(r, g, b, a)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn цвет_панели_в_строку_модели() {
        assert_eq!(hex_of(1.0, 1.0, 1.0, 1.0), "#ffffff");
        assert_eq!(hex_of(0.0, 0.5, 1.0, 0.5), "#0080ff80");
        assert_eq!(hex_of(1.2, -0.1, 0.0, 1.0), "#ff0000");
    }

    #[test]
    fn строка_модели_в_доли() {
        assert_eq!(rgba_of("#ff0000"), Some([1.0, 0.0, 0.0, 1.0]));
        assert_eq!(rgba_of("#00000080").map(|c| (c[3] * 255.0).round()), Some(128.0));
        assert_eq!(rgba_of("red"), None);
        assert_eq!(rgba_of("#12345"), None);
    }

    #[test]
    fn первое_место_панели_от_рамки_окна() {
        // окно 1400 × 900 с левым верхним углом (100, 60) на экране высотой 1260
        let window = [100.0, 1260.0 - 60.0 - 900.0, 1400.0, 900.0];
        let place = PanelPlace { right: 1065.0, top: 660.0 };
        assert_eq!(panel_top_left(window, place, 266.0), (899.0, 1260.0 - 720.0));
    }

    #[test]
    fn рамка_панели_только_конечная_и_непустая() {
        assert!(usable_frame([10.0, 20.0, 266.0, 400.0]));
        assert!(!usable_frame([f64::NAN, 20.0, 266.0, 400.0]));
        assert!(!usable_frame([10.0, f64::INFINITY, 266.0, 400.0]));
        assert!(!usable_frame([10.0, 20.0, 0.0, 400.0]));
        assert!(!usable_frame([10.0, 20.0, 266.0, -1.0]));
    }

    #[test]
    fn заголовок_панели_как_у_keynote() {
        assert_eq!(panel_title(Some("Заливка цветом".into())), "Заливка цветом");
        assert_eq!(panel_title(None), "Цвета");
        assert_eq!(panel_title(Some(" ".into())), "Цвета");
    }

    #[test]
    fn туда_и_обратно() {
        for hex in ["#73bff9", "#1e4c7c80", "#000000"] {
            let [r, g, b, a] = rgba_of(hex).unwrap();
            assert_eq!(hex_of(r, g, b, a), hex);
        }
    }
}
