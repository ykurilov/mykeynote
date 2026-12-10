//! Показ «В окне», как в Keynote (Воспроизведение → В окне).
//!
//! Окно показа — обычное окно macOS: программы захвата окна (эфиры, запись)
//! находят его по имени документа. Внутри только слайд: заголовок прозрачный,
//! кнопок окна нет. Окна других документов на время показа спрятаны, как у Keynote.
//! Пропорции окна закреплены по слайду. Окно не засыпает в фоне, иначе
//! переходы в захвате замирают. Докладчик — отдельное окно в фокусе.
//!
//! Режим и место окна — настройки приложения (файл в папке настроек),
//! а не документа.
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::utils::config::BackgroundThrottlingPolicy;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Monitor, Runtime, WebviewUrl, WebviewWindow, WindowEvent};

/// Пункты меню «Воспроизведение»: режим показа.
pub const MODE_FULLSCREEN: &str = "play.modeFullscreen";
pub const MODE_WINDOW: &str = "play.modeWindow";
/// «Показать экран докладчика в окне» / «Скрыть …», как в Keynote.
pub const PRESENTER_IN_WINDOW: &str = "play.presenterInWindow";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Settings {
    /// По умолчанию показ «В окне»: так удобно вести трансляции.
    #[serde(default = "windowed_by_default")]
    windowed: bool,
    /// Место и размер окна показа (логические точки) с прошлого показа.
    #[serde(default)]
    bounds: Option<Bounds>,
    /// Место и размер окна докладчика с прошлого показа, как в Keynote.
    #[serde(default)]
    presenter: Option<Bounds>,
    /// Показ «В окне»: открывать ли окно докладчика. Как у Keynote 14.5 (замер 05.12) — у нового
    /// пользователя да, дальше выбор помнится до следующего показа и после перезапуска.
    #[serde(default = "presenter_in_window_by_default")]
    presenter_in_window: bool,
}

fn windowed_by_default() -> bool {
    true
}

fn presenter_in_window_by_default() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Settings { windowed: windowed_by_default(), bounds: None, presenter: None, presenter_in_window: presenter_in_window_by_default() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(super) struct Bounds {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

fn settings_path<R: Runtime>(app: &AppHandle<R>) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("show.json"))
}

fn load<R: Runtime>(app: &AppHandle<R>) -> Settings {
    settings_path(app).and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn save<R: Runtime>(app: &AppHandle<R>, s: &Settings) {
    let Some(p) = settings_path(app) else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(b) = serde_json::to_vec_pretty(s) {
        let _ = std::fs::write(p, b);
    }
}

/// Выбран ли режим «В окне».
pub fn windowed_mode<R: Runtime>(app: &AppHandle<R>) -> bool {
    load(app).windowed
}

/// Открывать ли докладчика при показе «В окне».
pub fn presenter_in_window<R: Runtime>(app: &AppHandle<R>) -> bool {
    load(app).presenter_in_window
}

/// Надпись пункта меню докладчика, как у Keynote: пункт говорит, что он сделает.
pub fn presenter_menu_title(shown: bool) -> &'static str {
    if shown {
        "Скрыть экран докладчика в окне"
    } else {
        "Показать экран докладчика в окне"
    }
}

/// Показать или спрятать докладчика: запомнить выбор и применить к идущему показу «В окне».
fn set_presenter_in_window<R: Runtime>(app: &AppHandle<R>, shown: bool) {
    let mut s = load(app);
    s.presenter_in_window = shown;
    save(app, &s);
    if let Some(item) = super::play_menu::menu_item(app, PRESENTER_IN_WINDOW).and_then(|i| i.as_menuitem().cloned()) {
        let _ = item.set_text(presenter_menu_title(shown));
    }
    let window = |prefix: &str| app.webview_windows().into_iter().find(|(l, _)| l.starts_with(prefix)).map(|(_, w)| w);
    let (Some(show), Some(presenter)) = (window("show-"), window("presenter-")) else { return };
    if super::stage::is_stage(&show) {
        return;
    }
    if shown {
        let _ = presenter.show();
        let _ = presenter.unminimize();
        let _ = presenter.set_focus();
    } else {
        let _ = presenter.hide();
        // Клавиши показа теперь идут окну показа.
        let _ = show.set_focus();
    }
}

/// Пункт меню режима показа. `true` — пункт обработан здесь.
pub fn handle_menu<R: Runtime>(app: &AppHandle<R>, id: &str) -> bool {
    if id == PRESENTER_IN_WINDOW {
        set_presenter_in_window(app, !presenter_in_window(app));
        return true;
    }
    let windowed = match id {
        MODE_FULLSCREEN => false,
        MODE_WINDOW => true,
        _ => return false,
    };
    let mut s = load(app);
    s.windowed = windowed;
    save(app, &s);
    for (item, on) in [(MODE_FULLSCREEN, !windowed), (MODE_WINDOW, windowed)] {
        if let Some(check) = super::play_menu::menu_item(app, item).and_then(|i| i.as_check_menuitem().cloned()) {
            let _ = check.set_checked(on);
        }
    }
    true
}

/// Размер окна показа по умолчанию: половина ширины экрана, по пропорциям слайда.
fn default_bounds(m: Option<&Monitor>, aspect: f64) -> Bounds {
    let (mx, my, mw, mh) = m
        .map(|m| {
            let s = m.scale_factor();
            let p: LogicalPosition<f64> = m.position().to_logical(s);
            let z: LogicalSize<f64> = m.size().to_logical(s);
            (p.x, p.y, z.width, z.height)
        })
        .unwrap_or((0.0, 0.0, 1440.0, 900.0));
    let width = (mw * 0.5).min(1280.0);
    let height = width / aspect;
    Bounds { x: mx + mw - width - 40.0, y: my + 60.0, width, height: height.min(mh - 80.0) }
}

/// Первое место окна показа, как у Keynote: той же ширины, что окно документа,
/// посередине него по высоте; высота — по пропорциям слайда. Целиком на экране.
fn over_editor(editor: Bounds, aspect: f64, area: Bounds) -> Bounds {
    let b = fit_window(editor, aspect, (area.width, area.height));
    let x = editor.x + (editor.width - b.width) / 2.0;
    let y = editor.y + (editor.height - b.height) / 2.0;
    Bounds { x: x.min(area.x + area.width - b.width).max(area.x), y: y.min(area.y + area.height - b.height).max(area.y), ..b }
}

/// Окна документов, спрятанные на время показа.
static HIDDEN_DOCUMENTS: parking_lot::Mutex<Vec<String>> = parking_lot::Mutex::new(Vec::new());

/// Какие окна спрятать на время показа, как Keynote 14.5 (замер 04.12): окно показываемого
/// документа `editor` — в обоих режимах, окна других документов — только «В окне» (`others`).
/// Окна самого показа и уже спрятанные окна не трогаем.
fn windows_to_hide(windows: impl Iterator<Item = (String, bool)>, editor: Option<&str>, others: bool) -> Vec<String> {
    let mut hide: Vec<String> = windows
        .filter(|(label, visible)| *visible && !super::is_show_window(label) && (others || Some(label.as_str()) == editor))
        .map(|(label, _)| label)
        .collect();
    hide.sort();
    hide
}

/// Спрятать окна документов на время показа; [`show_hidden_documents`] вернёт их после.
pub(super) fn hide_documents<R: Runtime>(app: &AppHandle<R>, editor: Option<&WebviewWindow<R>>, others: bool) {
    let editor = editor.map(|w| w.label().to_string());
    let hidden = windows_to_hide(app.webview_windows().into_iter().map(|(l, w)| (l, w.is_visible().unwrap_or(false))), editor.as_deref(), others);
    for label in &hidden {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.hide();
        }
    }
    HIDDEN_DOCUMENTS.lock().extend(hidden);
}

