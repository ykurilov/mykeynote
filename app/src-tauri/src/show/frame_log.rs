//! Журнал плавности показа для замеров: включается переменной окружения
//! `MYKEYNOTE_FRAME_LOG=<файл>`, иначе ничего не пишет.
use std::io::Write;

fn path() -> Option<String> {
    std::env::var("MYKEYNOTE_FRAME_LOG").ok().filter(|p| !p.is_empty())
}

#[tauri::command]
pub fn show_frame_log_enabled() -> bool {
    path().is_some()
}

#[tauri::command]
pub fn show_frame_log(line: String) {
    let Some(p) = path() else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{line}");
    }
}
