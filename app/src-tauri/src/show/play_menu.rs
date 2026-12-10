//! Меню «Воспроизведение» как у Keynote: какие пункты доступны.
//!
//! Во время показа Keynote гасит все пункты, кроме «Показать/Скрыть экран
//! докладчика в окне», а вне показа серым стоит только он. Меню общее для приложения, поэтому доступность
//! пересчитывается при начале и конце показа. «Воспроизвести запись» и
//! «Очистить запись…» доступны, только когда у документа в фокусе есть запись.
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Runtime};

use super::window_mode::{MODE_FULLSCREEN, MODE_WINDOW, PRESENTER_IN_WINDOW};

pub const PLAY_START: &str = "play.start";
pub const PLAY_REHEARSE: &str = "play.rehearse";
pub const PLAY_CUSTOMIZE_PRESENTER: &str = "play.customizePresenter";
pub const PLAY_RECORDING: &str = "play.recording";
pub const PLAY_RECORD: &str = "play.record";
pub const PLAY_CLEAR_RECORDING: &str = "play.clearRecording";

/// Все пункты «Воспроизведения», чья доступность зависит от показа.
const PLAY_ITEMS: &[&str] = &[PLAY_START, PLAY_RECORDING, MODE_FULLSCREEN, MODE_WINDOW, PLAY_REHEARSE, PLAY_RECORD, PLAY_CLEAR_RECORDING, PRESENTER_IN_WINDOW, PLAY_CUSTOMIZE_PRESENTER];

static SHOWING: AtomicBool = AtomicBool::new(false);
static HAS_RECORDING: AtomicBool = AtomicBool::new(false);

/// Доступен ли пункт: во время показа — только докладчик, вне показа — всё,
/// кроме докладчика (как у Keynote); проигрывать и очищать можно только
/// существующую запись.
pub fn enabled(id: &str, showing: bool, has_recording: bool) -> bool {
    if id == PRESENTER_IN_WINDOW {
        return showing;
    }
    !showing && (has_recording || (id != PLAY_RECORDING && id != PLAY_CLEAR_RECORDING))
}

/// Показ начался или кончился.
pub fn set_showing<R: Runtime>(app: &AppHandle<R>, showing: bool) {
    SHOWING.store(showing, Ordering::Relaxed);
    refresh(app);
}

/// Есть ли запись у документа в фокусе (окно сообщает при фокусе и правке).
pub fn set_has_recording<R: Runtime>(app: &AppHandle<R>, has: bool) {
    HAS_RECORDING.store(has, Ordering::Relaxed);
    refresh(app);
}

/// Пересчитать доступность пунктов.
pub fn refresh<R: Runtime>(app: &AppHandle<R>) {
    let (showing, has) = (SHOWING.load(Ordering::Relaxed), HAS_RECORDING.load(Ordering::Relaxed));
    for id in PLAY_ITEMS {
        let Some(item) = menu_item(app, id) else { continue };
        let on = enabled(id, showing, has);
        let _ = match item {
            tauri::menu::MenuItemKind::MenuItem(i) => i.set_enabled(on),
            tauri::menu::MenuItemKind::Check(i) => i.set_enabled(on),
            _ => Ok(()),
        };
    }
}

/// Пункт меню по id в любом подменю.
pub fn menu_item<R: Runtime>(app: &AppHandle<R>, id: &str) -> Option<tauri::menu::MenuItemKind<R>> {
    crate::menu::find_item(app, id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn while_showing_only_presenter_toggle_is_enabled_like_keynote() {
        for id in PLAY_ITEMS {
            for has in [false, true] {
                assert_eq!(enabled(id, true, has), *id == PRESENTER_IN_WINDOW, "{id} во время показа");
            }
        }
    }

    #[test]
    fn outside_show_all_but_presenter_toggle_are_enabled_like_keynote() {
        for id in PLAY_ITEMS {
            assert_eq!(enabled(id, false, true), *id != PRESENTER_IN_WINDOW, "{id} вне показа");
        }
    }

    #[test]
    fn without_recording_it_cannot_be_played_or_cleared() {
        for id in PLAY_ITEMS {
            let expected = *id != PLAY_RECORDING && *id != PLAY_CLEAR_RECORDING && *id != PRESENTER_IN_WINDOW;
            assert_eq!(enabled(id, false, false), expected, "{id} без записи");
        }
    }
}
