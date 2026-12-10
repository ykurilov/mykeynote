//! Картинка скопированного в системном буфере, как у Keynote: после «Скопировать» слайда или
//! объектов рядом со своим типом буфера ложится PNG, и TextEdit или Заметки вставляют изображение.
//!
//! Копия документа снимается сразу, до «Вырезать» и других правок. Картинка рисуется в фоне без
//! замка документа и добавляется к той записи буфера, где появился свой тип WebKit, — если за это
//! время буфер не сменился и не скопировали снова.
use mk_core::DocId;
use mk_model::{ObjectId, SlideId};

/// Тип, которым WebKit кладёт данные `setData` страницы: по нему видно, что в буфере наша копия.
#[cfg(target_os = "macos")]
const WEBKIT_CUSTOM: &str = "com.apple.WebKit.custom-pasteboard-data";

/// Номер последней копии: картинку старой копии не кладём, если после неё скопировали снова.
#[cfg(target_os = "macos")]
static LATEST_COPY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Возвращается, как только снята копия документа; рисование и запись в буфер идут дальше в фоне.
#[tauri::command]
pub async fn window_clipboard_add_picture<R: tauri::Runtime>(
    window: tauri::Window<R>,
    state: tauri::State<'_, crate::state::AppState>,
    doc: DocId,
    slide: SlideId,
    objects: Vec<ObjectId>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use std::sync::atomic::Ordering;
        let ticket = LATEST_COPY.fetch_add(1, Ordering::SeqCst) + 1;
        let document = state.workspace.snapshot(&doc).map_err(|e| e.to_string())?;
        let fonts = state.fonts.clone();
        tauri::async_runtime::spawn(async move {
            // WebKit пишет свой тип чуть позже события копирования: ждём его до ~300 мс и
            // запоминаем номер записи буфера, чтобы картинка не легла в чужую запись.
            let mut stamp = None;
            for _ in 0..15 {
                stamp = on_main(&window, macos::our_copy_stamp).await.flatten();
                if stamp.is_some() {
                    break;
                }
                let _ = tauri::async_runtime::spawn_blocking(|| std::thread::sleep(std::time::Duration::from_millis(20))).await;
            }
            let Some(stamp) = stamp else { return };
            let png = tauri::async_runtime::spawn_blocking(move || {
                let p = &document.presentation;
                let slide = p.slide(&slide)?;
                mk_render::clipboard_picture_png(p, slide, &objects, &document.media, &fonts).ok()
            })
            .await
            .ok()
            .flatten();
            let Some(png) = png else { return };
            on_main(&window, move || {
                if LATEST_COPY.load(Ordering::SeqCst) == ticket {
                    macos::add_png(stamp, &png);
                }
            })
            .await;
        });
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, state, doc, slide, objects);
        Ok(())
    }
}

#[cfg(target_os = "macos")]
async fn on_main<R: tauri::Runtime, T: Send + 'static>(window: &tauri::Window<R>, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = std::sync::mpsc::channel();
    window.run_on_main_thread(crate::appkit_guard::guarded("windows/clipboard_picture", move || {
        let _ = tx.send(f());
    })).ok()?;
    tauri::async_runtime::spawn_blocking(move || rx.recv().ok()).await.ok().flatten()
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;

    fn board() -> Option<&'static AnyObject> {
        // SAFETY: generalPasteboard живёт всё время работы приложения.
        unsafe {
            let board: *mut AnyObject = msg_send![class!(NSPasteboard), generalPasteboard];
            board.as_ref()
        }
    }

    /// Номер записи буфера, если в нём наша копия (свой тип WebKit) и картинки ещё нет.
    pub fn our_copy_stamp() -> Option<isize> {
        let board = board()?;
        let has = |t: &str| -> bool {
            let ty = NSString::from_str(t);
            // SAFETY: types — массив строк или nil; containsObject: принимает любую строку.
            unsafe {
                let types: *mut AnyObject = msg_send![board, types];
                types.as_ref().is_some_and(|types| msg_send![types, containsObject: &*ty])
            }
        };
        // SAFETY: changeCount — целое без побочных действий.
        (has(super::WEBKIT_CUSTOM) && !has("public.png")).then(|| unsafe { msg_send![board, changeCount] })
    }

    /// Добавить PNG к той же записи буфера; если буфер уже сменился — ничего не трогать.
    pub fn add_png(stamp: isize, png: &[u8]) {
        let Some(board) = board() else { return };
        // SAFETY: всё на главном потоке; массив и данные живут до конца вызовов.
        unsafe {
            let now: isize = msg_send![board, changeCount];
            if now != stamp {
                return;
            }
            let ty = NSString::from_str("public.png");
            let types: Retained<AnyObject> = msg_send![class!(NSArray), arrayWithObject: &*ty];
            let _: isize = msg_send![board, addTypes: &*types, owner: std::ptr::null::<AnyObject>()];
            let data: Retained<AnyObject> = msg_send![class!(NSData), dataWithBytes: png.as_ptr().cast::<std::ffi::c_void>(), length: png.len()];
            let _: bool = msg_send![board, setData: &*data, forType: &*ty];
        }
    }
}
