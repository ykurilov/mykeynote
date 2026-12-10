//! «Формат → Шрифт → Показать шрифты» (⌘T): системная панель шрифтов macOS.
//!
//! Окно сообщает шрифт выделения ([`FontFace`]); панель показывает его.
//! Выбор в панели AppKit присылает как `changeFont:` — получатель здесь
//! переводит его в правку стиля символов и шлёт окну событием
//! [`FONT_PANEL_EVENT`] только изменённые поля: смена кегля не сбивает
//! разные шрифты в выделении.
use serde::{Deserialize, Serialize};

/// Событие Tauri с правкой стиля символов ([`FontPatch`]).
pub const FONT_PANEL_EVENT: &str = "font-panel-change";

/// Шрифт, как его видят панель и стиль символов. Пустое поле — в выделении разное.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontFace {
    pub font_family: Option<String>,
    pub font_size: Option<f64>,
    /// 100..900, как `fontWeight` стиля символов.
    pub font_weight: Option<u16>,
    pub italic: Option<bool>,
}

/// Правка стиля символов: только то, что сменили в панели.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_weight: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
}

impl FontPatch {
    pub fn is_empty(&self) -> bool {
        *self == FontPatch::default()
    }
}

fn changed<T: PartialEq + Clone>(a: &Option<T>, b: &Option<T>) -> Option<T> {
    if a != b { b.clone() } else { None }
}

/// Что изменилось между шрифтом до панели и после.
pub fn patch(before: &FontFace, after: &FontFace) -> FontPatch {
    let font_weight = changed(&before.font_weight, &after.font_weight);
    FontPatch {
        font_family: changed(&before.font_family, &after.font_family),
        font_size: match (before.font_size, after.font_size) {
            (Some(a), Some(b)) if (a - b).abs() < 0.01 => None,
            (_, b) => b,
        },
        bold: font_weight.map(|w| w >= 600),
        font_weight,
        italic: changed(&before.italic, &after.italic),
    }
}

/// Насыщенность AppKit (0..15, 5 — обычный, 9 — жирный) в 100..900.
pub fn css_weight(appkit: isize) -> u16 {
    match appkit {
        ..=2 => 100,
        3 => 200,
        4 => 300,
        5 => 400,
        6 | 7 => 500,
        8 => 600,
        9 => 700,
        10 => 800,
        _ => 900,
    }
}

/// 100..900 в насыщенность AppKit.
pub fn appkit_weight(css: u16) -> isize {
    match css {
        ..=150 => 2,
        151..=250 => 3,
        251..=350 => 4,
        351..=450 => 5,
        451..=550 => 6,
        551..=650 => 8,
        651..=750 => 9,
        751..=850 => 10,
        _ => 12,
    }
}

/// Показать панель шрифтов с шрифтом выделения окна, которое её открыло.
#[tauri::command]
pub fn window_font_panel_show<R: tauri::Runtime>(window: tauri::Window<R>, face: FontFace) {
    #[cfg(target_os = "macos")]
    macos::show(sink(window), face);
    #[cfg(not(target_os = "macos"))]
    let _ = (window, face);
}

/// Выделение сменилось: панель показывает его шрифт (если открыта).
#[tauri::command]
pub fn window_font_panel_select<R: tauri::Runtime>(window: tauri::Window<R>, face: FontFace) {
    #[cfg(target_os = "macos")]
    macos::select(sink(window), face);
    #[cfg(not(target_os = "macos"))]
    let _ = (window, face);
}

/// Куда слать правку из панели: окну, чьё выделение в ней показано.
type Sink = Box<dyn Fn(FontPatch) + Send>;

#[cfg(target_os = "macos")]
fn sink<R: tauri::Runtime>(window: tauri::Window<R>) -> Sink {
    use tauri::Emitter;
    Box::new(move |patch| {
        let _ = window.emit_to(window.label(), FONT_PANEL_EVENT, patch);
    })
}

/// Кегль для панели «Шрифты»: без числа, с NaN или не больше нуля — 12 pt.
fn panel_font_size(size: Option<f64>) -> f64 {
    size.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(12.0)
}

#[cfg(target_os = "macos")]
mod macos {
    use std::sync::{Mutex, OnceLock};

