//! Заголовок окна документа — системный, как у Keynote: значок документа
//! (его можно перетащить, ⌘-щелчок показывает путь), имя, «— Изменено ⌄» и
//! панель «Имя / Теги / Где» по щелчку на имени.
//!
//! Всё это AppKit даёт окну, у которого есть `NSDocument` с автосохранением
//! на месте. Окно Tauri — не документное, поэтому к каждому окну редактора
//! прикрепляется лёгкий `MKTitleDocument` (подкласс `NSDocument`). Он ничего
//! не читает и не хранит: имя, сохранение и перенос файла он отдаёт ядру
//! через [`TitleHost`], а ядро — единственный источник правды.
//!
//! * Панель «Имя / Где» зовёт `moveToURL` и у нового документа, и у
//!   сохранённого: ядро (`place_file`) новый сохраняет в выбранное место, у
//!   сохранённого переименовывает и переносит файл. «Сохранить» из меню
//!   системы для нового документа идёт через `save`.
//! * Теги и «Защищено» система пишет в сам файл, ядру они не нужны.
//! * Автосохранение и закрытие окна остаются нашими: системные отключены.
//! * Значок документа, как у Keynote: у сохранённого виден всегда, у черновика —
//!   только при открытой панели «Имя / Где»; «⌄» нетронутого черновика — только
//!   при наведении. Система так не делает, прячем и показываем сами
//!   ([`reveal_icon_on_hover`]).
//! * Расширение файла скрыто, как у Keynote: у черновика и у файла, которому
//!   дали имя в панели, — в заголовке и в панели имя без «.mykey».
//!
//! Все функции — только из главного потока.
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSPoint, NSRect, NSString};

use super::logic::KeepDraftSheet;
use parking_lot::Mutex;

use mk_core::DocId;

/// Тип документа для AppKit: идентификатор из `LSItemContentTypes`. По имени
/// типа лист «Сохранить» не находит расширение и пишет файл без «.mykey».
const DOCUMENT_TYPE: &str = "cloud.kurilov.mykeynote.presentation";
/// Пустая системная панель, ради которой имя стоит по центру (см. [`attach`]).
pub const TITLE_TOOLBAR: &str = "MKDocumentTitle";
const EXTENSION: &str = "mykey";
/// `NSChangeDone`, `NSChangeCleared`.
const CHANGE_DONE: usize = 0;
const CHANGE_CLEARED: usize = 2;
/// `NSSaveOperation`, `NSSaveAsOperation`, `NSSaveToOperation`.
const SAVE_OPERATIONS: [usize; 3] = [0, 1, 2];
/// `NSTrackingMouseEnteredAndExited | NSTrackingMouseMoved | NSTrackingActiveAlways | NSTrackingInVisibleRect`.
const TRACK_HOVER: usize = 0x01 | 0x02 | 0x80 | 0x200;
/// Запас вокруг имени, в котором значок ещё виден.
const HOVER_MARGIN: f64 = 6.0;
/// `NSFileWriteUnknownError`.
const WRITE_ERROR: isize = 512;

/// Что окну нужно от ядра.
pub trait TitleHost: Send + Sync {
    /// Имя нового (ещё не сохранённого) документа, как у Keynote: первое
    /// свободное «Без названия N»; `in_use` — имена других открытых новых документов.
    fn untitled_name(&self, doc: &DocId, in_use: &[String]) -> Option<String>;
    /// Начать сохранение документа в файл `path` (новый документ из меню
    /// системы) и сразу вернуться: диск может не отвечать. `done` — на главной нити.
    fn start_save(&self, doc: &DocId, path: &Path, done: Finished<()>);
    /// Начать класть документ по пути из панели: новый — сохранить,
    /// сохранённый — переименовать или перенести файл. Сразу возвращается;
    /// `done` с итоговым путём — на главной нити.
    fn start_place_file(&self, doc: &DocId, path: &Path, done: Finished<PathBuf>);
    /// Сказать человеку, что `what` не получилось (исключение macOS в журнале).
    fn tell_failure(&self, what: &str);
}

/// Итог работы с файлом; вызывается ровно один раз, на главной нити.
pub type Finished<T> = Box<dyn FnOnce(Result<T, String>) + Send>;

/// Объект AppKit, который ждёт итога записи в другом потоке. Отдаётся
/// обратно на главную нить, там и используется.
struct MainThreadOnly<T>(T);
unsafe impl<T> Send for MainThreadOnly<T> {}

unsafe extern "C" {
    fn _Block_copy(block: *const c_void) -> *mut c_void;
    fn _Block_release(block: *const c_void);
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(queue: *const c_void, context: *mut c_void, work: extern "C" fn(*mut c_void));
}

static HOST: OnceLock<Box<dyn TitleHost>> = OnceLock::new();

/// Прикреплённые документы: AppKit-объекты держим сами (+1), ключ — документ ядра.
struct Attached {
    document: usize,
    controller: usize,
    edited: bool,
    /// Черновик «Без названия N»: значок только при открытой панели.
    draft: bool,
    /// Имя нового документа: выбирается один раз, пока окно открыто.
    untitled: Option<String>,
    /// Открыт лист закрытия: файл и «Изменено» не трогать.
    asking: bool,
    /// В открытом листе закрытия нажали «Сохранить», и файл записан.
    saved_in_sheet: bool,
    /// Копия «Дублировать» ([`mark_copy`]): пока её не правили, значка нет и при открытой панели.
    copy: bool,
    /// Папка оригинала копии: лист сохранения копии-черновика начинает с неё, как у Keynote.
    copy_folder: Option<String>,
    /// Открыта панель имени этого окна: имя копии в ней — «Копия Имя», без «Без названия (…)».
    renaming: bool,
}