/// Вернуть окна документов, спрятанные на время показа.
pub(super) fn show_hidden_documents<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.emit(RUNNING_EVENT, String::new());
    for label in std::mem::take(&mut *HIDDEN_DOCUMENTS.lock()) {
        if let Some(w) = app.get_webview_window(&label) {
            show_without_zoom(&w);
        }
    }
}

/// Вернуть окно документа сразу, без увеличения из точки: Keynote 14.5 после показа
/// просто показывает редактор (запись g3 05.12), а macOS у окна документа играет «наезд» ~0,5 с.
fn show_without_zoom<R: Runtime>(w: &WebviewWindow<R>) {
    #[cfg(target_os = "macos")]
    reveal_when_painted(w, REPAINT_TIME, Vec::new(), || true, || {});
    #[cfg(not(target_os = "macos"))]
    let _ = w.show();
}

/// Показать окно прозрачным и проявить, когда оно скажет, что нарисовалось (не дольше `limit`).
/// Без «наезда» macOS: окно просто появляется, как у Keynote. Окна `along` проявляются вместе с ним,
/// `then` идёт в тот же миг (например, спрятать редактор, который стоял, пока окно рисовалось).
#[cfg(target_os = "macos")]
fn reveal_when_painted<R: Runtime>(w: &WebviewWindow<R>, limit: Duration, along: Vec<WebviewWindow<R>>, still_wanted: impl FnOnce() -> bool + Send + 'static, then: impl FnOnce() + Send + 'static) {
    let mut all = along;
    all.push(w.clone());
    // Порядок задач главной нити: сначала выключить анимацию и сделать окно прозрачным, потом показать.
    // Окно документа после показа хранит старую картинку (слайд, с которого начали показ), новое окно
    // докладчика — пустую белую страницу: первые кадры они мигнули бы на экране (запись g3 05.12, замечание R).
    for w in &all {
        // SAFETY: живое NSWindow окна, главная нить.
        with_ns_window(w, "окно: без анимации", |ns| unsafe {
            let _: () = objc2::msg_send![ns, setAnimationBehavior: NO_ANIMATION];
            let _: () = objc2::msg_send![ns, setAlphaValue: 0.0f64];
        });
        let _ = w.show();
    }
    let label = w.label().to_string();
    std::thread::spawn(move || {
        wait_for_paint(&PAINTED_WINDOWS, &label, limit);
        let (shown, main) = (all.clone(), all[0].clone());
        reveal_on_main(
            |task| {
                let _ = main.run_on_main_thread(crate::appkit_guard::guarded("окно: видно", task));
            },
            still_wanted,
            move || {
                // Прямо в этой задаче, не новой: иначе редактор спрятался бы раньше, чем окна стали видны.
                for w in &shown {
                    let Ok(ptr) = w.ns_window() else { continue };
                    // SAFETY: указатель на живое NSWindow этого окна или null, вызов на главной нити.
                    if let Some(ns) = unsafe { (ptr as *const objc2::runtime::AnyObject).as_ref() } {
                        let _: () = unsafe { objc2::msg_send![ns, setAlphaValue: 1.0f64] };
                    }
                }
                then();
            },
        );
        std::thread::sleep(Duration::from_secs(1));
        for w in &all {
            // Окна документов, показа и докладчика всегда с Default: другого значения мы не ставим, его и возвращаем.
            // SAFETY: живое NSWindow окна, главная нить.
            with_ns_window(w, "окно: анимация как была", |ns| unsafe {
                let _: () = objc2::msg_send![ns, setAnimationBehavior: DEFAULT_ANIMATION];
            });
        }
    });
}

/// Окно дорисовалось: проверить, нужно ли ещё, и проявить — одной задачей главной нити.
/// Остановка показа (show_stop) тоже идёт на главной нити, поэтому она либо до задачи (тогда `reveal`
/// не идёт), либо после (тогда она сама вернёт спрятанное): редактор не остаётся спрятанным (замечание R2).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn reveal_on_main(on_main: impl FnOnce(Box<dyn FnOnce() + Send>), still_wanted: impl FnOnce() -> bool + Send + 'static, reveal: impl FnOnce() + Send + 'static) {
    on_main(Box::new(move || {
        if still_wanted() {
            reveal();
        }
    }));
}

/// Докладчик дорисовался: проявлять окна и прятать редактор, только если показ `n` ещё идёт.
/// Esc за время ожидания (до 1,5 с) уже вернул окна документов: иначе редактор спрятался бы после показа навсегда (замечание R2).
fn reveals_after_paint(running: u32, n: u32) -> bool {
    super::show_still_running(running, n)
}

/// Дольше этого окно докладчика «В окне» не стоит прозрачным: Keynote 14.5 выводит его через ≈1 с после команды.
#[cfg(target_os = "macos")]
const PRESENTER_PAINT_LIMIT: Duration = Duration::from_millis(1500);

/// Дольше этого окно документа после показа не стоит прозрачным, даже если о своей отрисовке не сказало (6 кадров).
#[cfg(target_os = "macos")]
const REPAINT_TIME: Duration = Duration::from_millis(100);

