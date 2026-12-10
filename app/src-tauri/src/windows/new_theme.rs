//! Окно «Выбрать тему» новой презентации (⌘N, меню Dock), как у Keynote.
//! Это не документ: презентация создаётся только по «Создать». «Отменить»,
//! Esc и кнопка окна закрывают его без следа — ни черновика, ни строки
//! в «Недавних», ни вопроса о сохранении.

use std::sync::atomic::Ordering;

use tauri::{AppHandle, Manager, Runtime, WebviewUrl};

use mk_core::Origin;

use super::Windows;
use crate::state::AppState;

pub const LABEL: &str = "new-theme";

/// Открыть окно; уже открыто — показать его.
pub fn show<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(crate::appkit_guard::guarded_or_tell(&app.clone(), "открыть окно «Выбрать тему»", move || {
        let builder = super::separate_window(&app, LABEL, WebviewUrl::App("index.html?view=newTheme".into()))
            .title("Выбрать тему")
            // Как у Keynote 14.5: окно 1661 × 1138 пт; на экране меньше macOS ужмёт его сама.
            .inner_size(1661.0, 1138.0)
            .min_inner_size(640.0, 420.0)
            .minimizable(false)
            .center();
        // Как у Keynote: заголовка в строке окна нет, кнопки окна — над боковой панелью,
        // крупный «Выбрать тему» стоит в содержимом.
        #[cfg(target_os = "macos")]
        // Под окном системный материал «под страницей», под боковой панелью — материал
        // боковой панели (его ставит страница по ширине панели): macOS подкрашивает его обоями, как у Keynote.
        let builder = {
            use tauri::window::{Effect, EffectState, EffectsBuilder};
            builder
                .title_bar_style(tauri::TitleBarStyle::Overlay)
                .hidden_title(true)
                .transparent(true)
                .effects(EffectsBuilder::new().effect(Effect::UnderPageBackground).state(EffectState::FollowsWindowActiveState).build())
        };
        let built = builder.build();
        match built {
            Ok(w) => {
                // Tauri у прозрачного окна выключает системные вкладки у всей программы — возвращаем.
                #[cfg(target_os = "macos")]
                {
                    let app = app.clone();
                    crate::menu_look::allow_window_tabs(move || super::route_menu(&app, "file.new"));
                }
                // Диалог, не документ: вкладкой к окну документа не прилипает и при настройке
                // «Всегда открывать вкладки», как у Keynote. NSWindowTabbingModeDisallowed = 2.
                #[cfg(target_os = "macos")]
                if let Ok(ns) = w.ns_window() {
                    // SAFETY: главный поток (run_on_main_thread), окно только что создано и живо.
                    unsafe {
                        let _: () = objc2::msg_send![ns as *mut objc2::runtime::AnyObject, setTabbingMode: 2isize];
                    }
                }
                let _ = w.set_focus();
            }
            Err(e) => eprintln!("окно «Выбрать тему»: {e}"),
        }
    }));
}

/// Окно закрывается. Если окон документов нет, это не выход: приложение остаётся, как Keynote.
pub fn closing<R: Runtime>(app: &AppHandle<R>) {
    let windows = app.state::<Windows>();
    if windows.registry.lock().is_empty() {
        windows.last_window_closed.store(true, Ordering::SeqCst);
    }
}

fn close<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    // Через главную очередь — после окна нового документа: оно встаёт в очередь раньше,
    // и приложение ни на миг не остаётся без окон.
    let _ = app.clone().run_on_main_thread(crate::appkit_guard::guarded("windows/new_theme::close", move || {
        closing(&app);
        if let Some(w) = app.get_webview_window(LABEL) {
            let _ = w.destroy();
        }
    }));
}

/// Что окно помнит между запусками, как Keynote: последние выбранные темы
/// (раздел «Недавние») и размер слайда («Широкие (16:9)» или «Стандартные (4:3)»).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewThemeMemory {
    #[serde(default)]
    pub recent: Vec<String>,
    #[serde(default = "wide_default")]
    pub wide: bool,
}

fn wide_default() -> bool {
    true
}

impl Default for NewThemeMemory {
    fn default() -> Self {
        Self { recent: Vec::new(), wide: true }
    }
}

/// Сколько тем в «Недавних», как у Keynote — один ряд.
const RECENT_LIMIT: usize = 4;

impl NewThemeMemory {
    /// Выбранная тема встаёт первой в «Недавних», повтор убирается.
    pub fn chosen(&mut self, theme: &str, wide: bool) {
        self.used(theme);
        self.wide = wide;
    }

    /// Тема встаёт первой в «Недавних» (и после «Изменить тему…»), размер не меняется.
    pub fn used(&mut self, theme: &str) {
        self.recent.retain(|t| t != theme);
        self.recent.insert(0, theme.to_string());
        self.recent.truncate(RECENT_LIMIT);
    }

