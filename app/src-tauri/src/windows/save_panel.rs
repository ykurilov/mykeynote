//! Окно сохранения как у Keynote: лист у окна документа, в поле имени видно
//! расширение («Без названия 1.mykey», выделено только имя). Окно сохранения
//! из модуля диалогов прячет расширение и не даёт это изменить, поэтому на macOS
//! показываем NSSavePanel сами.

use tauri::{Runtime, WebviewWindow};

/// Спросить, куда сохранить: путь или `None`, если человек нажал «Отменить».
/// `directory` — папка, в которой открыть окно (экспорт — папка презентации, как у Keynote);
/// без неё окно открывается там, куда сохраняли в прошлый раз.
#[tauri::command]
pub async fn window_choose_save_path<R: Runtime>(window: WebviewWindow<R>, name: String, extension: String, prompt: Option<String>, directory: Option<String>) -> Result<Option<String>, String> {
    let directory = directory.filter(|d| std::path::Path::new(d).is_dir());
    let (tx, rx) = std::sync::mpsc::channel::<Option<String>>();
    #[cfg(target_os = "macos")]
    {
        let w = window.clone();
        window
            .run_on_main_thread(crate::appkit_guard::guarded_or_tell(tauri::Manager::app_handle(&window), "открыть панель «Сохранить как…»", move || {
                let Ok(ptr) = w.ns_window() else {
                    let _ = tx.send(None);
                    return;
                };
                // SAFETY: главный поток, окно живо; панель держит лист до ответа.
                unsafe { macos::present(ptr.cast(), &name, &extension, prompt.as_deref(), directory.as_deref(), tx) }
            }))
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "macos"))]
    {
        use tauri_plugin_dialog::DialogExt;
        let _ = &prompt;
        let mut dialog = window.dialog().file().set_file_name(&name).set_parent(&window);
        if let Some(directory) = &directory {
            dialog = dialog.set_directory(directory);
        }
        if !extension.is_empty() {
            dialog = dialog.add_filter(&extension, &[extension.as_str()]);
        }
        dialog.save_file(move |path| {
            let _ = tx.send(path.and_then(|p| p.into_path().ok()).map(|p| p.to_string_lossy().into_owned()));
        });
    }
    tauri::async_runtime::spawn_blocking(move || rx.recv().ok().flatten()).await.map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::Cell;
    use std::sync::mpsc::Sender;

    use block2::RcBlock;
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;

    /// NSModalResponseOK.
    const OK: isize = 1;

    pub unsafe fn present(window: *mut AnyObject, name: &str, extension: &str, prompt: Option<&str>, directory: Option<&str>, tx: Sender<Option<String>>) {
        let panel: *mut AnyObject = msg_send![class!(NSSavePanel), savePanel];
        let Some(panel) = panel.as_ref() else {
            let _ = tx.send(None);
            return;
        };
        // Без расширения — папка («Экспортировать в › Изображения…»): тип не ограничиваем.
        if !extension.is_empty() {
            let ext = NSString::from_str(extension);
            let types: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: &*ext];
            let _: () = msg_send![panel, setAllowedFileTypes: types];
        }
        if let Some(directory) = directory {
            let url: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: &*NSString::from_str(directory), isDirectory: Bool::YES];
            if !url.is_null() {
                let _: () = msg_send![panel, setDirectoryURL: url];
            }
        }
        let _: () = msg_send![panel, setNameFieldStringValue: &*NSString::from_str(name)];
        let _: () = msg_send![panel, setExtensionHidden: Bool::NO];
        // Кнопка «Экспортировать» вместо «Сохранить» — у экспорта, как в Keynote.
        if let Some(prompt) = prompt {
            let _: () = msg_send![panel, setPrompt: &*NSString::from_str(prompt)];
        }
        let sink = Cell::new(Some(tx));
        let reply = panel as *const AnyObject;
        let done = RcBlock::new(move |code: isize| {
            let path = if code == OK { chosen_path(reply) } else { None };
            if let Some(tx) = sink.take() {
                let _ = tx.send(path);
            }
        });
        let _: () = msg_send![panel, beginSheetModalForWindow: window, completionHandler: &*done];
    }

    unsafe fn chosen_path(panel: *const AnyObject) -> Option<String> {
        let url: *mut AnyObject = msg_send![&*panel, URL];
        let path: *mut NSString = msg_send![url.as_ref()?, path];
        Some(path.as_ref()?.to_string())
    }
}
