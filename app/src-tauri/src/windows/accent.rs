//! Акцент системы (Настройки → Оформление) для интерфейса окон.
//!
//! CSS `AccentColor` в веб-виде берёт цвет один раз и не меняется, пока
//! окно открыто. Keynote же перекрашивается сразу. Поэтому окно само
//! читает `controlAccentColor` — для светлой и тёмной темы — и шлёт его в
//! интерфейс при каждой смене акцента (событие [`ACCENT_EVENT`]).
use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};

/// Событие Tauri с новым [`SystemAccent`].
pub const ACCENT_EVENT: &str = "system-accent";

/// Акцент системы в sRGB, `#rrggbb`: в светлой и в тёмной теме он разный.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SystemAccent {
    pub light: String,
    pub dark: String,
}

/// Текущий акцент системы. Не macOS — `None`: интерфейс берёт `AccentColor`.
#[tauri::command]
pub fn window_system_accent() -> Option<SystemAccent> {
    read()
}

/// Следить за сменой акцента и сообщать окнам.
pub fn watch<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    macos::watch(app.clone());
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

#[allow(dead_code)]
fn emit<R: Runtime>(app: &AppHandle<R>) {
    if let Some(accent) = read() {
        let _ = app.emit(ACCENT_EVENT, accent);
    }
}

fn read() -> Option<SystemAccent> {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: только чтение цветов AppKit; вызывается на главном потоке
        // (команды Tauri синхронные — тоже на главном).
        unsafe { Some(SystemAccent { light: macos::accent("NSAppearanceNameAqua")?, dark: macos::accent("NSAppearanceNameDarkAqua")? }) }
    }
    #[cfg(not(target_os = "macos"))]
    None
}

/// `#rrggbb` из компонент 0…1.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn hex(r: f64, g: f64, b: f64) -> String {
    let c = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", c(r), c(g), c(b))
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::Cell;
    use std::rc::Rc;

    use block2::RcBlock;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;
    use tauri::{AppHandle, Runtime};

    /// `controlAccentColor` в оформлении `appearance` (например, тёмном).
    pub unsafe fn accent(appearance: &str) -> Option<String> {
        let name = NSString::from_str(appearance);
        let appearance: *mut AnyObject = msg_send![class!(NSAppearance), appearanceNamed: &*name];
        let appearance = appearance.as_ref()?;
        let out = Rc::new(Cell::new(None));
        let sink = out.clone();
        let block = RcBlock::new(move || sink.set(current_accent()));
        let _: () = msg_send![appearance, performAsCurrentDrawingAppearance: &*block];
        out.take()
    }

    unsafe fn current_accent() -> Option<String> {
        let color: *mut AnyObject = msg_send![class!(NSColor), controlAccentColor];
        let srgb: *mut AnyObject = msg_send![class!(NSColorSpace), sRGBColorSpace];
        let color: *mut AnyObject = msg_send![color.as_ref()?, colorUsingColorSpace: srgb];
        let color = color.as_ref()?;
        let r: f64 = msg_send![color, redComponent];
        let g: f64 = msg_send![color, greenComponent];
        let b: f64 = msg_send![color, blueComponent];
        Some(super::hex(r, g, b))
    }

    pub fn watch<R: Runtime>(app: AppHandle<R>) {
        // Смена акцента: системные цвета приложения и общее уведомление macOS.
        // SAFETY: подписка на главном потоке (setup), наблюдатели живут до выхода.
        unsafe {
            let local: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            let shared: *mut AnyObject = msg_send![class!(NSDistributedNotificationCenter), defaultCenter];
            let main: *mut AnyObject = msg_send![class!(NSOperationQueue), mainQueue];
            for (center, name) in [(local, "NSSystemColorsDidChangeNotification"), (shared, "AppleColorPreferencesChangedNotification")] {
                let Some(center) = center.as_ref() else { continue };
                let app = app.clone();
                let block = RcBlock::new(move |_note: *mut AnyObject| super::emit(&app));
                let name = NSString::from_str(name);
                let observer: *mut AnyObject = msg_send![center, addObserverForName: &*name, object: std::ptr::null::<AnyObject>(), queue: main, usingBlock: &*block];
                // Наблюдатель нужен до выхода из приложения.
                std::mem::forget(observer);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::hex;

    #[test]
    fn hex_rounds_and_clamps_components() {
        assert_eq!(hex(0.0, 0.5, 1.0), "#0080ff");
        assert_eq!(hex(-0.1, 1.2, 0.2), "#00ff33");
    }
}