    /// Размер слайда новой презентации: те же размеры, что в инспекторе «Документ».
    pub fn slide_size(wide: bool) -> mk_model::Size {
        if wide { mk_model::Size::new(1920.0, 1080.0) } else { mk_model::Size::new(1024.0, 768.0) }
    }
}

fn memory_path<R: Runtime>(app: &AppHandle<R>) -> Option<std::path::PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("new-theme.json"))
}

fn load_memory<R: Runtime>(app: &AppHandle<R>) -> NewThemeMemory {
    let text = memory_path(app).and_then(|p| std::fs::read_to_string(p).ok());
    let mut memory: NewThemeMemory = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    // Тема могла пропасть из программы или из «Моих тем» — в «Недавних» её не показывать.
    let mine = app.state::<AppState>().workspace.user_themes();
    memory.recent.retain(|t| mk_themes::theme_by_id(t).is_some() || mine.iter().any(|m| &m.id == t));
    memory
}

fn save_memory<R: Runtime>(app: &AppHandle<R>, memory: &NewThemeMemory) {
    let Some(path) = memory_path(app) else { return };
    let written = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, serde_json::to_vec(memory).unwrap_or_default()));
    if let Err(e) = written {
        eprintln!("окно «Выбрать тему»: не записан {}: {e}", path.display());
    }
}

/// «Изменить тему…» выбрал тему: она первая в «Недавних», как у Keynote 14.5.
pub fn remember_recent<R: Runtime>(app: &AppHandle<R>, theme: &str) {
    let mut memory = load_memory(app);
    memory.used(theme);
    save_memory(app, &memory);
}

/// Недавние темы и размер слайда — для окна при открытии.
#[tauri::command]
pub fn window_new_theme_memory<R: Runtime>(app: AppHandle<R>) -> NewThemeMemory {
    load_memory(&app)
}

/// «Создать»: новая презентация с выбранной темой, размером слайда и языком, у неё своё окно.
/// Своя тема («Мои темы») приносит свои слайды и свой размер слайда, как у Keynote.
/// `language` нет — язык и регион компьютера (пункт по умолчанию в списке языка).
#[tauri::command]
pub fn window_new_theme_create<R: Runtime>(app: AppHandle<R>, theme: String, wide: bool, language: Option<String>) -> Result<(), String> {
    let workspace = app.state::<AppState>().workspace.clone();
    // Пустой код — тот же пункт по умолчанию: язык компьютера.
    let language = language.map(|l| l.trim().to_string()).filter(|l| !l.is_empty());
    let locale = mk_model::DocumentLocale { language, region: None };
    workspace.create_chosen_document(&theme, Some(NewThemeMemory::slide_size(wide)), locale, Origin::User).map_err(|e| e.to_string())?;
    let mut memory = load_memory(&app);
    memory.chosen(&theme, wide);
    save_memory(&app, &memory);
    close(&app);
    Ok(())
}

/// «Отменить» и Esc: закрыть окно, ничего не создав.
#[tauri::command]
pub fn window_new_theme_cancel<R: Runtime>(app: AppHandle<R>) {
    close(&app);
}

#[cfg(test)]
mod tests {
    use super::NewThemeMemory;

    #[test]
    fn chosen_theme_goes_first_in_recent_without_repeats() {
        let mut m = NewThemeMemory::default();
        for t in ["white", "black", "ocean", "paper", "accent"] {
            m.chosen(t, true);
        }
        assert_eq!(m.recent, ["accent", "paper", "ocean", "black"], "не больше четырёх, новые первыми");
        m.chosen("ocean", false);
        assert_eq!(m.recent, ["ocean", "accent", "paper", "black"], "повтор встаёт первым, не дублируется");
        assert!(!m.wide, "размер запоминается");
    }

    /// Как у Keynote 14.5: тема из «Изменить тему…» первая в «Недавних», размер новой презентации прежний.
    #[test]
    fn changed_theme_goes_first_in_recent_and_keeps_new_document_size() {
        let mut m = NewThemeMemory::default();
        m.chosen("white", false);
        m.used("black");
        assert_eq!(m.recent, ["black", "white"]);
        assert!(!m.wide);
    }

    #[test]
    fn sizes_match_document_inspector() {
        assert_eq!(NewThemeMemory::slide_size(true), mk_model::Size::new(1920.0, 1080.0));
        assert_eq!(NewThemeMemory::slide_size(false), mk_model::Size::new(1024.0, 768.0));
    }

    #[test]
    fn missing_memory_file_means_wide_and_no_recent() {
        let m: NewThemeMemory = serde_json::from_str("{}").unwrap();
        assert_eq!(m, NewThemeMemory::default());
        assert!(m.wide);
    }
}
