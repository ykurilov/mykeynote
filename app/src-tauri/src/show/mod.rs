//! Этап B — показ, переходы, экспорт и импорт.
//!
//! Папка принадлежит этому этапу. Все команды Tauri этапа называются `show_*`
//! и регистрируются в [`handler`]; запуск фоновых служб — в [`setup`].
//! Файлы вне своих папок этап не правит (см. docs/ARCHITECTURE.md).
//!
//! Показ — два окна того же фронтенда: `show-N` (`?view=show`, слайды во весь
//! экран) и `presenter-N` (`?view=presenter`, режим докладчика). Есть второй
//! экран — как у Keynote: показ на внешнем, докладчик на экране Mac, X меняет
//! их местами (см. [`displays`]). Экран один —
//! показ во весь экран, докладчик обычным окном позади.
//!
//! Режим «В окне» (как в Keynote): показ — обычное окно без рамки и заголовка,
//! в нём только слайд. Его видят программы захвата окна (эфиры, запись).
//! Окна других документов на время показа спрятаны. Управляют показом из окна
//! докладчика или клавишами в окне показа.
mod curtain;
mod stage;
mod displays;
pub(crate) use displays::show_swap_displays;
mod interop;
mod frame_log;
pub(crate) mod movie_frames;
mod window_mode;

mod play_menu;
mod reactivate;
mod rehearsal;
pub use play_menu::{PLAY_CLEAR_RECORDING, PLAY_CUSTOMIZE_PRESENTER, PLAY_RECORD, PLAY_RECORDING, PLAY_REHEARSE, PLAY_START};
pub use interop::{import_keynote_file_with_password, import_pptx_file, ImportResult};
pub use window_mode::{handle_menu, show_focus_presenter, presenter_in_window, presenter_menu_title, windowed_mode, MODE_FULLSCREEN, MODE_WINDOW, PRESENTER_IN_WINDOW};

use std::sync::atomic::{AtomicU32, Ordering};

use tauri::{ipc::Invoke, AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Monitor, Runtime, WebviewUrl, WebviewWindowBuilder};

pub fn handler<R: Runtime>() -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    tauri::generate_handler![show_available, show_start, displays::show_swap_displays, displays::show_open_display_settings, show_stop, show_at_slide, show_menu_state, show_add_recording_audio, window_mode::show_ack_close, window_mode::show_window_chrome, window_mode::show_focus_presenter, window_mode::show_hide_app, window_mode::show_window_painted, show_shortcuts_toggle, frame_log::show_frame_log_enabled, frame_log::show_frame_log, interop::show_export_pdf, interop::show_export_pptx, interop::show_export_movie, interop::show_export_images, interop::show_cancel_export_movie, interop::show_import_pptx, interop::show_import_keynote]
}

/// Пересчитать доступность пунктов «Воспроизведения» (после сборки меню).
pub fn refresh_play_menu<R: Runtime>(app: &AppHandle<R>) {
    play_menu::refresh(app);
}

pub fn setup<R: Runtime>(_app: &AppHandle<R>) -> tauri::Result<()> {
    Ok(())
}

/// Готов ли этап. Окно может прятать его пункты, пока этап не сделан.
#[tauri::command]
fn show_available() -> bool {
    true
}

static NEXT_SHOW: AtomicU32 = AtomicU32::new(1);
/// Номер идущего показа, 0 — показа нет.
static RUNNING_SHOW: AtomicU32 = AtomicU32::new(0);

/// Показ `n` ещё идёт: его не закончили и не сменили новым, пока закрывалась шторка.
fn show_still_running(running: u32, n: u32) -> bool {
    running != 0 && running == n
}
/// Документ идущего показа: после показа фокус возвращается его окну.
static LAST_SHOW_DOC: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);

/// Слайд, на котором идёт показ: после выхода редактор встаёт на него, как у Keynote 14.5 (запись g3 05.12).
static LAST_SHOWN_SLIDE: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);

/// Событие окнам документов: показ документа `doc` кончился на слайде `slide`.
const ENDED_AT_EVENT: &str = "show-ended-at";

#[derive(Clone, serde::Serialize)]
struct ShowEndedAt {
    doc: String,
    slide: String,
}