fn attached() -> &'static Mutex<HashMap<DocId, Attached>> {
    static A: OnceLock<Mutex<HashMap<DocId, Attached>>> = OnceLock::new();
    A.get_or_init(Default::default)
}

pub fn set_host(host: impl TitleHost + 'static) {
    let _ = HOST.set(Box::new(host));
}

/// Прикрепить системный документ к окну `ns_window` документа `doc`.
///
/// # Safety
/// `ns_window` — живой `NSWindow`, вызов из главного потока.
pub unsafe fn attach(ns_window: *mut c_void, doc: &DocId, path: Option<&str>, dirty: bool, draft: bool) {
    let window = ns_window as *mut AnyObject;
    if window.is_null() || attached().lock().contains_key(doc) {
        return;
    }
    unsafe {
        let document: *mut AnyObject = msg_send![document_class(), new];
        let _: () = msg_send![document, setFileType: &*NSString::from_str(DOCUMENT_TYPE)];
        attached().lock().insert(doc.clone(), Attached { document: document as usize, controller: 0, edited: false, draft, untitled: None, asking: false, saved_in_sheet: false, copy: false, copy_folder: None, renaming: false });
        set_file_url(document, path, draft);
        let controller: *mut AnyObject = msg_send![class!(NSWindowController), alloc];
        let controller: *mut AnyObject = msg_send![controller, initWithWindow: window];
        let _: () = msg_send![controller, setShouldCloseDocument: Bool::NO];
        let _: () = msg_send![document, addWindowController: controller];
        // Overlay-заголовок Tauri прячет имя; у Keynote оно видно над панелью инструментов.
        let _: () = msg_send![window, setTitleVisibility: 0isize];
        // Имя по центру над панелью инструментов, как у Keynote. В macOS 27 имя
        // стоит по центру только у окна с системной панелью в стиле «preference»;
        // без панели или в других стилях оно прижато к кнопкам окна. Панель пустая:
        // её область пропускает щелчки к кнопкам страницы под ней.
        let toolbar: *mut AnyObject = msg_send![class!(NSToolbar), alloc];
        let toolbar: *mut AnyObject = msg_send![toolbar, initWithIdentifier: &*NSString::from_str(TITLE_TOOLBAR)];
        let _: () = msg_send![toolbar, setShowsBaselineSeparator: Bool::NO];
        let _: () = msg_send![window, setToolbar: toolbar];
        let _: () = msg_send![toolbar, release];
        let _: () = msg_send![window, setToolbarStyle: 2isize];
        if let Some(a) = attached().lock().get_mut(doc) {
            a.controller = controller as usize;
        }
        reveal_icon_on_hover(window);
        update(doc, path, dirty, draft);
    }
}

/// Привести заголовок к состоянию ядра: путь файла и «Изменено».
pub fn update(doc: &DocId, path: Option<&str>, dirty: bool, draft: bool) {
    let (document, controller, change, shown) = {
        let mut map = attached().lock();
        let Some(a) = map.get_mut(doc) else { return };
        // Открыт лист закрытия: файл и «Изменено» сейчас его (см. `ask_keep_draft`).
        if a.asking {
            a.edited = dirty;
            a.draft = draft;
            return;
        }
        let change = (a.edited != dirty).then_some(if dirty { CHANGE_DONE } else { CHANGE_CLEARED });
        a.edited = dirty;
        a.draft = draft;
        (a.document as *mut AnyObject, a.controller as *mut AnyObject, change, shown_path(a, path))
    };
    unsafe {
        set_file_url(document, shown.as_deref(), draft);
        if let Some(change) = change {
            let _: () = msg_send![document, updateChangeCount: change];
        }
        if !controller.is_null() {
            let _: () = msg_send![controller, synchronizeWindowTitleWithDocumentName];
            // Значок появляется вместе с путём файла: сразу спрятать, если указатель не над именем.
            let window: *mut AnyObject = msg_send![controller, window];
            show_icon_if_hovered(window, None);
        }
    }
}

/// Открепить документ перед закрытием окна (окно закрывает Tauri, не AppKit).
pub fn detach(doc: &DocId) {
    let Some(a) = attached().lock().remove(doc) else { return };
    unsafe {
        let (document, controller) = (a.document as *mut AnyObject, a.controller as *mut AnyObject);
        if !controller.is_null() {
            let _: () = msg_send![document, removeWindowController: controller];
            let _: () = msg_send![controller, release];
        }
        let _: () = msg_send![document, close];
        let _: () = msg_send![document, release];
    }
}

/// «Файл › Переименовать…» и «Переместить в…», как у Keynote: системная панель
/// имени у заголовка и окно «Переместить». Файл переносит ядро (`moveToURL`).
/// Вызов из главного потока. `false` — у окна нет системного документа.
pub fn perform(doc: &DocId, action: super::FileAction) -> bool {
    use super::FileAction;
    let Some(document) = attached().lock().get_mut(doc).map(|a| {
        // Панель имени читает имя до того, как система скажет, что она открыта.
        a.renaming = matches!(action, FileAction::Rename);
        a.document as *mut AnyObject
    }) else {
        return false;
    };
    let sender = std::ptr::null_mut::<AnyObject>();
    unsafe {
        match action {
            FileAction::Rename => {
                let _: () = msg_send![document, renameDocument: sender];
            }
            FileAction::MoveTo => {
                let _: () = msg_send![document, moveDocument: sender];
            }
        }
    }
    true
}

