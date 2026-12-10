//! «Файл › Открыть недавние», как у Keynote. Список один на всю программу
//! и лежит в её настройках (`recent.json`), поэтому переживает перезапуск.
//! Открытие и сохранение презентации ставят её первой; черновики «Без названия»
//! в список не попадают. Тот же список получает macOS — его показывает меню
//! значка в Dock. Правила списка (порядок, число, подписи) — `mk_agent::recent`.
use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use tauri::menu::{IsMenuItem, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager, Runtime};

use mk_agent::recent::{RecentDocuments, RecentEntry, RecentHost};
use mk_core::{DocId, WorkspaceEvent};

use crate::state::AppState;

pub const SUBMENU: &str = "Открыть недавние";
const CLEAR: &str = "file.recentClear";
const ITEM_PREFIX: &str = "file.recent.";

struct Recent<R: Runtime> {
    list: Mutex<RecentDocuments>,
    /// Пункты меню сейчас: id пункта `file.recent.N` — N-й путь.
    shown: Mutex<Vec<RecentEntry>>,
    menu: Mutex<Option<Submenu<R>>>,
    /// Номер последнего пересчёта: ответ старого пересчёта, пришедший позже, не ставится.
    generation: std::sync::atomic::AtomicU64,
}

fn settings_path<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("recent.json"))
}

fn load<R: Runtime>(app: &AppHandle<R>) -> RecentDocuments {
    settings_path(app).map(|p| RecentDocuments::load(&p)).unwrap_or_default()
}

fn save<R: Runtime>(app: &AppHandle<R>, list: &RecentDocuments) {
    if let Some(p) = settings_path(app) {
        if let Err(e) = list.save(&p) {
            eprintln!("недавние: не записан {}: {e}", p.display());
        }
    }
}

/// Пустое подменю «Открыть недавние» для меню «Файл»; пункты ставит [`refresh`].
pub fn submenu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
    if app.try_state::<Recent<R>>().is_none() {
        app.manage(Recent::<R> { list: Mutex::new(load(app)), shown: Mutex::default(), menu: Mutex::default(), generation: Default::default() });
    }
    let menu = Submenu::with_id(app, "file.recentMenu", SUBMENU, true)?;
    *app.state::<Recent<R>>().menu.lock() = Some(menu.clone());
    Ok(menu)
}

/// Слушать открытия и сохранения. После установки меню.
pub fn setup<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    app.state::<AppState>().workspace.subscribe(move |event| on_workspace_event(&handle, event));
    // Список Dock дополняется недостающими файлами из нашего: что уже там, не трогаем —
    // файл, открытый за время проверки диска, не выпадет.
    #[cfg(target_os = "macos")]
    if let Some(state) = app.try_state::<Recent<R>>() {
        let handle = app.clone();
        state.list.lock().refresh_off_thread(
            |_, _| None,
            |p| p.exists(),
            move |_, list| {
                let _ = handle.run_on_main_thread(crate::appkit_guard::guarded("recent::setup", move || native::add_missing(&list)));
            },
        );
    }
    #[cfg(target_os = "macos")]
    {
        let handle = app.clone();
        let _ = app.run_on_main_thread(crate::appkit_guard::guarded("recent::setup", move || {
            set_dock_menu(&handle, 0);
            // Файл удалили, пока окно в фокусе: пункт уходит, как только открывают меню «Файл».
            let opened = handle.clone();
            crate::menu_look::on_menu_open("Файл", move || refresh(&opened));
        }));
    }
    refresh(app);
}

/// Пункт «Новый…» в меню Dock (окно «Выбрать тему», как ⌘N). Делегата приложения может ещё не быть —
/// тогда повтор чуть позже, иначе пункта в Dock не будет совсем.
#[cfg(target_os = "macos")]
fn set_dock_menu<R: Runtime>(app: &AppHandle<R>, tries: u32) {
    let new = app.clone();
    if crate::menu_look::set_dock_menu("Новый…", move || crate::windows::route_menu(&new, "file.new")) || tries >= 50 {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(100));
        let again = app.clone();
        let _ = app.run_on_main_thread(crate::appkit_guard::guarded("recent::set_dock_menu", move || set_dock_menu(&again, tries + 1)));
    });
}

