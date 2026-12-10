//! Всплывающие окна инспектора отдельными окнами системы, как NSPopover у Keynote:
//! окно может выйти за край окна программы, под ним системный материал всплывающего окна
//! со стрелкой к кнопке. Страница окна документа открывает пустое окно (`window.open`) и
//! рисует в него своё содержимое; здесь это окно создаётся и ставится на место.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

use tauri::webview::{NewWindowFeatures, NewWindowResponse};
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Runtime, Url, WebviewUrl, WebviewWindow};

const PREFIX: &str = "popover-";
/// Событие окну документа: его всплывающее окно закрыто не страницей (имя окна — в данных).
const GONE_EVENT: &str = "popover-gone";

/// Всплывающее окно каждого окна документа (у Keynote оно одно на окно).
#[derive(Default)]
pub struct Popovers(Mutex<PopoverState>);

#[derive(Default)]
pub struct PopoverState {
    shown: HashMap<String, Popover>,
}

/// Окно (`label` — имя в Tauri) и метка, которой его зовёт страница (`about:blank#метка`).
struct Popover {
    label: String,
    token: String,
}

impl Popover {
    /// Как назвать окно странице: её меткой, а без метки — именем.
    fn name(&self) -> &str {
        if self.token.is_empty() { &self.label } else { &self.token }
    }
}

fn shown_label<R: Runtime>(app: &AppHandle<R>, owner: &str) -> Option<String> {
    app.state::<Popovers>().0.lock().unwrap().shown.get(owner).map(|p| p.label.clone())
}

/// Обработчик `window.open` окна документа `owner`: пустая страница — всплывающее окно, прочее не открывается.
pub fn on_new_window<R: Runtime>(app: AppHandle<R>, owner: String) -> impl Fn(Url, NewWindowFeatures) -> NewWindowResponse<R> + Send + 'static {
    move |url, features| {
        if url.scheme() != "about" || url.path() != "blank" {
            return NewWindowResponse::Deny;
        }
        // `window.open` ждёт этот ответ (WebKit спрашивает синхронно), поэтому окно попадает в список
        // раньше, чем страница успеет его закрыть: закрытия «до открытия» не бывает.
        let token = url.fragment().unwrap_or_default().to_string();
        match create(&app, &owner, url, features, token) {
            Ok(window) => NewWindowResponse::Create { window },
            Err(_) => NewWindowResponse::Deny,
        }
    }
}

fn create<R: Runtime>(app: &AppHandle<R>, owner: &str, url: Url, features: NewWindowFeatures, token: String) -> tauri::Result<WebviewWindow<R>> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let label = format!("{PREFIX}{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let parent = app.get_webview_window(owner).ok_or(tauri::Error::WindowNotFound)?;
    let window = super::separate_window(app, &label, WebviewUrl::External(url))
        .window_features(features)
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .resizable(false)
        .visible(false)
        .focused(false)
        .accept_first_mouse(true)
        // Как у NSPopover: щелчок по кнопке в окне не забирает клавиатуру и не делает окно главным.
        .focusable(false)
        .parent(&parent)?
        .build()?;
    #[cfg(target_os = "macos")]
    if let Ok(ns) = window.ns_window() {
        // Прозрачное до первой отрисовки страницы: WebKit может показать окно сам, ещё пустым;
        // проявляет `window_popover_reveal`. Страница его так и не позвала — окно всё равно
        // проявляется: невидимое окно не должно ловить щелчки.
        let _ = crate::appkit_guard::catch("всплывающее окно: создано", || unsafe {
            macos::make_popover(ns as *mut _);
            macos::set_alpha(ns as *mut _, 0.0);
        });
        reveal_later(app.clone(), label.clone(), UNREVEALED_LATEST_MS);
    }
    let previous = app.state::<Popovers>().0.lock().unwrap().shown.insert(owner.to_string(), Popover { label, token });
    // Прежнее окно этого документа страница уже закрыла; осталось — закрываем и говорим странице.
    if let Some(p) = previous {
        let _ = app.emit_to(owner, GONE_EVENT, p.name());
        if let Some(w) = app.get_webview_window(&p.label) {
            let _ = w.destroy();
        }
    }
    Ok(window)
}

