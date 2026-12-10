//! «Настройки › Слайд‑шоу», как у Keynote: одни на всю программу, лежат в её настройках
//! (`slideshow.json`). Правка из окна настроек или от агента рассылается всем окнам
//! событием [`CHANGED_EVENT`]; окно показа читает их при старте.
use std::path::PathBuf;

use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use mk_agent::preferences::{PreferencesHost, SlideshowPrefs};

pub const CHANGED_EVENT: &str = "slideshow-prefs-changed";

fn settings_path<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("slideshow.json"))
}

pub fn load<R: Runtime>(app: &AppHandle<R>) -> SlideshowPrefs {
    settings_path(app)
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .map(|v| SlideshowPrefs::from_saved(&v))
        .unwrap_or_default()
}

pub fn save<R: Runtime>(app: &AppHandle<R>, prefs: &SlideshowPrefs) -> Result<(), String> {
    let p = settings_path(app).ok_or("нет папки настроек программы")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(prefs).map_err(|e| e.to_string())?;
    // Через временный файл и rename: оборванная запись не оставит полфайла.
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())?;
    crate::show::apply_presenter_capture(app, prefs);
    let _ = app.emit(CHANGED_EVENT, prefs);
    Ok(())
}

/// Настройки показа для агента (`preferences`).
pub struct AppPreferences<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> AppPreferences<R> {
    pub fn new(app: &AppHandle<R>) -> Self {
        Self { app: app.clone() }
    }
}

impl<R: Runtime> PreferencesHost for AppPreferences<R> {
    fn slideshow(&self) -> SlideshowPrefs {
        load(&self.app)
    }
    fn set_slideshow(&self, prefs: SlideshowPrefs) -> Result<(), String> {
        save(&self.app, &prefs)
    }
}

#[tauri::command]
pub fn window_slideshow_prefs_get<R: Runtime>(app: AppHandle<R>) -> SlideshowPrefs {
    load(&app)
}

/// Настройки из окна: неизвестное отбрасывается так же, как при чтении файла.
#[tauri::command]
pub fn window_slideshow_prefs_set<R: Runtime>(app: AppHandle<R>, prefs: Value) -> Result<SlideshowPrefs, String> {
    let prefs = SlideshowPrefs::from_saved(&prefs);
    save(&app, &prefs)?;
    Ok(prefs)
}