fn on_workspace_event<R: Runtime>(app: &AppHandle<R>, event: &WorkspaceEvent) {
    let (doc, path) = match event {
        WorkspaceEvent::DocumentOpened { doc, path: Some(path), .. } => (doc, path),
        WorkspaceEvent::DocumentSaved { doc, path, .. } | WorkspaceEvent::DocumentMoved { doc, path, .. } => (doc, path),
        _ => return,
    };
    if !is_named_file(app, doc) {
        return;
    }
    note(app, Path::new(path));
}

/// Черновик «Без названия N» — ещё не файл человека, у Keynote его нет в недавних.
fn is_named_file<R: Runtime>(app: &AppHandle<R>, doc: &DocId) -> bool {
    app.state::<AppState>().workspace.summary(doc).is_ok_and(|s| !s.draft && s.path.is_some())
}

/// Файл открыт или сохранён. Запись — сразу, в порядке открытий; закладка делается на
/// диске в своей нити и дописывается на место, не сдвигая список.
fn note<R: Runtime>(app: &AppHandle<R>, path: &Path) {
    let Some(state) = app.try_state::<Recent<R>>() else { return };
    let changed = state.list.lock().note(path, None);
    #[cfg(target_os = "macos")]
    {
        let path = path.to_path_buf();
        let _ = app.run_on_main_thread(crate::appkit_guard::guarded("recent::note", move || native::note(&path)));
    }
    let (app, path) = (app.clone(), path.to_path_buf());
    std::thread::spawn(move || {
        let Some(state) = app.try_state::<Recent<R>>() else { return };
        #[cfg(target_os = "macos")]
        let bookmark = native::bookmark(&path);
        #[cfg(not(target_os = "macos"))]
        let bookmark: Option<String> = None;
        let mut list = state.list.lock();
        let marked = bookmark.is_some_and(|b| list.set_bookmark(&path, b));
        if changed || marked {
            save(&app, &list);
        }
        drop(list);
        refresh(&app);
    });
}

/// Где файл сейчас, по закладке. Трогает диск — не на главной нити.
fn locate(path: &str, bookmark: Option<&str>) -> Option<(String, Option<String>)> {
    #[cfg(target_os = "macos")]
    return native::locate(path, bookmark?);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (path, bookmark);
        None
    }
}

/// Список сдвинулся по закладкам: запомнить, если за это время его никто не менял.
fn keep_followed<R: Runtime>(app: &AppHandle<R>, before: &RecentDocuments, followed: Option<RecentDocuments>) {
    let (Some(followed), Some(state)) = (followed, app.try_state::<Recent<R>>()) else { return };
    let mut list = state.list.lock();
    if *list == *before {
        *list = followed;
        save(app, &list);
    }
}

/// Пункты меню: по закладкам и только существующие файлы. Трогает диск — не на главной нити.
pub fn entries<R: Runtime>(app: &AppHandle<R>) -> Vec<RecentEntry> {
    let Some(state) = app.try_state::<Recent<R>>() else { return Vec::new() };
    let before = state.list.lock().clone();
    let mut list = before.clone();
    let followed = list.follow(locate).then(|| list.clone());
    keep_followed(app, &before, followed);
    list.entries(|p| p.exists())
}

/// Сколько окно «Открыть…» ждёт ответа диска о папке.
const FOLDER_CHECK_LIMIT: std::time::Duration = std::time::Duration::from_millis(300);

/// С какой папки начать окно «Открыть…»: папка текущего файла, иначе последнего недавнего.
pub fn open_folder<R: Runtime>(app: &AppHandle<R>, current: Option<&Path>) -> Option<String> {
    let folder = app.try_state::<Recent<R>>()?.list.lock().open_folder(current)?;
    // Мёртвый сетевой том отвечает долго — окно «Открыть…» его не ждёт, открывается без папки.
    let asked = folder.clone();
    let is_dir = mk_agent::recent::answer_within(FOLDER_CHECK_LIMIT, move || Path::new(&asked).is_dir());
    (is_dir == Some(true)).then_some(folder)
}

