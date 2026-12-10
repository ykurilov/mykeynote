//! «Отправить копию» листа экспорта, как у Keynote: копия пишется во временную
//! папку, под кнопкой выпадает обычное меню служб «Поделиться» (AirDrop, Сообщения,
//! Заметки…). Выбрали службу — лист закрывается; закрыли меню — лист остаётся.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Копии старше суток удаляются при следующей отправке: службы читают файл
/// не сразу (письмо собирается позже), поэтому сразу после выбора не трогаем.
const KEEP_COPIES: Duration = Duration::from_secs(24 * 60 * 60);

/// Место кнопки в окне (точки CSS от левого верхнего угла).
#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct ButtonRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Путь копии: своя новая папка в `base`, имя файла — как в окне сохранения
/// (без косых черт, чтобы не уйти в другую папку).
pub fn share_copy_path(base: &Path, unique: &str, name: &str) -> PathBuf {
    let safe: String = name.chars().map(|c| if c == '/' || c == ':' { '-' } else { c }).collect();
    let safe = safe.trim().trim_start_matches('.');
    base.join(unique).join(if safe.is_empty() { "Презентация" } else { safe })
}

fn share_base() -> PathBuf {
    std::env::temp_dir().join("MyKeynote-share")
}

fn remove_old_copies(base: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(base) else { return };
    for entry in entries.flatten() {
        let old = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| now.duration_since(t).ok()).is_some_and(|age| age > KEEP_COPIES);
        if old {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Куда записать копию для отправки.
#[tauri::command]
pub fn window_share_copy_path(name: String) -> Result<String, String> {
    let base = share_base();
    let now = SystemTime::now();
    remove_old_copies(&base, now);
    let unique = format!("{}-{}", now.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos(), std::process::id());
    let path = share_copy_path(&base, &unique, &name);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Не удалось создать папку для копии: {e}"))?;
    }
    Ok(path.to_string_lossy().into_owned())
}

/// Показать меню «Поделиться» с файлом у кнопки: `true`, если выбрали службу.
#[tauri::command]
pub async fn window_share_file<R: tauri::Runtime>(window: tauri::WebviewWindow<R>, path: String, rect: ButtonRect) -> Result<bool, String> {
    let (tx, rx) = std::sync::mpsc::channel::<bool>();
    #[cfg(target_os = "macos")]
    {
        let w = window.clone();
        window
            .run_on_main_thread(crate::appkit_guard::guarded_or_tell(tauri::Manager::app_handle(&window), "открыть «Поделиться…»", move || {
                let Ok(ptr) = w.ns_window() else {
                    let _ = tx.send(false);
                    return;
                };
                // SAFETY: главный поток, окно живо.
                unsafe { macos::show(ptr.cast(), &path, rect, tx) }
            }))
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, path, rect);
        let _ = tx.send(false);
    }
    tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(false)).await.map_err(|e| e.to_string())
}

/// «Файл › Поделиться…», как у Keynote: копия презентации в нынешнем виде (под её
/// именем) и то же меню служб у точки `rect`. Сам документ не меняется.
#[tauri::command]
pub async fn window_share_document<R: tauri::Runtime>(window: tauri::WebviewWindow<R>, state: tauri::State<'_, crate::state::AppState>, doc: mk_core::DocId, name: String, rect: ButtonRect) -> Result<bool, String> {
    let path = window_share_copy_path(name)?;
    let workspace = state.workspace.clone();
    let to = PathBuf::from(&path);
    tauri::async_runtime::spawn_blocking(move || workspace.write_copy_to(&doc, &to)).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    window_share_file(window, path, rect).await
}

#[cfg(target_os = "macos")]
mod macos {
    use std::sync::mpsc::Sender;
    use std::sync::{Mutex, OnceLock};

