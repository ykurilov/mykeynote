//! Меню кнопки «Медиа», системный выбор из «Фото» (`PHPickerViewController`)
//! и Continuity Camera macOS («Импортировать с iPhone или iPad»: «Снять фото»,
//! «Отсканировать документы», «Добавить зарисовку»).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use super::share_picker::ButtonRect;

/// Событие окну редактора: пользователь выбрал фото/видео из «Фото» или снял через iPhone/iPad.
pub const MEDIA_PICKED_EVENT: &str = "media-library-picked";

/// Временные файлы импорта из «Фото» / iPhone старше суток удаляются при следующем импорте.
const KEEP_IMPORTS: Duration = Duration::from_secs(24 * 60 * 60);

/// Пункты меню кнопки «Медиа» в порядке Keynote 14.5 (замер 03.12; «Музыка…» вынесена в ветку music-browser-g до замера Keynote).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MediaMenuItemSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub symbol: &'static str,
    /// Отключается в режиме редактирования макетов слайдов.
    pub disabled_in_layout: bool,
    /// Разделитель перед этим пунктом.
    pub separator_before: bool,
}

pub const TOOLBAR_MEDIA_ITEMS: &[MediaMenuItemSpec] = &[
    MediaMenuItemSpec { id: "photos", label: "Фото или видео…", symbol: "photo.on.rectangle", disabled_in_layout: false, separator_before: false },
    MediaMenuItemSpec { id: "gallery", label: "Галерея изображений", symbol: "mk.gallery", disabled_in_layout: true, separator_before: false },
    MediaMenuItemSpec { id: "webVideo", label: "Видео из интернета…", symbol: "mk.webVideo", disabled_in_layout: true, separator_before: false },
    MediaMenuItemSpec { id: "recordAudio", label: "Запись звука", symbol: "mic", disabled_in_layout: true, separator_before: false },
    MediaMenuItemSpec { id: "liveVideo", label: "Видеотрансляция", symbol: "mk.liveVideo", disabled_in_layout: true, separator_before: false },
    MediaMenuItemSpec { id: "choose", label: "Выбрать…", symbol: "ellipsis", disabled_in_layout: false, separator_before: true },
];

/// Расширение файла по UTI / типу буфера обмена для Continuity Camera и PhotosUI.
pub fn pasteboard_extension(uti: &str) -> Option<&'static str> {
    match uti {
        "public.png" | "Apple PNG pasteboard type" => Some("png"),
        "public.jpeg" | "public.jpg" => Some("jpg"),
        "public.heic" => Some("heic"),
        "public.tiff" | "NeXT TIFF v4.0 pasteboard type" => Some("tif"),
        "com.adobe.pdf" | "Apple PDF pasteboard type" => Some("pdf"),
        "com.apple.quicktime-movie" => Some("mov"),
        "public.mpeg-4" | "public.movie" => Some("mp4"),
        "com.compuserve.gif" => Some("gif"),
        _ => None,
    }
}

/// Очистить имя файла и выдать уникальный путь во временной папке импорта.
pub fn unique_import_path(base: &Path, stem: &str, ext: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let clean_stem: String = stem
        .chars()
        .map(|c| if c == '/' || c == '\\' || c == ':' || c == '\0' { '-' } else { c })
        .collect();
    let clean_stem = clean_stem.trim().trim_start_matches('.');
    let stem = if clean_stem.is_empty() { "media" } else { clean_stem };
    let clean_ext = ext.trim().trim_start_matches('.');
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let ts = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_millis();
    let folder = base.join(format!("{ts}-{}-{n}", std::process::id()));
    let file_name = if clean_ext.is_empty() { stem.to_string() } else { format!("{stem}.{clean_ext}") };
    folder.join(file_name)
}

fn remove_old_imports(base: &Path, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(base) else { return };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .is_some_and(|age| age > KEEP_IMPORTS);
        if old {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Показать системное меню кнопки «Медиа» (как у Keynote 14.5: значки и Continuity Camera).
/// Возвращает id выбранного пункта (`"photos"`, `"gallery"`, `"webVideo"`, `"recordAudio"`,
/// `"liveVideo"`, `"choose"`) или `None`, если меню закрыли без выбора / сработала Continuity Camera.
#[tauri::command]
pub async fn window_media_menu<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    rect: ButtonRect,
    layout_mode: bool,
) -> Result<Option<String>, String> {
    let (tx, rx) = std::sync::mpsc::channel::<Option<String>>();
    #[cfg(target_os = "macos")]
    {
        let w = window.clone();
        window
            .run_on_main_thread(crate::appkit_guard::guarded_or_tell(
                tauri::Manager::app_handle(&window),
                "открыть меню «Медиа»",
                move || {
                    let Ok(ptr) = w.ns_window() else {
                        let _ = tx.send(None);
                        return;
                    };
                    // SAFETY: главный поток, окно живо.
                    unsafe { macos::show_media_menu(ptr.cast(), rect, layout_mode, tx) }
                },
            ))
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, rect, layout_mode);
        let _ = tx.send(None);
    }
    tauri::async_runtime::spawn_blocking(move || rx.recv().unwrap_or(None))
        .await
        .map_err(|e| e.to_string())
}