pub fn clear<R: Runtime>(app: &AppHandle<R>) {
    let Some(state) = app.try_state::<Recent<R>>() else { return };
    state.list.lock().clear();
    save(app, &state.list.lock());
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(crate::appkit_guard::guarded("recent::clear", native::clear));
    refresh(app);
}

/// Пересобрать подменю: файл могли удалить, пока программа работала. Файлы проверяются
/// в своей нити (диск может не отвечать), главной нити достаётся готовый список.
pub fn refresh<R: Runtime>(app: &AppHandle<R>) {
    let Some(state) = app.try_state::<Recent<R>>() else { return };
    let generation = state.generation.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    let handle = app.clone();
    let before = state.list.lock().clone();
    before.clone().refresh_off_thread(
        locate,
        |p| p.exists(),
        move |followed, list| {
            keep_followed(&handle, &before, followed);
            let app = handle.clone();
            let _ = handle.run_on_main_thread(crate::appkit_guard::guarded("recent::refresh", move || rebuild(&app, generation, list)));
        },
    );
}

/// Только на главной нити; диск не трогает.
fn rebuild<R: Runtime>(app: &AppHandle<R>, generation: u64, list: Vec<RecentEntry>) {
    let Some(state) = app.try_state::<Recent<R>>() else { return };
    if state.generation.load(std::sync::atomic::Ordering::SeqCst) != generation {
        return;
    }
    let Some(menu) = state.menu.lock().clone() else { return };
    if *state.shown.lock() == list && menu.items().map(|i| !i.is_empty()).unwrap_or(false) {
        return;
    }
    let build = || -> tauri::Result<()> {
        for item in menu.items()? {
            menu.remove(&item as &dyn IsMenuItem<R>)?;
        }
        for (i, e) in list.iter().enumerate() {
            menu.append(&MenuItem::with_id(app, format!("{ITEM_PREFIX}{i}"), e.title(), true, None::<&str>)?)?;
        }
        if !list.is_empty() {
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        }
        // Пустой список — один серый «Очистить меню», как у Keynote.
        menu.append(&MenuItem::with_id(app, CLEAR, "Очистить меню", !list.is_empty(), None::<&str>)?)?;
        Ok(())
    };
    if let Err(e) = build() {
        eprintln!("меню «{SUBMENU}»: {e}");
        return;
    }
    #[cfg(target_os = "macos")]
    crate::menu_look::set_recent_looks(&["Файл", SUBMENU], &list);
    *state.shown.lock() = list;
}

/// Пункт подменю: открыть файл или очистить список. `true` — пункт наш.
pub fn handle_menu<R: Runtime>(app: &AppHandle<R>, id: &str) -> bool {
    if id == CLEAR {
        clear(app);
        return true;
    }
    let Some(index) = id.strip_prefix(ITEM_PREFIX).and_then(|n| n.parse::<usize>().ok()) else { return false };
    let path = app.try_state::<Recent<R>>().and_then(|s| s.shown.lock().get(index).map(|e| e.path.clone()));
    if let Some(path) = path {
        let app = app.clone();
        std::thread::spawn(move || {
            if let Err(e) = open(&app, &path) {
                crate::windows::show_error(&app, "Не удалось открыть презентацию", &e);
            }
        });
    }
    true
}

