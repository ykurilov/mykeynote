//! Панель «Найти и заменить», как в Keynote: одно плавающее окно на всё приложение,
//! ищет в последнем окне презентации, которое было в фокусе. Поиск и замена — в ядре
//! (`doc_find`, `doc_replace`); здесь окно панели и пересылка между ним и окном документа.
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl};

use mk_core::{DocId, TextMatch};

use super::{last_editor, Windows};

pub const LABEL: &str = "find";
/// Окну панели: шаг по совпадениям (`1` — следующее, `-1` — предыдущее).
const STEP_EVENT: &str = "find-step";
/// Окну панели: искать этот текст (или заменять им) — «Найти выбранное», «Использовать выбранное для замены».
const USE_EVENT: &str = "find-use";
/// Окну документа: найденное и номер текущего — плашки на холсте, переход на слайд.
const SHOW_EVENT: &str = "find-show";
/// Всем окнам: панель открыта или закрыта (для «Скрыть панель поиска» в меню).
const OPEN_EVENT: &str = "find-panel-open";

/// Размер панели Keynote, в точках: ширина и высота вместе со строкой заголовка (19 + 61,5).
const SIZE: (f64, f64) = (520.0, 80.5);
/// Строка заголовка служебной панели (NSPanel с NSWindowStyleMaskUtilityWindow), как у Keynote.
#[cfg(target_os = "macos")]
const TITLEBAR: f64 = 19.0;

/// Пункты меню «Правка › Поиск», которые ведёт панель. Остальные — у окна документа.
pub fn handle_menu<R: Runtime>(app: &AppHandle<R>, id: &str) -> bool {
    match id {
        "edit.find" => open(app),
        "edit.findHide" => hide(app),
        "edit.findNext" | "edit.findPrevious" => {
            open(app);
            let step: i32 = if id == "edit.findNext" { 1 } else { -1 };
            let _ = app.emit_to(LABEL, STEP_EVENT, step);
        }
        _ => return false,
    }
    true
}

pub fn is_open<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.get_webview_window(LABEL).and_then(|w| w.is_visible().ok()).unwrap_or(false)
}

fn open<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window(LABEL) {
        // Панель могла быть только что спрятана и ещё не уничтожена: отменить её уничтожение.
        CLOSINGS.cancel();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit(OPEN_EVENT, true);
        return;
    }
    allow_panel(app);
    let url = WebviewUrl::App("index.html?view=find".into());
    let builder = super::separate_window(app, LABEL, url)
        .title("Найти и заменить")
        .inner_size(SIZE.0, SIZE.1)
        .resizable(false)
        .maximizable(false);
    // Своя строка заголовка (страница рисует название, кнопки — системные служебные):
    // родная строка прозрачна и без названия.
    #[cfg(target_os = "macos")]
    let builder = builder.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
    let builder = match super::menu_target(app).and_then(|w| w.outer_position().ok().zip(w.scale_factor().ok()).zip(w.outer_size().ok())) {
        // Как у Keynote: посередине окна презентации, ниже середины.
        Some(((pos, scale), size)) => {
            let (pos, size) = (pos.to_logical::<f64>(scale), size.to_logical::<f64>(scale));
            builder.position(pos.x + (size.width - SIZE.0) / 2.0, pos.y + size.height * 0.55)
        }
        None => builder.center(),
    };
    match builder.build() {
        Ok(w) => {
            #[cfg(target_os = "macos")]
            if let Ok(ns) = w.ns_window() {
                // SAFETY: главный поток (пункт меню), окно только что создано.
                crate::appkit_guard::catch("панель поиска: служебные кнопки", || unsafe { float(ns as *mut objc2::runtime::AnyObject) });
            }
            let _ = w.set_focus();
            let _ = app.emit(OPEN_EVENT, true);
        }
        Err(e) => eprintln!("панель поиска не открылась: {e}"),
    }
}

/// Закрыть панель. Сразу уничтожать окно нельзя: WebKit ещё досылает кадр прокрутки
/// его вида и падает (`ScrollingTree::takePendingScrollUpdates`). Поэтому окно прячется,
/// а уничтожается через полсекунды, если его за это время не открыли снова.
pub fn hide<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_webview_window(LABEL) else { return };
    let _ = w.hide();
    let _ = app.emit(OPEN_EVENT, false);
    let ticket = CLOSINGS.begin();
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let main = app.clone();
        let _ = app.run_on_main_thread(crate::appkit_guard::guarded("windows/find_panel::hide", move || {
            // Панель с тех пор открывали или закрывали снова — уничтожит последний таймер.
            if !CLOSINGS.is_latest(ticket) {
                return;
            }
            if let Some(w) = main.get_webview_window(LABEL) {
                if !w.is_visible().unwrap_or(true) {
                    let _ = w.destroy();
                }
            }
        }));
    });
}

