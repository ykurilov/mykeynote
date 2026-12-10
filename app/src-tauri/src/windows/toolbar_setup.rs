//! Набор кнопок панели инструментов, как «Вид › Настроить панель инструментов…» у Keynote:
//! один на всю программу, лежит в её настройках (`toolbar.json`). Правка из окна или от
//! агента рассылается всем окнам событием [`CHANGED_EVENT`].
use std::path::PathBuf;

use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use mk_agent::toolbar::{ToolbarHost, ToolbarSetup};

pub const CHANGED_EVENT: &str = "toolbar-changed";

fn settings_path<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("toolbar.json"))
}

pub fn load<R: Runtime>(app: &AppHandle<R>) -> ToolbarSetup {
    settings_path(app)
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .map(|v| ToolbarSetup::from_saved(&v))
        .unwrap_or_default()
}

pub fn save<R: Runtime>(app: &AppHandle<R>, setup: &ToolbarSetup) -> Result<(), String> {
    let p = settings_path(app).ok_or("нет папки настроек программы")?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let bytes = serde_json::to_vec_pretty(setup).map_err(|e| e.to_string())?;
    std::fs::write(p, bytes).map_err(|e| e.to_string())?;
    let _ = app.emit(CHANGED_EVENT, setup);
    Ok(())
}

/// Набор панели для агента (`toolbar`).
pub struct AppToolbar<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> AppToolbar<R> {
    pub fn new(app: &AppHandle<R>) -> Self {
        Self { app: app.clone() }
    }
}

impl<R: Runtime> ToolbarHost for AppToolbar<R> {
    fn toolbar(&self) -> ToolbarSetup {
        load(&self.app)
    }
    fn set_toolbar(&self, setup: ToolbarSetup) -> Result<(), String> {
        save(&self.app, &setup)
    }
}

#[tauri::command]
pub fn window_toolbar_get<R: Runtime>(app: AppHandle<R>) -> ToolbarSetup {
    load(&app)
}

/// Набор из окна настройки: неизвестное отбрасывается так же, как при чтении файла.
#[tauri::command]
pub fn window_toolbar_set<R: Runtime>(app: AppHandle<R>, setup: Value) -> Result<ToolbarSetup, String> {
    let setup = ToolbarSetup::from_saved(&setup);
    save(&app, &setup)?;
    Ok(setup)
}

/// Кнопка панели — тот же путь, что пункт меню с этим id (выход программы кнопкой нельзя).
#[tauri::command]
pub fn window_menu_run<R: Runtime>(app: AppHandle<R>, id: String) -> Result<(), String> {
    if id == crate::menu::QUIT {
        return Err("выход — только из меню".into());
    }
    super::route_menu(&app, &id);
    Ok(())
}