/// Открыть, как «Открыть…»: защищённый файл — после окна пароля, уже открытый — показать его окно.
/// Не на главном потоке: диск может не отвечать.
fn open<R: Runtime>(app: &AppHandle<R>, path: &str) -> Result<String, String> {
    let p = Path::new(path);
    if !p.exists() {
        refresh(app);
        return Err(format!("Файла «{path}» больше нет."));
    }
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("key")) {
        return match crate::password::open_keynote(app, p)? {
            Some(imported) => {
                crate::windows::focus(app, &imported.doc);
                crate::windows::show_import_report(app, "Импорт Keynote", &imported.report);
                Ok(format!("imported {path} as doc {}", imported.doc.0))
            }
            None => Ok(format!("{path} is password-protected: the password window is shown to the person")),
        };
    }
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pptx")) {
        let workspace = app.state::<crate::state::AppState>().workspace.clone();
        let imported = crate::show::import_pptx_file(&workspace, path)?;
        crate::windows::focus(app, &imported.doc);
        crate::windows::show_import_report(app, "Импорт PowerPoint", &imported.report);
        return Ok(format!("imported {path} as doc {}", imported.doc.0));
    }
    match crate::password::open_file(app, p) {
        Ok(Some(doc)) => {
            crate::windows::focus(app, &doc);
            Ok(format!("opened {path} as doc {}", doc.0))
        }
        Ok(None) => Ok(format!("{path} is password-protected: the password window is shown to the person")),
        Err(e) => Err(e.to_string()),
    }
}

/// Файлы, которые прислала система (значок в Dock, Finder): открыть, как из меню.
/// Файлы, которые система прислала до запуска окон: двойной щелчок по файлу,
/// когда программа закрыта, приходит раньше, чем она готова. Их открывает
/// [`take_early_opens`] в конце запуска — вместо пустой новой презентации, как у Keynote.
static EARLY_OPENS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

pub fn open_when_ready(paths: Vec<PathBuf>) {
    EARLY_OPENS.lock().extend(paths);
}

pub fn take_early_opens() -> Vec<PathBuf> {
    std::mem::take(&mut *EARLY_OPENS.lock())
}

pub fn open_from_system<R: Runtime>(app: &AppHandle<R>, paths: Vec<PathBuf>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let launch_draft = crate::windows::take_launch_draft(&app);
        let mut opened = false;
        for path in paths {
            // Файл темы ставится в «Мои темы», и открывается окно выбора темы, как у Keynote;
            // пустой черновик запуска ему уступает.
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case(mk_core::user_themes::THEME_EXTENSION)) {
                match crate::windows::file_tools::install_theme_file(&app, &path) {
                    Ok(_) => {
                        crate::windows::new_theme::show(&app);
                        opened = true;
                    }
                    Err(e) => crate::windows::show_error(&app, "Не удалось добавить тему", &e.to_string()),
                }
                continue;
            }
            let path = path.to_string_lossy().into_owned();
            match open(&app, &path) {
                Ok(_) => opened = true,
                Err(e) => crate::windows::show_error(&app, "Не удалось открыть презентацию", &e),
            }
        }
        if let (true, Some(draft)) = (opened, launch_draft) {
            crate::windows::give_way(&app, &draft);
        }
    });
}

/// Недавние для агента (`recent`).
pub struct AppRecent<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> AppRecent<R> {
    pub fn new(app: &AppHandle<R>) -> Self {
        Self { app: app.clone() }
    }
}

impl<R: Runtime> RecentHost for AppRecent<R> {
    fn recent(&self) -> Vec<RecentEntry> {
        entries(&self.app)
    }
    fn open_recent(&self, path: &str) -> Result<String, String> {
        open(&self.app, path)
    }
    fn clear_recent(&self) -> Result<(), String> {
        clear(&self.app);
        Ok(())
    }
}

/// Тот же список у macOS: его показывает меню значка в Dock.
#[cfg(target_os = "macos")]
mod native {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;

