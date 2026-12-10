//! Тактильная отдача трекпада при прилипании к направляющей, как у Keynote
//! («Настройки › Линейки › Использовать тактильный отклик при привязке к направляющим»): `NSHapticFeedbackManager`,
//! узор «выравнивание». Без трекпада с Force Touch macOS ничего не делает.

/// Один щелчок «выравнивание». Синхронная команда — идёт на главном потоке.
#[tauri::command]
pub fn window_haptic_alignment() {
    #[cfg(target_os = "macos")]
    // SAFETY: класс AppKit есть с macOS 10.11; вызов на главном потоке.
    unsafe {
        use objc2::runtime::AnyObject;
        use objc2::{class, msg_send};
        // NSHapticFeedbackPatternAlignment и NSHapticFeedbackPerformanceTimeNow.
        const ALIGNMENT: isize = 1;
        const NOW: usize = 1;
        let performer: *mut AnyObject = msg_send![class!(NSHapticFeedbackManager), defaultPerformer];
        if let Some(performer) = performer.as_ref() {
            let _: () = msg_send![performer, performFeedbackPattern: ALIGNMENT, performanceTime: NOW];
        }
    }
}