/// Окна (метки), которые уже нарисовали своё (команда [`show_window_painted`]): окна документов после
/// показа — слайд, где вышли; окно докладчика «В окне» — текущий слайд.
/// Каждое окно отвечает за себя: окно другого документа или второе окно того же не отпускает чужой ответ.
static PAINTED_WINDOWS: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Показ кончается: ни одно окно документа ещё не перерисовалось.
pub(super) fn expect_window_paint() {
    PAINTED_WINDOWS.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Окно нарисовало своё (документ — слайд, где вышли; докладчик — текущий слайд): его можно делать видимым.
#[tauri::command]
pub(crate) fn show_window_painted<R: Runtime>(window: WebviewWindow<R>) {
    PAINTED_WINDOWS.lock().unwrap_or_else(|e| e.into_inner()).insert(window.label().to_string());
}

/// Ждать, пока окно `label` скажет, что нарисовалось, но не дольше `limit`. Нарисовалось ли.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn wait_for_paint(painted: &Mutex<BTreeSet<String>>, label: &str, limit: Duration) -> bool {
    let start = std::time::Instant::now();
    while !painted.lock().unwrap_or_else(|e| e.into_inner()).contains(label) {
        if start.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    true
}

/// NSWindowAnimationBehaviorNone и NSWindowAnimationBehaviorDefault.
#[cfg(target_os = "macos")]
const NO_ANIMATION: isize = 2;
#[cfg(target_os = "macos")]
const DEFAULT_ANIMATION: isize = 0;

/// Прошлое место окна, если оно ещё на каком-то экране; высота — по пропорциям слайда.
/// Где открыть окно показа: над окном документа; без него — где было в прошлый раз.
fn show_place(editor_place: Option<Bounds>, remembered: Option<Bounds>, fallback: Bounds) -> Bounds {
    editor_place.or(remembered).unwrap_or(fallback)
}

fn restored_bounds<R: Runtime>(app: &AppHandle<R>, aspect: f64) -> Option<Bounds> {
    let b = load(app).bounds?;
    Some(fit_window(b, aspect, screen_under(app, b)?))
}

/// Прошлое место окна докладчика, если оно ещё на каком-то экране.
pub(super) fn restored_presenter<R: Runtime>(app: &AppHandle<R>) -> Option<Bounds> {
    let b = load(app).presenter?;
    Some(fit_presenter(b, screen_under(app, b)?))
}

/// Размер экрана, на котором лежит левый верхний угол окна.
fn screen_under<R: Runtime>(app: &AppHandle<R>, b: Bounds) -> Option<(f64, f64)> {
    app.available_monitors().ok()?.iter().find_map(|m| {
        let s = m.scale_factor();
        let p: LogicalPosition<f64> = m.position().to_logical(s);
        let z: LogicalSize<f64> = m.size().to_logical(s);
        let on = b.x + 40.0 >= p.x && b.y >= p.y && b.x + 40.0 <= p.x + z.width && b.y + 40.0 <= p.y + z.height;
        on.then_some((z.width, z.height))
    })
}

/// Рабочая область экрана (без строки меню и Dock), на котором лежит левый верхний угол окна.
fn work_area_under<R: Runtime>(app: &AppHandle<R>, b: Bounds) -> Option<Bounds> {
    app.available_monitors().ok()?.iter().find_map(|m| {
        let s = m.scale_factor();
        let p: LogicalPosition<f64> = m.position().to_logical(s);
        let z: LogicalSize<f64> = m.size().to_logical(s);
        let on = b.x + 40.0 >= p.x && b.y >= p.y && b.x + 40.0 <= p.x + z.width && b.y + 40.0 <= p.y + z.height;
        let wa = m.work_area();
        let (wp, wz): (LogicalPosition<f64>, LogicalSize<f64>) = (wa.position.to_logical(s), wa.size.to_logical(s));
        on.then_some(Bounds { x: wp.x, y: wp.y, width: wz.width, height: wz.height })
    })
}

/// Окно докладчика не больше экрана и не меньше своего наименьшего размера.
fn fit_presenter(b: Bounds, (screen_w, screen_h): (f64, f64)) -> Bounds {
    Bounds { width: b.width.min(screen_w).max(PRESENTER_MIN.0), height: b.height.min(screen_h).max(PRESENTER_MIN.1), ..b }
}

const PRESENTER_MIN: (f64, f64) = (800.0, 500.0);

/// Окно показа по пропорциям слайда и не больше 90 % экрана: обычное окно, а не во весь экран.
fn fit_window(b: Bounds, aspect: f64, (screen_w, screen_h): (f64, f64)) -> Bounds {
    let width = b.width.min(screen_w * 0.9).min(screen_h * 0.9 * aspect).max(240.0);
    Bounds { width, height: width / aspect, ..b }
}

/// Как окно показа «В окне» принимает щелчки и клавиши.
#[derive(Debug, PartialEq)]
struct ShowWindowInput {
    /// Окно открывается в фокусе, только если докладчика нет: иначе фокус у докладчика.
    opens_focused: bool,
    /// Первый щелчок по неактивному окну листает слайд, а не только активирует окно.
    first_click_acts: bool,
    /// Страница слайда — получатель клавиш, как только окно становится активным.
    page_takes_keys: bool,
    /// С докладчиком окно показа и редактор ждут, пока докладчик нарисует слайд, и меняются разом:
    /// иначе ≈0,33 с видно пустое чёрное окно показа (запись g3 05.12), у Keynote 14.5 такого нет.
    waits_for_presenter: bool,
}

fn show_window_input(presenter_shown: bool) -> ShowWindowInput {
    ShowWindowInput { opens_focused: !presenter_shown, first_click_acts: true, page_takes_keys: true, waits_for_presenter: presenter_shown }
}

/// Открыть окна показа «В окне». Докладчик — только если он выбран в меню
/// (как в Keynote); тогда фокус у него, иначе у окна показа.
#[allow(clippy::too_many_arguments)]
pub(super) fn start<R: Runtime>(app: &AppHandle<R>, n: u32, presenter_url: WebviewUrl, show_url: WebviewUrl, title: &str, aspect: f64, editor: Option<&WebviewWindow<R>>, editor_monitor: Option<&Monitor>) -> Result<(), String> {
    let editor_place = editor.and_then(window_bounds).and_then(|e| Some(over_editor(e, aspect, work_area_under(app, e)?)));
    let bounds = show_place(editor_place, restored_bounds(app, aspect), default_bounds(editor_monitor, aspect));
    let presenter_shown = presenter_in_window(app);
    let input = show_window_input(presenter_shown);

    let show = crate::windows::separate_window(app, format!("show-{n}"), show_url)
        .title(title)
        .background_color(tauri::window::Color(0, 0, 0, 255))
        .background_throttling(BackgroundThrottlingPolicy::Disabled)
        .position(bounds.x, bounds.y)
        .inner_size(bounds.width, bounds.height)
        .min_inner_size(240.0, 240.0 / aspect)
        // Разворот (двойной щелчок по заголовку) растянул бы окно не по пропорциям слайда.
        .maximizable(false)
        .focused(input.opens_focused)
        .visible(!input.waits_for_presenter)
        // Без этого macOS тратит первый щелчок по окну только на активацию.
        .accept_first_mouse(input.first_click_acts);
    #[cfg(target_os = "macos")]
    let show = show.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
    let show = show.build().map_err(|e| e.to_string())?;
    if input.page_takes_keys {
        // Страница — получатель ввода в своём окне. Окно при этом не выходит вперёд,
        // а после щелчка клавиши сразу идут слайду.
        let _ = AsRef::<tauri::Webview<R>>::as_ref(&show).set_focus();
    }
    keep_aspect(&show, aspect);
    keep_square_corners(&show);
    set_buttons_visible(&show, false);
    if !input.waits_for_presenter {
        hide_documents(app, editor, true);
    }
    let _ = app.emit(RUNNING_EVENT, editor.map(|w| w.label().to_string()).unwrap_or_default());
    end_show_on_close(app, &show);
    watch_pointer(app, show.label().to_string());
    if let Some(editor) = editor {
        keep_above_editor(app, show.label().to_string(), editor);
    }

    // Докладчик появляется, когда нарисовал текущий слайд: пустым белым окном он не мелькает (запись g3 05.12).
    let presenter = super::presenter_window(app, n, presenter_url).title("Экран докладчика").min_inner_size(PRESENTER_MIN.0, PRESENTER_MIN.1).visible(false).focused(presenter_shown);
    // Панель докладчика стоит в заголовке окна, как у Keynote.
    // Кнопки окна ниже и правее, по середине панели докладчика, как у Keynote 14.5 (замер 05.12).
    #[cfg(target_os = "macos")]
    let presenter = presenter.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true).traffic_light_position(tauri::LogicalPosition::new(19.0, 24.0));
    let presenter = match (restored_presenter(app), editor_monitor) {
        (Some(b), _) => presenter.position(b.x, b.y).inner_size(b.width, b.height),
        (None, Some(m)) => super::place(presenter, m, Some(super::PRESENTER_SIZE)),
        (None, None) => presenter.inner_size(super::PRESENTER_SIZE.0, super::PRESENTER_SIZE.1),
    };
    let presenter = presenter.build().map_err(|e| e.to_string())?;
    end_show_on_close(app, &presenter);
    if presenter_shown {
        #[cfg(target_os = "macos")]
        {
            let (app, editor) = (app.clone(), editor.cloned());
            let still_running = move || reveals_after_paint(super::RUNNING_SHOW.load(std::sync::atomic::Ordering::SeqCst), n);
            reveal_when_painted(&presenter, PRESENTER_PAINT_LIMIT, vec![show.clone()], still_running, move || hide_documents(&app, editor.as_ref(), true));
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = show.show();
            hide_documents(app, editor, true);
            let _ = presenter.show();
        }
        let _ = presenter.set_focus();
    } else {
        let _ = show.set_focus();
    }
    Ok(())
}

/// Событие всем окнам: метка окна документа, чей показ «В окне» идёт (пусто — показа нет).
/// Панель этого окна бледнеет, как у Keynote: окно остаётся за показом, а его кнопки не работают.
pub const RUNNING_EVENT: &str = "show-running-in-window";