/// Тронутый черновик закрывается, как у Keynote, после системного листа
/// «Вы хотите оставить этот новый документ?»: имя, теги, «Где» и кнопки
/// «Удалить», «Отменить», «Сохранить». «Сохранить» кладёт черновик через
/// `moveToURL` / `saveToURL` (то есть через ядро). В `done` — какую кнопку нажали.
/// `false` — у окна нет системного документа, лист не показан.
pub fn ask_keep_draft(doc: &DocId, done: Box<dyn FnOnce(KeepDraftSheet) + Send>) -> bool {
    let document = {
        let mut map = attached().lock();
        let Some(a) = map.get_mut(doc) else { return false };
        a.asking = true;
        a.saved_in_sheet = false;
        a.document as *mut AnyObject
    };
    unsafe {
        // Лист «оставить новый документ» система показывает только черновику с правками.
        let edited: Bool = msg_send![document, isDocumentEdited];
        if !edited.as_bool() {
            let _: () = msg_send![document, updateChangeCount: CHANGE_DONE];
        }
        let _: () = msg_send![document, setDraft: Bool::YES];
        // У черновика есть файл в папке приложения, и система спросила бы
        // «Сохранить изменения?» с «Не сохранять». Без файла она спрашивает,
        // как Keynote, «оставить ли новый документ» с «Удалить». Имя то же.
        let file: *mut AnyObject = msg_send![document, fileURL];
        if !file.is_null() {
            let stem = Path::new(&path_of_url(file)).file_stem().map(|s| s.to_string_lossy().into_owned());
            if let Some(a) = attached().lock().get_mut(doc) {
                a.untitled = stem;
            }
            let _: *mut AnyObject = msg_send![file, retain];
            let _: () = msg_send![super(&*document, class!(NSDocument)), setFileURL: std::ptr::null_mut::<AnyObject>()];
        }
        let context = Box::into_raw(Box::new(CloseAnswer { doc: doc.clone(), file: file as usize, done })) as *mut c_void;
        let _: () = msg_send![super(&*document, class!(NSDocument)), canCloseDocumentWithDelegate: close_answer(), shouldCloseSelector: sel!(document:shouldClose:contextInfo:), contextInfo: context];
    }
    true
}

struct CloseAnswer {
    doc: DocId,
    /// Файл черновика (+1), убранный на время листа.
    file: usize,
    done: Box<dyn FnOnce(KeepDraftSheet) + Send>,
}

/// Получатель ответа листа закрытия.
fn close_answer() -> *mut AnyObject {
    static ANSWER: OnceLock<usize> = OnceLock::new();
    *ANSWER.get_or_init(|| unsafe {
        let mut b = ClassBuilder::new(c"MKCloseAnswer", class!(NSObject)).expect("класс MKCloseAnswer");
        b.add_method(sel!(document:shouldClose:contextInfo:), on_close_answer as unsafe extern "C-unwind" fn(_, _, _, _, _));
        let class = b.register();
        let answer: *mut AnyObject = msg_send![class, new];
        answer as usize
    }) as *mut AnyObject
}

unsafe extern "C-unwind" fn on_close_answer(_: &AnyObject, _: Sel, document: *mut AnyObject, close: Bool, context: *mut c_void) {
    let answer = unsafe { Box::from_raw(context as *mut CloseAnswer) };
    log(|| format!("лист закрытия: {}", if close.as_bool() { "закрыть" } else { "отменить" }));
    let (edited, saved) = attached()
        .lock()
        .get_mut(&answer.doc)
        .map(|a| {
            a.asking = false;
            (Some(a.edited), std::mem::take(&mut a.saved_in_sheet))
        })
        .unwrap_or((None, false));
    unsafe {
        let _: () = msg_send![document, setDraft: Bool::NO];
        let file = answer.file as *mut AnyObject;
        if !file.is_null() {
            // Отменили или выбрали «Удалить» — вернуть файл черновика; сохранили —
            // новый путь уже поставлен.
            let now: *mut AnyObject = msg_send![document, fileURL];
            if now.is_null() {
                let _: () = msg_send![super(&*document, class!(NSDocument)), setFileURL: file];
            }
            let _: () = msg_send![file, release];
        }
        // Отменили — «Изменено» в заголовке снова как у ядра.
        if edited == Some(false) {
            let _: () = msg_send![document, updateChangeCount: CHANGE_CLEARED];
        }
    }
    (answer.done)(match (close.as_bool(), saved) {
        (false, _) => KeepDraftSheet::Cancelled,
        (true, true) => KeepDraftSheet::Saved,
        (true, false) => KeepDraftSheet::Deleted,
    });
}

/// Лист «оставить новый документ» и «Сохранить как» начинают, как у Keynote, не с папки
/// черновиков: у копии-черновика — с папки оригинала, у остальных — с «Документов».
unsafe extern "C-unwind" fn prepare_save_panel(this: &AnyObject, _: Sel, panel: *mut AnyObject) -> Bool {
    crate::appkit_guard::catch("заголовок: панель сохранения", || unsafe {
        let copy_folder = doc_of(this).and_then(|d| attached().lock().get(&d).filter(|a| a.draft).and_then(|a| a.copy_folder.clone()));
        let folder = copy_folder.map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join("Documents")));
        if let Some(folder) = folder {
            let url: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: &*NSString::from_str(&folder.to_string_lossy()), isDirectory: Bool::YES];
            let _: () = msg_send![panel, setDirectoryURL: url];
        }
        msg_send![super(this, class!(NSDocument)), prepareSavePanel: panel]
    })
    .unwrap_or(Bool::YES)
}

