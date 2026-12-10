//! Материал под лентой слайдов, как у Keynote: под всем окном — материал «под
//! страницей», под лентой — свой системный материал боковой панели. Его macOS
//! подкрашивает обоями за окном, поэтому вуалью в CSS его не подобрать.

/// Ширина ленты в точках; 0 — ленты нет.
#[tauri::command]
pub fn window_navigator_material<R: tauri::Runtime>(window: tauri::Window<R>, width: f64) {
    #[cfg(target_os = "macos")]
    {
        let Ok(ns) = window.ns_window() else { return };
        let ns = ns as usize;
        let _ = window.run_on_main_thread(crate::appkit_guard::guarded("windows/panel_material::window_navigator_material", move || unsafe { macos::place(ns as *mut _, width) }));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (window, width);
}

#[cfg(target_os = "macos")]
mod macos {
        use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use std::ffi::c_void;
    
    const ID: &str = "mk-navigator-material";
    /// NSVisualEffectMaterialSidebar, BlendingModeBehindWindow, StateFollowsWindowActiveState.
    const SIDEBAR: isize = 7;
    /// NSViewHeightSizable | NSViewMaxXMargin.
    const STICK_LEFT: usize = 16 | 4;

    unsafe fn find(content: *mut AnyObject) -> Option<*mut AnyObject> {
        let subviews: *mut AnyObject = msg_send![content, subviews];
        let count: usize = msg_send![subviews, count];
        let id = NSString::from_str(ID);
        (0..count).map(|i| -> *mut AnyObject { msg_send![subviews, objectAtIndex: i] }).find(|&v| {
            let ident: *mut NSString = msg_send![v, identifier];
            !ident.is_null() && (*ident).isEqualToString(&id)
        })
    }

    /// Вид материала «под страницей», который ставит window-vibrancy (самый нижний).
    unsafe fn under_page(content: *mut AnyObject) -> *mut AnyObject {
        let subviews: *mut AnyObject = msg_send![content, subviews];
        let count: usize = msg_send![subviews, count];
        let effect = class!(NSVisualEffectView);
        for i in 0..count {
            let v: *mut AnyObject = msg_send![subviews, objectAtIndex: i];
            let is_effect: bool = msg_send![v, isKindOfClass: effect];
            if is_effect {
                return v;
            }
        }
        std::ptr::null_mut()
    }

    pub unsafe fn place(ns_window: *mut c_void, width: f64) {
        let window = ns_window as *mut AnyObject;
        let content: *mut AnyObject = msg_send![window, contentView];
        if content.is_null() {
            return;
        }
        let bounds: NSRect = msg_send![content, bounds];
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(width.max(0.0), bounds.size.height));
        let view = match find(content) {
            Some(v) => v,
            None => {
                let alloc: *mut AnyObject = msg_send![class!(NSVisualEffectView), alloc];
                let v: *mut AnyObject = msg_send![alloc, initWithFrame: frame];
                let id = NSString::from_str(ID);
                let _: () = msg_send![v, setIdentifier: &*id];
                let _: () = msg_send![v, setMaterial: SIDEBAR];
                let _: () = msg_send![v, setBlendingMode: 0isize];
                let _: () = msg_send![v, setState: 0isize];
                let _: () = msg_send![v, setAutoresizingMask: STICK_LEFT];
                // Над материалом окна, под страницей приложения.
                // Материала окна нет — в самый низ.
                let below = under_page(content);
                let order: isize = if below.is_null() { -1 } else { 1 };
                let _: () = msg_send![content, addSubview: v, positioned: order, relativeTo: below];
                // addSubview удерживает вид; наш +1 от alloc больше не нужен.
                let _: () = msg_send![v, release];
                v
            }
        };
        let _: () = msg_send![view, setFrame: frame];
        let _: () = msg_send![view, setHidden: width <= 0.0];
    }
}
