//! Окна редактора, как в Keynote: каждая открытая презентация — в своём окне.
//!
//! * Документ открыт (окном, агентом, импортом) — у него появляется окно
//!   `editor-N` с адресом `index.html?doc=<id>`.
//! * Документ закрыт (в том числе агентом) — его окно убирается.
//! * Закрытие окна и выход (⌘Q) при несохранённых правках спрашивают
//!   «Сохранить / Не сохранять / Отменить».
//!
//! Решения без Tauri — в [`logic`]. Вопросы задаются в отдельном потоке:
//! диалог ждёт ответа, а главный поток должен оставаться свободным.
mod accent;
pub mod writing_direction;
mod fullscreen_titlebar;
mod clipboard_picture;
mod color_panel;
mod font_panel;
mod haptic;
#[cfg(target_os = "macos")]
mod document_title;
pub mod file_tools;
pub mod find_panel;
mod locale_sheet;
pub mod media_library;
mod logic;
#[cfg(target_os = "macos")]
mod native_alert;
mod open_link;
pub mod new_theme;
mod panel_material;
mod popover_window;
mod print;
mod save_panel;
mod share_picker;
pub mod slideshow_prefs;
pub mod toolbar_setup;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use tauri::{ipc::Invoke, AppHandle, Emitter, Manager, RunEvent, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::DialogExt;

use mk_core::{DocId, Origin, WorkspaceEvent};

use crate::state::AppState;
use logic::{asks_again, close_step, keep_draft_answer, quit_all, quit_review_answer, quit_step, reopen_kept_drafts, save_and_quit_into, Answer, QuitReview, QuitStep, CANCEL, REVIEW_CHANGES, SAVE_AND_QUIT, CloseStep, Closing, Registry, SlowWrite, SlowWriteUi, Waited, EDITOR_PREFIX};

const SAVE: &str = "Сохранить";
const DONT_SAVE: &str = "Не сохранять";
/// У черновика «не сохранять» — это удалить его файл, как у Keynote.
const DELETE: &str = "Удалить";
/// Сдвиг нового окна от предыдущего, в точках.
const CASCADE: f64 = 28.0;

#[derive(Default)]
struct Windows {
    registry: Mutex<Registry>,
    /// Последнее окно редактора только что закрыто: просьба о выходе от
    /// Tauri в этот момент — не ⌘Q, приложение остаётся работать (как Keynote).
    last_window_closed: AtomicBool,
    /// Пустая презентация, созданная при запуске или щелчком по Dock: первый
    /// файл из Finder её заменяет, если её не трогали и не прошла минута
    /// ([`logic::gives_way_to_opened_file`]). Первая правка её отпускает.
    launch_draft: Mutex<Option<(DocId, Instant)>>,
    /// Пустая презентация запуска ещё не создана и будет создана, если
    /// система не пришлёт файл раньше.
    launch_draft_due: AtomicBool,
    /// Идёт выход: вопросы уже задаются, второй ⌘Q их не дублирует.
    quitting: AtomicBool,
    /// ⌘Q нажали ещё раз, пока идёт выход: закрытие, ждущее диск, снова
    /// спрашивает «выйти без сохранения».
    quit_again: AtomicBool,
    /// Выход подтверждён — просьбу о выходе больше не останавливать.
    exit_confirmed: AtomicBool,
    /// Последнее окно редактора в фокусе: ему пункты меню, пока в фокусе панель поиска.
    last_editor: Mutex<Option<String>>,
}

/// Последнее окно редактора, бывшее в фокусе (если оно ещё открыто).
pub(crate) fn last_editor<R: Runtime>(app: &AppHandle<R>) -> Option<String> {
    let label = app.state::<Windows>().last_editor.lock().clone();
    label.filter(|l| app.get_webview_window(l).is_some()).or_else(|| menu_target(app).map(|w| w.label().to_string()))
}

pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![window_focus_doc, window_open_folder, new_theme::window_new_theme_create, new_theme::window_new_theme_cancel, new_theme::window_new_theme_memory, window_duplicate_document, window_file_action, window_menu_state, window_text_action, window_clipboard_has_content, clipboard_picture::window_clipboard_add_picture, accent::window_system_accent, writing_direction::window_right_to_left_languages, fullscreen_titlebar::window_titlebar_cover, font_panel::window_font_panel_show, font_panel::window_font_panel_select, save_panel::window_choose_save_path, share_picker::window_share_copy_path, share_picker::window_share_file, share_picker::window_share_document, color_panel::window_color_panel_show, color_panel::window_color_panel_toggle, find_panel::window_find_target, find_panel::window_find_show, find_panel::window_find_use, find_panel::window_find_open, find_panel::window_find_pending, slideshow_prefs::window_slideshow_prefs_get, slideshow_prefs::window_slideshow_prefs_set, toolbar_setup::window_toolbar_get, toolbar_setup::window_toolbar_set, toolbar_setup::window_menu_run, panel_material::window_navigator_material, file_tools::window_file_size_estimate, file_tools::window_reduce_file_size, file_tools::window_write_reduced_copy, file_tools::window_save_theme_ask, file_tools::window_add_user_theme, file_tools::window_write_theme_file, file_tools::window_user_themes, file_tools::window_print, locale_sheet::window_locale_sheet, locale_sheet::window_document_currency, popover_window::window_popover_place, popover_window::window_popover_focus, popover_window::window_popover_reveal, popover_window::window_popover_close, popover_window::window_popover_area, media_library::window_media_menu, media_library::window_open_photos_picker, open_link::window_open_link, haptic::window_haptic_alignment]
}

/// С какой папки начать окно «Открыть…», как у Keynote: папка текущего файла, иначе последнего недавнего.
#[tauri::command]
async fn window_open_folder<R: Runtime>(app: AppHandle<R>, current: Option<String>) -> Option<String> {
    crate::recent::open_folder(&app, current.as_deref().map(std::path::Path::new))
}

/// Показать окно документа (например, «Открыть» выбрал уже открытый файл).
#[tauri::command]
fn window_focus_doc<R: Runtime>(app: AppHandle<R>, doc: DocId) {
    focus(&app, &doc);
}

/// «Файл › Переименовать…» и «Переместить в…».
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileAction {
    Rename,
    MoveTo,
}