/// Событие окну показа: курсор двинулся над ним (`true`) или ушёл (`false`).
pub const POINTER_EVENT: &str = "show-pointer";

/// Следить за курсором над окном показа. Окно не в фокусе (фокус у докладчика),
/// а macOS не шлёт движения мыши окну без фокуса — поэтому опрос.
fn watch_pointer<R: Runtime>(app: &AppHandle<R>, label: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut last: Option<(f64, f64)> = None;
        let mut inside_before = false;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let Some(w) = app.get_webview_window(&label) else { break };
            let (Ok(c), Ok(pos), Ok(size)) = (app.cursor_position(), w.outer_position(), w.outer_size()) else { continue };
            let inside = c.x >= pos.x as f64 && c.y >= pos.y as f64 && c.x < (pos.x + size.width as i32) as f64 && c.y < (pos.y + size.height as i32) as f64;
            let moved = last.is_some_and(|(x, y)| (x - c.x).abs() > 0.5 || (y - c.y).abs() > 0.5);
            last = Some((c.x, c.y));
            if (inside && moved) || inside != inside_before {
                let _ = w.emit_to(w.label(), POINTER_EVENT, inside);
            }
            inside_before = inside;
        }
    });
}

/// Как у Keynote: щелчок в окно документа не поднимает его над окном показа.
fn keep_above_editor<R: Runtime>(app: &AppHandle<R>, show_label: String, editor: &WebviewWindow<R>) {
    let app = app.clone();
    let ed = editor.clone();
    editor.on_window_event(move |e| crate::appkit_guard::catch("show/window_mode::keep_above_editor: событие окна", || {
        if !matches!(e, WindowEvent::Focused(true)) {
            return;
        }
        // Прошлые показы: окна с их меткой уже нет — ничего не делаем.
        let Some(show) = app.get_webview_window(&show_label) else { return };
        order_above(&show, &ed);
        // Веб-страница редактора выводит окно вперёд только при отпускании кнопки
        // мыши — поэтому ещё раз, когда кнопка отпущена.
        let ed = ed.clone();
        std::thread::spawn(move || {
            for _ in 0..500 {
                if !mouse_pressed() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            std::thread::sleep(std::time::Duration::from_millis(60));
            order_above(&show, &ed);
        });
    }).unwrap_or_default());
}

/// Нажата ли сейчас какая-нибудь кнопка мыши.
fn mouse_pressed() -> bool {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: метод класса NSEvent только читает состояние кнопок.
        let buttons: usize = unsafe { objc2::msg_send![objc2::class!(NSEvent), pressedMouseButtons] };
        buttons != 0
    }
    #[cfg(not(target_os = "macos"))]
    false
}