/// Окно показа перешло на слайд `slide`.
#[tauri::command]
fn show_at_slide(slide: String) {
    *LAST_SHOWN_SLIDE.lock() = Some(slide);
}

/// Начать показ документа `doc` со слайда `slide` (без него — с первого).
/// `title` — имя окна показа в режиме «В окне» (его видят программы захвата),
/// `aspect` — ширина слайда к высоте. `rehearse` — «rehearse» или «customize»:
/// вместо показа только экран докладчика (см. [`rehearsal`]). `recording` —
/// «record» (записать показ с голосом) или «play» (проиграть запись).
/// `presenter` — «Включить экран докладчика в полноэкранном режиме» (без него — да):
/// снят — при двух экранах во весь экран идёт один показ, без окна докладчика; на одном экране
/// флажок не действует, как у Keynote.
#[tauri::command]
pub(crate) fn show_start<R: Runtime>(app: AppHandle<R>, doc: String, slide: Option<String>, title: Option<String>, aspect: Option<f64>, rehearse: Option<String>, recording: Option<String>, windowed: Option<bool>, presenter: Option<bool>) -> Result<(), String> {
    close_show_windows(&app);
    rehearsal::finish();
    let rehearse = rehearse.as_deref().and_then(rehearsal::Rehearsal::parse);
    let n = NEXT_SHOW.fetch_add(1, Ordering::Relaxed);
    RUNNING_SHOW.store(n, Ordering::SeqCst);
    // `windowed` — только этот показ (кнопка «Воспроизвести в окне»), режим из меню не меняется.
    let windowed = windowed.unwrap_or_else(|| windowed_mode(&app));
    let address = |view: &str| {
        let mut q = format!("index.html?view={view}&doc={}", encode(&doc));
        if windowed {
            q.push_str("&windowed=1");
        }
        if let Some(s) = &slide {
            q.push_str(&format!("&slide={}", encode(s)));
        }
        q.push_str(recording_query(recording.as_deref()));
        q
    };
    let query = |view: &str| WebviewUrl::App(address(view).into());

    *LAST_SHOW_DOC.lock() = Some(doc.clone());
    *LAST_SHOWN_SLIDE.lock() = None;
    let editor = crate::windows::editor_window(&app, &mk_core::DocId(doc.clone()));
    let editor_monitor = editor.as_ref().and_then(|w| w.current_monitor().ok().flatten());
    // Как у Keynote: показ — на внешнем экране, докладчик — на экране Mac (X меняет их местами).
    let (show_monitor, presenter_monitor, two_screens) = match displays::current(&app) {
        Some((show, presenter, two)) => (Some(show), Some(presenter), two),
        None => (editor_monitor.clone().or_else(|| app.primary_monitor().ok().flatten()), editor_monitor.clone(), false),
    };

    // Имя окна показа — имя презентации, как в Keynote: по нему окно находят в программах захвата.
    let title = title.or_else(|| presentation_name(&app, &doc)).map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| "Без названия".into());
    let aspect = aspect.filter(|a| a.is_finite() && *a > 0.1).unwrap_or(16.0 / 9.0);
    play_menu::set_showing(&app, true);
    if let Some(kind) = rehearse {
        let presenter = WebviewUrl::App(format!("{}{}", address("presenter"), kind.query()).into());
        return rehearsal::start(&app, n, presenter, query("show"), !rehearsal::presenter_full_screen(Some(kind), windowed), editor_monitor.as_ref(), false);
    }
    if recording.as_deref() == Some("record") {
        // Студия записи Keynote: экран докладчика с панелью записи во весь экран (или «В окне»),
        // а скрытое окно показа проигрывает переходы и сборки.
        return rehearsal::start(&app, n, query("presenter"), query("show"), !rehearsal::presenter_full_screen(None, windowed), editor_monitor.as_ref(), true);
    }
    if windowed {
        return window_mode::start(&app, n, query("presenter"), query("show"), &title, aspect, editor.as_ref(), editor_monitor.as_ref());
    }

    // Как у Keynote: экран гаснет под чёрной шторкой, под ней появляется показ, потом шторка растворяется.
    // Окна создаются спрятанными ещё до шторки: пока она закрывает экран, показ уже грузит первый слайд.
    let with_presenter = presenter.unwrap_or(true) || !two_screens;
    let windows = match build_fullscreen(&app, n, (query("presenter"), query("show")), with_presenter, presenter_monitor.as_ref(), show_monitor.as_ref(), two_screens, &title) {
        Ok(windows) => windows,
        Err(e) => {
            eprintln!("показ не открылся: {e}");
            stop_now(&app);
            return Ok(());
        }
    };
    stage::prepare(&windows.show, show_monitor.as_ref());
    let app2 = app.clone();
    let monitor = show_monitor.clone();
    curtain::close(&app, show_monitor.as_ref(), "show: открыть показ под шторкой", move || {
        reveal_fullscreen(&app2, windows, monitor.as_ref(), editor.as_ref());
    });
    Ok(())
}