/// «Файл › Дублировать» (⇧⌘S), как у Keynote: копия со всеми правками — черновик
/// в своём окне, и окно сразу открывает панель имени у заголовка. Команда синхронная,
/// то есть в главном потоке: окно копии строится после неё и уже видит пометку.
#[tauri::command]
fn window_duplicate_document<R: Runtime>(app: AppHandle<R>, doc: DocId) -> Result<DocId, mk_core::CoreError> {
    let workspace = app.state::<AppState>().workspace.clone();
    let copy = workspace.duplicate(&doc, mk_core::Origin::User)?;
    // Окно копии открывается с панелью имени, как у Keynote. Окно строится по
    // событию открытия; из другого потока панель встаёт в очередь главного
    // потока после него (из главного потока очередь выполнилась бы сразу).
    #[cfg(target_os = "macos")]
    {
        // Лист сохранения копии начинает с папки оригинала, как у Keynote.
        let folder = workspace.summary(&doc).ok().filter(|s| !s.draft).and_then(|s| s.path).and_then(|p| std::path::Path::new(&p).parent().map(|d| d.to_string_lossy().into_owned()));
        let (app, copy) = (app.clone(), copy.clone());
        std::thread::spawn(move || {
            let _ = app.run_on_main_thread(crate::appkit_guard::guarded_or_tell(&app, "переименовать копию", move || {
                document_title::mark_copy(&copy, folder);
                document_title::perform(&copy, FileAction::Rename);
            }));
        });
    }
    Ok(copy)
}

/// «Переименовать…» и «Переместить в…» для окна документа: панели системы, как у Keynote.
#[tauri::command]
fn window_file_action<R: Runtime>(window: WebviewWindow<R>, action: FileAction) {
    let Some(doc) = window.app_handle().state::<Windows>().registry.lock().doc_of(window.label()) else { return };
    #[cfg(target_os = "macos")]
    let _ = window.run_on_main_thread(crate::appkit_guard::guarded_or_tell(window.app_handle(), "переименовать или переместить документ", move || {
        document_title::perform(&doc, action);
    }));
    #[cfg(not(target_os = "macos"))]
    let _ = (doc, action);
}

/// Окно в фокусе: какие пункты меню сейчас доступны и их подписи (как Keynote гасит пункты без выделения).
#[tauri::command]
fn window_menu_state<R: Runtime>(app: AppHandle<R>, enabled: std::collections::HashMap<String, bool>, titles: std::collections::HashMap<String, String>, checked: Option<std::collections::HashMap<String, bool>>) {
    let mut enabled = enabled;
    // Панель поиска в фокусе — её пункты «Правка › Поиск» доступны, что бы ни прислало окно документа.
    if find_panel::is_focused(&app) {
        enabled.extend(find_panel::FOCUSED_ITEMS.map(|id| (id.to_string(), true)));
    }
    crate::menu::set_state(&app, &enabled, &titles, &checked.unwrap_or_default());
    #[cfg(target_os = "macos")]
    let _ = app.run_on_main_thread(crate::appkit_guard::guarded("windows/mod::window_menu_state", crate::menu_look::sync_tab_items));
    // У объекта со ссылкой — «Редактировать ссылку» вместо «Добавить ссылку», как у Keynote.
    #[cfg(target_os = "macos")]
    if let Some(edit) = enabled.get(crate::menu::EDIT_LINK).copied() {
        let _ = app.run_on_main_thread(crate::appkit_guard::guarded("windows/mod::show_link_edit", move || crate::menu_look::show_link_edit(edit)));
    }
}

/// В системном буфере есть что вставить: «Вставить» в меню ячеек серое при пустом буфере, как у Keynote.
/// Синхронная команда идёт на главном потоке — там NSPasteboard и читается.
#[tauri::command]
fn window_clipboard_has_content() -> bool {
    #[cfg(target_os = "macos")]
    // SAFETY: NSPasteboard.generalPasteboard живёт всё время работы приложения; types — массив или nil.
    unsafe {
        use objc2::runtime::AnyObject;
        use objc2::{class, msg_send};
        let board: *mut AnyObject = msg_send![class!(NSPasteboard), generalPasteboard];
        let Some(board) = board.as_ref() else { return false };
        let types: *mut AnyObject = msg_send![board, types];
        let Some(types) = types.as_ref() else { return false };
        let count: usize = msg_send![types, count];
        count > 0
    }
    #[cfg(not(target_os = "macos"))]
    false
}

/// «Вставить в текущем стиле»: системное действие вставки полю ввода в фокусе, как у Keynote.
#[tauri::command]
fn window_text_action<R: Runtime>(app: AppHandle<R>, action: String) -> Result<(), String> {
    if !crate::menu::TEXT_ACTIONS.contains(&action.as_str()) {
        return Err(format!("нет действия {action}"));
    }
    #[cfg(target_os = "macos")]
    app.run_on_main_thread(crate::appkit_guard::guarded("windows/mod::window_text_action", move || crate::menu_look::send_action(&action))).map_err(|e| e.to_string())?;
    #[cfg(not(target_os = "macos"))]
    let _ = app;
    Ok(())
}