static CLOSINGS: Closings = Closings::new();

/// Счётчик закрытий и открытий панели: отложенное уничтожение окна срабатывает,
/// только если после его закрытия панель не открывали и не закрывали снова.
struct Closings(std::sync::atomic::AtomicU64);

impl Closings {
    const fn new() -> Self {
        Self(std::sync::atomic::AtomicU64::new(0))
    }
    /// Новое закрытие: его номер.
    fn begin(&self) -> u64 {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
    }
    /// Панель открыли снова: прежние закрытия больше не действуют.
    fn cancel(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
    fn is_latest(&self, ticket: u64) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst) == ticket
    }
}

/// Панель уже закрылась (кнопкой окна): сообщить окнам.
pub fn closed<R: Runtime>(app: &AppHandle<R>) {
    let _ = app.emit(OPEN_EVENT, false);
}

/// Пункты, доступные при панели в фокусе.
pub const FOCUSED_ITEMS: [&str; 4] = ["edit.findSelection", "edit.useSelectionForReplace", "edit.findHide", "edit.jumpToSelection"];

pub fn is_focused<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.get_webview_window(LABEL).and_then(|w| w.is_focused().ok()).unwrap_or(false)
}

/// Панель в фокусе: как у Keynote, «Найти выбранное» и «Использовать выбранное для замены»
/// доступны (окно документа, вернув фокус, пришлёт своё состояние меню заново).
pub fn focused<R: Runtime>(app: &AppHandle<R>) {
    let enabled = FOCUSED_ITEMS.map(|id| (id.to_string(), true)).into_iter().collect();
    crate::menu::set_state(app, &enabled, &Default::default(), &Default::default());
}

/// Служебная панель, как «Найти и заменить» у Keynote: плавает над окнами программы,
/// прячется, когда программа не активна, строка заголовка 19 пт с маленькими кнопками.
#[cfg(target_os = "macos")]
unsafe fn float(ns: *mut objc2::runtime::AnyObject) {
    use objc2::msg_send;
    let Some(w) = ns.as_ref() else { return };
    // NSFloatingWindowLevel; без вкладок (NSWindowTabbingModeDisallowed).
    let _: () = msg_send![w, setLevel: 3isize];
    let _: () = msg_send![w, setHidesOnDeactivate: true];
    let _: () = msg_send![w, setTabbingMode: 2isize];
    utility_buttons(w);
}

/// Кнопки окна служебной панели. Служебная строка бывает только у NSPanel, а окно Tauri —
/// NSWindow, и класс окна после создания менять нельзя (AppKit уже следит за ним). Поэтому
/// обычные кнопки скрыты, а на их место встают системные кнопки служебного окна
/// (`standardWindowButton:forStyleMask:`) — у строки 19 пт, как у Keynote.
#[cfg(target_os = "macos")]
unsafe fn utility_buttons(w: &objc2::runtime::AnyObject) {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, Sel};
    use objc2::{class, msg_send, sel};
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    }
    unsafe impl objc2::Encode for Rect {
        const ENCODING: objc2::Encoding = objc2::Encoding::Struct("CGRect", &[
            objc2::Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]),
            objc2::Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]),
        ]);
    }
    // Titled | Closable | Miniaturizable | UtilityWindow.
    let mask: usize = 1 | 2 | 4 | (1 << 4);
    let actions: [Option<Sel>; 3] = [Some(sel!(performClose:)), Some(sel!(performMiniaturize:)), None];
    // Кнопки встают туда же, где были обычные: в строку заголовка окна.
    let close: Option<Retained<AnyObject>> = msg_send![w, standardWindowButton: 0usize];
    let Some(parent) = close.and_then(|c| -> Option<Retained<AnyObject>> { msg_send![&*c, superview] }) else { return };
    let bounds: Rect = msg_send![&*parent, bounds];
    let flipped: bool = msg_send![&*parent, isFlipped];
    let mut x = 0.0;
    for (kind, action) in actions.iter().enumerate() {
        let old: Option<Retained<AnyObject>> = msg_send![w, standardWindowButton: kind];
        if let Some(old) = old {
            let _: () = msg_send![&*old, setHidden: true];
        }
        let button: Option<Retained<AnyObject>> = msg_send![class!(NSWindow), standardWindowButton: kind, forStyleMask: mask];
        let Some(button) = button else { continue };
        let f: Rect = msg_send![&*button, frame];
        if kind == 0 {
            // Как у Keynote: середина первой кнопки в 10 пт от края.
            x = 10.0 - f.w / 2.0;
        }
        let top = (TITLEBAR - f.h) / 2.0;
        let at = Rect { x, y: if flipped { top } else { bounds.h - top - f.h }, w: f.w, h: f.h };
        let _: () = msg_send![&*button, setFrame: at];
        // Держаться верхнего края (NSViewMaxYMargin у перевёрнутого вида, иначе NSViewMinYMargin).
        let _: () = msg_send![&*button, setAutoresizingMask: if flipped { 32usize } else { 8usize }];
        match action {
            Some(a) => {
                let _: () = msg_send![&*button, setTarget: w];
                let _: () = msg_send![&*button, setAction: *a];
            }
            None => {
                let _: () = msg_send![&*button, setEnabled: false];
            }
        }
        let _: () = msg_send![&*parent, addSubview: &*button];
        // Шаг кнопок Keynote — 14 пт между серединами.
        x += 14.0;
    }
}

