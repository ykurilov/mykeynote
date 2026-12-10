//! Возврат в программу во время полноэкранного показа (⌘Tab, Dock) открывает сам показ,
//! а не рабочий стол с окном докладчика — как у Keynote 14.5 (замер 04.12, один экран).

use tauri::{AppHandle, Runtime};

/// Следить за возвратом в программу; подписка ставится один раз за жизнь программы.
pub(super) fn watch<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(target_os = "macos")]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        let handle = app.clone();
        let _ = app.run_on_main_thread(crate::appkit_guard::guarded("show/reactivate::watch", move || ONCE.call_once(|| macos::observe(handle))));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// Вывести вперёд сцену идущего полноэкранного показа.
fn bring_show_forward<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = super::stage::current(app) {
        let _ = w.set_focus();
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use block2::RcBlock;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;
    use tauri::{AppHandle, Runtime};

    pub fn observe<R: Runtime>(app: AppHandle<R>) {
        // SAFETY: подписка на главном потоке, наблюдатель живёт до выхода из программы.
        unsafe {
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            let main: *mut AnyObject = msg_send![class!(NSOperationQueue), mainQueue];
            let Some(center) = center.as_ref() else { return };
            let name = NSString::from_str("NSApplicationDidBecomeActiveNotification");
            let block: RcBlock<dyn Fn(*mut AnyObject)> = RcBlock::new(move |_note: *mut AnyObject| {
                crate::appkit_guard::catch("show/reactivate::активна", || super::bring_show_forward(&app));
            });
            // Центр уведомлений сам держит наблюдателя (и копию блока) до выхода из программы.
            let _observer: *mut AnyObject = msg_send![center, addObserverForName: &*name, object: std::ptr::null::<AnyObject>(), queue: main, usingBlock: &*block];
        }
    }
}