pub fn setup<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    app.manage(Windows::default());
    app.manage(popover_window::Popovers::default());
    accent::watch(app);
    fullscreen_titlebar::watch(app);
    #[cfg(target_os = "macos")]
    {
        document_title::set_host(TitleHost { app: app.clone() });
        let _ = app.run_on_main_thread(crate::appkit_guard::guarded("media_library::register_continuity_services", media_library::register_continuity_services));
    }
    let handle = app.clone();
    let workspace = app.state::<AppState>().workspace.clone();
    // Как у Keynote: новый документ сразу лежит файлом «Без названия N» —
    // у заголовка настоящий значок, панель «Имя / Где» его переименовывает.
    #[cfg(target_os = "macos")]
    workspace.set_drafts_folder(drafts_folder());
    workspace.set_versions_folder(mk_core::default_versions_folder());
    workspace.set_themes_folder(mk_core::default_themes_folder());
    workspace.set_shapes_folder(mk_core::default_shapes_folder());
    workspace.subscribe(move |event| on_workspace_event(&handle, event));
    // Черновики, оставленные «Сохранить и завершить», открываются снова.
    #[cfg(target_os = "macos")]
    if let Some(folder) = drafts_folder() {
        reopen_kept_drafts(&workspace, &folder);
    }
    // Окна создаются только для открытых документов: при запуске — новая
    // презентация, если система не прислала файлы, с которыми программу открыли.
    let early = crate::recent::take_early_opens();
    if !early.is_empty() {
        crate::recent::open_from_system(app, early);
    } else if workspace.documents().is_empty() {
        // Не сразу: файл, с которым программу открыли из Finder, приходит
        // чуть позже запуска — тогда пустая презентация не нужна вовсе.
        app.state::<Windows>().launch_draft_due.store(true, Ordering::SeqCst);
        let app = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(LAUNCH_FILE_WAIT);
            let _ = app.clone().run_on_main_thread(crate::appkit_guard::guarded("windows/mod::setup", move || {
                let windows = app.state::<Windows>();
                if !windows.launch_draft_due.swap(false, Ordering::SeqCst) {
                    return;
                }
                let draft = app.state::<AppState>().workspace.create_document_as(None, Origin::System);
                *windows.launch_draft.lock() = Some((draft, Instant::now()));
            }));
        });
    }
    Ok(())
}

/// Сколько ждать файл из Finder, прежде чем открыть пустую презентацию запуска.
const LAUNCH_FILE_WAIT: Duration = Duration::from_millis(400);

/// Окно редактора, куда направлять пункты меню: в фокусе, иначе любое.
pub fn menu_target<R: Runtime>(app: &AppHandle<R>) -> Option<WebviewWindow<R>> {
    let editors: Vec<_> = app.webview_windows().into_iter().filter(|(l, _)| l.starts_with(EDITOR_PREFIX)).map(|(_, w)| w).collect();
    let last = app.state::<Windows>().last_editor.lock().clone();
    editors.iter().find(|w| w.is_focused().unwrap_or(false)).or_else(|| editors.iter().find(|w| Some(w.label()) == last.as_deref())).or(editors.first()).cloned()
}

/// Окно редактора документа `doc`.
pub fn editor_window<R: Runtime>(app: &AppHandle<R>, doc: &DocId) -> Option<WebviewWindow<R>> {
    let label = app.state::<Windows>().registry.lock().label_of(doc)?;
    app.get_webview_window(&label)
}

pub fn focus<R: Runtime>(app: &AppHandle<R>, doc: &DocId) {
    if let Some(w) = editor_window(app, doc) {
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Что открывает «Файл › Открыть…»: свои презентации, PowerPoint и Keynote (импортируются).
const OPEN_EXTENSIONS: &[&str] = &["mykey", "pptx", "key"];

fn is_powerpoint(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pptx"))
}

fn is_keynote(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("key"))
}

pub(crate) fn show_import_report<R: Runtime>(app: &AppHandle<R>, title: &str, report: &mk_interop::ImportReport) {
    let mut unique = Vec::new();
    for s in &report.skipped {
        let s = s.trim();
        if !s.is_empty() && !unique.iter().any(|u| u == s) {
            unique.push(s.to_string());
        }
    }
    if unique.is_empty() {
        return;
    }
    let shown: Vec<String> = unique.iter().take(12).map(|s| format!("• {s}")).collect();
    let more = unique.len().saturating_sub(12);
    let mut lines = vec![format!("Слайдов перенесено: {}. Не перенеслось:", report.slide_count)];
    lines.extend(shown);
    if more > 0 {
        lines.push(format!("…и ещё {more}"));
    }
    let text = lines.join("\n");
    app.dialog().message(text).title(title).kind(tauri_plugin_dialog::MessageDialogKind::Info).blocking_show();
}

/// Пункт меню без окна редактора (все окна закрыты): то, что можно сделать без него.
pub fn menu_without_window<R: Runtime>(app: &AppHandle<R>, id: &str) {
    let workspace = app.state::<AppState>().workspace.clone();
    match id {
        "file.open" => {
            let app = app.clone();
            std::thread::spawn(move || {
                let mut dialog = app.dialog().file().add_filter("Презентация", OPEN_EXTENSIONS);
                if let Some(folder) = crate::recent::open_folder(&app, None) {
                    dialog = dialog.set_directory(folder);
                }
                let Some(path) = dialog.blocking_pick_file() else { return };
                let Ok(path) = path.into_path() else { return };
                // PowerPoint и Keynote открываются новым документом с отчётом о потерях.
                if is_powerpoint(&path) {
                    match crate::show::import_pptx_file(&workspace, &path.to_string_lossy()) {
                        Ok(imported) => {
                            focus(&app, &imported.doc);
                            show_import_report(&app, "Импорт PowerPoint", &imported.report);
                        }
                        Err(e) => error(&app, None, "Не удалось открыть PowerPoint", &e),
                    }
                    return;
                }
                if is_keynote(&path) {
                    match crate::password::open_keynote(&app, &path) {
                        Ok(Some(imported)) => {
                            focus(&app, &imported.doc);
                            show_import_report(&app, "Импорт Keynote", &imported.report);
                        }
                        Ok(None) => {}
                        Err(e) => error(&app, None, "Не удалось открыть Keynote", &e),
                    }
                    return;
                }
                // Защищённый файл откроется после окна «Ввод пароля».
                match crate::password::open_file(&app, &path) {
                    Ok(Some(doc)) => focus(&app, &doc),
                    Ok(None) => {}
                    Err(e) => error(&app, None, "Не удалось открыть презентацию", &e.to_string()),
                }
            });
        }
        _ => {}
    }
}

fn on_workspace_event<R: Runtime>(app: &AppHandle<R>, event: &WorkspaceEvent) {
    let windows = app.state::<Windows>();
    match event {
        WorkspaceEvent::DocumentOpened { doc, .. } => {
            // Версия для окна версий показывается внутри окна своего документа.
            if app.state::<AppState>().workspace.summary(doc).is_ok_and(|s| s.preview) {
                return;
            }
            let Some(label) = windows.registry.lock().open(doc) else { return };
            windows.last_window_closed.store(false, Ordering::SeqCst);
            let (app, doc) = (app.clone(), doc.clone());
            // Событие может прийти из обработчика команды в главном потоке.
            let _ = app.clone().run_on_main_thread(crate::appkit_guard::guarded_or_tell(&app.clone(), "открыть окно документа", move || {
                // Документ успели закрыть, пока окно ждало очереди (пустая
                // презентация запуска уступила место файлу): окно не нужно.
                if app.state::<Windows>().registry.lock().label_of(&doc).as_deref() != Some(label.as_str()) {
                    return;
                }
                if let Err(e) = build_editor(&app, &label, &doc) {
                    eprintln!("окно документа {doc:?}: {e}");
                }
            }));
        }
        WorkspaceEvent::DocumentSaved { doc, .. } | WorkspaceEvent::DocumentMoved { doc, .. } | WorkspaceEvent::DocumentProtectionChanged { doc, .. } | WorkspaceEvent::DocumentFileKindChanged { doc, .. } => sync_title(app, doc),
        WorkspaceEvent::DocumentChanged(c) => {
            // В пустой презентации запуска начали работать — она больше не уступает место.
            let mut launch = windows.launch_draft.lock();
            if launch.as_ref().is_some_and(|(d, _)| *d == c.doc) {
                *launch = None;
            }
            drop(launch);
            sync_title(app, &c.doc);
        }
        WorkspaceEvent::DocumentClosed { doc } => {
            let (label, empty) = {
                let mut r = windows.registry.lock();
                (r.close(doc), r.is_empty())
            };
            let Some(label) = label else { return };
            if empty {
                windows.last_window_closed.store(true, Ordering::SeqCst);
            }
            let (app, doc) = (app.clone(), doc.clone());
            let _ = app.clone().run_on_main_thread(crate::appkit_guard::guarded_or_tell(&app.clone(), "закрыть окно документа", move || {
                #[cfg(target_os = "macos")]
                {
                    document_title::detach(&doc);
                    media_library::detach_window(&label);
                }
                let _ = doc;
                if let Some(w) = app.get_webview_window(&label) {
                    let _ = w.destroy();
                }
            }));
        }
        _ => {}
    }
}

/// Окно не документа (показ, докладчик, пароль): своя группа вкладок. Иначе tao у окна без группы
/// выключает системные вкладки у всей программы, а с ними «Показать панель вкладок» у окон документов.
pub(crate) fn separate_window<'a, R: Runtime, M: Manager<R>>(manager: &'a M, label: impl Into<String>, url: WebviewUrl) -> WebviewWindowBuilder<'a, R, M> {
    let label = label.into();
    let builder = WebviewWindowBuilder::new(manager, &label, url);
    #[cfg(target_os = "macos")]
    let builder = builder.tabbing_identifier(&label);
    builder
}