    /// Только на главном потоке.
    pub fn note(path: &std::path::Path) {
        let Some(path) = path.to_str() else { return };
        // SAFETY: главный поток (run_on_main_thread); общий NSDocumentController живёт всё время работы.
        unsafe {
            let controller: *mut AnyObject = msg_send![class!(NSDocumentController), sharedDocumentController];
            let url: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: &*NSString::from_str(path)];
            if let (Some(controller), Some(url)) = (controller.as_ref(), url.as_ref()) {
                let _: () = msg_send![controller, noteNewRecentDocumentURL: url];
            }
        }
    }

    /// Дописать в список macOS файлы, которых там нет (старые первыми). Только на главном потоке.
    pub fn add_missing(list: &[mk_agent::recent::RecentEntry]) {
        // SAFETY: главный поток; общий NSDocumentController живёт всё время работы.
        let known: Vec<std::path::PathBuf> = unsafe {
            let controller: *mut AnyObject = msg_send![class!(NSDocumentController), sharedDocumentController];
            let Some(controller) = controller.as_ref() else { return };
            let urls: *mut AnyObject = msg_send![controller, recentDocumentURLs];
            let Some(urls) = urls.as_ref() else { return };
            let count: usize = msg_send![urls, count];
            (0..count)
                .filter_map(|i| {
                    let url: *mut AnyObject = msg_send![urls, objectAtIndex: i];
                    let path: *mut NSString = msg_send![url.as_ref()?, path];
                    path.as_ref().map(|p| mk_core::nfc(std::path::Path::new(&p.to_string())))
                })
                .collect()
        };
        for e in list.iter().rev() {
            if !known.contains(&mk_core::nfc(std::path::Path::new(&e.path))) {
                note(std::path::Path::new(&e.path));
            }
        }
    }

    /// Закладка файла (base64). Трогает диск — не на главной нити.
    pub fn bookmark(path: &std::path::Path) -> Option<String> {
        use base64::Engine;
        let path = path.to_str()?;
        // SAFETY: NSURL и NSData потокобезопасны; объекты живут в этом вызове.
        unsafe {
            let url: *mut AnyObject = msg_send![class!(NSURL), fileURLWithPath: &*NSString::from_str(path)];
            let data: *mut AnyObject = msg_send![
                url.as_ref()?,
                bookmarkDataWithOptions: 0usize,
                includingResourceValuesForKeys: std::ptr::null::<AnyObject>(),
                relativeToURL: std::ptr::null::<AnyObject>(),
                error: std::ptr::null_mut::<*mut AnyObject>()
            ];
            let data = data.as_ref()?;
            let len: usize = msg_send![data, length];
            let bytes: *const u8 = msg_send![data, bytes];
            (!bytes.is_null()).then(|| base64::engine::general_purpose::STANDARD.encode(std::slice::from_raw_parts(bytes, len)))
        }
    }

    /// Где файл сейчас по закладке и свежая закладка, если старая устарела.
    /// Сетевые диски не подключает, окон не показывает. Трогает диск — не на главной нити.
    pub fn locate(_path: &str, bookmark: &str) -> Option<(String, Option<String>)> {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD.decode(bookmark).ok()?;
        const WITHOUT_UI: usize = 1 << 8;
        const WITHOUT_MOUNTING: usize = 1 << 9;
        // SAFETY: как в `bookmark`.
        unsafe {
            let data: *mut AnyObject = msg_send![class!(NSData), dataWithBytes: bytes.as_ptr().cast::<std::ffi::c_void>(), length: bytes.len()];
            let mut stale = objc2::runtime::Bool::NO;
            let url: *mut AnyObject = msg_send![
                class!(NSURL),
                URLByResolvingBookmarkData: data.as_ref()?,
                options: WITHOUT_UI | WITHOUT_MOUNTING,
                relativeToURL: std::ptr::null::<AnyObject>(),
                bookmarkDataIsStale: &mut stale,
                error: std::ptr::null_mut::<*mut AnyObject>()
            ];
            let path: *mut NSString = msg_send![url.as_ref()?, path];
            let path = path.as_ref()?.to_string();
            let fresh = if stale.as_bool() { bookmark_of(&path) } else { None };
            Some((path, fresh))
        }
    }

    fn bookmark_of(path: &str) -> Option<String> {
        bookmark(std::path::Path::new(path))
    }

    /// Только на главном потоке.
    pub fn clear() {
        // SAFETY: как в `note`.
        unsafe {
            let controller: *mut AnyObject = msg_send![class!(NSDocumentController), sharedDocumentController];
            if let Some(controller) = controller.as_ref() {
                let _: () = msg_send![controller, clearRecentDocuments: std::ptr::null::<AnyObject>()];
            }
        }
    }
}
