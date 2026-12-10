#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// Имя приложения в строке меню macOS («MyKeynote», а не имя файла программы)
// для сборки без пакета .app. В режиме разработки Tauri вшивает своё описание.
#[cfg(all(target_os = "macos", not(dev)))]
tauri::embed_plist::embed_info_plist!("../menu-name.plist");

fn main() { mykeynote_lib::run() }