/// Окно документа — копия «Дублировать». Система тогда сама пишет в листе закрытия
/// «Удалить копию», как у Keynote (признак копии у NSDocument — скрытый `_setDuplicate:`;
/// панель листа рисует другой процесс, её кнопки снаружи не переименовать).
/// `folder` — папка оригинала, если он сохранён в файл (не черновик).
pub fn mark_copy(doc: &DocId, folder: Option<String>) {
    let Some(document) = attached().lock().get_mut(doc).map(|a| {
        a.copy = true;
        a.copy_folder = folder;
        a.document as *mut AnyObject
    }) else {
        return;
    };
    unsafe {
        let can: Bool = msg_send![document, respondsToSelector: sel!(_setDuplicate:)];
        if can.as_bool() {
            let _: () = msg_send![document, _setDuplicate: Bool::YES];
        }
        let url: *mut AnyObject = msg_send![document, fileURL];
        if !url.is_null() {
            let path = path_of_url(url);
            let shown = attached().lock().get(doc).and_then(|a| shown_path(a, Some(&path)));
            set_file_url(document, shown.as_deref(), true);
        }
    }
}

/// Путь, который видит система. Несохранённая копия файла, как у Keynote,
/// «лежит» в папке оригинала: панель имени показывает её в «Где». Сам
/// черновик остаётся в папке приложения — пишет и переносит его ядро.
fn shown_path(a: &Attached, path: Option<&str>) -> Option<String> {
    match (&a.copy_folder, path) {
        (Some(folder), Some(p)) if a.copy && a.draft => Path::new(p).file_name().map(|name| Path::new(folder).join(name).to_string_lossy().into_owned()),
        _ => path.map(str::to_owned),
    }
}

/// Документ ядра для системного документа (для методов-переопределений).
fn doc_of(this: &AnyObject) -> Option<DocId> {
    let ptr = this as *const AnyObject as usize;
    attached().lock().iter().find(|(_, a)| a.document == ptr).map(|(d, _)| d.clone())
}

/// Путь файла в документ AppKit; дата изменения — «сейчас», чтобы AppKit не
/// счёл наше сохранение чужой правкой файла. У черновика расширение скрыто.
unsafe fn set_file_url(document: *mut AnyObject, path: Option<&str>, draft: bool) {
    unsafe {
        let current_url: *mut AnyObject = msg_send![document, fileURL];
        let current = (!current_url.is_null()).then(|| path_of_url(current_url));
        if current.as_deref() == path && draft && !current_url.is_null() {
            // Агент сохранил черновик на месте: файл переписан целиком, и
            // пометка «скрыть расширение» пропала — поставить снова.
            hide_extension(current_url);
        }
        if current.as_deref() != path {
            let url: *mut AnyObject = match path {
                Some(p) => msg_send![class!(NSURL), fileURLWithPath: &*NSString::from_str(p)],
                None => std::ptr::null_mut(),
            };
            if draft && !url.is_null() {
                hide_extension(url);
            }
            let _: () = msg_send![document, setFileURL: url];
        }
        if path.is_some() {
            let now: *mut AnyObject = msg_send![class!(NSDate), date];
            let _: () = msg_send![document, setFileModificationDate: now];
        }
    }
}

/// Скрыть расширение файла (как «Скрыть расширение» в Finder): система
/// тогда показывает имя без «.mykey». Пометка едет с файлом при переносе.
unsafe fn hide_extension(url: *mut AnyObject) {
    unsafe {
        if !Path::new(&path_of_url(url)).exists() {
            return; // путь несохранённой копии в папке оригинала: файла ещё нет
        }
        let yes: *mut AnyObject = msg_send![class!(NSNumber), numberWithBool: Bool::YES];
        let key = NSString::from_str("NSURLHasHiddenExtensionKey");
        let ok: Bool = msg_send![url, setResourceValue: yes, forKey: &*key, error: std::ptr::null_mut::<*mut AnyObject>()];
        if !ok.as_bool() {
            log(|| format!("скрыть расширение не вышло: {}", path_of_url(url)));
        }
        let _: () = msg_send![url, removeAllCachedResourceValues];
    }
}

/// Следить за указателем над полосой заголовка окна: значок документа виден,
/// только пока указатель над именем или открыта панель «Имя / Где».
unsafe fn reveal_icon_on_hover(window: *mut AnyObject) {
    unsafe {
        let Some(titlebar) = titlebar_of(window) else { return };
        let area: *mut AnyObject = msg_send![class!(NSTrackingArea), alloc];
        let area: *mut AnyObject = msg_send![area, initWithRect: NSRect::ZERO, options: TRACK_HOVER, owner: hover_watcher(), userInfo: std::ptr::null_mut::<AnyObject>()];
        let _: () = msg_send![titlebar, addTrackingArea: area];
        let _: () = msg_send![area, release];
    }
}

unsafe fn titlebar_of(window: *mut AnyObject) -> Option<*mut AnyObject> {
    if window.is_null() {
        return None;
    }
    unsafe {
        let close: *mut AnyObject = msg_send![window, standardWindowButton: 0isize];
        if close.is_null() {
            return None;
        }
        let titlebar: *mut AnyObject = msg_send![close, superview];
        (!titlebar.is_null()).then_some(titlebar)
    }
}

