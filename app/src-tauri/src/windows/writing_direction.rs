//! Язык справа налево в системе: как у Keynote, только тогда видны кнопка «Направление абзаца»
//! (панель «Текст») и пункт «Формат › Текст › Изменить направление текста». Список языков
//! читается один раз при запуске: Keynote тоже показывает их только после перезапуска.
use std::sync::OnceLock;

/// В «Предпочитаемых языках» системы есть язык с письмом справа налево (иврит, арабский…).
pub fn right_to_left_languages() -> bool {
    static ANSWER: OnceLock<bool> = OnceLock::new();
    *ANSWER.get_or_init(read)
}

/// Для окна: показывать ли кнопку и сочетания направления текста.
#[tauri::command]
pub fn window_right_to_left_languages() -> bool {
    right_to_left_languages()
}

fn read() -> bool {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: только чтение списка языков Foundation.
        objc2::rc::autoreleasepool(|_| unsafe { macos::any_right_to_left() })
    }
    #[cfg(not(target_os = "macos"))]
    false
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};

    /// `NSLocaleLanguageDirectionRightToLeft`.
    const RIGHT_TO_LEFT: isize = 2;

    pub unsafe fn any_right_to_left() -> bool {
        let languages: *mut AnyObject = msg_send![class!(NSLocale), preferredLanguages];
        let Some(languages) = languages.as_ref() else { return false };
        let count: usize = msg_send![languages, count];
        (0..count).any(|i| {
            let code: *mut AnyObject = msg_send![languages, objectAtIndex: i];
            let Some(code) = code.as_ref() else { return false };
            let direction: isize = msg_send![class!(NSLocale), characterDirectionForLanguage: code];
            direction == RIGHT_TO_LEFT
        })
    }
}