/// Группа вкладок окон документов: как у Keynote, их можно собрать вкладками в одно окно.
#[cfg(target_os = "macos")]
const DOCUMENT_TABS: &str = "mykeynote-document";

/// Окно сужается до 600 пт, как у Keynote: панель инструментов прячет кнопки в ».
fn build_editor<R: Runtime>(app: &AppHandle<R>, label: &str, doc: &DocId) -> tauri::Result<()> {
    let url = WebviewUrl::App(format!("index.html?doc={}", encode(&doc.0)).into());
    let mut builder = WebviewWindowBuilder::new(app, label, url).title(title_of(app, doc)).inner_size(1440.0, 900.0).min_inner_size(600.0, 600.0)
        .on_new_window(popover_window::on_new_window(app.clone(), label.to_string()));
    #[cfg(target_os = "macos")]
    {
        // Как в Keynote: одна шапка вместо заголовка окна, кнопки окна над
        // лентой слайдов. Под всем окном системный материал «под страницей»:
        // macOS подкрашивает его от обоев, области отличаются вуалью в CSS.
        use tauri::window::{Effect, EffectState, EffectsBuilder};
        builder = builder
            .tabbing_identifier(DOCUMENT_TABS)
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            .transparent(true)
            .effects(EffectsBuilder::new().effect(Effect::UnderPageBackground).state(EffectState::FollowsWindowActiveState).build());
        // Кнопки окна ставит сама система: программа собрана с SDK 15 (build.rs),
        // как Keynote, и кнопки встают точно как у него — 12 точек, шаг 20.
    }
    // Новое окно — лесенкой от окна в фокусе, чтобы не закрыть его целиком.
    if let Some(prev) = menu_target(app).filter(|w| w.label() != label) {
        if let (Ok(pos), Ok(scale)) = (prev.outer_position(), prev.scale_factor()) {
            let pos = pos.to_logical::<f64>(scale);
            builder = builder.position(pos.x + CASCADE, pos.y + CASCADE);
        }
    }
    let window = builder.build()?;
    // Tauri у прозрачного окна выключает системные вкладки у всей программы — возвращаем,
    // как у Keynote: окна документов собираются вкладками. Мы в главном потоке.
    #[cfg(target_os = "macos")]
    {
        let app = app.clone();
        crate::menu_look::allow_window_tabs(move || route_menu(&app, "file.new"));
    }
    #[cfg(target_os = "macos")]
    if let (Ok(ns), Ok(s)) = (window.ns_window(), app.state::<AppState>().workspace.summary(doc)) {
        // Мы в главном потоке (см. `DocumentOpened`), окно только что создано.
        // «Изменено» — и у тронутого черновика: без ответа его не закрыть, как у Keynote.
        // У нетронутой копии «Изменено» нет, хотя закрыть её молча тоже нельзя (лист сам ставит «Изменено»).
        unsafe {
            document_title::attach(ns, doc, s.path.as_deref(), s.shows_edited(), s.draft);
            media_library::attach_continuity_camera(ns, app.clone(), window.label().to_string());
        };
    }
    let _ = window.set_focus();
    #[cfg(target_os = "macos")]
    crate::menu_look::sync_tab_items();
    Ok(())
}

/// Заголовок окна по состоянию документа: имя, путь файла, «Изменено».
fn sync_title<R: Runtime>(app: &AppHandle<R>, doc: &DocId) {
    let (app, doc) = (app.clone(), doc.clone());
    let _ = app.clone().run_on_main_thread(crate::appkit_guard::guarded("windows/mod::sync_title", move || {
        let Ok(s) = app.state::<AppState>().workspace.summary(&doc) else { return };
        #[cfg(target_os = "macos")]
        document_title::update(&doc, s.path.as_deref(), s.shows_edited(), s.draft);
        #[cfg(not(target_os = "macos"))]
        if let Some(w) = editor_window(&app, &doc) {
            let _ = w.set_title(&s.title);
        }
    }));
}