/// Значок документа и «⌄», как у Keynote:
/// * значок у сохранённого документа виден всегда, у черновика — только при
///   открытой панели «Имя / Где»;
/// * «⌄» у нетронутого черновика — только при наведении или открытой панели.
///
/// `at` — указатель в координатах окна (без него — где он сейчас).
unsafe fn show_icon_if_hovered(window: *mut AnyObject, at: Option<NSPoint>) {
    unsafe {
        let Some(titlebar) = titlebar_of(window) else { return };
        let at = at.unwrap_or_else(|| msg_send![window, mouseLocationOutsideOfEventStream]);
        let subviews: *mut AnyObject = msg_send![titlebar, subviews];
        let count: usize = msg_send![subviews, count];
        let (mut icon, mut chevron, mut name): (*mut AnyObject, *mut AnyObject, Option<NSRect>) = (std::ptr::null_mut(), std::ptr::null_mut(), None);
        for i in 0..count {
            let view: *mut AnyObject = msg_send![subviews, objectAtIndex: i];
            let class_name = (*view).class().name().to_string_lossy();
            match &*class_name {
                "NSThemeDocumentButton" => icon = view,
                "NSThemeAutosaveButton" => chevron = view,
                "NSTextField" => {}
                _ => continue,
            }
            let bounds: NSRect = msg_send![view, bounds];
            let r: NSRect = msg_send![view, convertRect: bounds, toView: std::ptr::null_mut::<AnyObject>()];
            name = Some(name.map_or(r, |u| union(u, r)));
        }
        let over_name = name.is_some_and(|r| {
            let (x, y) = (r.origin.x - HOVER_MARGIN, r.origin.y - HOVER_MARGIN);
            at.x >= x && at.x <= x + r.size.width + 2.0 * HOVER_MARGIN && at.y >= y && at.y <= y + r.size.height + 2.0 * HOVER_MARGIN
        });
        let panel_open = PANEL_OPEN.load(Ordering::Relaxed);
        let (draft, edited, copy) = attached()
            .lock()
            .values()
            .find(|a| a.controller != 0 && { let w: *mut AnyObject = msg_send![a.controller as *mut AnyObject, window]; w == window })
            .map_or((false, false, false), |a| (a.draft, a.edited, a.copy));
        if !icon.is_null() {
            // Нетронутая копия в панели «Имя» сразу после «Дублировать» — без значка, как у Keynote.
            let _: () = msg_send![icon, setHidden: Bool::new(draft && (!panel_open || (copy && !edited)))];
        }
        if !chevron.is_null() {
            // У копии стрелка видна всегда, как у Keynote.
            let _: () = msg_send![chevron, setHidden: Bool::new(draft && !copy && !edited && !(panel_open || over_name))];
        }
    }
}

/// Открыта ли панель «Имя / Теги / Где»: системное всплывающее окно (NSPopover).
/// Других всплывающих окон AppKit у приложения нет — страница рисует свои сама.
static PANEL_OPEN: AtomicBool = AtomicBool::new(false);

fn union(a: NSRect, b: NSRect) -> NSRect {
    let (x0, y0) = (a.origin.x.min(b.origin.x), a.origin.y.min(b.origin.y));
    let x1 = (a.origin.x + a.size.width).max(b.origin.x + b.size.width);
    let y1 = (a.origin.y + a.size.height).max(b.origin.y + b.size.height);
    NSRect::new(NSPoint::new(x0, y0), objc2_foundation::NSSize::new(x1 - x0, y1 - y0))
}

/// Общий получатель событий указателя для всех окон документов.
fn hover_watcher() -> *mut AnyObject {
    static WATCHER: OnceLock<usize> = OnceLock::new();
    *WATCHER.get_or_init(|| {
        let mut b = ClassBuilder::new(c"MKTitleIconHover", class!(NSObject)).expect("класс MKTitleIconHover");
        unsafe {
            b.add_method(sel!(mouseEntered:), on_pointer as unsafe extern "C-unwind" fn(_, _, _));
            b.add_method(sel!(mouseMoved:), on_pointer as unsafe extern "C-unwind" fn(_, _, _));
            b.add_method(sel!(mouseExited:), on_pointer as unsafe extern "C-unwind" fn(_, _, _));
            b.add_method(sel!(panelShown:), on_panel_shown as unsafe extern "C-unwind" fn(_, _, _));
            b.add_method(sel!(panelClosed:), on_panel_closed as unsafe extern "C-unwind" fn(_, _, _));
            let class = b.register();
            let watcher: *mut AnyObject = msg_send![class, new];
            // Панель «Имя / Где» — системное всплывающее окно: открылась —
            // значок виден, закрылась — снова по правилу.
            let center: *mut AnyObject = msg_send![class!(NSNotificationCenter), defaultCenter];
            for (selector, name) in [(sel!(panelShown:), "NSPopoverDidShowNotification"), (sel!(panelClosed:), "NSPopoverDidCloseNotification")] {
                let name = NSString::from_str(name);
                let _: () = msg_send![center, addObserver: watcher, selector: selector, name: &*name, object: std::ptr::null_mut::<AnyObject>()];
            }
            watcher as usize
        }
    }) as *mut AnyObject
}

/// Панель открылась или закрылась — пересчитать значок у главного окна.
unsafe extern "C-unwind" fn on_panel_shown(_: &AnyObject, _: Sel, _note: *mut AnyObject) {
    PANEL_OPEN.store(true, Ordering::Relaxed);
    // Панель открыли щелчком по имени, а не «Переименовать…»: заголовок — как в панели.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let window: *mut AnyObject = msg_send![app, mainWindow];
        for a in attached().lock().values_mut() {
            let w: *mut AnyObject = if a.controller == 0 { std::ptr::null_mut() } else { msg_send![a.controller as *mut AnyObject, window] };
            if !w.is_null() && w == window {
                a.renaming = true;
            }
        }
    }
    crate::appkit_guard::catch("заголовок: панель открылась", || unsafe { refresh_main_window() });
}