/// Место всплывающего окна: `x`, `y`, `width`, `height` — в точках от левого верхнего угла
/// страницы окна документа; `arrow_x` — где стрелка (от левого края окна); `arrow_top` — высота
/// стрелки: больше нуля — сверху, меньше — снизу, ноль — без стрелки. Возвращает имя окна.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn window_popover_place<R: Runtime>(app: AppHandle<R>, window: WebviewWindow<R>, x: f64, y: f64, width: f64, height: f64, arrow_x: f64, arrow_top: f64, radius: f64) -> Option<String> {
    if !(width >= 1.0 && height >= 1.0) {
        return None;
    }
    let label = shown_label(&app, window.label())?;
    let popover = app.get_webview_window(&label)?;
    let scale = window.scale_factor().ok()?;
    let origin = window.inner_position().ok()?.to_logical::<f64>(scale);
    let _ = popover.set_size(LogicalSize::new(width, height));
    let _ = popover.set_position(LogicalPosition::new(origin.x + x, origin.y + y));
    #[cfg(target_os = "macos")]
    if let Ok(ns) = popover.ns_window() {
        let ns = ns as usize;
        let shown = popover.clone();
        // Форма — до показа и на той же нити: окно не мелькает прямоугольником.
        let _ = popover.run_on_main_thread(crate::appkit_guard::guarded_or_tell(&app, "открыть всплывающее окно", move || {
            unsafe { macos::shape(ns as *mut _, arrow_x, arrow_top, radius) };
            let _ = shown.show();
        }));
        return Some(label);
    }
    let _ = (arrow_x, arrow_top, radius);
    let _ = popover.show();
    Some(label)
}

/// Страница всплывающего окна нарисована — окно проявляется (до этого оно показано прозрачным,
/// чтобы не мелькнуть пустым).
#[tauri::command]
pub fn window_popover_reveal<R: Runtime>(app: AppHandle<R>, window: WebviewWindow<R>) {
    let Some(label) = shown_label(&app, window.label()) else { return };
    let Some(popover) = app.get_webview_window(&label) else { return };
    #[cfg(target_os = "macos")]
    {
        // Кадр страницы до экрана доходит позже её кадров анимации: проявляем, когда WebKit передал
        // свежую отрисовку окну; не дождался — всё равно проявляем, окно не должно пропасть.
        let (shown_app, shown_label) = (app.clone(), label.clone());
        let on_render = move || {
            let _ = crate::appkit_guard::catch("всплывающее окно: проявить", || reveal_now(&shown_app, &shown_label));
        };
        let _ = popover.with_webview(move |w| {
            let _ = crate::appkit_guard::catch("всплывающее окно: ждать кадр", || unsafe { macos::after_render(w.inner(), on_render) });
        });
        reveal_later(app, label, REVEAL_LATEST_MS);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = popover;
}

/// Позже этого окно проявляется, даже если WebKit не ответил.
#[cfg(target_os = "macos")]
const REVEAL_LATEST_MS: u64 = 400;
/// Позже этого после создания окно проявляется, даже если страница не позвала `window_popover_reveal`.
#[cfg(target_os = "macos")]
const UNREVEALED_LATEST_MS: u64 = 2000;

/// Окно `label`, если оно ещё есть, — непрозрачное. Только на главной нити.
#[cfg(target_os = "macos")]
fn reveal_now<R: Runtime>(app: &AppHandle<R>, label: &str) {
    if let Some(ns) = app.get_webview_window(label).and_then(|w| w.ns_window().ok()) {
        unsafe { macos::set_alpha(ns as *mut _, 1.0) };
    }
}

/// Через `ms` мс проявить окно `label` на главной нити (окно могло закрыться — тогда ничего).
#[cfg(target_os = "macos")]
fn reveal_later<R: Runtime>(app: AppHandle<R>, label: String, ms: u64) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
        let main = app.clone();
        let _ = main.run_on_main_thread(crate::appkit_guard::guarded("windows/popover_window::reveal_later", move || reveal_now(&app, &label)));
    });
}