/// Окна полноэкранного показа, ещё спрятанные: сцена показа и докладчик (если нужен).
struct FullscreenWindows<R: Runtime> {
    n: u32,
    show: tauri::WebviewWindow<R>,
    presenter: Option<tauri::WebviewWindow<R>>,
}

/// Создать спрятанными окна полноэкранного показа: докладчик (если нужен) и сцену показа.
#[allow(clippy::too_many_arguments)]
fn build_fullscreen<R: Runtime>(app: &AppHandle<R>, n: u32, (presenter_url, show_url): (WebviewUrl, WebviewUrl), with_presenter: bool, presenter_monitor: Option<&Monitor>, show_monitor: Option<&Monitor>, two_screens: bool, title: &str) -> Result<FullscreenWindows<R>, String> {
    // Докладчик создаётся первым: тогда окно показа оказывается сверху.
    // Keynote 14.5 на одном экране с флажком и без него открывает те же окна (замер) — флажок там ни на что не влияет.
    let presenter = if with_presenter { Some(build_presenter(app, n, presenter_url, presenter_monitor, two_screens)?) } else { None };
    let show = crate::windows::separate_window(app, format!("show-{n}"), show_url).title(title).background_color(tauri::window::Color(0, 0, 0, 255));
    // Щелчок после докладчика на втором экране сразу листает, а не только активирует окно.
    let show = stage::build(show, show_monitor).focused(true).accept_first_mouse(true).build().map_err(|e| e.to_string())?;
    // Окно закрыли не через «Закончить показ» (⌘W) — показ кончается целиком, строка меню и Dock возвращаются.
    window_mode::end_show_on_close(app, &show);
    if let Some(presenter) = &presenter {
        window_mode::end_show_on_close(app, presenter);
    }
    Ok(FullscreenWindows { n, show, presenter })
}

/// Под закрытой шторкой вывести показ на экран; документ уходит с экрана.
fn reveal_fullscreen<R: Runtime>(app: &AppHandle<R>, FullscreenWindows { n, show, presenter }: FullscreenWindows<R>, show_monitor: Option<&Monitor>, editor: Option<&tauri::WebviewWindow<R>>) {
    // Esc, пока шторка закрывалась: показ уже закончен, его окна закрыты — шторка просто уходит.
    if !show_still_running(RUNNING_SHOW.load(Ordering::SeqCst), n) {
        curtain::open_when(app, || true);
        return;
    }
    stage::enter(app, &show, show_monitor);
    // Шторка растворяется, когда показ нарисовал первый слайд: слайд проявляется, как у Keynote.
    let shown = show.clone();
    // Первый слайд сцена нарисовала ещё прозрачной, пока шторка закрывала экран: ждать больше нечего.
    // Докладчик, фокус и уход окна документа — когда шторка уже растворяется: под сценой их не видно,
    // а пока они делаются (≈50 мс), экран стоял бы чёрным.
    let (app2, editor) = (app.clone(), editor.cloned());
    let after = move || {
        if !show_still_running(RUNNING_SHOW.load(Ordering::SeqCst), n) {
            return;
        }
        if let Some(presenter) = &presenter {
            let _ = presenter.show();
        }
        let _ = show.set_focus();
        // Как у Keynote: окно документа уходит с экрана до конца показа (Cmd-Tab его не возвращает).
        window_mode::hide_documents(&app2, editor.as_ref(), false);
        reactivate::watch(&app2);
    };
    curtain::open_when_then(app, move || LAST_SHOWN_SLIDE.lock().is_some() && curtain::on_screen(&shown), after);
}