unsafe extern "C-unwind" fn on_panel_closed(_: &AnyObject, _: Sel, _note: *mut AnyObject) {
    PANEL_OPEN.store(false, Ordering::Relaxed);
    attached().lock().values_mut().for_each(|a| a.renaming = false);
    crate::appkit_guard::catch("заголовок: панель закрылась", || unsafe { refresh_main_window() });
}

unsafe fn refresh_main_window() {
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let window: *mut AnyObject = msg_send![app, mainWindow];
        // Имя несохранённой копии в заголовке зависит от того, открыта ли панель.
        let controller = attached().lock().values().map(|a| a.controller as *mut AnyObject).find(|&c| !c.is_null() && { let w: *mut AnyObject = msg_send![c, window]; w == window });
        if let Some(controller) = controller {
            let _: () = msg_send![controller, synchronizeWindowTitleWithDocumentName];
        }
        show_icon_if_hovered(window, None);
    }
}

unsafe extern "C-unwind" fn on_pointer(_: &AnyObject, _: Sel, event: *mut AnyObject) {
    if event.is_null() {
        return;
    }
    crate::appkit_guard::catch("заголовок: указатель над окном", || unsafe {
        let window: *mut AnyObject = msg_send![event, window];
        let at: NSPoint = msg_send![event, locationInWindow];
        show_icon_if_hovered(window, Some(at));
    });
}

unsafe fn path_of_url(url: *mut AnyObject) -> String {
    unsafe {
        let path: *mut NSString = msg_send![url, path];
        if path.is_null() { String::new() } else { (*path).to_string() }
    }
}

fn log(what: impl FnOnce() -> String) {
    if std::env::var_os("MK_TITLE_LOG").is_some() {
        eprintln!("[заголовок] {}", what());
    }
}

/// Указатель на блок Objective-C (`@?`).
#[repr(transparent)]
#[derive(Clone, Copy)]
struct BlockPtr(*mut c_void);
unsafe impl Encode for BlockPtr {
    const ENCODING: Encoding = Encoding::Block;
}

/// Вызвать блок `^(NSError *)` (раскладка блока: isa, flags, reserved, invoke).
unsafe fn call_error_block(block: BlockPtr, error: *mut AnyObject) {
    if block.0.is_null() {
        return;
    }
    unsafe {
        let invoke = *(block.0 as *const *const c_void).add(2);
        let invoke: unsafe extern "C-unwind" fn(*mut c_void, *mut AnyObject) = std::mem::transmute(invoke);
        invoke(block.0, error);
    }
}

unsafe fn ns_error(message: &str) -> *mut AnyObject {
    unsafe {
        let key = NSString::from_str("NSLocalizedDescription");
        let text = NSString::from_str(message);
        let info: *mut AnyObject = msg_send![class!(NSDictionary), dictionaryWithObject: &*text, forKey: &*key];
        let domain = NSString::from_str("NSCocoaErrorDomain");
        msg_send![class!(NSError), errorWithDomain: &*domain, code: WRITE_ERROR, userInfo: info]
    }
}

fn ns_string_return(s: &str) -> *mut AnyObject {
    Retained::autorelease_return(NSString::from_str(s)) as *mut AnyObject
}

fn document_class() -> &'static AnyClass {
    static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        let mut b = ClassBuilder::new(c"MKTitleDocument", class!(NSDocument)).expect("класс MKTitleDocument");
        unsafe {
            b.add_class_method(sel!(autosavesInPlace), autosaves_in_place as unsafe extern "C-unwind" fn(_, _) -> _);
            b.add_class_method(sel!(readableTypes), document_types as unsafe extern "C-unwind" fn(_, _) -> _);
            b.add_class_method(sel!(writableTypes), document_types as unsafe extern "C-unwind" fn(_, _) -> _);
            b.add_method(sel!(displayName), display_name as unsafe extern "C-unwind" fn(_, _) -> _);
            b.add_method(sel!(writableTypesForSaveOperation:), writable_types_for as unsafe extern "C-unwind" fn(_, _, _) -> _);
            b.add_method(sel!(fileNameExtensionForType:saveOperation:), file_extension as unsafe extern "C-unwind" fn(_, _, _, _) -> _);
            b.add_method(sel!(saveToURL:ofType:forSaveOperation:completionHandler:), save_to_url as unsafe extern "C-unwind" fn(_, _, _, _, _, _));
            b.add_method(sel!(moveToURL:completionHandler:), move_to_url as unsafe extern "C-unwind" fn(_, _, _, _));
            b.add_method(sel!(setFileURL:), set_file_url_traced as unsafe extern "C-unwind" fn(_, _, _));
            b.add_method(sel!(autosaveWithImplicitCancellability:completionHandler:), autosave as unsafe extern "C-unwind" fn(_, _, _, _));
            b.add_method(sel!(readFromURL:ofType:error:), read_nothing as unsafe extern "C-unwind" fn(_, _, _, _, _) -> _);
            b.add_method(sel!(revertToContentsOfURL:ofType:error:), read_nothing as unsafe extern "C-unwind" fn(_, _, _, _, _) -> _);
            b.add_method(sel!(canCloseDocumentWithDelegate:shouldCloseSelector:contextInfo:), can_close as unsafe extern "C-unwind" fn(_, _, _, _, _));
            b.add_method(sel!(prepareSavePanel:), prepare_save_panel as unsafe extern "C-unwind" fn(_, _, _) -> _);
        }
        b.register()
    })
}

/// Без этого у заголовка нет «⌄» и панели «Имя / Теги / Где».
unsafe extern "C-unwind" fn autosaves_in_place(_: &AnyClass, _: Sel) -> Bool {
    Bool::YES
}