/// Всплывающее окно окна документа принимает ввод с клавиатуры (в нём поле), как NSPopover:
/// окно документа остаётся главным.
#[tauri::command]
pub fn window_popover_focus<R: Runtime>(app: AppHandle<R>, window: WebviewWindow<R>) {
    let Some(label) = shown_label(&app, window.label()) else { return };
    let Some(popover) = app.get_webview_window(&label) else { return };
    // Окно принимает клавиатуру, пока открыто: в нём поле ввода.
    let _ = popover.set_focusable(true);
    #[cfg(target_os = "macos")]
    if let Ok(ns) = popover.ns_window() {
        let ns = ns as usize;
        let _ = popover.run_on_main_thread(crate::appkit_guard::guarded("windows/popover_window::window_popover_focus", move || unsafe { macos::make_key(ns as *mut _) }));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = popover.set_focus();
}

/// Страница закрыла своё всплывающее окно с меткой `token` (и именем `label`, если оно уже пришло) —
/// убираем его. Окно ищем у владельца по метке: имя могло ещё не дойти до страницы, а новое окно могло
/// открыться раньше, чем дошла эта команда, — его не трогаем.
#[tauri::command]
pub fn window_popover_close<R: Runtime>(app: AppHandle<R>, window: WebviewWindow<R>, token: String, label: Option<String>) {
    let target = {
        let state = app.state::<Popovers>();
        let mut s = state.0.lock().unwrap();
        let ours = s.shown.get(window.label()).is_some_and(|p| (!token.is_empty() && p.token == token) || label.as_deref() == Some(p.label.as_str()));
        if ours { s.shown.remove(window.label()).map(|p| p.label) } else { label }
    };
    if let Some(w) = target.filter(|l| l.starts_with(PREFIX)).and_then(|l| app.get_webview_window(&l)) {
        let _ = w.destroy();
    }
}

/// Рабочая область экрана, на котором окно документа (без строки меню и Dock), в точках
/// от левого верхнего угла его страницы: `[left, top, width, height]`. Всплывающее окно не выходит за неё.
#[tauri::command]
pub fn window_popover_area<R: Runtime>(window: WebviewWindow<R>) -> Option<[f64; 4]> {
    let monitor = window.current_monitor().ok()??;
    let scale = monitor.scale_factor();
    let work = monitor.work_area();
    let origin = window.inner_position().ok()?.to_logical::<f64>(scale);
    let pos = work.position.to_logical::<f64>(scale);
    let size = work.size.to_logical::<f64>(scale);
    Some([pos.x - origin.x, pos.y - origin.y, size.width, size.height])
}

/// Всплывающее окно уничтожено — убираем его из списка; если его закрыла не страница, говорим ей.
pub fn forget<R: Runtime>(app: &AppHandle<R>, label: &str) {
    if !label.starts_with(PREFIX) {
        return;
    }
    let state = app.state::<Popovers>();
    let gone = {
        let mut s = state.0.lock().unwrap();
        let owner = s.shown.iter().find(|(_, p)| p.label == label).map(|(o, _)| o.clone());
        owner.and_then(|o| s.shown.remove(&o).map(|p| (o, p.name().to_string())))
    };
    if let Some((owner, name)) = gone {
        let _ = app.emit_to(owner.as_str(), GONE_EVENT, name);
    }
}

/// Окно документа закрывается — его всплывающее окно уходит вместе с ним.
pub fn owner_closed<R: Runtime>(app: &AppHandle<R>, owner: &str) {
    let label = app.state::<Popovers>().0.lock().unwrap().shown.remove(owner).map(|p| p.label);
    if let Some(w) = label.and_then(|l| app.get_webview_window(&l)) {
        let _ = w.destroy();
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use std::ffi::c_void;

    const MATERIAL_ID: &str = "mk-popover-material";
    /// NSVisualEffectMaterialPopover, BlendingModeBehindWindow, StateActive.
    const POPOVER: isize = 6;
    /// NSWindowTabbingModeDisallowed.
    const NO_TABS: isize = 2;
    /// NSViewWidthSizable | NSViewHeightSizable.
    const FILL: usize = 2 | 16;

    /// Поле в окне: окно принимает клавиатуру, но не становится главным — окно документа
    /// остаётся активным, как у NSPopover.
    pub unsafe fn make_key(ns_window: *mut c_void) {
        let window = ns_window as *mut AnyObject;
        let _: () = msg_send![window, makeKeyWindow];
    }

    /// `done` — когда свежая отрисовка страницы `web_view` (WKWebView) дошла до окна; в старом
    /// WebKit без этого вызова — когда WebKit отдал снимок страницы.
    pub unsafe fn after_render(web_view: *mut c_void, done: impl Fn() + 'static) {
        let web_view = web_view as *mut AnyObject;
        if web_view.is_null() {
            return done();
        }
        let after_update = objc2::sel!(_doAfterNextPresentationUpdate:);
        let can: bool = msg_send![web_view, respondsToSelector: after_update];
        if can {
            let handler = block2::RcBlock::new(move || done());
            let _: () = msg_send![web_view, _doAfterNextPresentationUpdate: &*handler];
            return;
        }
        let handler = block2::RcBlock::new(move |_image: *mut AnyObject, _error: *mut AnyObject| done());
        let _: () = msg_send![web_view, takeSnapshotWithConfiguration: std::ptr::null_mut::<AnyObject>(), completionHandler: &*handler];
    }

    pub unsafe fn set_alpha(ns_window: *mut c_void, alpha: f64) {
        let window = ns_window as *mut AnyObject;
        let _: () = msg_send![window, setAlphaValue: alpha];
    }

    pub unsafe fn make_popover(ns_window: *mut c_void) {
        let window = ns_window as *mut AnyObject;
        let _: () = msg_send![window, setTabbingMode: NO_TABS];
        let _: () = msg_send![window, setHasShadow: true];
    }

    unsafe fn material(content: *mut AnyObject) -> *mut AnyObject {
        let subviews: *mut AnyObject = msg_send![content, subviews];
        let count: usize = msg_send![subviews, count];
        let id = NSString::from_str(MATERIAL_ID);
        for i in 0..count {
            let v: *mut AnyObject = msg_send![subviews, objectAtIndex: i];
            let ident: *mut NSString = msg_send![v, identifier];
            if !ident.is_null() && (*ident).isEqualToString(&id) {
                return v;
            }
        }
        let bounds: NSRect = msg_send![content, bounds];
        let alloc: *mut AnyObject = msg_send![class!(NSVisualEffectView), alloc];
        let v: *mut AnyObject = msg_send![alloc, initWithFrame: bounds];
        let _: () = msg_send![v, setIdentifier: &*id];
        let _: () = msg_send![v, setMaterial: POPOVER];
        let _: () = msg_send![v, setBlendingMode: 0isize];
        let _: () = msg_send![v, setState: 1isize];
        let _: () = msg_send![v, setAutoresizingMask: FILL];
        // Под страницей окна.
        let _: () = msg_send![content, addSubview: v, positioned: -1isize, relativeTo: std::ptr::null_mut::<AnyObject>()];
        let _: () = msg_send![v, release];
        v
    }

    /// Стрелка NSPopover 28 × 10 точек со скруглённым кончиком и плавным переходом в тело — в точках
    /// от левого края стрелки и от её кончика вниз (та же форма — `.popover--window::before` в editor.css).
    const ARROW_HALF: f64 = 14.0;
    const ARROW_SHAPE: [[(f64, f64); 3]; 6] = [
        [(2.0, 10.0), (2.7, 9.1), (3.4, 8.4)],
        [(3.4, 8.4), (10.7, 1.6), (10.7, 1.6)],
        [(11.6, 0.7), (12.7, 0.4), (14.0, 0.4)],
        [(15.3, 0.4), (16.4, 0.7), (17.3, 1.6)],
        [(17.3, 1.6), (24.6, 8.4), (24.6, 8.4)],
        [(25.3, 9.1), (26.0, 10.0), (28.0, 10.0)],
    ];

    /// Стрелка у `arrow_x` окна высотой `h`: сверху (`up`) или снизу; координаты AppKit, начало внизу.
    unsafe fn arrow_path(arrow_x: f64, h: f64, up: bool) -> *mut AnyObject {
        let at = |(x, y): (f64, f64)| NSPoint::new(arrow_x - ARROW_HALF + x, if up { h - y } else { y });
        let p: *mut AnyObject = msg_send![class!(NSBezierPath), bezierPath];
        let _: () = msg_send![p, moveToPoint: at((0.0, 10.0))];
        for [c1, c2, end] in ARROW_SHAPE {
            let _: () = msg_send![p, curveToPoint: at(end), controlPoint1: at(c1), controlPoint2: at(c2)];
        }
        let _: () = msg_send![p, closePath];
        p
    }

    /// Форма окна: скруглённое тело и стрелка у `arrow_x` (сверху при `arrow_top` > 0, снизу при < 0), как у NSPopover.
    pub unsafe fn shape(ns_window: *mut c_void, arrow_x: f64, arrow_top: f64, radius: f64) {
        let window = ns_window as *mut AnyObject;
        let content: *mut AnyObject = msg_send![window, contentView];
        if content.is_null() {
            return;
        }
        let view = material(content);
        let bounds: NSRect = msg_send![content, bounds];
        let _: () = msg_send![view, setFrame: bounds];
        let (w, h) = (bounds.size.width, bounds.size.height);
        // У NSImage нулевого размера lockFocus бросает исключение.
        if w < 1.0 || h < 1.0 {
            return;
        }
        let size = NSSize::new(w, h);
        let alloc: *mut AnyObject = msg_send![class!(NSImage), alloc];
        let image: *mut AnyObject = msg_send![alloc, initWithSize: size];
        let _: () = msg_send![image, lockFocus];
        // Рисуем в координатах AppKit: начало внизу слева.
        let arrow = arrow_top.abs();
        let body_y = if arrow_top < 0.0 { arrow } else { 0.0 };
        let body = NSRect::new(NSPoint::new(0.0, body_y), NSSize::new(w, (h - arrow).max(0.0)));
        let path: *mut AnyObject = msg_send![class!(NSBezierPath), bezierPathWithRoundedRect: body, xRadius: radius, yRadius: radius];
        if arrow > 0.0 {
            let _: () = msg_send![path, appendBezierPath: arrow_path(arrow_x, h, arrow_top > 0.0)];
        }
        let black: *mut AnyObject = msg_send![class!(NSColor), blackColor];
        let _: () = msg_send![black, setFill];
        let _: () = msg_send![path, fill];
        let _: () = msg_send![image, unlockFocus];
        let _: () = msg_send![view, setMaskImage: image];
        let _: () = msg_send![image, release];
        let _: () = msg_send![window, invalidateShadow];
    }
}
