//! «Опробовать слайд-шоу» и «Настроить экран докладчика…», как в Keynote:
//! на экране только докладчик, зрителям ничего не показывается.
//!
//! Окно показа всё равно создаётся, но спрятанным: в нём идёт ход показа,
//! а докладчик берёт оттуда состояние, как в обычном показе.
use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Monitor, Runtime, WebviewUrl};

/// Что открыть вместо показа.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rehearsal {
    /// «Опробовать слайд-шоу»: экран докладчика с ходом показа.
    Rehearse,
    /// «Настроить экран докладчика…»: тот же экран с открытыми параметрами.
    Customize,
}

impl Rehearsal {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "rehearse" => Some(Self::Rehearse),
            "customize" => Some(Self::Customize),
            _ => None,
        }
    }

    /// Параметр адреса докладчика.
    pub fn query(self) -> &'static str {
        match self {
            Self::Rehearse => "&rehearse=1",
            Self::Customize => "&rehearse=1&customize=1",
        }
    }
}

/// Экран докладчика во весь экран. «Опробовать» и «Настроить экран докладчика…» у Keynote 14.5
/// всегда во весь экран, даже в режиме «В окне» (замер 05.12); студия записи (`kind = None`) — по режиму показа.
pub fn presenter_full_screen(kind: Option<Rehearsal>, windowed: bool) -> bool {
    kind.is_some() || !windowed
}

/// Идёт репетиция: место спрятанного окна показа не запоминается.
static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

pub fn finish() {
    ACTIVE.store(false, Ordering::Relaxed);
}

/// Окно показа спрятано, докладчик — на экране редактора: «В окне» обычным окном,
/// иначе во весь экран, как у Keynote. В студии записи (`recording = true`) закрытие окна
/// сначала шлёт событие `show-close-requested`, чтобы студия успела сохранить идущую запись.
pub(super) fn start<R: Runtime>(
    app: &AppHandle<R>,
    n: u32,
    presenter_url: WebviewUrl,
    show_url: WebviewUrl,
    windowed: bool,
    editor_monitor: Option<&Monitor>,
    recording: bool,
) -> Result<(), String> {
    ACTIVE.store(true, Ordering::Relaxed);
    let show = crate::windows::separate_window(app, format!("show-{n}"), show_url)
        .title("Репетиция")
        .visible(false)
        .focused(false)
        // Спрятанное окно продолжает считать ход показа и анимации.
        .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled)
        .inner_size(super::PRESENTER_SIZE.0, super::PRESENTER_SIZE.1 * 9.0 / 16.0);
    show.build().map_err(|e| e.to_string())?;

    let presenter = super::presenter_window(app, n, presenter_url).title("Экран докладчика").min_inner_size(800.0, 500.0).focused(true);
    #[cfg(target_os = "macos")]
    let presenter = presenter.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
    let presenter = match (windowed, super::window_mode::restored_presenter(app), editor_monitor) {
        (true, Some(b), _) => presenter.position(b.x, b.y).inner_size(b.width, b.height),
        (true, None, Some(m)) => super::place(presenter, m, Some(super::PRESENTER_SIZE)),
        (false, _, Some(m)) => super::place(presenter, m, None).fullscreen(true),
        (false, _, None) => presenter.fullscreen(true),
        (true, None, None) => presenter.inner_size(super::PRESENTER_SIZE.0, super::PRESENTER_SIZE.1),
    };
    let presenter = presenter.build().map_err(|e| e.to_string())?;
    if recording {
        super::window_mode::save_recording_on_close(app, &presenter);
    } else {
        super::window_mode::end_show_on_close(app, &presenter);
    }
    let _ = presenter.set_focus();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_kinds_map_to_presenter_query() {
        assert_eq!(Rehearsal::parse("rehearse"), Some(Rehearsal::Rehearse));
        assert_eq!(Rehearsal::parse("customize"), Some(Rehearsal::Customize));
        assert_eq!(Rehearsal::parse("show"), None);
        assert!(Rehearsal::Customize.query().contains("customize=1"));
        assert!(!Rehearsal::Rehearse.query().contains("customize"));
    }

    #[test]
    fn rehearsal_is_full_screen_even_in_window_mode_like_keynote() {
        // Keynote 14.5 (замер 05.12, режим «В окне»): «Опробовать» и «Настроить экран докладчика…» — во весь экран.
        assert!(presenter_full_screen(Some(Rehearsal::Rehearse), true));
        assert!(presenter_full_screen(Some(Rehearsal::Customize), true));
        assert!(presenter_full_screen(Some(Rehearsal::Rehearse), false));
        // Студия записи идёт по режиму показа.
        assert!(!presenter_full_screen(None, true));
        assert!(presenter_full_screen(None, false));
    }
}