unsafe extern "C-unwind" fn document_types(_: &AnyClass, _: Sel) -> *mut AnyObject {
    unsafe { msg_send![class!(NSArray), arrayWithObject: &*NSString::from_str(DOCUMENT_TYPE)] }
}

unsafe extern "C-unwind" fn writable_types_for(_: &AnyObject, _: Sel, _op: usize) -> *mut AnyObject {
    unsafe { document_types(class!(NSDocument), sel!(writableTypes)) }
}

unsafe extern "C-unwind" fn file_extension(_: &AnyObject, _: Sel, _ty: *mut AnyObject, _op: usize) -> *mut AnyObject {
    ns_string_return(EXTENSION)
}

/// Имя в заголовке: у сохранённого — имя файла (как решит система), у нового — из ядра.
unsafe extern "C-unwind" fn display_name(this: &AnyObject, _: Sel) -> *mut AnyObject {
    crate::appkit_guard::catch("заголовок: имя документа", || unsafe {
        let url: *mut AnyObject = msg_send![this, fileURL];
        if url.is_null() {
            if let Some(name) = doc_of(this).and_then(|d| untitled_name(&d)) {
                return ns_string_return(&name);
            }
        }
        // Несохранённая копия, как у Keynote: в панели имени — «Копия Имя»,
        // в заголовке — «Без названия (Копия Имя)». Её файла в папке оригинала
        // ещё нет, и имя берётся из пути, а не у системы.
        let unsaved_copy = doc_of(this).and_then(|d| attached().lock().get(&d).filter(|a| a.copy && a.draft).map(|a| a.renaming));
        if let Some(renaming) = unsaved_copy.filter(|_| !url.is_null()) {
            let path = path_of_url(url);
            let stem = Path::new(&path).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            return ns_string_return(&if renaming { stem } else { unsaved_copy_title(&stem) });
        }
        msg_send![super(this, class!(NSDocument)), displayName]
    })
    .unwrap_or_else(|| ns_string_return(""))
}

/// Заголовок несохранённой копии, как у Keynote.
fn unsaved_copy_title(name: &str) -> String {
    format!("Без названия ({name})")
}

/// Имя нового документа: выбрать при первом показе и держать до закрытия окна.
fn untitled_name(doc: &DocId) -> Option<String> {
    let in_use: Vec<String> = {
        let map = attached().lock();
        if let Some(name) = map.get(doc)?.untitled.clone() {
            return Some(name);
        }
        map.values().filter_map(|a| a.untitled.clone()).collect()
    };
    let name = HOST.get()?.untitled_name(doc, &in_use)?;
    attached().lock().get_mut(doc)?.untitled = Some(name.clone());
    Some(name)
}

/// Сохранение, которое просит сама система («Сохранить» из её меню). Запись
/// идёт в ядре без ожидания: окно живо, пока диск не отвечает. Путь и
/// «Изменено» заголовок получает от ядра (`DocumentSaved`), ошибку система
/// показывает сама — по `NSError` в блоке.
unsafe extern "C-unwind" fn save_to_url(this: &AnyObject, _: Sel, url: *mut AnyObject, ty: *mut AnyObject, op: usize, done: BlockPtr) {
    let handed = std::cell::Cell::new(false);
    let saved = crate::appkit_guard::catch("сохранить документ", || unsafe { start_save_to_url(this, url, ty, op, done, &handed) });
    if saved.is_none() {
        unsafe { fail_file_operation(done, handed.get(), "сохранить документ") };
    }
}

/// Исключение посреди сохранения или переноса. Блок ещё не отдан — система
/// получает ошибку и показывает её сама; уже отдан — сообщаем сами.
unsafe fn fail_file_operation(done: BlockPtr, handed: bool, what: &str) {
    if handed {
        if let Some(host) = HOST.get() {
            host.tell_failure(what);
        }
        return;
    }
    let message = format!("Не получилось {what}. Подробности — в журнале {}.", crate::appkit_guard::log_place());
    let _ = crate::appkit_guard::catch("ошибка в блок системы", || unsafe { call_error_block(done, ns_error(&message)) });
}

unsafe fn start_save_to_url(this: &AnyObject, url: *mut AnyObject, _ty: *mut AnyObject, op: usize, done: BlockPtr, handed: &std::cell::Cell<bool>) {
    let path = unsafe { path_of_url(url) };
    log(|| format!("saveToURL op={op} {path}"));
    if !SAVE_OPERATIONS.contains(&op) {
        return unsafe { call_error_block(done, std::ptr::null_mut()) }; // автосохранение — наше, не системное
    }
    let (Some(doc), Some(host)) = (doc_of(this), HOST.get()) else {
        return unsafe { call_error_block(done, ns_error("документ уже закрыт")) };
    };
    let waiting = unsafe { Waiting::keep(this, done) };
    handed.set(true);
    let saved_doc = doc.clone();
    host.start_save(
        &doc,
        Path::new(&path),
        Box::new(move |result| {
            log(|| format!("saveToURL итог: {result:?}"));
            if result.is_ok() {
                if let Some(a) = attached().lock().get_mut(&saved_doc).filter(|a| a.asking) {
                    a.saved_in_sheet = true;
                }
            }
            let error = match &result {
                Ok(()) => std::ptr::null_mut(),
                Err(message) => unsafe { ns_error(message) },
            };
            unsafe { waiting.finish(error) };
        }),
    );
}

/// Документ AppKit и его блок завершения, пока ядро пишет файл: оба
/// удерживаются (+1), а отпускаются после вызова блока на главной нити.
struct Waiting(MainThreadOnly<(*mut AnyObject, *mut c_void)>);