    use objc2::runtime::{AnyObject, Bool, ClassBuilder, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_foundation::NSString;
    use super::{FontFace, Sink};

    /// Окно, чьё выделение сейчас в панели, и его шрифт (AppKit, удержан).
    struct Current {
        window: Sink,
        face: FontFace,
        font: usize,
    }
    // SAFETY: доступ только с главного потока (команды Tauri синхронные, changeFont: — AppKit).
    unsafe impl Send for Current {}

    static CURRENT: Mutex<Option<Current>> = Mutex::new(None);

    const ITALIC: usize = 1;
    const BOLD: usize = 2;

    pub fn show(window: Sink, face: FontFace) {
        // SAFETY: главный поток; объекты AppKit живут, пока живо приложение.
        unsafe {
            remember(window, face);
            let fm = manager();
            let _: () = msg_send![fm, orderFrontFontPanel: std::ptr::null::<AnyObject>()];
        }
    }

    pub fn select(window: Sink, face: FontFace) {
        // SAFETY: как в show.
        unsafe {
            let fm = manager();
            let panel: *mut AnyObject = msg_send![fm, fontPanel: Bool::NO];
            let visible: bool = match panel.as_ref() {
                Some(p) => {
                    let v: Bool = msg_send![p, isVisible];
                    v.as_bool()
                }
                None => false,
            };
            if visible {
                remember(window, face);
            }
        }
    }

    /// Запомнить окно и шрифт выделения, показать его в панели.
    unsafe fn remember(window: Sink, face: FontFace) {
        unsafe {
            let fm = manager();
            let font = font_for(fm, &face);
            // nil в setSelectedFont: — исключение AppKit.
            if font.is_null() {
                return;
            }
            let multiple = face.font_family.is_none() || face.font_size.is_none() || face.font_weight.is_none() || face.italic.is_none();
            let _: () = msg_send![fm, setSelectedFont: font, isMultiple: Bool::new(multiple)];
            replace(Current { window, face, font: retain(font) });
        }
    }

    fn replace(next: Current) {
        let mut cur = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(old) = cur.replace(next) {
            // SAFETY: шрифт был удержан в retain.
            unsafe { release(old.font) };
        }
    }

    unsafe fn retain(font: *mut AnyObject) -> usize {
        unsafe {
            let _: *mut AnyObject = msg_send![font, retain];
        }
        font as usize
    }

    unsafe fn release(font: usize) {
        unsafe {
            let font = font as *mut AnyObject;
            if !font.is_null() {
                let _: () = msg_send![font, release];
            }
        }
    }

    /// Общий NSFontManager; получатель выбора — наш объект.
    unsafe fn manager() -> *mut AnyObject {
        unsafe {
            let fm: *mut AnyObject = msg_send![class!(NSFontManager), sharedFontManager];
            let _: () = msg_send![fm, setTarget: receiver()];
            let _: () = msg_send![fm, setAction: sel!(mkChangeFont:)];
            fm
        }
    }

    fn receiver() -> *mut AnyObject {
        static RECEIVER: OnceLock<usize> = OnceLock::new();
        *RECEIVER.get_or_init(|| {
            let mut b = ClassBuilder::new(c"MKFontPanelReceiver", class!(NSObject)).expect("класс MKFontPanelReceiver");
            // SAFETY: метод с сигнатурой действия AppKit (self, _cmd, sender).
            unsafe {
                b.add_method(sel!(mkChangeFont:), on_change_font as unsafe extern "C-unwind" fn(_, _, _));
                let class = b.register();
                let obj: *mut AnyObject = msg_send![class, new];
                obj as usize
            }
        }) as *mut AnyObject
    }

    /// NSFont для шрифта выделения; неизвестное семейство — системный шрифт.
    unsafe fn font_for(fm: *mut AnyObject, face: &FontFace) -> *mut AnyObject {
        unsafe {
            let size = super::panel_font_size(face.font_size);
            let mut traits = 0usize;
            if face.italic == Some(true) {
                traits |= ITALIC;
            }
            let weight = super::appkit_weight(face.font_weight.unwrap_or(400));
            if weight >= 9 {
                traits |= BOLD;
            }
            let family = NSString::from_str(face.font_family.as_deref().unwrap_or(""));
            let font: *mut AnyObject = msg_send![fm, fontWithFamily: &*family, traits: traits, weight: weight, size: size];
            if !font.is_null() {
                return font;
            }
            msg_send![class!(NSFont), systemFontOfSize: size]
        }
    }

    unsafe fn face_of(fm: *mut AnyObject, font: *mut AnyObject) -> FontFace {
        unsafe {
            let family: *mut NSString = msg_send![font, familyName];
            let size: f64 = msg_send![font, pointSize];
            let traits: usize = msg_send![fm, traitsOfFont: font];
            let weight: isize = msg_send![fm, weightOfFont: font];
            FontFace {
                font_family: family.as_ref().map(|s| s.to_string()),
                font_size: Some((size * 100.0).round() / 100.0),
                font_weight: Some(super::css_weight(weight)),
                italic: Some(traits & ITALIC != 0),
            }
        }
    }

    unsafe extern "C-unwind" fn on_change_font(_: &AnyObject, _: Sel, sender: *mut AnyObject) {
        let _ = crate::appkit_guard::catch("панель «Шрифты»: выбран шрифт", || unsafe { change_font(sender) });
    }

    unsafe fn change_font(sender: *mut AnyObject) {
        unsafe {
            let mut guard = CURRENT.lock().unwrap_or_else(|e| e.into_inner());
            let Some(cur) = guard.as_mut() else { return };
            let fm = if sender.is_null() { manager() } else { sender };
            let font = cur.font as *mut AnyObject;
            let next: *mut AnyObject = msg_send![fm, convertFont: font];
            if next.is_null() {
                return;
            }
            let before = face_of(fm, font);
            let after = face_of(fm, next);
            let patch = super::patch(&before, &after);
            // Стиль выделения теперь — новый шрифт; разные поля остаются разными.
            let face = FontFace {
                font_family: patch.font_family.clone().or(cur.face.font_family.clone()),
                font_size: patch.font_size.or(cur.face.font_size),
                font_weight: patch.font_weight.or(cur.face.font_weight),
                italic: patch.italic.or(cur.face.italic),
            };
            release(cur.font);
            cur.font = retain(next);
            cur.face = face;
            if !patch.is_empty() {
                (cur.window)(patch);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_font_size_is_finite_and_positive() {
        assert_eq!(panel_font_size(Some(24.0)), 24.0);
        for bad in [None, Some(0.0), Some(-3.0), Some(f64::NAN), Some(f64::INFINITY)] {
            assert_eq!(panel_font_size(bad), 12.0, "{bad:?}");
        }
    }

    fn face(family: &str, size: f64, weight: u16, italic: bool) -> FontFace {
        FontFace { font_family: Some(family.into()), font_size: Some(size), font_weight: Some(weight), italic: Some(italic) }
    }

    #[test]
    fn правка_только_изменённых_полей() {
        let a = face("Helvetica Neue", 24.0, 400, false);
        assert!(patch(&a, &a).is_empty());
        let p = patch(&a, &face("Helvetica Neue", 30.0, 400, false));
        assert_eq!(p, FontPatch { font_size: Some(30.0), ..Default::default() });
        let p = patch(&a, &face("Georgia", 24.0, 700, true));
        assert_eq!(p, FontPatch { font_family: Some("Georgia".into()), font_weight: Some(700), bold: Some(true), italic: Some(true), ..Default::default() });
    }

    #[test]
    fn разное_в_выделении_меняется_целиком() {
        let mixed = FontFace { font_family: None, ..face("x", 24.0, 400, false) };
        let p = patch(&mixed, &face("Georgia", 24.0, 400, false));
        assert_eq!(p.font_family.as_deref(), Some("Georgia"));
        assert_eq!(p.font_size, None);
    }

    #[test]
    fn насыщенность_туда_и_обратно() {
        for css in [100, 200, 300, 400, 500, 600, 700, 800, 900] {
            assert_eq!(css_weight(appkit_weight(css)), css);
        }
        assert_eq!(css_weight(5), 400);
        assert_eq!(css_weight(9), 700);
    }
}