/// События и команды ядра окну панели (окна документов получают их по общим правам).
fn allow_panel<R: Runtime>(app: &AppHandle<R>) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let capability = tauri::ipc::CapabilityBuilder::new("find-panel").window(LABEL)
            .permission("core:default")
            // Режим замены выше режима поиска; Esc закрывает панель.
            .permission("core:window:allow-set-size")
            .permission("core:window:allow-close");
        if let Err(e) = app.add_capability(capability) {
            eprintln!("панель поиска: права не выданы: {e}");
        }
    });
}

/// В какой презентации искать: последнее окно документа в фокусе.
#[tauri::command]
pub fn window_find_target<R: Runtime>(app: AppHandle<R>) -> Option<DocId> {
    let label = last_editor(&app)?;
    app.state::<Windows>().registry.lock().doc_of(&label)
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct FindShow {
    matches: Vec<TextMatch>,
    current: Option<u32>,
}

/// Показать найденное в окне его документа.
#[tauri::command]
pub fn window_find_show<R: Runtime>(app: AppHandle<R>, doc: DocId, found: FindShow) {
    if let Some(w) = super::editor_window(&app, &doc) {
        let _ = w.emit_to(w.label(), SHOW_EVENT, found);
    }
}

/// «Найти выбранное» (`replace: false`) и «Использовать выбранное для замены» (`replace: true`).
#[tauri::command]
pub fn window_find_use<R: Runtime>(app: AppHandle<R>, text: String, replace: bool) {
    let used = FindUse { text, replace };
    // Окно уже загружено (даже спрятанное — его покажет `open`): текст ему событием.
    if app.get_webview_window(LABEL).is_some() {
        let _ = app.emit_to(LABEL, USE_EVENT, used);
        if !replace {
            open(&app);
        }
        return;
    }
    // Панель ещё загружается: заберёт текст сама (`window_find_pending`).
    *PENDING.lock() = Some(used);
    if !replace {
        open(&app);
    }
}

#[derive(Clone, serde::Serialize)]
pub struct FindUse {
    text: String,
    replace: bool,
}

static PENDING: parking_lot::Mutex<Option<FindUse>> = parking_lot::Mutex::new(None);

/// Текст, переданный панели до того, как она загрузилась.
#[tauri::command]
pub fn window_find_pending() -> Option<FindUse> {
    PENDING.lock().take()
}

/// Открыта ли панель — окну документа при запуске.
#[tauri::command]
pub fn window_find_open<R: Runtime>(app: AppHandle<R>) -> bool {
    is_open(&app)
}

#[cfg(test)]
mod tests {
    use super::Closings;

    #[test]
    fn only_the_last_closing_destroys() {
        let c = Closings::new();
        let first = c.begin();
        let second = c.begin();
        assert!(!c.is_latest(first));
        assert!(c.is_latest(second));
    }

    #[test]
    fn reopening_cancels_a_pending_closing() {
        let c = Closings::new();
        let first = c.begin();
        c.cancel();
        assert!(!c.is_latest(first));
        // Закрыли → открыли → закрыли: первый таймер не трогает окно, второй — уничтожает.
        let second = c.begin();
        assert!(!c.is_latest(first));
        assert!(c.is_latest(second));
    }
}