/// Окно докладчика полноэкранного показа, спрятанное: на втором экране — развёрнутое, на одном — окном.
fn build_presenter<R: Runtime>(app: &AppHandle<R>, n: u32, url: WebviewUrl, monitor: Option<&Monitor>, two_screens: bool) -> Result<tauri::WebviewWindow<R>, String> {
    let presenter = presenter_window(app, n, url).title("Режим докладчика").min_inner_size(800.0, 500.0).visible(false);
    #[cfg(target_os = "macos")]
    let presenter = presenter.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
    let presenter = match monitor {
        Some(m) if two_screens => place(presenter, m, None).maximized(true),
        Some(m) => place(presenter, m, Some(PRESENTER_SIZE)),
        None => presenter.inner_size(PRESENTER_SIZE.0, PRESENTER_SIZE.1),
    };
    let presenter = presenter.build().map_err(|e| e.to_string())?;
    // Окно показа в своём полноэкранном пространстве и так не видно из других программ, а докладчик — на рабочем столе.
    window_mode::hide_on_deactivate(&presenter);
    Ok(presenter)
}

/// Часть адреса окон показа для записи: только известные режимы.
fn recording_query(recording: Option<&str>) -> &'static str {
    match recording {
        Some("record") => "&recording=record",
        Some("play") => "&recording=play",
        _ => "",
    }
}

/// У документа в фокусе есть запись показа: пункты «Воспроизвести запись»
/// и «Очистить запись…» доступны.
#[tauri::command]
fn show_menu_state<R: Runtime>(app: AppHandle<R>, has_recording: bool) {
    play_menu::set_has_recording(&app, has_recording);
}

/// Голос записи показа: байты — телом запроса, id документа и тип звука —
/// в заголовках `doc` и `mime`.
#[tauri::command]
fn show_add_recording_audio(state: tauri::State<crate::AppState>, request: tauri::ipc::Request<'_>) -> Result<mk_model::MediaInfo, mk_core::CoreError> {
    let header = |name: &str| request.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string);
    let doc = header("doc").map(mk_core::DocId).ok_or_else(|| mk_core::CoreError::Invalid("не указан документ".into()))?;
    let mime = header("mime").ok_or_else(|| mk_core::CoreError::Invalid("не указан тип звука".into()))?;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(mk_core::CoreError::Invalid("ожидались байты звука".into()));
    };
    state.workspace.add_audio(&doc, bytes.clone(), &mime)
}

/// Имя презентации: имя файла без расширения, а у несохранённой — её заголовок.
fn presentation_name<R: Runtime>(app: &AppHandle<R>, doc: &str) -> Option<String> {
    let summary = app.state::<crate::AppState>().workspace.summary(&mk_core::DocId(doc.to_string())).ok()?;
    let from_path = summary.path.as_deref().and_then(|p| std::path::Path::new(p).file_stem()).map(|s| s.to_string_lossy().into_owned());
    from_path.filter(|s| !s.trim().is_empty()).or(Some(summary.title))
}

/// Закончить показ: закрыть его окна и вернуть фокус окну документа.
#[tauri::command]
pub(crate) fn show_stop<R: Runtime>(app: AppHandle<R>) {
    stop(&app);
}

fn stop<R: Runtime>(app: &AppHandle<R>) {
    // Полноэкранный показ уходит под шторкой, как у Keynote.
    let Some(show) = stage::current(app) else { return stop_now(app) };
    if STOPPING.swap(true, Ordering::SeqCst) {
        return;
    }
    let monitor = show.current_monitor().ok().flatten();
    let app2 = app.clone();
    curtain::close(app, monitor.as_ref(), "show: закончить показ под шторкой", move || {
        STOPPING.store(false, Ordering::SeqCst);
        let editor = LAST_SHOW_DOC.lock().clone().and_then(|doc| crate::windows::editor_window(&app2, &mk_core::DocId(doc)));
        stop_now(&app2);
        // Шторка растворяется, как только окно документа вернулось на экран: оно проявляется, уже
        // перерисовавшись, поэтому лишней паузы не нужно (у Keynote между затемнением и проявлением 50 мс).
        curtain::open_when(&app2, move || editor.as_ref().is_none_or(curtain::on_screen));
    });
}