impl Waiting {
    unsafe fn keep(document: &AnyObject, done: BlockPtr) -> Self {
        let document = document as *const AnyObject as *mut AnyObject;
        unsafe {
            let _: *mut AnyObject = msg_send![document, retain];
            let block = if done.0.is_null() { std::ptr::null_mut() } else { _Block_copy(done.0) };
            Self(MainThreadOnly((document, block)))
        }
    }

    fn document(&self) -> *mut AnyObject {
        self.0.0.0
    }

    unsafe fn finish(self, error: *mut AnyObject) {
        let (document, block) = self.0.0;
        std::mem::forget(self);
        unsafe {
            call_error_block(BlockPtr(block), error);
            release(document, block);
        }
    }
}

/// Итог не дошёл до главной нити (приложение уже закрывается,
/// `run_on_main_thread` вернул ошибку): блок не зовём. Копию блока отпускаем
/// здесь же, а документ — через главную очередь: последний `release`
/// NSDocument не должен случиться на фоновой нити.
impl Drop for Waiting {
    fn drop(&mut self) {
        let (document, block) = self.0.0;
        unsafe {
            if !block.is_null() {
                _Block_release(block);
            }
            dispatch_async_f(&raw const _dispatch_main_q, document.cast(), release_on_main);
        }
    }
}

/// Зовёт главная очередь (`extern "C"`: раскрутка наружу запрещена) —
/// исключение ловится здесь же.
extern "C" fn release_on_main(document: *mut c_void) {
    let document: *mut AnyObject = document.cast();
    crate::appkit_guard::catch("заголовок: отпустить документ", || unsafe {
        let _: () = msg_send![document, release];
    });
}

unsafe fn release(document: *mut AnyObject, block: *mut c_void) {
    unsafe {
        if !block.is_null() {
            _Block_release(block);
        }
        let _: () = msg_send![document, release];
    }
}

/// Переименование и перенос из панели заголовка. У нового документа система
/// зовёт этот же метод («положить» черновик), тогда ядро сохраняет его в файл.
/// Сразу возвращается: работа с диском — в ядре, итог — в блоке на главной нити.
unsafe extern "C-unwind" fn move_to_url(this: &AnyObject, _: Sel, url: *mut AnyObject, done: BlockPtr) {
    let handed = std::cell::Cell::new(false);
    let moved = crate::appkit_guard::catch("переместить документ", || unsafe { start_move_to_url(this, url, done, &handed) });
    if moved.is_none() {
        unsafe { fail_file_operation(done, handed.get(), "переместить документ") };
    }
}

unsafe fn start_move_to_url(this: &AnyObject, url: *mut AnyObject, done: BlockPtr, handed: &std::cell::Cell<bool>) {
    let path = unsafe { path_of_url(url) };
    log(|| format!("moveToURL {path}"));
    let (Some(doc), Some(host)) = (doc_of(this), HOST.get()) else {
        return unsafe { call_error_block(done, ns_error("документ уже закрыт")) };
    };
    let waiting = unsafe { Waiting::keep(this, done) };
    handed.set(true);
    host.start_place_file(
        &doc,
        Path::new(&path),
        Box::new(move |result| {
            log(|| format!("moveToURL итог: {result:?}"));
            unsafe {
                match result {
                    Ok(moved) => {
                        // Имя из панели — без расширения, как у Keynote. Пометку ставим
                        // самому файлу: окно могло уже получить новый путь от ядра.
                        let document = waiting.document();
                        let moved = moved.to_string_lossy();
                        let url: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: &*NSString::from_str(&moved)];
                        hide_extension(url);
                        set_file_url(document, Some(&moved), false);
                        let current: *mut AnyObject = msg_send![document, fileURL];
                        if !current.is_null() {
                            let _: () = msg_send![current, removeAllCachedResourceValues];
                        }
                        waiting.finish(std::ptr::null_mut());
                    }
                    Err(message) => waiting.finish(ns_error(&message)),
                }
            }
        }),
    );
}

unsafe extern "C-unwind" fn set_file_url_traced(this: &AnyObject, _: Sel, url: *mut AnyObject) {
    log(|| format!("setFileURL {}", if url.is_null() { "nil".into() } else { unsafe { path_of_url(url) } }));
    unsafe {
        let _: () = msg_send![super(this, class!(NSDocument)), setFileURL: url];
    }
}

unsafe extern "C-unwind" fn autosave(_: &AnyObject, _: Sel, _implicit: Bool, done: BlockPtr) {
    unsafe { call_error_block(done, std::ptr::null_mut()) };
}

/// Содержимое держит ядро: системе читать и откатывать нечего.
unsafe extern "C-unwind" fn read_nothing(_: &AnyObject, _: Sel, _url: *mut AnyObject, _ty: *mut AnyObject, _error: *mut *mut AnyObject) -> Bool {
    Bool::YES
}

/// Закрытие решает окно Tauri (вопрос «Сохранить?»): системе — сразу «можно».
unsafe extern "C-unwind" fn can_close(this: &AnyObject, _: Sel, delegate: *mut AnyObject, selector: Option<Sel>, context: *mut c_void) {
    let (Some(selector), false) = (selector, delegate.is_null()) else { return };
    crate::appkit_guard::catch("заголовок: можно закрыть", || unsafe {
        let send: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *const AnyObject, Bool, *mut c_void) = std::mem::transmute(objc2::ffi::objc_msgSend as *const c_void);
        send(delegate, selector, this, Bool::YES, context);
    });
}
