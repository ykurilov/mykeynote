use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use mk_core::Workspace;
use mk_render::FontLibrary;

/// Общее состояние приложения: одно ядро и одни шрифты на процесс.
/// Агентский пульт (этап C) работает с тем же `workspace`, поэтому его
/// правки сразу видны в окне.
pub struct AppState {
    pub workspace: Arc<Workspace>,
    pub fonts: Arc<FontLibrary>,
    /// Активные задачи экспорта фильма: `job_id` → токен отмены.
    pub movie_exports: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    /// Активные задачи перекодирования медиафайлов (вставка и «Оптимизировать для iPhone и iPad»): `job_id` → токен отмены.
    pub media_transcodes: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    /// Что показывали формулы — чтобы после котировок растить только изменившиеся.
    pub formula_seen: Arc<crate::editor::FormulaSeen>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            workspace: Workspace::new(),
            fonts: Arc::new(FontLibrary::with_system_fonts()),
            movie_exports: Arc::new(Mutex::new(HashMap::new())),
            media_transcodes: Arc::new(Mutex::new(HashMap::new())),
            formula_seen: Arc::default(),
        }
    }
}

impl AppState {
    /// Состояние приложения с журналом записи и переноса файлов
    /// `~/Library/Logs/MyKeynote/files.log` (до 1 МБ, плюс одна прежняя часть).
    pub fn with_file_log() -> Self {
        let state = Self::new();
        if let Some(home) = std::env::var_os("HOME") {
            let path = std::path::PathBuf::from(home).join("Library/Logs/MyKeynote/files.log");
            state.workspace.set_file_log(Some(mk_core::FileLog::new(path, 1024 * 1024)));
        }
        state
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}
