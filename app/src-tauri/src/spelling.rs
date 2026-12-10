//! Проверка орфографии при вводе, как у Keynote: красная волнистая черта под
//! словом с ошибкой. WKWebView проверяет на лету, только если в настройках
//! приложения включён `WebContinuousSpellCheckingEnabled`; по умолчанию он
//! выключен. Ставим его значением по умолчанию (`registerDefaults`), чтобы
//! выбор человека в меню «Правописание», если появится, имел приоритет.
//! Автозамену слов выключаем, как у Keynote: иначе macOS молча меняет «helo» на
//! «help», а исправленное слово WebKit уже не подчёркивает.

/// Ключ настроек WebKit для проверки орфографии при вводе.
pub const CONTINUOUS_SPELL_CHECKING_KEY: &str = "WebContinuousSpellCheckingEnabled";
/// Ключ настроек WebKit для автозамены слов с ошибкой.
pub const AUTOMATIC_SPELLING_CORRECTION_KEY: &str = "WebAutomaticSpellingCorrectionEnabled";

/// Включить проверку орфографии при вводе и выключить автозамену. Вызывать до создания окон.
pub fn enable_continuous_spell_checking() {
    #[cfg(target_os = "macos")]
    // SAFETY: вызовы Foundation с корректными объектами; NSUserDefaults потокобезопасен.
    unsafe {
        macos::register_defaults(&[(CONTINUOUS_SPELL_CHECKING_KEY, true), (AUTOMATIC_SPELLING_CORRECTION_KEY, false)])
    }
}

/// Системная настройка macOS «Автоматически писать с заглавной». Её нет в
/// настройках — значит, включена (так macOS ведёт себя по умолчанию).
pub const AUTOMATIC_CAPITALIZATION_KEY: &str = "NSAutomaticCapitalizationEnabled";

/// Ставить ли заглавную в начале предложения, как Keynote.
pub fn automatic_capitalization_enabled() -> bool {
    #[cfg(target_os = "macos")]
    // SAFETY: чтение NSUserDefaults с корректными объектами.
    unsafe {
        macos::read_bool_or(AUTOMATIC_CAPITALIZATION_KEY, true)
    }
    #[cfg(not(target_os = "macos"))]
    false
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;

    pub unsafe fn register_defaults(values: &[(&str, bool)]) {
        let store: *mut AnyObject = msg_send![class!(NSUserDefaults), standardUserDefaults];
        for &(key, on) in values {
            let key = NSString::from_str(key);
            let value: *mut AnyObject = msg_send![class!(NSNumber), numberWithBool: Bool::new(on)];
            let defaults: *mut AnyObject = msg_send![class!(NSDictionary), dictionaryWithObject: value, forKey: &*key];
            let _: () = msg_send![store, registerDefaults: defaults];
        }
    }

    pub unsafe fn read_bool_or(key: &str, missing: bool) -> bool {
        let key = NSString::from_str(key);
        let store: *mut AnyObject = msg_send![class!(NSUserDefaults), standardUserDefaults];
        let value: *mut AnyObject = msg_send![store, objectForKey: &*key];
        if value.is_null() {
            return missing;
        }
        let on: Bool = msg_send![store, boolForKey: &*key];
        on.as_bool()
    }

    #[cfg(test)]
    pub unsafe fn read_bool(key: &str) -> bool {
        let key = NSString::from_str(key);
        let store: *mut AnyObject = msg_send![class!(NSUserDefaults), standardUserDefaults];
        let value: Bool = msg_send![store, boolForKey: &*key];
        value.as_bool()
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn проверка_орфографии_при_вводе_включена_автозамена_выключена() {
        enable_continuous_spell_checking();
        assert!(unsafe { macos::read_bool(CONTINUOUS_SPELL_CHECKING_KEY) });
        assert!(!unsafe { macos::read_bool(AUTOMATIC_SPELLING_CORRECTION_KEY) });
    }

    #[test]
    fn заглавная_по_системной_настройке_а_без_неё_включена() {
        assert!(unsafe { macos::read_bool_or("MyKeynoteTestNoSuchKey", true) });
        assert!(!unsafe { macos::read_bool_or("MyKeynoteTestNoSuchKey", false) });
    }
}