/// Показ уже уходит под шторкой: повторный Esc ничего не добавляет.
static STOPPING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn stop_now<R: Runtime>(app: &AppHandle<R>) {
    RUNNING_SHOW.store(0, Ordering::SeqCst);
    window_mode::cancel_close_fallback();
    window_mode::remember_bounds(app);
    close_show_windows(app);
    stage::leave(app);
    rehearsal::finish();
    play_menu::set_showing(app, false);
    let doc = LAST_SHOW_DOC.lock().take();
    // Редактор встаёт на последний показанный слайд ещё до того, как его окно вернётся на экран.
    window_mode::expect_window_paint();
    if let (Some(doc), Some(slide)) = (doc.clone(), LAST_SHOWN_SLIDE.lock().take()) {
        let _ = app.emit(ENDED_AT_EVENT, ShowEndedAt { doc, slide });
    }
    window_mode::show_hidden_documents(app);
    if let Some(doc) = doc {
        crate::windows::focus(app, &mk_core::DocId(doc));
    }
}

/// Окна показа и докладчика закрываются вместе, окна документов — никогда.
pub(super) fn is_show_window(label: &str) -> bool {
    label.starts_with("show-") || label.starts_with("presenter-") || label == SHORTCUTS_WINDOW
}

/// Окно «Сочетания клавиш» показа в окне (клавиша ? или кнопка на полоске), как у Keynote 14.5:
/// отдельное тёмное окно 520×874 со сворачиваемыми разделами (кадр 05.12).
const SHORTCUTS_WINDOW: &str = "shortcuts";

fn shortcuts_url(from: &str) -> String {
    format!("index.html?view=shortcuts&from={}", encode(from))
}

/// Окна, которые, как у Keynote, по умолчанию не видны в захвате экрана: докладчик и его справка.
fn hidden_from_capture_window(label: &str) -> bool {
    label.starts_with("presenter-") || label == SHORTCUTS_WINDOW
}

/// ? в показе в окне: открыть окно «Сочетания клавиш» или закрыть открытое.
/// Клавиши, нажатые в справке, она передаёт окну, которое её открыло (`from`).
#[tauri::command]
pub(crate) fn show_shortcuts_toggle<R: Runtime>(app: AppHandle<R>, window: tauri::WebviewWindow<R>) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(SHORTCUTS_WINDOW) {
        return w.destroy().map_err(|e| e.to_string());
    }
    let prefs = crate::windows::slideshow_prefs::load(&app);
    crate::windows::separate_window(&app, SHORTCUTS_WINDOW, WebviewUrl::App(shortcuts_url(window.label()).into()))
        .title("Сочетания клавиш")
        .inner_size(520.0, 874.0)
        .theme(Some(tauri::Theme::Dark))
        .background_color(tauri::window::Color(53, 49, 47, 255))
        .center()
        .focused(true)
        .content_protected(presenter_hidden_from_capture(&prefs))
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn close_show_windows<R: Runtime>(app: &AppHandle<R>) {
    for (label, w) in app.webview_windows() {
        if is_show_window(&label) {
            let _ = w.destroy();
        }
    }
}

/// Окно докладчика по умолчанию — как у Keynote.
pub(super) const PRESENTER_SIZE: (f64, f64) = (1600.0, 1000.0);

/// Окно докладчика. Как у Keynote, по умолчанию его не видно в записи и захвате экрана:
/// в эфир попадает только показ, а заметки и следующий слайд остаются у докладчика.
/// «Настройки › Слайд‑шоу › Показывать окно экрана докладчика в других приложениях» открывает его захвату.
pub(super) fn presenter_window<'a, R: Runtime>(app: &'a AppHandle<R>, n: u32, url: WebviewUrl) -> WebviewWindowBuilder<'a, R, AppHandle<R>> {
    let prefs = crate::windows::slideshow_prefs::load(app);
    crate::windows::separate_window(app, format!("presenter-{n}"), url).content_protected(presenter_hidden_from_capture(&prefs))
}

/// Прятать ли окно докладчика от захвата экрана другими приложениями.
pub(crate) fn presenter_hidden_from_capture(prefs: &mk_agent::preferences::SlideshowPrefs) -> bool {
    !prefs.presenter_visible_to_other_apps
}