/// Панель заголовка macOS сохраняет и переносит файл через ядро.
#[cfg(target_os = "macos")]
struct TitleHost<R: Runtime> {
    app: AppHandle<R>,
}

#[cfg(target_os = "macos")]
impl<R: Runtime> document_title::TitleHost for TitleHost<R> {
    fn tell_failure(&self, what: &str) {
        tell_failure(&self.app, what, "");
    }

    fn untitled_name(&self, doc: &DocId, in_use: &[String]) -> Option<String> {
        let folder = drafts_folder()?;
        let base = self.app.state::<AppState>().workspace.summary(doc).ok()?.title;
        Some(mk_core::untitled_name(&base, &folder, in_use))
    }

    fn start_save(&self, doc: &DocId, path: &std::path::Path, done: document_title::Finished<()>) {
        let app = self.app.clone();
        self.app.state::<AppState>().workspace.start_save(doc, Some(path.to_path_buf()), Origin::User, move |result| {
            let result = result.map(|_| ()).map_err(|e| e.to_string());
            // Ошибка — главной нити уже нет: замыкание с `done` удаляется здесь,
            // и `Waiting` отпускает блок и документ сам (см. его `Drop`).
            let _ = app.run_on_main_thread(crate::appkit_guard::guarded_or_tell_note(&app, "закончить сохранение", "Файл, возможно, уже записан — проверьте его", move || done(result)));
        });
    }

    fn start_place_file(&self, doc: &DocId, path: &std::path::Path, done: document_title::Finished<std::path::PathBuf>) {
        let app = self.app.clone();
        self.app.state::<AppState>().workspace.start_place_file(doc, path, Origin::User, move |result| {
            let result = result.map_err(|e| e.to_string());
            // Ошибка — главной нити уже нет: замыкание с `done` удаляется здесь,
            // и `Waiting` отпускает блок и документ сам (см. его `Drop`).
            let _ = app.run_on_main_thread(crate::appkit_guard::guarded_or_tell_note(&app, "закончить перенос", "Файл, возможно, уже на новом месте — проверьте его", move || done(result)));
        });
    }
}

#[cfg(target_os = "macos")]
/// Папка черновиков — своя папка приложения, как у Keynote («Keynote — iCloud»):
/// в панели «Где» она видна как «MyKeynote». Не «Документы»: туда приложение
/// само, без выбора человека, писать не может без системного запроса доступа.
fn drafts_folder() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/MyKeynote"))
}

fn title_of<R: Runtime>(app: &AppHandle<R>, doc: &DocId) -> String {
    app.state::<AppState>().workspace.summary(doc).map(|s| s.title).unwrap_or_else(|_| "MyKeynote".into())
}

/// События окон и приложения: закрытие окна, выход, щелчок по значку в Dock.
pub fn on_run_event<R: Runtime>(app: &AppHandle<R>, event: &RunEvent) {
    let Some(windows) = app.try_state::<Windows>() else {
        // Программа ещё запускается: файл откроется в конце `setup`.
        #[cfg(target_os = "macos")]
        if let RunEvent::Opened { urls } = event {
            crate::recent::open_when_ready(urls.iter().filter_map(|u| u.to_file_path().ok()).collect());
        }
        return;
    };
    match event {
        RunEvent::WindowEvent { label, event: WindowEvent::CloseRequested { api, .. }, .. } if label == find_panel::LABEL => {
            // Esc и кнопка окна: панель сначала прячется, уничтожается позже (см. `find_panel::hide`).
            api.prevent_close();
            find_panel::hide(app);
        }
        RunEvent::WindowEvent { label, event: WindowEvent::CloseRequested { .. }, .. } if label == new_theme::LABEL => new_theme::closing(app),
        RunEvent::WindowEvent { label, event: WindowEvent::CloseRequested { api, .. }, .. } => {
            let Some(doc) = windows.registry.lock().doc_of(label) else { return };
            api.prevent_close();
            let app = app.clone();
            std::thread::spawn(move || {
                close_document(&app, &doc);
            });
        }
        RunEvent::WindowEvent { label, event: WindowEvent::Focused(true), .. } if label.starts_with(EDITOR_PREFIX) => {
            *windows.last_editor.lock() = Some(label.clone());
            // Файл из «Открыть недавние» могли удалить, пока окно было в фоне.
            crate::recent::refresh(app);
        }
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            windows.launch_draft_due.store(false, Ordering::SeqCst);
            crate::recent::open_from_system(app, urls.iter().filter_map(|u| u.to_file_path().ok()).collect());
        }
        RunEvent::WindowEvent { label, event: WindowEvent::Destroyed, .. } if label == find_panel::LABEL => find_panel::closed(app),
        RunEvent::WindowEvent { label, event: WindowEvent::Destroyed, .. } if label.starts_with("popover-") => popover_window::forget(app, label),
        // Окно документа закрыто — его всплывающее окно не остаётся сиротой.
        RunEvent::WindowEvent { label, event: WindowEvent::Destroyed, .. } => popover_window::owner_closed(app, label),
        RunEvent::WindowEvent { label, event: WindowEvent::Focused(true), .. } if label == find_panel::LABEL => find_panel::focused(app),
        RunEvent::Exit => {
            let workspace = &app.state::<crate::state::AppState>().workspace;
            workspace.wait_versions_written(Duration::from_secs(5));
            workspace.flush_file_log(Duration::from_secs(1));
        }
        RunEvent::ExitRequested { code, api, .. } => {
            if windows.exit_confirmed.load(Ordering::SeqCst) || code.is_some() {
                return;
            }
            api.prevent_exit();
            // Все окна закрыты — приложение остаётся, как Keynote. Иначе это
            // выход (меню Dock, завершение работы) — с вопросами.
            if !windows.last_window_closed.swap(false, Ordering::SeqCst) {
                quit(app);
            }
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { has_visible_windows: false, .. } => {
            if windows.registry.lock().is_empty() {
                let draft = app.state::<AppState>().workspace.create_document_as(None, Origin::User);
                *windows.launch_draft.lock() = Some((draft, Instant::now()));
            }
        }
        _ => {}
    }
}