/// Открыть системный выбор «Фото или видео…» (`PHPickerViewController`, 471×476 pt как у Keynote 14.5).
/// Выбранные файлы приходят событием `media-library-picked` с полем `paths`.
#[tauri::command]
pub fn window_open_photos_picker<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    rect: Option<ButtonRect>,
) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let app = tauri::Manager::app_handle(&window).clone();
        let app_for_guard = app.clone();
        let label = window.label().to_string();
        let w = window.clone();
        window
            .run_on_main_thread(crate::appkit_guard::guarded_or_tell(
                &app_for_guard,
                "открыть «Фото или видео…»",
                move || {
                    let Ok(ptr) = w.ns_window() else { return };
                    // SAFETY: главный поток, окно живо.
                    unsafe { macos::open_photos_picker(ptr.cast(), app, label, rect) }
                },
            ))
            .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, rect);
        Err("Выбор из медиатеки «Фото» доступен только на macOS.".to_string())
    }
}

/// Зарегистрировать типы служб macOS для Continuity Camera при запуске приложения.
#[cfg(target_os = "macos")]
pub fn register_continuity_services() {
    // SAFETY: вызывается на главной нити при запуске приложения.
    unsafe { macos::register_services() }
}

/// Подключить Continuity Camera (`NSServicesMenuRequestor`) к окну документа.
#[cfg(target_os = "macos")]
pub unsafe fn attach_continuity_camera<R: tauri::Runtime>(
    ns_window: *mut std::ffi::c_void,
    app: tauri::AppHandle<R>,
    label: String,
) {
    unsafe { macos::attach_continuity(ns_window.cast(), app, label) }
}

/// Отключить Continuity Camera и закрыть окно «Фото» при закрытии окна документа.
#[cfg(target_os = "macos")]
pub fn detach_window(label: &str) {
    // SAFETY: вызывается на главной нити при закрытии окна документа.
    unsafe { macos::detach_window(label) }
}