/// Флажок поменяли посреди показа: открытые окна докладчика — сразу по нему.
pub(crate) fn apply_presenter_capture<R: Runtime>(app: &AppHandle<R>, prefs: &mk_agent::preferences::SlideshowPrefs) {
    for (label, w) in app.webview_windows() {
        if hidden_from_capture_window(&label) {
            let _ = w.set_content_protected(presenter_hidden_from_capture(prefs));
        }
    }
}

/// Поставить окно на экран `m`: во весь экран или заданного размера по центру.
fn place<'a, R: Runtime, M: Manager<R>>(b: WebviewWindowBuilder<'a, R, M>, m: &Monitor, size: Option<(f64, f64)>) -> WebviewWindowBuilder<'a, R, M> {
    let scale = m.scale_factor();
    let pos: LogicalPosition<f64> = m.position().to_logical(scale);
    let full: LogicalSize<f64> = m.size().to_logical(scale);
    // Заданный размер ужимается до 90 % экрана с теми же пропорциями.
    let (w, h) = match size {
        Some((w, h)) => {
            let k = (full.width * 0.9 / w).min(full.height * 0.9 / h).min(1.0);
            (w * k, h * k)
        }
        None => (full.width, full.height),
    };
    b.position(pos.x + (full.width - w) / 2.0, pos.y + (full.height - h) / 2.0).inner_size(w, h)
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
mod tests {
    #[test]
    fn presenter_window_hidden_from_capture_unless_allowed_in_settings() {
        let mut prefs = mk_agent::preferences::SlideshowPrefs::default();
        assert!(super::presenter_hidden_from_capture(&prefs));
        prefs.presenter_visible_to_other_apps = true;
        assert!(!super::presenter_hidden_from_capture(&prefs));
    }

    #[test]
    fn show_reveals_only_while_it_is_still_the_running_show() {
        use super::show_still_running;
        assert!(show_still_running(7, 7));
        // Esc, пока шторка закрывалась: показ закончен.
        assert!(!show_still_running(0, 7));
        // Пока шторка закрывалась, начали новый показ.
        assert!(!show_still_running(8, 7));
    }

    #[test]
    fn only_known_recording_modes_reach_show_windows() {
        assert_eq!(super::recording_query(Some("record")), "&recording=record");
        assert_eq!(super::recording_query(Some("play")), "&recording=play");
        assert_eq!(super::recording_query(Some("x&y=1")), "");
        assert_eq!(super::recording_query(None), "");
    }

    #[test]
    fn stopping_closes_show_and_presenter_windows_but_not_documents() {
        assert!(super::is_show_window("show-1"));
        assert!(super::is_show_window("presenter-1"));
        assert!(!super::is_show_window("main"));
        assert!(!super::is_show_window("doc-3"));
        // Окно «Сочетания клавиш» уходит вместе с показом, как у Keynote.
        assert!(super::is_show_window("shortcuts"));
    }

    #[test]
    fn shortcuts_window_may_send_keys_to_the_show() {
        // Без прав окна справка не может передать клавиши показу (emitTo из core:default).
        let caps: serde_json::Value = serde_json::from_str(include_str!("../../capabilities/default.json")).unwrap();
        let windows: Vec<&str> = caps["windows"].as_array().unwrap().iter().filter_map(|w| w.as_str()).collect();
        assert!(windows.contains(&super::SHORTCUTS_WINDOW), "{windows:?}");
    }

    #[test]
    fn shortcuts_window_knows_which_window_opened_it() {
        assert_eq!(super::shortcuts_url("presenter-3"), "index.html?view=shortcuts&from=presenter-3");
    }

    #[test]
    fn shortcuts_window_hides_from_capture_like_presenter() {
        // Keynote 14.5 (05.12): справка показа в окне прячется от захвата, как докладчик.
        assert!(super::hidden_from_capture_window("presenter-2"));
        assert!(super::hidden_from_capture_window("shortcuts"));
        assert!(!super::hidden_from_capture_window("show-2"));
        assert!(!super::hidden_from_capture_window("editor-1"));
    }

    #[test]
    fn query_values_are_percent_encoded() {
        assert_eq!(super::encode("doc-1"), "doc-1");
        assert_eq!(super::encode("a b&c"), "a%20b%26c");
    }
}