/// Поставить окно `w` сразу над окном `below`, не делая его активным.
fn order_above<R: Runtime>(w: &WebviewWindow<R>, below: &WebviewWindow<R>) {
    #[cfg(target_os = "macos")]
    {
        let below = below.clone();
        with_ns_window(w, "окно показа: над другим окном", move |ns| {
            // Окно под ним ищем уже на главной нити: закрытое — не трогаем.
            let Ok(other) = below.ns_window() else { return };
            // SAFETY: указатели на живые NSWindow, вызов на главном потоке.
            unsafe {
                let Some(other) = (other as *const objc2::runtime::AnyObject).as_ref() else { return };
                let visible: objc2::runtime::Bool = objc2::msg_send![other, isVisible];
                let number: isize = objc2::msg_send![other, windowNumber];
                if !visible.as_bool() || number <= 0 {
                    return;
                }
                // NSWindowAbove = 1.
                let _: () = objc2::msg_send![ns, orderWindow: 1isize, relativeTo: number];
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (w, below);
}

/// Закрыли окно показа или докладчика кнопкой — показ кончился.
pub(super) fn end_show_on_close<R: Runtime>(app: &AppHandle<R>, w: &WebviewWindow<R>) {
    let app = app.clone();
    w.on_window_event(move |e| crate::appkit_guard::catch("show/window_mode::end_show_on_close: событие окна", || {
        if let WindowEvent::CloseRequested { api, .. } = e {
            api.prevent_close();
            let app = app.clone();
            let _ = app.clone().run_on_main_thread(crate::appkit_guard::guarded_or_tell(&app.clone(), "закончить показ", move || super::stop(&app)));
        }
    }).unwrap_or_default());
}

const CLOSE_FALLBACK_TIMEOUT: Duration = Duration::from_secs(4);

#[derive(Default)]
struct CloseFallbackState {
    pending: bool,
    gen: u64,
}

/// Запасной таймер закрытия окна студии записи: если после `show-close-requested`
/// фронтенд не подтвердил приём (`ack`) за `timeout` — срабатывает `on_timeout` (`super::stop`).
struct CloseFallback {
    inner: Arc<(Mutex<CloseFallbackState>, Condvar)>,
}

impl CloseFallback {
    fn new() -> Self {
        Self { inner: Arc::new((Mutex::new(CloseFallbackState::default()), Condvar::new())) }
    }

    /// Поставить запасной таймер. Если таймер уже идёт (повторный клик по крестику
    /// при зависшем фронтенде), не сбрасываем его, чтобы окно всё равно закрылось в срок.
    fn arm(&self, timeout: Duration, on_timeout: impl FnOnce() + Send + 'static) {
        let token = {
            let mut st = self.inner.0.lock().unwrap_or_else(|e| e.into_inner());
            if st.pending {
                return;
            }
            st.pending = true;
            st.gen = st.gen.wrapping_add(1);
            st.gen
        };
        let inner = Arc::clone(&self.inner);
        std::thread::spawn(move || {
            let guard = inner.0.lock().unwrap_or_else(|e| e.into_inner());
            let (mut guard, _) = inner
                .1
                .wait_timeout_while(guard, timeout, |st| st.pending && st.gen == token)
                .unwrap_or_else(|e| e.into_inner());
            if guard.pending && guard.gen == token {
                guard.pending = false;
                drop(guard);
                on_timeout();
            }
        });
    }

    /// Фронтенд принял запрос на закрытие (или показ уже остановился) — отменить запасной таймер.
    fn ack(&self) {
        let mut st = self.inner.0.lock().unwrap_or_else(|e| e.into_inner());
        if st.pending {
            st.pending = false;
            st.gen = st.gen.wrapping_add(1);
            self.inner.1.notify_all();
        }
    }
}

static CLOSE_FALLBACK: OnceLock<CloseFallback> = OnceLock::new();

fn close_fallback() -> &'static CloseFallback {
    CLOSE_FALLBACK.get_or_init(CloseFallback::new)
}

/// Отменить запасной таймер закрытия студии (при подтверждении от фронта или остановке показа).
pub(super) fn cancel_close_fallback() {
    close_fallback().ack();
}

/// Фронтенд студии записи подтвердил получение `show-close-requested` и сам закроет показ после сохранения.
#[tauri::command]
pub fn show_ack_close() {
    cancel_close_fallback();
}

/// В студии записи при закрытии окна сначала просим фронтенд остановить и сохранить запись;
/// если окно не принимает события или фронтенд не подтвердил приём за 4 с — закрываем показ напрямую.
pub(super) fn save_recording_on_close<R: Runtime>(app: &AppHandle<R>, w: &WebviewWindow<R>) {
    let app = app.clone();
    let target = w.clone();
    w.on_window_event(move |e| crate::appkit_guard::catch("show/window_mode::save_recording_on_close: событие окна", || {
        if let WindowEvent::CloseRequested { api, .. } = e {
            api.prevent_close();
            if target.emit("show-close-requested", ()).is_err() {
                let app = app.clone();
                let _ = app.clone().run_on_main_thread(crate::appkit_guard::guarded_or_tell(&app.clone(), "закончить запись", move || super::stop(&app)));
                return;
            }
            let app = app.clone();
            close_fallback().arm(CLOSE_FALLBACK_TIMEOUT, move || {
                let app_run = app.clone();
                let _ = app.run_on_main_thread(crate::appkit_guard::guarded_or_tell(&app_run.clone(), "закончить запись по таймауту", move || super::stop(&app_run)));
            });
        }
    }).unwrap_or_default());
}

/// Запомнить место окон показа «В окне» и докладчика до следующего показа.
pub fn remember_bounds<R: Runtime>(app: &AppHandle<R>) {
    let mut s = load(app);
    if !s.windowed {
        return;
    }
    let window = |prefix: &str| app.webview_windows().into_iter().find(|(l, _)| l.starts_with(prefix)).map(|(_, w)| w);
    // На репетиции окно показа спрятано: его место не настоящее.
    let show = if super::rehearsal::active() { None } else { window("show-") };
    if let Some(b) = show.as_ref().and_then(window_bounds) {
        s.bounds = Some(b);
    }
    if let Some(b) = window("presenter-").as_ref().and_then(window_bounds) {
        s.presenter = Some(b);
    }
    save(app, &s);
}

/// Место и размер обычного окна в логических точках; развёрнутое, полноэкранное и сцена показа не запоминаются.
fn window_bounds<R: Runtime>(w: &WebviewWindow<R>) -> Option<Bounds> {
    if super::stage::is_stage(w) || w.is_fullscreen().unwrap_or(false) || w.is_maximized().unwrap_or(false) {
        return None;
    }
    let (Ok(pos), Ok(size), Ok(scale)) = (w.outer_position(), w.inner_size(), w.scale_factor()) else { return None };
    let pos: LogicalPosition<f64> = pos.to_logical(scale);
    let size: LogicalSize<f64> = size.to_logical(scale);
    Some(Bounds { x: pos.x, y: pos.y, width: size.width, height: size.height })
}

/// Показать или спрятать кнопки окна показа (вместе с полоской при наведении).
#[tauri::command]
pub fn show_window_chrome<R: Runtime>(window: WebviewWindow<R>, visible: bool) {
    set_buttons_visible(&window, visible);
}

/// Перейти к окну докладчика (кнопка на полоске окна показа); спрятанного — показать.
#[tauri::command]
pub fn show_focus_presenter<R: Runtime>(app: AppHandle<R>) {
    let Some((_, w)) = app.webview_windows().into_iter().find(|(l, _)| l.starts_with("presenter-")) else { return };
    if w.is_visible().unwrap_or(true) {
        let _ = w.unminimize();
        let _ = w.set_focus();
    } else {
        set_presenter_in_window(&app, true);
    }
}

/// Клавиша H: спрятать приложение, как «Скрыть презентацию» у Keynote.
#[tauri::command]
pub fn show_hide_app<R: Runtime>(app: AppHandle<R>) {
    #[cfg(target_os = "macos")]
    let _ = app.hide();
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

#[cfg(target_os = "macos")]
/// Выполнить `f` с NSWindow окна `w` на главной нити, с ловушкой исключений
/// (место в журнале — `place`). NSWindow берётся уже на главной нити: окно,
/// закрытое до этого, не трогаем.
pub(super) fn with_ns_window<R: Runtime>(w: &WebviewWindow<R>, place: &'static str, f: impl FnOnce(&objc2::runtime::AnyObject) + Send + 'static) {
    let win = w.clone();
    let _ = w.run_on_main_thread(crate::appkit_guard::guarded(place, move || {
        let Ok(ptr) = win.ns_window() else { return };
        // SAFETY: указатель на живое NSWindow этого окна или null, вызов на главном потоке.
        let Some(obj) = (unsafe { (ptr as *const objc2::runtime::AnyObject).as_ref() }) else { return };
        f(obj);
    }));
}

/// Пропорции окна, которые можно отдать AppKit: конечное число больше нуля.
fn valid_aspect(aspect: f64) -> Option<f64> {
    (aspect.is_finite() && aspect > 0.0).then_some(aspect)
}

/// Окно показа всегда по пропорциям слайда, без чёрных полос: macOS держит
/// пропорции при растягивании, а любой другой размер (разворот, команда
/// системы) поправляется по ширине. В полном экране полосы неизбежны — не трогаем.
pub(super) fn keep_aspect<R: Runtime>(w: &WebviewWindow<R>, aspect: f64) {
    lock_aspect(w, aspect);
    let win = w.clone();
    w.on_window_event(move |e| crate::appkit_guard::catch("show/window_mode::keep_aspect: событие окна", || {
        let WindowEvent::Resized(size) = e else { return };
        if size.width == 0 || size.height == 0 || win.is_fullscreen().unwrap_or(true) || win.is_minimized().unwrap_or(false) {
            return;
        }
        let Some(aspect) = valid_aspect(aspect) else { return };
        let want = (size.width as f64 / aspect).round();
        if (want - size.height as f64).abs() > 2.0 {
            let _ = win.set_size(tauri::PhysicalSize::new(size.width, want as u32));
        }
    }).unwrap_or_default());
}

/// Окно уходит с экрана, пока программа не активна, и возвращается вместе с ней — как окна
/// полноэкранного показа Keynote 14.5 при переходе в другую программу (замер 04.12).
pub(super) fn hide_on_deactivate<R: Runtime>(w: &WebviewWindow<R>) {
    #[cfg(target_os = "macos")]
    with_ns_window(w, "окно показа: прятать в фоне", |ns| {
        // SAFETY: -[NSWindow setHidesOnDeactivate:] принимает BOOL.
        unsafe {
            let _: () = objc2::msg_send![ns, setHidesOnDeactivate: objc2::runtime::Bool::YES];
        }
    });
    #[cfg(not(target_os = "macos"))]
    let _ = w;
}

/// Окно меняет размер только с пропорциями слайда.
fn lock_aspect<R: Runtime>(w: &WebviewWindow<R>, aspect: f64) {
    let Some(aspect) = valid_aspect(aspect) else { return };
    #[cfg(target_os = "macos")]
    with_ns_window(w, "окно показа: пропорции", move |ns| {
        let size = objc2_foundation::NSSize::new(aspect, 1.0);
        // SAFETY: -[NSWindow setContentAspectRatio:] принимает NSSize.
        unsafe {
            let _: () = objc2::msg_send![ns, setContentAspectRatio: size];
        }
    });
    #[cfg(not(target_os = "macos"))]
    let _ = (w, aspect);
}

/// Углы окна показа «В окне» прямые, как у Keynote: слайд до самого края,
/// иначе в захвате окна по скруглённым углам виден тёмный фон.
const SHOW_WINDOW_SQUARE_CORNERS: bool = true;

/// Прямые углы окна показа. Класс окон приложения получает свои `_cornerMask`,
/// `_cornerRadius` и (macOS 26+) `_cornerRadii`/`_effectiveCornerRadii`: окну показа —
/// сплошная маска и нулевые радиусы, остальным окнам
/// (документы, докладчик) — обычные методы macOS. Класс самого окна не меняем:
/// macOS 27 падает на окне, у которого подменили класс.
fn keep_square_corners<R: Runtime>(w: &WebviewWindow<R>) {
    if !SHOW_WINDOW_SQUARE_CORNERS {
        return;
    }
    #[cfg(target_os = "macos")]
    {
        let Ok(ptr) = w.ns_window() else { return };
        let ptr = ptr as usize;
        with_ns_window(w, "окно показа: прямые углы", square_corners::apply);
        // До первого показа окна с веб-страницей macOS маску не берёт —
        // обновляем её, когда окно уже на экране, и после смены размера, фокуса, полного экрана.
        let win = w.clone();
        std::thread::spawn(move || {
            for ms in [150, 500, 1500] {
                std::thread::sleep(std::time::Duration::from_millis(ms));
                with_ns_window(&win, "окно показа: обновить углы", square_corners::refresh);
            }
        });
        let win = w.clone();
        w.on_window_event(move |e| crate::appkit_guard::catch("show/window_mode::keep_square_corners: событие окна", || match e {
            WindowEvent::Destroyed => square_corners::forget(ptr),
            WindowEvent::Resized(_) | WindowEvent::Focused(_) | WindowEvent::ScaleFactorChanged { .. } => with_ns_window(&win, "окно показа: обновить углы", square_corners::refresh),
            _ => {}
        }).unwrap_or_default());
    }
    #[cfg(not(target_os = "macos"))]
    let _ = w;
}

#[cfg(target_os = "macos")]
mod square_corners {
    use std::collections::{HashMap, HashSet};
    use std::sync::OnceLock;

    use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use parking_lot::Mutex;

    /// Окна (адреса NSWindow) с прямыми углами.
    static SQUARE: Mutex<Option<HashSet<usize>>> = Mutex::new(None);
    /// Прежние методы macOS: (адрес класса, имя метода) → реализация.
    static ORIGINAL: Mutex<Option<HashMap<(usize, Sel), Imp>>> = Mutex::new(None);

    type ObjectFn = unsafe extern "C-unwind" fn(&AnyObject, Sel) -> *mut AnyObject;
    type RadiusFn = unsafe extern "C-unwind" fn(&AnyObject, Sel) -> f64;

    fn is_square(this: &AnyObject) -> bool {
        SQUARE.lock().as_ref().is_some_and(|s| s.contains(&(this as *const AnyObject as usize)))
    }

    /// Прежний метод macOS для класса окна (ищем вверх по цепочке классов).
    fn original(this: &AnyObject, cmd: Sel) -> Option<Imp> {
        let map = ORIGINAL.lock();
        let map = map.as_ref()?;
        let mut cls = Some(this.class());
        while let Some(c) = cls {
            if let Some(o) = map.get(&(c as *const AnyClass as usize, cmd)) {
                return Some(*o);
            }
            cls = c.superclass();
        }
        None
    }

    /// Сплошная маска и нулевые радиусы: создаются один раз в `apply` на главной нити,
    /// хуки только читают готовые (0 — нет такого класса в этой macOS).
    static SQUARE_MASK: OnceLock<usize> = OnceLock::new();
    static ZERO_RADII: OnceLock<usize> = OnceLock::new();

    /// Сплошная маска 1×1, растягивается на всё окно: углы не срезаются.
    fn make_square_mask() -> usize {
        // SAFETY: зовётся из apply на главной нити; изображение живёт до конца программы.
        unsafe {
            let image: *mut AnyObject = msg_send![class!(NSImage), alloc];
            let image: *mut AnyObject = msg_send![image, initWithSize: NSSize::new(1.0, 1.0)];
            let _: () = msg_send![image, lockFocus];
            let black: *mut AnyObject = msg_send![class!(NSColor), blackColor];
            let _: () = msg_send![black, set];
            let _: () = msg_send![class!(NSBezierPath), fillRect: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1.0, 1.0))];
            let _: () = msg_send![image, unlockFocus];
            // NSImageResizingModeStretch = 1.
            let _: () = msg_send![image, setResizingMode: 1isize];
            image as usize
        }
    }

    /// Нулевые радиусы углов (закрытый класс NSViewCornerRadii, есть с macOS 26).
    fn make_zero_radii() -> usize {
        let Some(cls) = AnyClass::get(c"NSViewCornerRadii") else { return 0 };
        // SAFETY: проверяем, что у класса есть +zero; объект держим до конца программы.
        unsafe {
            let yes: Bool = msg_send![cls, respondsToSelector: sel!(zero)];
            if !yes.as_bool() {
                return 0;
            }
            let zero: *mut AnyObject = msg_send![cls, zero];
            let _: *mut AnyObject = msg_send![zero, retain];
            zero as usize
        }
    }

    fn ready(cell: &OnceLock<usize>) -> Option<*mut AnyObject> {
        cell.get().copied().filter(|&p| p != 0).map(|p| p as *mut AnyObject)
    }

    fn call_original_object(this: &AnyObject, cmd: Sel) -> *mut AnyObject {
        match original(this, cmd) {
            // SAFETY: прежний метод этого класса с той же сигнатурой «объект без аргументов».
            Some(imp) => unsafe { std::mem::transmute::<Imp, ObjectFn>(imp)(this, cmd) },
            None => std::ptr::null_mut(),
        }
    }

    // Хуки зовёт AppKit для всех окон этого класса: исключение из прежнего
    // метода ловится здесь, окно тогда получает пустой ответ (обычные углы).
    unsafe extern "C-unwind" fn corner_mask(this: &AnyObject, cmd: Sel) -> *mut AnyObject {
        crate::appkit_guard::catch("углы окна: _cornerMask", || {
            if is_square(this) {
                if let Some(mask) = ready(&SQUARE_MASK) {
                    return mask;
                }
            }
            call_original_object(this, cmd)
        })
        .unwrap_or(std::ptr::null_mut())
    }

    unsafe extern "C-unwind" fn corner_radii(this: &AnyObject, cmd: Sel) -> *mut AnyObject {
        crate::appkit_guard::catch("углы окна: _cornerRadii", || {
            if is_square(this) {
                if let Some(zero) = ready(&ZERO_RADII) {
                    return zero;
                }
            }
            call_original_object(this, cmd)
        })
        .unwrap_or(std::ptr::null_mut())
    }

    unsafe extern "C-unwind" fn corner_radius(this: &AnyObject, cmd: Sel) -> f64 {
        crate::appkit_guard::catch("углы окна: _cornerRadius", || {
            if is_square(this) {
                return 0.0;
            }
            match original(this, cmd) {
                // SAFETY: прежний -_cornerRadius этого класса с той же сигнатурой.
                Some(imp) => unsafe { std::mem::transmute::<Imp, RadiusFn>(imp)(this, cmd) },
                None => 0.0,
            }
        })
        .unwrap_or(0.0)
    }

    fn responds(ns: &AnyObject, sel: Sel) -> bool {
        // SAFETY: respondsToSelector: есть у любого NSObject.
        let yes: Bool = unsafe { msg_send![ns, respondsToSelector: sel] };
        yes.as_bool()
    }

    /// Методы углов окна, которые подменяем: имя, своя реализация, типы.
    fn hooks() -> [(Sel, Imp, &'static std::ffi::CStr); 4] {
        // SAFETY: приводим свои функции к общему типу Imp; вызываются с той же сигнатурой.
        unsafe {
            [
                (sel!(_cornerMask), std::mem::transmute::<ObjectFn, Imp>(corner_mask), c"@@:"),
                (sel!(_cornerRadius), std::mem::transmute::<RadiusFn, Imp>(corner_radius), c"d@:"),
                // macOS 26+: форма окна берётся из радиусов, а не из маски.
                (sel!(_cornerRadii), std::mem::transmute::<ObjectFn, Imp>(corner_radii), c"@@:"),
                (sel!(_effectiveCornerRadii), std::mem::transmute::<ObjectFn, Imp>(corner_radii), c"@@:"),
            ]
        }
    }

    /// Добавить классу окна свои методы углов (только те, что есть в этой macOS).
    /// Класс, у которого метод уже свой, не трогаем. Без маски и радиуса — false.
    fn install(cls: &AnyClass) -> bool {
        let key = cls as *const AnyClass as usize;
        let mut map = ORIGINAL.lock();
        let map = map.get_or_insert_with(HashMap::new);
        let mut essential = true;
        for (i, (sel, imp, types)) in hooks().into_iter().enumerate() {
            let slot = (key, sel);
            if map.contains_key(&slot) {
                continue;
            }
            let Some(method) = cls.instance_method(sel) else {
                essential &= i >= 2;
                continue;
            };
            // Прежний метод запоминаем до добавления своего.
            map.insert(slot, method.implementation());
            // SAFETY: class_addMethod добавляет метод только если у класса нет своего с этим именем.
            let added = unsafe { objc2::ffi::class_addMethod(cls as *const AnyClass as *mut AnyClass, sel, imp, types.as_ptr()).as_bool() };
            if !added {
                map.remove(&slot);
                essential &= i >= 2;
            }
        }
        essential
    }

    pub(super) fn apply(ns: &AnyObject) {
        // Закрытые методы macOS: без них в этой версии системы оставляем обычные углы.
        if !responds(ns, sel!(_cornerMask)) || !responds(ns, sel!(_cornerRadius)) {
            return;
        }
        SQUARE_MASK.get_or_init(make_square_mask);
        ZERO_RADII.get_or_init(make_zero_radii);
        SQUARE.lock().get_or_insert_with(HashSet::new).insert(ns as *const AnyObject as usize);
        if install(ns.class()) {
            refresh(ns);
        } else {
            forget(ns as *const AnyObject as usize);
        }
    }

    /// Попросить macOS заново взять форму углов окна.
    pub(super) fn refresh(ns: &AnyObject) {
        if is_square(ns) && responds(ns, sel!(_cornerMaskChanged)) {
            // SAFETY: закрытый метод без аргументов, наличие проверено.
            let _: () = unsafe { msg_send![ns, _cornerMaskChanged] };
        }
    }

    pub(super) fn forget(ns: usize) {
        if let Some(s) = SQUARE.lock().as_mut() {
            s.remove(&ns);
        }
    }
}

fn set_buttons_visible<R: Runtime>(w: &WebviewWindow<R>, visible: bool) {
    #[cfg(target_os = "macos")]
    with_ns_window(w, "окно показа: кнопки окна", move |ns| {
        // Закрыть, свернуть, развернуть: NSWindowButton 0, 1, 2.
        for kind in 0usize..3 {
            // SAFETY: -[NSWindow standardWindowButton:] возвращает NSButton или nil.
            unsafe {
                let button: *mut objc2::runtime::AnyObject = objc2::msg_send![ns, standardWindowButton: kind];
                if let Some(button) = button.as_ref() {
                    let _: () = objc2::msg_send![button, setHidden: objc2::runtime::Bool::new(!visible)];
                }
            }
        }
    });
    #[cfg(not(target_os = "macos"))]
    let _ = (w, visible);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_becomes_visible_once_it_painted_itself_or_at_the_limit() {
        let painted = Mutex::new(BTreeSet::from(["doc-a".to_string()]));
        let start = std::time::Instant::now();
        assert!(wait_for_paint(&painted, "doc-a", Duration::from_secs(5)));
        assert!(start.elapsed() < Duration::from_millis(500), "отрисованное окно не ждёт предела");

        // Ответило другое окно (второе окно того же документа или окно другого документа): это ждёт до предела.
        let start = std::time::Instant::now();
        assert!(!wait_for_paint(&painted, "doc-b", Duration::from_millis(60)));
        assert!(start.elapsed() >= Duration::from_millis(60), "без своей отрисовки ждём до предела");
    }

    #[test]
    fn aspect_for_appkit_is_finite_and_positive() {
        assert_eq!(valid_aspect(16.0 / 9.0), Some(16.0 / 9.0));
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(valid_aspect(bad), None, "{bad}");
        }
    }

    #[test]
    fn old_settings_without_bounds_still_read() {
        let s: Settings = serde_json::from_str(r#"{"windowed":true}"#).unwrap();
        assert!(s.windowed);
        assert_eq!(s.bounds, None);
        let s: Settings = serde_json::from_str(r#"{"windowed":false}"#).unwrap();
        assert!(!s.windowed);
    }

    #[test]
    fn window_mode_is_default() {
        assert!(Settings::default().windowed);
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert!(s.windowed);
    }

    #[test]
    fn remembered_window_never_fills_the_screen() {
        let b = fit_window(Bounds { x: 0.0, y: 0.0, width: 2240.0, height: 1260.0 }, 16.0 / 9.0, (2240.0, 1260.0));
        assert!(b.width <= 2240.0 * 0.9 && b.height <= 1260.0 * 0.9);
        assert!((b.width / b.height - 16.0 / 9.0).abs() < 1e-9);
    }

    #[test]
    fn presenter_place_is_remembered_and_old_settings_still_read() {
        let s: Settings = serde_json::from_str(r#"{"windowed":true,"bounds":null}"#).unwrap();
        assert_eq!(s.presenter, None);
        let mut s = Settings::default();
        s.presenter = Some(Bounds { x: 100.0, y: 80.0, width: 1300.0, height: 900.0 });
        let back: Settings = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.presenter, s.presenter);
    }

    #[test]
    fn remembered_presenter_fits_the_screen() {
        let b = fit_presenter(Bounds { x: 10.0, y: 20.0, width: 3000.0, height: 2000.0 }, (1440.0, 900.0));
        assert_eq!((b.x, b.y, b.width, b.height), (10.0, 20.0, 1440.0, 900.0));
        let b = fit_presenter(Bounds { x: 0.0, y: 0.0, width: 1200.0, height: 700.0 }, (2240.0, 1260.0));
        assert_eq!((b.width, b.height), (1200.0, 700.0));
    }

    #[test]
    fn show_window_takes_clicks_without_stealing_focus() {
        // Докладчик листает щелчками по окну показа; с докладчиком фокус при старте у него.
        assert_eq!(show_window_input(true), ShowWindowInput { opens_focused: false, first_click_acts: true, page_takes_keys: true, waits_for_presenter: true });
    }

    #[test]
    fn show_window_waits_for_presenter_like_keynote() {
        // Запись g3 05.12: окно показа выходило чёрным на ≈0,33 с, пока докладчик рисовал слайд.
        // У Keynote 14.5 редактор стоит, пока докладчик не готов, и докладчик выходит сразу со слайдом.
        assert!(show_window_input(true).waits_for_presenter);
        // Без докладчика ждать некого: окно показа выходит сразу.
        assert!(!show_window_input(false).waits_for_presenter);
    }

    #[test]
    fn presenter_reveal_skips_stopped_show() {
        // Замечание R2: Esc, пока докладчик рисуется (до 1,5 с), уже вернул окна документов —
        // поздний поток не должен прятать редактор и проявлять закрытые окна.
        assert!(reveals_after_paint(7, 7));
        assert!(!reveals_after_paint(0, 7));
        assert!(!reveals_after_paint(8, 7));
    }

    #[test]
    fn presenter_reveal_decides_inside_main_thread_task() {
        // Замечание R2: Esc (show_stop на главной нити) между проверкой «показ идёт» и скрытием редактора
        // оставлял редактор спрятанным. Проверка и скрытие — одна задача главной нити: Esc либо до неё, либо после.
        use std::sync::atomic::{AtomicU32, Ordering};
        use std::sync::{Arc, Mutex};
        let running = Arc::new(AtomicU32::new(7));
        let revealed = Arc::new(Mutex::new(false));
        let mut queue: Vec<Box<dyn FnOnce() + Send>> = Vec::new();
        let (r, done) = (running.clone(), revealed.clone());
        reveal_on_main(|task| queue.push(task), move || reveals_after_paint(r.load(Ordering::SeqCst), 7), move || *done.lock().unwrap() = true);
        // Esc успел в главную нить раньше задачи проявления.
        running.store(0, Ordering::SeqCst);
        for task in queue {
            task();
        }
        assert!(!*revealed.lock().unwrap(), "показ остановлен до задачи главной нити — редактор не прятать");
    }

    #[test]
    fn presenter_in_window_is_on_by_default_like_keynote() {
        // Замер 05.12: у Keynote 14.5 без сохранённого выбора (новый пользователь) «В окне»
        // сразу открыт «Экран докладчика»; дальше выбор помнится.
        assert!(Settings::default().presenter_in_window);
        let old: Settings = serde_json::from_str(r#"{"windowed":true}"#).unwrap();
        assert!(old.presenter_in_window);
        let hidden: Settings = serde_json::from_str(r#"{"windowed":true,"presenter_in_window":false}"#).unwrap();
        assert!(!hidden.presenter_in_window);
        assert!(show_window_input(false).opens_focused);
        // Пункт меню говорит, что сделает, как в Keynote.
        assert_eq!(presenter_menu_title(false), "Показать экран докладчика в окне");
        assert_eq!(presenter_menu_title(true), "Скрыть экран докладчика в окне");
    }

    /// Рабочая область экрана Mac из замеров: 2240×1260, строка меню сверху.
    const IMAC_AREA: Bounds = Bounds { x: 0.0, y: 25.0, width: 2240.0, height: 1235.0 };

    fn rounded(b: Bounds) -> (f64, f64, f64, f64) {
        let r = |v: f64| (v * 10.0).round() / 10.0;
        (r(b.x), r(b.y), r(b.width), r(b.height))
    }

    #[test]
    fn show_window_stands_on_the_middle_of_the_editor_like_keynote() {
        // Замер Keynote: окно документа 427,316 1358×610 → окно показа 427,239 1358×764.
        let b = over_editor(Bounds { x: 427.0, y: 316.0, width: 1358.0, height: 610.0 }, 16.0 / 9.0, IMAC_AREA);
        assert_eq!(rounded(b), (427.0, 239.1, 1358.0, 763.9));
        // Окно документа выше слайда: показ посередине по высоте, на том же x.
        let b = over_editor(Bounds { x: 400.0, y: 100.0, width: 1440.0, height: 900.0 }, 16.0 / 9.0, IMAC_AREA);
        assert_eq!(rounded(b), (400.0, 145.0, 1440.0, 810.0));
    }

    #[test]
    fn show_window_stays_inside_the_screen() {
        // Низкое окно у самого верха: середина увела бы показ под строку меню.
        let b = over_editor(Bounds { x: 200.0, y: 40.0, width: 1600.0, height: 400.0 }, 16.0 / 9.0, IMAC_AREA);
        assert_eq!(rounded(b), (200.0, 25.0, 1600.0, 900.0));
        // Окно у правого нижнего края: показ целиком на экране.
        let b = over_editor(Bounds { x: 1500.0, y: 1000.0, width: 1000.0, height: 400.0 }, 16.0 / 9.0, IMAC_AREA);
        assert!(b.x + b.width <= 2240.0 && b.y + b.height <= 1260.0, "{b:?}");
        // Редактор во весь экран: окно показа не больше 90 % экрана, по пропорциям слайда и по центру редактора.
        let b = over_editor(Bounds { x: 0.0, y: 30.0, width: 1920.0, height: 1050.0 }, 16.0 / 9.0, Bounds { x: 0.0, y: 30.0, width: 1920.0, height: 1050.0 });
        assert!(b.height <= 1080.0 * 0.9 && (b.width / b.height - 16.0 / 9.0).abs() < 1e-9);
        assert!((b.x + b.width / 2.0 - 960.0).abs() < 1e-6, "{b:?}");
    }

    #[test]
    fn show_window_opens_over_the_document_even_after_it_was_moved() {
        // Прогон родителя: прошлый показ оставил окно в (1080,60), документ в (400,100) 1440×900.
        let editor = Bounds { x: 400.0, y: 100.0, width: 1440.0, height: 900.0 };
        let over = over_editor(editor, 16.0 / 9.0, IMAC_AREA);
        let remembered = Bounds { x: 1080.0, y: 60.0, width: 1120.0, height: 630.0 };
        let fallback = default_bounds(None, 16.0 / 9.0);
        assert_eq!(show_place(Some(over), Some(remembered), fallback), over);
        // Окна документа нет — прошлое место.
        assert_eq!(show_place(None, Some(remembered), fallback), remembered);
    }

    #[test]
    fn documents_hide_during_the_show_like_keynote() {
        // Замер Keynote 14.5 (04.12, один экран): окно показываемого документа уходит с экрана
        // в обоих режимах и возвращается после выхода; «В окне» прячутся и окна других документов.
        let windows = [("editor-1", true), ("editor-2", true), ("editor-3", false), ("editor-5", true), ("show-4", true), ("presenter-4", false), ("shortcuts", true)];
        let list = || windows.iter().map(|(l, v)| (l.to_string(), *v));
        assert_eq!(windows_to_hide(list(), Some("editor-2"), true), vec!["editor-1".to_string(), "editor-2".to_string(), "editor-5".to_string()]);
        // Во весь экран Keynote окна других документов не трогает.
        assert_eq!(windows_to_hide(list(), Some("editor-2"), false), vec!["editor-2".to_string()]);
        // Уже спрятанное окно документа второй раз не прячем.
        assert_eq!(windows_to_hide(list(), Some("editor-3"), false), Vec::<String>::new());
    }

    #[test]
    fn show_window_has_square_corners_like_keynote() {
        // На трансляции по скруглённым углам окна виден тёмный фон; у Keynote углы прямые.
        assert!(SHOW_WINDOW_SQUARE_CORNERS);
    }

    #[test]
    fn default_window_keeps_slide_proportions() {
        let b = default_bounds(None, 16.0 / 9.0);
        assert!((b.width / b.height - 16.0 / 9.0).abs() < 1e-9);
        assert!(b.width <= 1280.0);
    }

    #[test]
    fn close_fallback_fires_when_frontend_does_not_ack() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let fb = CloseFallback::new();
        let fired = Arc::new(AtomicUsize::new(0));
        let f = Arc::clone(&fired);
        fb.arm(Duration::from_millis(35), move || {
            f.fetch_add(1, Ordering::SeqCst);
        });
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(fired.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn close_fallback_is_cancelled_by_ack() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let fb = CloseFallback::new();
        let fired = Arc::new(AtomicUsize::new(0));
        let f = Arc::clone(&fired);
        fb.arm(Duration::from_millis(90), move || {
            f.fetch_add(1, Ordering::SeqCst);
        });
        std::thread::sleep(Duration::from_millis(15));
        fb.ack();
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(fired.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn close_fallback_repeated_arm_does_not_double_fire_or_delay() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let fb = CloseFallback::new();
        let fired = Arc::new(AtomicUsize::new(0));
        let f1 = Arc::clone(&fired);
        fb.arm(Duration::from_millis(60), move || {
            f1.fetch_add(1, Ordering::SeqCst);
        });
        std::thread::sleep(Duration::from_millis(20));
        let f2 = Arc::clone(&fired);
        fb.arm(Duration::from_millis(60), move || {
            f2.fetch_add(1, Ordering::SeqCst);
        });
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(fired.load(Ordering::SeqCst), 1);
    }
}