/// Пустая презентация запуска — если её ещё не трогали; забирается один раз.
pub fn take_launch_draft<R: Runtime>(app: &AppHandle<R>) -> Option<DocId> {
    let (doc, created) = app.state::<Windows>().launch_draft.lock().take()?;
    let summary = app.state::<AppState>().workspace.summary(&doc).ok()?;
    logic::gives_way_to_opened_file(&summary, created.elapsed()).then_some(doc)
}

/// Файл из Finder открылся: нетронутая пустая презентация запуска закрывается.
pub fn give_way<R: Runtime>(app: &AppHandle<R>, draft: &DocId) {
    let still_untouched = app.state::<AppState>().workspace.summary(draft).is_ok_and(|s| logic::gives_way_to_opened_file(&s, Duration::ZERO));
    if still_untouched {
        close_document(app, draft);
    }
}

/// ⌘Q: закрыть все документы с вопросами; отмена любого вопроса — выхода нет.
pub fn quit<R: Runtime>(app: &AppHandle<R>) {
    let windows = app.state::<Windows>();
    if windows.quitting.swap(true, Ordering::SeqCst) {
        windows.quit_again.store(true, Ordering::SeqCst);
        return;
    }
    windows.quit_again.store(false, Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        let windows = app.state::<Windows>();
        let mut docs = windows.registry.lock().docs();
        for d in app.state::<AppState>().workspace.documents() {
            if !docs.contains(&d.id) {
                docs.push(d.id);
            }
        }
        let quit_now = match quit_step(review_before_quit(&app, &docs), || save_and_quit(&app)) {
            QuitStep::Stay => false,
            QuitStep::Exit => true,
            QuitStep::ReviewEach => quit_all(&docs, |doc| close_document(&app, doc), |doc| wait_closed(&app, doc)),
        };
        if quit_now {
            windows.exit_confirmed.store(true, Ordering::SeqCst);
            app.exit(0);
        }
        windows.quitting.store(false, Ordering::SeqCst);
    });
}

/// «Файл › Закрыть все» (⌥⌘W), как у Keynote: окна документов закрываются по одному, у каждого
/// с несохранёнными правками — свой вопрос, как при ⌘W; «Отменить» оставляет его и остальные открытыми.
fn close_all<R: Runtime>(app: &AppHandle<R>) {
    let docs = app.state::<Windows>().registry.lock().docs();
    let app = app.clone();
    std::thread::spawn(move || {
        quit_all(&docs, |doc| close_document(&app, doc), |doc| wait_closed(&app, doc));
    });
}

/// Несколько документов ждут ответа — сначала, как у Keynote, спросить,
/// просматривать ли их или сохранить всё и выйти.
fn review_before_quit<R: Runtime>(app: &AppHandle<R>, docs: &[DocId]) -> QuitReview {
    let workspace = app.state::<AppState>().workspace.clone();
    let asking = docs.iter().filter(|d| workspace.summary(d).is_ok_and(|s| s.asks_on_close())).count();
    if asking < 2 {
        return QuitReview::Review;
    }
    let pressed = native_alert::ask(
        app,
        None,
        native_alert::Alert {
            title: &format!("Имеется несколько документов приложения MyKeynote с неподтвержденными изменениями ({asking}). Хотите просмотреть эти изменения перед завершением?"),
            message: "Если Вы не просмотрите эти документы, все внесенные изменения будут сохранены.",
            buttons: &[REVIEW_CHANGES, SAVE_AND_QUIT, CANCEL],
            cancel: Some(2),
            style: native_alert::AlertStyle::Warning,
        },
    );
    quit_review_answer(pressed.as_deref())
}

/// «Сохранить и завершить»: все правки записаны, тронутые черновики
/// вернутся при следующем запуске. `false` — записать не вышло: человек
/// узнаёт причину, дальше вопрос про каждый документ.
fn save_and_quit<R: Runtime>(app: &AppHandle<R>) -> bool {
    let workspace = app.state::<AppState>().workspace.clone();
    #[cfg(target_os = "macos")]
    let folder = drafts_folder();
    #[cfg(not(target_os = "macos"))]
    let folder: Option<std::path::PathBuf> = None;
    let Err(reason) = save_and_quit_into(&workspace, folder.as_deref()) else { return true };
    eprintln!("«Сохранить и завершить» не вышло: {reason}");
    native_alert::ask(
        app,
        None,
        native_alert::Alert {
            title: "Не удалось сохранить все документы",
            message: &format!("{reason}\n\nПросмотрите документы по одному."),
            buttons: &["OK"],
            cancel: None,
            style: native_alert::AlertStyle::Warning,
        },
    );
    false
}

/// Документы, которые сейчас закрываются (вопрос или ожидание записи).
fn closing_now() -> &'static parking_lot::Mutex<std::collections::HashSet<DocId>> {
    static CLOSING: std::sync::OnceLock<parking_lot::Mutex<std::collections::HashSet<DocId>>> = std::sync::OnceLock::new();
    CLOSING.get_or_init(Default::default)
}

/// Закрыть документ, спросив про несохранённые правки.
/// Ждёт ответа пользователя: вызывать не из главного потока.
fn close_document<R: Runtime>(app: &AppHandle<R>, doc: &DocId) -> Closing {
    // Закрытие уже идёт (ждёт записи) — второй вопрос «Сохранить?» не нужен.
    if !closing_now().lock().insert(doc.clone()) {
        return Closing::AlreadyClosing;
    }
    // Документ закрыли в другом месте (агент), пока висел вопрос, — он закрыт.
    let closed = close_document_once(app, doc) || app.state::<AppState>().workspace.summary(doc).is_err();
    closing_now().lock().remove(doc);
    if closed { Closing::Closed } else { Closing::Kept }
}

/// Дождаться закрытия, начатого другим потоком. `true` — документ закрыт.
fn wait_closed<R: Runtime>(app: &AppHandle<R>, doc: &DocId) -> bool {
    while closing_now().lock().contains(doc) {
        std::thread::sleep(Duration::from_millis(50));
    }
    app.state::<AppState>().workspace.summary(doc).is_err()
}