    use objc2::runtime::{AnyObject, Bool, ClassBuilder, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_foundation::{NSPoint, NSString};

    use super::{menu_top_left, ButtonRect};

    /// Служба, выбранная в открытом меню.
    static CHOSEN: Mutex<usize> = Mutex::new(0);

    /// Обычное меню служб под кнопкой, как у Keynote; выбор отправляет файл.
    pub unsafe fn show(window: *mut AnyObject, path: &str, rect: ButtonRect, tx: Sender<bool>) {
        unsafe {
            let Some(window) = window.as_ref() else {
                let _ = tx.send(false);
                return;
            };
            let view: *mut AnyObject = msg_send![window, contentView];
            let Some(view) = view.as_ref() else {
                let _ = tx.send(false);
                return;
            };
            let url: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: &*NSString::from_str(path)];
            let items: *mut AnyObject = msg_send![class!(NSArray), arrayWithObject: url];
            let services: *mut AnyObject = msg_send![class!(NSSharingService), sharingServicesForItems: items];
            let count: usize = if services.is_null() { 0 } else { msg_send![services, count] };
            let menu: *mut AnyObject = msg_send![class!(NSMenu), new];
            let Some(menu) = menu.as_ref() else {
                let _ = tx.send(false);
                return;
            };
            let _: () = msg_send![menu, setAutoenablesItems: Bool::NO];
            let _: () = msg_send![menu, setMinimumWidth: rect.width + 1.0];
            for i in 0..count {
                let service: *mut AnyObject = msg_send![services, objectAtIndex: i];
                let title: *mut AnyObject = msg_send![service, menuItemTitle];
                let item: *mut AnyObject = msg_send![class!(NSMenuItem), alloc];
                let empty = NSString::from_str("");
                let item: *mut AnyObject = msg_send![item, initWithTitle: title, action: sel!(mkShare:), keyEquivalent: &*empty];
                let image: *mut AnyObject = msg_send![service, image];
                if !image.is_null() {
                    let copy: *mut AnyObject = msg_send![image, copy];
                    let _: () = msg_send![copy, setSize: objc2_foundation::NSSize::new(16.0, 16.0)];
                    let _: () = msg_send![item, setImage: copy];
                    let _: () = msg_send![copy, release];
                }
                let _: () = msg_send![item, setTarget: chooser()];
                let _: () = msg_send![item, setRepresentedObject: service];
                let _: () = msg_send![menu, addItem: item];
                let _: () = msg_send![item, release];
            }
            *CHOSEN.lock().unwrap_or_else(|e| e.into_inner()) = 0;
            let flipped: Bool = msg_send![view, isFlipped];
            let bounds: objc2_foundation::NSRect = msg_send![view, bounds];
            let (x, y) = menu_top_left(rect, flipped.as_bool(), bounds.size.height);
            // Меню держит главный поток, пока его не закроют; выбор приходит в `mkShare:`.
            let _: Bool = msg_send![menu, popUpMenuPositioningItem: std::ptr::null::<AnyObject>(), atLocation: NSPoint::new(x, y), inView: view];
            let chosen = std::mem::take(&mut *CHOSEN.lock().unwrap_or_else(|e| e.into_inner())) as *mut AnyObject;
            let sent = match chosen.as_ref() {
                Some(service) => {
                    let _: () = msg_send![service, performWithItems: items];
                    true
                }
                None => false,
            };
            let _: () = msg_send![menu, release];
            let _ = tx.send(sent);
        }
    }

    fn chooser() -> *mut AnyObject {
        static CHOOSER: OnceLock<usize> = OnceLock::new();
        *CHOOSER.get_or_init(|| {
            let mut b = ClassBuilder::new(c"MKShareMenuTarget", class!(NSObject)).expect("класс MKShareMenuTarget");
            // SAFETY: действие пункта меню (self, _cmd, sender).
            unsafe {
                b.add_method(sel!(mkShare:), on_choose as unsafe extern "C-unwind" fn(_, _, _));
                let class = b.register();
                let obj: *mut AnyObject = msg_send![class, new];
                obj as usize
            }
        }) as *mut AnyObject
    }

    unsafe extern "C-unwind" fn on_choose(_: &AnyObject, _: Sel, item: *mut AnyObject) {
        unsafe {
            let Some(item) = item.as_ref() else { return };
            let service: *mut AnyObject = msg_send![item, representedObject];
            *CHOSEN.lock().unwrap_or_else(|e| e.into_inner()) = service as usize;
        }
    }
}

/// Левый верхний угол меню в виде окна: под кнопкой на 8 пт, по левому краю её рамки (замер Keynote).
/// `rect` — в точках CSS сверху вниз; у неперевёрнутого вида ось y идёт снизу вверх.
pub fn menu_top_left(rect: ButtonRect, flipped: bool, view_height: f64) -> (f64, f64) {
    let top = rect.y + rect.height + MENU_BELOW_BUTTON;
    (rect.x, if flipped { top } else { view_height - top })
}

/// Меню на столько ниже кнопки. Видимый зазор у Keynote 5 пт; AppKit ставит рамку меню
/// на 4 пт выше точки, поэтому 8 (сверено по кадрам fz22).
const MENU_BELOW_BUTTON: f64 = 8.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn копия_в_своей_папке_с_именем_экспорта() {
        let base = Path::new("/tmp/mk");
        assert_eq!(share_copy_path(base, "1", "Отчёт.pdf"), Path::new("/tmp/mk/1/Отчёт.pdf"));
        assert_eq!(share_copy_path(base, "2", "../a/b.pptx"), Path::new("/tmp/mk/2/-a-b.pptx"));
        assert_eq!(share_copy_path(base, "3", "  "), Path::new("/tmp/mk/3/Презентация"));
    }

    #[test]
    fn меню_под_кнопкой_как_у_keynote() {
        let button = ButtonRect { x: 851.0, y: 773.0, width: 140.0, height: 22.0 };
        assert_eq!(menu_top_left(button, true, 900.0), (851.0, 803.0));
        assert_eq!(menu_top_left(button, false, 900.0), (851.0, 97.0));
    }

    #[test]
    fn старые_копии_удаляются_свежие_остаются() {
        let base = std::env::temp_dir().join(format!("mk-share-test-{}", std::process::id()));
        std::fs::create_dir_all(base.join("fresh")).unwrap();
        let now = SystemTime::now();
        remove_old_copies(&base, now);
        assert!(base.join("fresh").exists());
        remove_old_copies(&base, now + KEEP_COPIES + Duration::from_secs(60));
        assert!(!base.join("fresh").exists());
        let _ = std::fs::remove_dir(&base);
    }
}