/// Пометить пункт верхнего меню «Вставить › Импортировать с iPhone или iPad» идентификатором Continuity Camera.
#[cfg(target_os = "macos")]
pub unsafe fn enable_continuity_menu_item(item: &objc2::runtime::AnyObject) {
    unsafe { macos::tag_import_from_device_item(item) }
}

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::ffi::{c_char, c_void, CStr};
    use std::path::PathBuf;
    use std::sync::mpsc::Sender;
    use std::sync::{Mutex, OnceLock};
    use std::time::SystemTime;

    use block2::RcBlock;
    use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use tauri::{Emitter, Runtime};

    use super::super::share_picker::{menu_top_left, ButtonRect};
    use super::{
        pasteboard_extension, remove_old_imports, unique_import_path, MEDIA_PICKED_EVENT, TOOLBAR_MEDIA_ITEMS,
    };

    const PHOTOS_PICKER_WIDTH: f64 = 471.0;
    // Высота клиентской области 448 + 28 пт заголовка окна = 476 пт (замер Keynote 14.5: 471×476 pt).
    const PHOTOS_PICKER_HEIGHT: f64 = 448.0;

    /// Выбор пункта из всплывающего меню «Медиа».
    static CHOSEN_MEDIA: Mutex<Option<&'static str>> = Mutex::new(None);
    /// Флаг режима редактирования макетов на время показа всплывающего меню «Медиа».
    static MENU_LAYOUT_MODE: Mutex<bool> = Mutex::new(false);

    /// Подписчик на выбранные медиафайлы, привязанный к окну документа (общий для PHPicker и Continuity Camera).
    type PickEmit = Box<dyn Fn(Vec<String>) + Send + Sync>;

    // Активные подписки по метке окна (главный поток).
    thread_local! {
        static WINDOW_EMITTERS: RefCell<HashMap<String, std::sync::Arc<PickEmit>>> = RefCell::new(HashMap::new());
        static CONTINUITY_RESPONDERS: RefCell<HashMap<String, usize>> = RefCell::new(HashMap::new());
        static RESPONDER_LABELS: RefCell<HashMap<usize, String>> = RefCell::new(HashMap::new());
        static ACTIVE_PICKERS: RefCell<HashMap<String, ActivePicker>> = RefCell::new(HashMap::new());
        static DELEGATE_LABELS: RefCell<HashMap<usize, String>> = RefCell::new(HashMap::new());
    }

    struct ActivePicker {
        window: *mut AnyObject,
        delegate: *mut AnyObject,
    }

    unsafe extern "C" {
        fn dlopen(path: *const c_char, mode: i32) -> *mut c_void;
        /// Системный идентификатор пункта Continuity Camera из AppKit.
        static NSMenuItemImportFromDeviceIdentifier: *const NSString;
    }

    const RTLD_LAZY: i32 = 0x1;

    fn ensure_framework_loaded(path: &'static CStr) {
        unsafe {
            let _ = dlopen(path.as_ptr(), RTLD_LAZY);
        }
    }

    fn make_emitter<R: Runtime>(app: tauri::AppHandle<R>, label: String) -> std::sync::Arc<PickEmit> {
        std::sync::Arc::new(Box::new(move |paths: Vec<String>| {
            if paths.is_empty() {
                return;
            }
            let _ = app.emit_to(&label, MEDIA_PICKED_EVENT, serde_json::json!({ "paths": paths }));
        }))
    }

    fn imports_base(subdir: &str) -> PathBuf {
        std::env::temp_dir().join(subdir)
    }

    // ---------- 1. Continuity Camera (NSServicesMenuRequestor + NSMenuItemImportFromDeviceIdentifier)

    pub unsafe fn register_services() {
        unsafe {
            let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let Some(app) = app.as_ref() else { return };
            let empty_send: *mut AnyObject = msg_send![class!(NSArray), array];
            let return_types: *mut AnyObject = msg_send![class!(NSMutableArray), array];
            for uti in ["public.png", "public.tiff", "public.jpeg", "com.adobe.pdf"] {
                let s = NSString::from_str(uti);
                let _: () = msg_send![return_types, addObject: &*s];
            }
            let _: () = msg_send![app, registerServicesMenuSendTypes: empty_send, returnTypes: return_types];
        }
    }

    pub unsafe fn tag_import_from_device_item(item: &AnyObject) {
        unsafe {
            let id = NSMenuItemImportFromDeviceIdentifier;
            if !id.is_null() {
                let _: () = msg_send![item, setIdentifier: id];
            }
            let sub: *mut AnyObject = msg_send![item, submenu];
            if let Some(sub) = sub.as_ref() {
                let _: () = msg_send![sub, setAutoenablesItems: Bool::YES];
            }
        }
    }

    pub unsafe fn attach_continuity<R: Runtime>(ns_window: *mut AnyObject, app: tauri::AppHandle<R>, label: String) {
        unsafe {
            let Some(win) = ns_window.as_ref() else { return };
            let emitter = make_emitter(app, label.clone());
            WINDOW_EMITTERS.with(|m| {
                m.borrow_mut().insert(label.clone(), emitter);
            });
            let already = CONTINUITY_RESPONDERS.with(|m| m.borrow().contains_key(&label));
            if already {
                return;
            }
            let cls = continuity_responder_class();
            let resp: *mut AnyObject = msg_send![cls, new];
            if resp.is_null() {
                return;
            }
            let prev_next: *mut AnyObject = msg_send![win, nextResponder];
            let _: () = msg_send![resp, setNextResponder: prev_next];
            let _: () = msg_send![win, setNextResponder: resp];
            CONTINUITY_RESPONDERS.with(|m| {
                m.borrow_mut().insert(label.clone(), resp as usize);
            });
            RESPONDER_LABELS.with(|m| {
                m.borrow_mut().insert(resp as usize, label);
            });
        }
    }

    pub unsafe fn detach_window(label: &str) {
        unsafe {
            WINDOW_EMITTERS.with(|m| {
                m.borrow_mut().remove(label);
            });
            let resp_ptr = CONTINUITY_RESPONDERS.with(|m| m.borrow_mut().remove(label));
            if let Some(ptr) = resp_ptr {
                RESPONDER_LABELS.with(|m| {
                    m.borrow_mut().remove(&ptr);
                });
                let obj = ptr as *mut AnyObject;
                if !obj.is_null() {
                    let _: () = msg_send![obj, release];
                }
            }
            let picker = ACTIVE_PICKERS.with(|m| m.borrow_mut().remove(label));
            if let Some(p) = picker {
                DELEGATE_LABELS.with(|m| {
                    m.borrow_mut().remove(&(p.delegate as usize));
                });
                if !p.window.is_null() {
                    let _: () = msg_send![p.window, setDelegate: std::ptr::null::<AnyObject>()];
                    let _: () = msg_send![p.window, close];
                    let _: () = msg_send![p.window, release];
                }
                if !p.delegate.is_null() {
                    let _: () = msg_send![p.delegate, release];
                }
            }
        }
    }

    fn continuity_responder_class() -> &'static AnyClass {
        static CLS: OnceLock<&'static AnyClass> = OnceLock::new();
        CLS.get_or_init(|| {
            let mut b = ClassBuilder::new(c"MKContinuityCameraResponder", class!(NSResponder))
                .expect("класс MKContinuityCameraResponder");
            // SAFETY: методы протокола NSServicesMenuRequestor / NSResponder.
            unsafe {
                b.add_method(
                    sel!(validRequestorForSendType:returnType:),
                    valid_requestor as unsafe extern "C-unwind" fn(_, _, _, _) -> _,
                );
                b.add_method(
                    sel!(readSelectionFromPasteboard:),
                    read_selection_from_pasteboard as unsafe extern "C-unwind" fn(_, _, _) -> _,
                );
                b.register()
            }
        })
    }

    unsafe extern "C-unwind" fn valid_requestor(
        this: &AnyObject,
        _cmd: Sel,
        send_type: *mut AnyObject,
        return_type: *mut AnyObject,
    ) -> *mut AnyObject {
        unsafe {
            if send_type.is_null() && !return_type.is_null() {
                let s: &NSString = &*(return_type as *const NSString);
                if pasteboard_extension(&s.to_string()).is_some() {
                    return this as *const AnyObject as *mut AnyObject;
                }
            }
            let next: *mut AnyObject = msg_send![this, nextResponder];
            if let Some(next) = next.as_ref() {
                msg_send![next, validRequestorForSendType: send_type, returnType: return_type]
            } else {
                std::ptr::null_mut()
            }
        }
    }

    unsafe extern "C-unwind" fn read_selection_from_pasteboard(
        this: &AnyObject,
        _cmd: Sel,
        pboard: *mut AnyObject,
    ) -> Bool {
        unsafe {
            let Some(pboard) = pboard.as_ref() else { return Bool::NO };
            let ptr = this as *const AnyObject as usize;
            let emitter = RESPONDER_LABELS.with(|labels| {
                let label = labels.borrow().get(&ptr)?.clone();
                WINDOW_EMITTERS.with(|em| em.borrow().get(&label).cloned())
            });
            let Some(emitter) = emitter else { return Bool::NO };

            for (uti, ext) in [
                ("public.png", "png"),
                ("public.jpeg", "jpg"),
                ("public.tiff", "tif"),
                ("com.adobe.pdf", "pdf"),
                ("Apple PNG pasteboard type", "png"),
                ("NeXT TIFF v4.0 pasteboard type", "tif"),
                ("Apple PDF pasteboard type", "pdf"),
            ] {
                let pb_type = NSString::from_str(uti);
                let data: *mut AnyObject = msg_send![pboard, dataForType: &*pb_type];
                if let Some(data) = data.as_ref() {
                    let len: usize = msg_send![data, length];
                    let bytes_ptr: *const u8 = msg_send![data, bytes];
                    if len > 0 && !bytes_ptr.is_null() {
                        let slice = std::slice::from_raw_parts(bytes_ptr, len);
                        let base = imports_base("MyKeynote-continuity");
                        remove_old_imports(&base, SystemTime::now());
                        let dest = unique_import_path(&base, "iphone-import", ext);
                        if let Some(parent) = dest.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        if std::fs::write(&dest, slice).is_ok() {
                            emitter(vec![dest.to_string_lossy().into_owned()]);
                            return Bool::YES;
                        }
                    }
                }
            }
            Bool::NO
        }
    }

    // ---------- 2. Системное меню кнопки «Медиа» с точными значками Keynote 14.5 и Continuity Camera

    /// Векторный шаблонный значок 16×16 пт (`setTemplate: YES`) в стиле Keynote 14.5:
    /// автоматически красится macOS в светлой, тёмной, выделенной и отключённой теме.
    unsafe fn custom_keynote_icon(kind: &str) -> *mut AnyObject {
        unsafe {
            let flipped = Bool::new(kind != "mk.webVideo");
            let kind = kind.to_string();
            let handler = RcBlock::new(move |_dst: NSRect| -> Bool {
                let black: *mut AnyObject = msg_send![class!(NSColor), blackColor];
                let _: () = msg_send![black, set];
                match kind.as_str() {
                    // «Галерея изображений»: рамка сверху и пять точек снизу (замер Keynote 14.5).
                    "mk.gallery" => {
                        let rect = NSRect::new(NSPoint::new(1.5, 2.5), NSSize::new(13.0, 8.0));
                        let frame: *mut AnyObject = msg_send![class!(NSBezierPath), bezierPathWithRoundedRect: rect, xRadius: 1.5f64, yRadius: 1.5f64];
                        let _: () = msg_send![frame, setLineWidth: 1.3f64];
                        let _: () = msg_send![frame, stroke];
                        for i in 0..5 {
                            let dot = NSRect::new(NSPoint::new(1.5 + (i as f64) * 2.85, 12.6), NSSize::new(1.6, 1.6));
                            let dp: *mut AnyObject = msg_send![class!(NSBezierPath), bezierPathWithRoundedRect: dot, xRadius: 0.4f64, yRadius: 0.4f64];
                            let _: () = msg_send![dp, fill];
                        }
                    }
                    // «Видео из интернета…»: облако icloud со стрелкой воспроизведения внутри (замер Keynote 14.5).
                    // Рисуется с flipped=NO, чтобы системный SF Symbol icloud не переворачивался.
                    "mk.webVideo" => {
                        let cloud: *mut AnyObject = msg_send![
                            class!(NSImage),
                            imageWithSystemSymbolName: &*NSString::from_str("icloud"),
                            accessibilityDescription: std::ptr::null::<AnyObject>()
                        ];
                        if !cloud.is_null() {
                            let dst = NSRect::new(NSPoint::new(0.0, 1.5), NSSize::new(16.0, 13.0));
                            let zero = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
                            // NSCompositingOperationSourceOver = 2
                            let _: () = msg_send![cloud, drawInRect: dst, fromRect: zero, operation: 2usize, fraction: 1.0f64];
                        }
                        let tri: *mut AnyObject = msg_send![class!(NSBezierPath), bezierPath];
                        let _: () = msg_send![tri, moveToPoint: NSPoint::new(6.8, 4.5)];
                        let _: () = msg_send![tri, lineToPoint: NSPoint::new(10.6, 6.7)];
                        let _: () = msg_send![tri, lineToPoint: NSPoint::new(6.8, 8.9)];
                        let _: () = msg_send![tri, closePath];
                        let _: () = msg_send![tri, fill];
                    }
                    // «Видеотрансляция»: кинокамера с двумя катушками сверху (замер Keynote 14.5).
                    "mk.liveVideo" => {
                        let r1 = NSRect::new(NSPoint::new(2.0, 2.0), NSSize::new(4.4, 4.4));
                        let c1: *mut AnyObject = msg_send![class!(NSBezierPath), bezierPathWithOvalInRect: r1];
                        let _: () = msg_send![c1, setLineWidth: 1.25f64];
                        let _: () = msg_send![c1, stroke];

                        let r2 = NSRect::new(NSPoint::new(6.9, 2.8), NSSize::new(3.6, 3.6));
                        let c2: *mut AnyObject = msg_send![class!(NSBezierPath), bezierPathWithOvalInRect: r2];
                        let _: () = msg_send![c2, setLineWidth: 1.25f64];
                        let _: () = msg_send![c2, stroke];

                        let body_rect = NSRect::new(NSPoint::new(1.8, 6.8), NSSize::new(9.2, 6.8));
                        let body: *mut AnyObject = msg_send![class!(NSBezierPath), bezierPathWithRoundedRect: body_rect, xRadius: 1.6f64, yRadius: 1.6f64];
                        let _: () = msg_send![body, setLineWidth: 1.3f64];
                        let _: () = msg_send![body, stroke];

                        let lens: *mut AnyObject = msg_send![class!(NSBezierPath), bezierPath];
                        let _: () = msg_send![lens, moveToPoint: NSPoint::new(11.1, 9.2)];
                        let _: () = msg_send![lens, lineToPoint: NSPoint::new(14.7, 7.1)];
                        let _: () = msg_send![lens, lineToPoint: NSPoint::new(14.7, 13.3)];
                        let _: () = msg_send![lens, lineToPoint: NSPoint::new(11.1, 11.2)];
                        let _: () = msg_send![lens, closePath];
                        let _: () = msg_send![lens, setLineWidth: 1.3f64];
                        let _: () = msg_send![lens, setLineJoinStyle: 1usize]; // Round
                        let _: () = msg_send![lens, stroke];
                    }
                    _ => {}
                }
                Bool::YES
            });
            let img: *mut AnyObject = msg_send![
                class!(NSImage),
                imageWithSize: NSSize::new(16.0, 16.0),
                flipped: flipped,
                drawingHandler: &*handler
            ];
            if !img.is_null() {
                let _: () = msg_send![img, setTemplate: Bool::YES];
            }
            img
        }
    }

    unsafe fn set_menu_icon(item: &AnyObject, symbol: &str) {
        unsafe {
            let image = if symbol.starts_with("mk.") {
                custom_keynote_icon(symbol)
            } else {
                msg_send![
                    class!(NSImage),
                    imageWithSystemSymbolName: &*NSString::from_str(symbol),
                    accessibilityDescription: std::ptr::null::<AnyObject>()
                ]
            };
            if !image.is_null() {
                let _: () = msg_send![item, setImage: image];
                let vis = sel!(setPreferredImageVisibility:);
                let can: bool = msg_send![item, respondsToSelector: vis];
                if can {
                    let _: () = msg_send![item, setPreferredImageVisibility: 1isize];
                }
            }
        }
    }

    pub unsafe fn show_media_menu(
        window: *mut AnyObject,
        rect: ButtonRect,
        layout_mode: bool,
        tx: Sender<Option<String>>,
    ) {
        unsafe {
            let Some(window) = window.as_ref() else {
                let _ = tx.send(None);
                return;
            };
            let view: *mut AnyObject = msg_send![window, contentView];
            let Some(view) = view.as_ref() else {
                let _ = tx.send(None);
                return;
            };
            let menu: *mut AnyObject = msg_send![class!(NSMenu), new];
            let Some(menu) = menu.as_ref() else {
                let _ = tx.send(None);
                return;
            };
            let _: () = msg_send![menu, setAutoenablesItems: Bool::YES];
            let _: () = msg_send![menu, setMinimumWidth: 225.0f64];

            *MENU_LAYOUT_MODE.lock().unwrap_or_else(|e| e.into_inner()) = layout_mode;
            *CHOSEN_MEDIA.lock().unwrap_or_else(|e| e.into_inner()) = None;
            let target = media_menu_target();
            let empty = NSString::from_str("");

            for (idx, spec) in TOOLBAR_MEDIA_ITEMS.iter().enumerate() {
                if spec.separator_before {
                    let sep: *mut AnyObject = msg_send![class!(NSMenuItem), separatorItem];
                    let _: () = msg_send![menu, addItem: sep];
                }
                let item: *mut AnyObject = msg_send![class!(NSMenuItem), alloc];
                let title = NSString::from_str(spec.label);
                let item: *mut AnyObject = msg_send![
                    item,
                    initWithTitle: &*title,
                    action: sel!(mkMediaPick:),
                    keyEquivalent: &*empty
                ];
                if let Some(item_ref) = item.as_ref() {
                    let _: () = msg_send![item_ref, setTarget: target];
                    let _: () = msg_send![item_ref, setTag: idx as isize];
                    set_menu_icon(item_ref, spec.symbol);
                    let _: () = msg_send![menu, addItem: item_ref];
                    let _: () = msg_send![item_ref, release];
                }
            }

            // Нижний блок Continuity Camera (как у Keynote 14.5: разделитель + Снять фото / Отсканировать документы / Добавить зарисовку).
            let sep: *mut AnyObject = msg_send![class!(NSMenuItem), separatorItem];
            let _: () = msg_send![menu, addItem: sep];

            let continuity_id = NSMenuItemImportFromDeviceIdentifier;
            let mut has_live_continuity = false;
            if !layout_mode && !continuity_id.is_null() {
                let probe_sub: *mut AnyObject = msg_send![class!(NSMenu), new];
                let _: () = msg_send![probe_sub, setAutoenablesItems: Bool::YES];
                let anchor: *mut AnyObject = msg_send![class!(NSMenuItem), alloc];
                let title = NSString::from_str("Импортировать с iPhone или iPad");
                let anchor: *mut AnyObject = msg_send![
                    anchor,
                    initWithTitle: &*title,
                    action: None::<Sel>,
                    keyEquivalent: &*empty
                ];
                if let Some(anchor_ref) = anchor.as_ref() {
                    let _: () = msg_send![anchor_ref, setIdentifier: continuity_id];
                    let _: () = msg_send![anchor_ref, setSubmenu: probe_sub];
                    set_menu_icon(anchor_ref, "ipad.and.iphone");
                    let _: () = msg_send![menu, addItem: anchor_ref];
                    let _: () = msg_send![probe_sub, update];
                    let count: usize = msg_send![probe_sub, numberOfItems];
                    if count > 0 {
                        has_live_continuity = true;
                    } else {
                        let _: () = msg_send![menu, removeItem: anchor_ref];
                    }
                    let _: () = msg_send![anchor_ref, release];
                }
                let _: () = msg_send![probe_sub, release];
            }

            if !has_live_continuity {
                for (label, sym) in [
                    ("Снять фото", "camera"),
                    ("Отсканировать документы", "doc.viewfinder"),
                    ("Добавить зарисовку", "scribble"),
                ] {
                    let item: *mut AnyObject = msg_send![class!(NSMenuItem), alloc];
                    let title = NSString::from_str(label);
                    let item: *mut AnyObject = msg_send![
                        item,
                        initWithTitle: &*title,
                        action: None::<Sel>,
                        keyEquivalent: &*empty
                    ];
                    if let Some(item_ref) = item.as_ref() {
                        let _: () = msg_send![item_ref, setEnabled: Bool::NO];
                        set_menu_icon(item_ref, sym);
                        let _: () = msg_send![menu, addItem: item_ref];
                        let _: () = msg_send![item_ref, release];
                    }
                }
            }

            let flipped: Bool = msg_send![view, isFlipped];
            let bounds: NSRect = msg_send![view, bounds];
            let (x, y) = menu_top_left(rect, flipped.as_bool(), bounds.size.height);
            let _: Bool = msg_send![
                menu,
                popUpMenuPositioningItem: std::ptr::null::<AnyObject>(),
                atLocation: NSPoint::new(x, y),
                inView: view
            ];
            let chosen = CHOSEN_MEDIA
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
                .map(str::to_string);
            let _: () = msg_send![menu, release];
            let _ = tx.send(chosen);
        }
    }

    fn media_menu_target() -> *mut AnyObject {
        static TARGET: OnceLock<usize> = OnceLock::new();
        *TARGET.get_or_init(|| {
            let mut b = ClassBuilder::new(c"MKMediaMenuTarget", class!(NSObject)).expect("класс MKMediaMenuTarget");
            // SAFETY: обработчики NSMenuItem (self, _cmd, sender).
            unsafe {
                b.add_method(sel!(mkMediaPick:), on_media_pick as unsafe extern "C-unwind" fn(_, _, _));
                b.add_method(
                    sel!(validateMenuItem:),
                    on_media_validate as unsafe extern "C-unwind" fn(_, _, _) -> _,
                );
                let cls = b.register();
                let obj: *mut AnyObject = msg_send![cls, new];
                obj as usize
            }
        }) as *mut AnyObject
    }

    unsafe extern "C-unwind" fn on_media_pick(_: &AnyObject, _: Sel, item: *mut AnyObject) {
        unsafe {
            let Some(item) = item.as_ref() else { return };
            let tag: isize = msg_send![item, tag];
            if let Some(spec) = TOOLBAR_MEDIA_ITEMS.get(tag as usize) {
                *CHOSEN_MEDIA.lock().unwrap_or_else(|e| e.into_inner()) = Some(spec.id);
            }
        }
    }

    unsafe extern "C-unwind" fn on_media_validate(_: &AnyObject, _: Sel, item: *mut AnyObject) -> Bool {
        unsafe {
            let Some(item) = item.as_ref() else { return Bool::NO };
            let tag: isize = msg_send![item, tag];
            let layout_mode = *MENU_LAYOUT_MODE.lock().unwrap_or_else(|e| e.into_inner());
            match TOOLBAR_MEDIA_ITEMS.get(tag as usize) {
                Some(spec) => Bool::new(!(layout_mode && spec.disabled_in_layout)),
                None => Bool::NO,
            }
        }
    }

    // ---------- 3. Системный выбор «Фото или видео…» (PHPickerViewController)

    pub unsafe fn open_photos_picker<R: Runtime>(
        owner_ns_window: *mut AnyObject,
        app: tauri::AppHandle<R>,
        label: String,
        rect: Option<ButtonRect>,
    ) {
        unsafe {
            ensure_framework_loaded(c"/System/Library/Frameworks/PhotosUI.framework/PhotosUI");
            let Some(cfg_cls) = AnyClass::get(c"PHPickerConfiguration") else { return };
            let Some(filter_cls) = AnyClass::get(c"PHPickerFilter") else { return };
            let Some(picker_cls) = AnyClass::get(c"PHPickerViewController") else { return };

            let emitter = make_emitter(app, label.clone());
            WINDOW_EMITTERS.with(|m| {
                m.borrow_mut().insert(label.clone(), emitter);
            });

            let existing = ACTIVE_PICKERS.with(|m| m.borrow().get(&label).map(|p| p.window));
            if let Some(win) = existing {
                if !win.is_null() {
                    let _: () = msg_send![win, makeKeyAndOrderFront: std::ptr::null::<AnyObject>()];
                    return;
                }
            }

            let config: *mut AnyObject = msg_send![cfg_cls, new];
            if config.is_null() {
                return;
            }
            let img_filter: *mut AnyObject = msg_send![filter_cls, imagesFilter];
            let vid_filter: *mut AnyObject = msg_send![filter_cls, videosFilter];
            let subfilters: *mut AnyObject = msg_send![class!(NSMutableArray), array];
            if !img_filter.is_null() {
                let _: () = msg_send![subfilters, addObject: img_filter];
            }
            if !vid_filter.is_null() {
                let _: () = msg_send![subfilters, addObject: vid_filter];
            }
            let any_filter: *mut AnyObject = msg_send![filter_cls, anyFilterMatchingSubfilters: subfilters];
            if !any_filter.is_null() {
                let _: () = msg_send![config, setFilter: any_filter];
            }
            let _: () = msg_send![config, setSelectionLimit: 1isize];
            let _: () = msg_send![config, setPreferredAssetRepresentationMode: 1isize];
            let set_sel = sel!(setSelection:);
            let can_sel: bool = msg_send![config, respondsToSelector: set_sel];
            if can_sel {
                let _: () = msg_send![config, setSelection: 2isize];
            }
            let set_dis = sel!(setDisabledCapabilities:);
            let can_dis: bool = msg_send![config, respondsToSelector: set_dis];
            if can_dis {
                let _: () = msg_send![config, setDisabledCapabilities: 8usize];
            }

            let picker: *mut AnyObject = msg_send![picker_cls, alloc];
            let picker: *mut AnyObject = msg_send![picker, initWithConfiguration: config];
            let _: () = msg_send![config, release];
            if picker.is_null() {
                return;
            }

            let delegate_cls = photos_delegate_class();
            let delegate: *mut AnyObject = msg_send![delegate_cls, new];
            if delegate.is_null() {
                let _: () = msg_send![picker, release];
                return;
            }
            DELEGATE_LABELS.with(|m| {
                m.borrow_mut().insert(delegate as usize, label.clone());
            });
            let _: () = msg_send![picker, setDelegate: delegate];

            let content_rect = NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(PHOTOS_PICKER_WIDTH, PHOTOS_PICKER_HEIGHT),
            );
            let style: usize = 1 | 2 | 4 | 8;
            let win: *mut AnyObject = msg_send![class!(NSWindow), alloc];
            let win: *mut AnyObject = msg_send![
                win,
                initWithContentRect: content_rect,
                styleMask: style,
                backing: 2usize,
                defer: Bool::NO
            ];
            if win.is_null() {
                DELEGATE_LABELS.with(|m| {
                    m.borrow_mut().remove(&(delegate as usize));
                });
                let _: () = msg_send![delegate, release];
                let _: () = msg_send![picker, release];
                return;
            }
            let _: () = msg_send![win, setReleasedWhenClosed: Bool::NO];
            let _: () = msg_send![win, setTitleVisibility: 1isize];
            let _: () = msg_send![win, setTitlebarAppearsTransparent: Bool::YES];
            let _: () = msg_send![win, setMinSize: NSSize::new(380.0, 360.0)];
            let _: () = msg_send![picker, setPreferredContentSize: NSSize::new(PHOTOS_PICKER_WIDTH, PHOTOS_PICKER_HEIGHT)];
            let _: () = msg_send![win, setContentViewController: picker];
            let _: () = msg_send![win, setContentSize: NSSize::new(PHOTOS_PICKER_WIDTH, PHOTOS_PICKER_HEIGHT)];
            let _: () = msg_send![win, setDelegate: delegate];
            let _: () = msg_send![picker, release];

            if let Some(owner) = owner_ns_window.as_ref() {
                let owner_frame: NSRect = msg_send![owner, frame];
                let total_h = PHOTOS_PICKER_HEIGHT + 28.0;
                let mut x = owner_frame.origin.x + (owner_frame.size.width - PHOTOS_PICKER_WIDTH) * 0.5;
                let mut y = owner_frame.origin.y + (owner_frame.size.height - total_h) * 0.5;
                if let Some(r) = rect {
                    x = owner_frame.origin.x + r.x + r.width * 0.5 - PHOTOS_PICKER_WIDTH * 0.5;
                    y = owner_frame.origin.y + owner_frame.size.height - (r.y + r.height + 12.0) - total_h;
                }
                let screen: *mut AnyObject = msg_send![owner, screen];
                if let Some(screen) = screen.as_ref() {
                    let vf: NSRect = msg_send![screen, visibleFrame];
                    x = x.clamp(vf.origin.x + 8.0, (vf.origin.x + vf.size.width - PHOTOS_PICKER_WIDTH - 8.0).max(vf.origin.x));
                    y = y.clamp(vf.origin.y + 8.0, (vf.origin.y + vf.size.height - total_h - 8.0).max(vf.origin.y));
                }
                let _: () = msg_send![win, setFrameOrigin: NSPoint::new(x, y)];
            }

            ACTIVE_PICKERS.with(|m| {
                m.borrow_mut().insert(label, ActivePicker { window: win, delegate });
            });
            let _: () = msg_send![win, makeKeyAndOrderFront: std::ptr::null::<AnyObject>()];
        }
    }

    fn photos_delegate_class() -> &'static AnyClass {
        static CLS: OnceLock<&'static AnyClass> = OnceLock::new();
        CLS.get_or_init(|| {
            let mut b = ClassBuilder::new(c"MKPhotosPickerDelegate", class!(NSObject))
                .expect("класс MKPhotosPickerDelegate");
            // SAFETY: делегат PHPickerViewControllerDelegate и NSWindowDelegate.
            unsafe {
                b.add_method(
                    sel!(picker:didFinishPicking:),
                    on_photos_picked as unsafe extern "C-unwind" fn(_, _, _, _),
                );
                b.add_method(
                    sel!(windowWillClose:),
                    on_photos_window_close as unsafe extern "C-unwind" fn(_, _, _),
                );
                b.register()
            }
        })
    }

    unsafe extern "C-unwind" fn on_photos_window_close(this: &AnyObject, _: Sel, _: *mut AnyObject) {
        unsafe {
            let ptr = this as *const AnyObject as usize;
            let label = DELEGATE_LABELS.with(|m| m.borrow_mut().remove(&ptr));
            if let Some(label) = label {
                let entry = ACTIVE_PICKERS.with(|m| m.borrow_mut().remove(&label));
                if let Some(p) = entry {
                    if !p.window.is_null() {
                        let _: () = msg_send![p.window, setDelegate: std::ptr::null::<AnyObject>()];
                        let _: () = msg_send![p.window, release];
                    }
                    if !p.delegate.is_null() {
                        let _: () = msg_send![p.delegate, release];
                    }
                }
            }
        }
    }

    unsafe extern "C-unwind" fn on_photos_picked(
        this: &AnyObject,
        _: Sel,
        _picker: *mut AnyObject,
        results: *mut AnyObject,
    ) {
        unsafe {
            let Some(results) = results.as_ref() else { return };
            let count: usize = msg_send![results, count];
            if count == 0 {
                return;
            }
            let ptr = this as *const AnyObject as usize;
            let emitter = DELEGATE_LABELS.with(|labels| {
                let label = labels.borrow().get(&ptr)?.clone();
                WINDOW_EMITTERS.with(|em| em.borrow().get(&label).cloned())
            });
            let Some(emitter) = emitter else { return };

            let base = imports_base("MyKeynote-photos");
            remove_old_imports(&base, SystemTime::now());

            for i in 0..count {
                let res: *mut AnyObject = msg_send![results, objectAtIndex: i];
                let Some(res) = res.as_ref() else { continue };
                let provider: *mut AnyObject = msg_send![res, itemProvider];
                let Some(provider) = provider.as_ref() else { continue };

                let uti = pick_provider_uti(provider);
                let Some((type_id, fallback_ext)) = uti else { continue };
                let suggested: *mut NSString = msg_send![provider, suggestedName];
                let stem = suggested
                    .as_ref()
                    .map(|s| s.to_string())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "photo".to_string());

                let base_copy = base.clone();
                let em = emitter.clone();
                let block = RcBlock::new(move |url: *mut AnyObject, _err: *mut AnyObject| {
                    let Some(url) = url.as_ref() else { return };
                    let path_ns: *mut NSString = msg_send![url, path];
                    let Some(path_ns) = path_ns.as_ref() else { return };
                    let src = PathBuf::from(path_ns.to_string());
                    let ext = src
                        .extension()
                        .and_then(|e| e.to_str())
                        .filter(|e| !e.is_empty())
                        .unwrap_or(fallback_ext);
                    let dest = unique_import_path(&base_copy, &stem, ext);
                    if let Some(parent) = dest.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    if std::fs::copy(&src, &dest).is_ok() {
                        em(vec![dest.to_string_lossy().into_owned()]);
                    }
                });
                let type_ns = NSString::from_str(&type_id);
                let _: *mut AnyObject = msg_send![
                    provider,
                    loadFileRepresentationForTypeIdentifier: &*type_ns,
                    completionHandler: &*block
                ];
            }
        }
    }

    unsafe fn pick_provider_uti(provider: &AnyObject) -> Option<(String, &'static str)> {
        unsafe {
            for (uti, ext) in [
                ("com.apple.quicktime-movie", "mov"),
                ("public.mpeg-4", "mp4"),
                ("public.movie", "mov"),
                ("public.heic", "heic"),
                ("public.jpeg", "jpg"),
                ("public.png", "png"),
                ("public.tiff", "tif"),
                ("com.compuserve.gif", "gif"),
                ("public.image", "jpg"),
            ] {
                let ns = NSString::from_str(uti);
                let has: Bool = msg_send![provider, hasItemConformingToTypeIdentifier: &*ns];
                if has.as_bool() {
                    return Some((uti.to_string(), ext));
                }
            }
            let ids: *mut AnyObject = msg_send![provider, registeredTypeIdentifiers];
            let Some(ids) = ids.as_ref() else { return None };
            let count: usize = msg_send![ids, count];
            if count == 0 {
                return None;
            }
            let first: *mut NSString = msg_send![ids, objectAtIndex: 0usize];
            let first = first.as_ref()?.to_string();
            let ext = pasteboard_extension(&first).unwrap_or("dat");
            Some((first, ext))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_media_menu_matches_keynote_order() {
        let labels: Vec<&str> = TOOLBAR_MEDIA_ITEMS.iter().map(|i| i.label).collect();
        assert_eq!(
            labels,
            vec![
                "Фото или видео…",
                "Галерея изображений",
                "Видео из интернета…",
                "Запись звука",
                "Видеотрансляция",
                "Выбрать…",
            ]
        );
        assert!(TOOLBAR_MEDIA_ITEMS.last().unwrap().separator_before);
        assert!(TOOLBAR_MEDIA_ITEMS.iter().find(|i| i.id == "gallery").unwrap().disabled_in_layout);
        assert!(!TOOLBAR_MEDIA_ITEMS.iter().find(|i| i.id == "photos").unwrap().disabled_in_layout);
    }

    #[test]
    fn pasteboard_extensions_cover_supported_formats() {
        assert_eq!(pasteboard_extension("public.png"), Some("png"));
        assert_eq!(pasteboard_extension("public.jpeg"), Some("jpg"));
        assert_eq!(pasteboard_extension("public.tiff"), Some("tif"));
        assert_eq!(pasteboard_extension("com.adobe.pdf"), Some("pdf"));
        assert_eq!(pasteboard_extension("public.plain-text"), None);
    }

    #[test]
    fn unique_import_path_sanitizes_and_is_unique() {
        let base = Path::new("/tmp/mk-import-test");
        let a = unique_import_path(base, "../my:photo/1", ".PNG");
        let b = unique_import_path(base, "../my:photo/1", "png");
        assert_ne!(a, b);
        assert!(a.file_name().unwrap().to_str().unwrap().ends_with(".PNG"));
        assert!(!a.file_name().unwrap().to_str().unwrap().contains(':'));
    }
}