fn close_document_once<R: Runtime>(app: &AppHandle<R>, doc: &DocId) -> bool {
    let workspace = app.state::<AppState>().workspace.clone();
    let Ok(summary) = workspace.summary(doc) else { return true };
    let window = editor_window(app, doc);
    // У черновика файл есть, но имени ему не давали: «Сохранить» спрашивает, куда.
    let name = summary.path.as_deref().filter(|_| summary.draft).and_then(|p| std::path::Path::new(p).file_stem()).map(|s| s.to_string_lossy().into_owned());
    let step = close_step(&summary, || {
        focus(app, doc);
        #[cfg(target_os = "macos")]
        if summary.draft {
            if let Some(answer) = ask_keep_draft(app, doc) {
                return answer;
            }
        }
        ask_save(app, window.as_ref(), name.as_deref().unwrap_or(&summary.title), summary.draft)
    });
    let saved = match step {
        CloseStep::Keep => return false,
        CloseStep::Close | CloseStep::Discard => Ok(Waited::Done(())),
        CloseStep::SaveThenClose => save_for_close(app, window.as_ref(), doc, None),
        CloseStep::AskPathThenClose => {
            let mut dialog = app.dialog().file().add_filter("Презентация MyKeynote", &["mykey"]).set_file_name(format!("{}.mykey", name.as_deref().unwrap_or(&summary.title)));
            if let Some(w) = &window {
                dialog = dialog.set_parent(w);
            }
            let Some(path) = dialog.blocking_save_file().and_then(|p| p.into_path().ok()) else { return false };
            save_for_close(app, window.as_ref(), doc, Some(path))
        }
    };
    match saved {
        Err(e) => {
            error(app, window.as_ref(), "Не удалось сохранить презентацию", &e.to_string());
            return false;
        }
        // «Выйти без сохранения»: запись доделается сама, если диск ответит.
        Ok(Waited::Abandoned) => return workspace.close(doc).is_ok(),
        Ok(Waited::Done(())) => {}
    }
    // Правки, сделанные, пока висела запись, в файл не попали: спросить снова.
    // Черновик, сохранённый из листа, тоже уже не черновик и проверяется здесь.
    if asks_again(&step, summary.draft, workspace.summary(doc).is_ok_and(|s| s.dirty)) {
        return close_document_once(app, doc);
    }
    workspace.close(doc).is_ok()
}

/// Сохранить перед закрытием и дождаться конца записи, сколько бы она ни
/// шла: закрыть, не дописав, — потерять правки. Окно всё это время живо
/// (ждёт поток закрытия, не главная нить). Диск не ответил за
/// [`SLOW_DISK`]: при обычном закрытии — сообщение, окно закроется само,
/// когда запись закончится; при выходе — вопрос «выйти без сохранения».
fn save_for_close<R: Runtime>(app: &AppHandle<R>, window: Option<&WebviewWindow<R>>, doc: &DocId, path: Option<std::path::PathBuf>) -> Result<Waited<()>, mk_core::CoreError> {
    let workspace = app.state::<AppState>().workspace.clone();
    let title = workspace.summary(doc).map(|s| s.title).unwrap_or_default();
    let mut ui = CloseUi { app, window, title: &title };
    let mut slow = SlowWrite::new(SLOW_DISK);
    // Уже идёт запись (автосохранение, агент) — сначала дождаться её.
    if slow.wait(WAIT_TICK, |tick| workspace.wait_file_idle(doc, tick).then_some(()), &mut ui) == Waited::Abandoned {
        return Ok(Waited::Abandoned);
    }
    let (tx, rx) = std::sync::mpsc::channel();
    workspace.start_save(doc, path, Origin::User, move |result| {
        let _ = tx.send(result);
    });
    let waited = slow.wait(
        WAIT_TICK,
        |tick| match rx.recv_timeout(tick) {
            Ok(result) => Some(result),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Some(Err(mk_core::CoreError::Io("запись файла прервалась".into()))),
        },
        &mut ui,
    );
    match waited {
        Waited::Done(result) => result.map(|_| Waited::Done(())),
        Waited::Abandoned => Ok(Waited::Abandoned),
    }
}

/// Шаг ожидания записи: так часто закрытие замечает ⌘Q.
const WAIT_TICK: Duration = Duration::from_millis(250);

/// Вопросы и сообщения закрытия, пока диск не отвечает.
struct CloseUi<'a, R: Runtime> {
    app: &'a AppHandle<R>,
    window: Option<&'a WebviewWindow<R>>,
    title: &'a str,
}

impl<R: Runtime> SlowWriteUi for CloseUi<'_, R> {
    fn quitting(&self) -> bool {
        self.app.state::<Windows>().quitting.load(Ordering::SeqCst)
    }

    fn quit_pressed_again(&mut self) -> bool {
        self.app.state::<Windows>().quit_again.swap(false, Ordering::SeqCst)
    }

    fn ask_quit_without_saving(&mut self) -> bool {
        let pressed = native_alert::ask(
            self.app,
            self.window,
            native_alert::Alert {
                title: &format!("Диск не отвечает. Выйти, не сохранив «{}»?", self.title),
                message: &format!("Если выйти сейчас, презентация «{}» закроется без сохранения: пропадут её правки после прошлого сохранения. Остальных презентаций это не касается. macOS могла спросить о доступе к папке — посмотрите, нет ли системного окна с вопросом.", self.title),
                buttons: &[QUIT_WITHOUT_SAVING, KEEP_WAITING],
                cancel: Some(1),
                style: native_alert::AlertStyle::Warning,
            },
        );
        pressed.as_deref() == Some(QUIT_WITHOUT_SAVING)
    }

    fn warn(&mut self) {
        slow_disk(self.app, self.window);
    }
}

const QUIT_WITHOUT_SAVING: &str = "Выйти без сохранения";
const KEEP_WAITING: &str = "Подождать";

/// Сколько закрытие ждёт записи молча.
const SLOW_DISK: Duration = Duration::from_secs(10);

/// Сообщение, что диск не отвечает. Не ждёт ответа: окно закроется само,
/// как только запись закончится.
fn slow_disk<R: Runtime>(app: &AppHandle<R>, window: Option<&WebviewWindow<R>>) {
    native_alert::tell(
        app,
        window,
        native_alert::Alert {
            title: "Презентация ещё сохраняется",
            message: "Диск не отвечает, или macOS ждёт ответа на вопрос о доступе к папке — посмотрите, нет ли системного окна с вопросом. Презентация закроется сама, как только запись закончится; правки не потеряются.",
            buttons: &["OK"],
            cancel: None,
            style: native_alert::AlertStyle::Warning,
        },
    );
}

/// Системный лист Keynote «Вы хотите оставить этот новый документ?» для
/// тронутого черновика (см. [`document_title::ask_keep_draft`]). Ждёт ответа:
/// не из главного потока. `None` — листа нет, спросить своим вопросом.
#[cfg(target_os = "macos")]
fn ask_keep_draft<R: Runtime>(app: &AppHandle<R>, doc: &DocId) -> Option<Answer> {
    let (tx, rx) = std::sync::mpsc::channel();
    let d = doc.clone();
    app.run_on_main_thread(crate::appkit_guard::guarded_or_tell(app, "спросить, сохранить ли черновик", move || {
        let answered = tx.clone();
        if !document_title::ask_keep_draft(&d, Box::new(move |sheet| {
            let _ = answered.send(Some(sheet));
        })) {
            let _ = tx.send(None);
        }
    }))
    .ok()?;
    // Окно закрыли, пока висел лист, — ответа не будет, не ждать вечно.
    let sheet = logic::wait_alert_answer(&rx, || editor_window(app, doc).is_some(), Duration::from_millis(250))??;
    Some(keep_draft_answer(&app.state::<AppState>().workspace, doc, sheet))
}

fn ask_save<R: Runtime>(app: &AppHandle<R>, window: Option<&WebviewWindow<R>>, title: &str, draft: bool) -> Answer {
    let (message, heading, dont_save) = if draft {
        ("Если не сохранить, презентация будет удалена.", format!("Сохранить презентацию «{title}»?"), DELETE)
    } else {
        ("Если не сохранить, изменения будут потеряны.", format!("Сохранить изменения в презентации «{title}»?"), DONT_SAVE)
    };
    let pressed = native_alert::ask(
        app,
        window,
        native_alert::Alert { title: &heading, message, buttons: &[SAVE, dont_save, CANCEL], cancel: Some(2), style: native_alert::AlertStyle::Warning },
    );
    match pressed.as_deref() {
        Some(SAVE) => Answer::Save,
        Some(DONT_SAVE | DELETE) => Answer::DontSave,
        _ => Answer::Cancel,
    }
}

fn error<R: Runtime>(app: &AppHandle<R>, window: Option<&WebviewWindow<R>>, title: &str, text: &str) {
    native_alert::ask(app, window, native_alert::Alert { title, message: text, buttons: &["OK"], cancel: None, style: native_alert::AlertStyle::Critical });
}

/// Действие человека не получилось из-за исключения macOS (оно в журнале).
/// Не ждёт ответа: зовётся и с главной нити.
/// `note` — пояснение в начале текста (пустое — без него).
pub(crate) fn tell_failure<R: Runtime>(app: &AppHandle<R>, what: &str, note: &str) {
    let message = failure_text(note, &crate::appkit_guard::log_place());
    native_alert::tell(app, None, native_alert::Alert { title: &failure_title(what), message: &message, buttons: &["OK"], cancel: None, style: native_alert::AlertStyle::Critical });
}

/// Заголовок сообщения о неудаче: коротко, что не получилось.
fn failure_title(what: &str) -> String {
    format!("Не получилось {what}")
}

/// Текст сообщения о неудаче: пояснение, затем что программа работает и где журнал.
fn failure_text(note: &str, log: &str) -> String {
    let main = format!("macOS сообщила об ошибке, MyKeynote продолжает работать. Подробности — в журнале {log}.");
    if note.is_empty() { main } else { format!("{note}. {main}") }
}

/// Сообщение об ошибке без окна-родителя.
pub(crate) fn show_error<R: Runtime>(app: &AppHandle<R>, title: &str, text: &str) {
    error(app, None, title, text);
}

/// Отправить пункт меню окну редактора в фокусе (а не всем окнам сразу).
pub fn route_menu<R: Runtime>(app: &AppHandle<R>, id: &str) {
    if id == crate::menu::QUIT {
        quit(app);
        return;
    }
    if crate::show::handle_menu(app, id) {
        return;
    }
    if crate::recent::handle_menu(app, id) {
        return;
    }
    if find_panel::handle_menu(app, id) {
        return;
    }
    if id == crate::menu::CLOSE_ALL {
        close_all(app);
        return;
    }
    // ⌘N, ⌥⌘N и «Новый…» в Dock — окно «Выбрать тему», в каком бы окне ни были.
    if id == "file.new" || id == crate::menu::NEW_ALT {
        new_theme::show(app);
        return;
    }
    if let Some(action) = crate::menu::window_tab_action(id) {
        #[cfg(target_os = "macos")]
        let _ = app.run_on_main_thread(crate::appkit_guard::guarded_or_tell(app, "выполнить команду меню вкладок", move || {
            crate::menu_look::send_action(action);
            crate::menu_look::sync_tab_items();
        }));
        #[cfg(not(target_os = "macos"))]
        let _ = action;
        return;
    }
    match menu_target(app) {
        Some(w) => {
            let _ = w.emit_to(w.label(), crate::menu::MENU_EVENT, id);
        }
        None => menu_without_window(app, id),
    }
}

/// Значение параметра адреса: всё, кроме букв, цифр и `-_.~`, кодируется.
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod failure_message_tests {
    use super::{failure_text, failure_title};

    #[test]
    fn title_is_short_and_note_goes_to_text() {
        assert_eq!(failure_title("закончить сохранение"), "Не получилось закончить сохранение");
        let text = failure_text("Файл, возможно, уже записан — проверьте его", "/tmp/appkit.log");
        assert!(text.starts_with("Файл, возможно, уже записан — проверьте его. "), "{text}");
        assert!(text.ends_with("в журнале /tmp/appkit.log."), "{text}");
        assert!(!failure_text("", "/tmp/appkit.log").starts_with(". "));
    }
}
