//! Вид пунктов меню, который Tauri задать не умеет, — как у Keynote: значки SF Symbols,
//! ярлыки на «{», «|», «}», «+» и подписи своим начертанием («Жирный» жирным).
//! Пункт ищется по пути подписей в строке меню; ярлык, заданный здесь, срабатывает
//! как обычный: действие пункта то же самое.
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;

const CMD: usize = 1 << 20;
const ALT: usize = 1 << 19;
const SHIFT: usize = 1 << 17;

#[derive(Clone, Copy)]
enum Face {
    Bold,
    Italic,
    Underline,
    Strike,
}

#[derive(Clone, Copy)]
enum Look {
    Icon(&'static str),
    Key(&'static str, usize),
    Face(Face),
    /// Цветной прямоугольник перед подписью (`0xRRGGBB` в Display P3, как на экране), как у «Авторского цвета» Keynote.
    Swatch(u32),
    /// Пункт виден вместо соседа сверху, пока нажата клавиша-модификатор (Option), как «Закрыть все» у Keynote.
    Alternate,
    /// Следующий за пунктом одноимённый пункт — его замена при нажатом Option («Новый…» ⌘N и «Новый…» ⌥⌘N).
    NextAlternate,
}
use Look::{Icon, Key, Swatch};

const FONT: &[&str] = &["Формат", "Шрифт"];
const SPELLING: &[&str] = &["Правка", "Правописание и грамматика"];
const TEXT: &[&str] = &["Формат", "Текст"];
const VIEW: &[&str] = &["Вид"];
const COMMENTS: &[&str] = &["Вид", "Комментарии"];
const ZOOM: &[&str] = &["Вид", "Изменение масштаба"];
const INSERT: &[&str] = &["Вставить"];
const AUTHOR_COLOR: &[&str] = &["Вид", "Комментарии", "Авторский цвет"];

/// (меню, пункт, вид). Меню — путь подписей от строки меню.
const LOOKS: &[(&[&str], &str, Look)] = &[
    (&["Формат"], "Шрифт", Icon("textformat")),
    (&["Формат"], "Текст", Icon("text.alignleft")),
    (FONT, "Показать шрифты", Icon("textformat")),
    (FONT, "Показать шрифты", Key("t", CMD)),
    (FONT, "Жирный", Look::Face(Face::Bold)),
    (FONT, "Курсив", Look::Face(Face::Italic)),
    (FONT, "Подчеркнутый", Look::Face(Face::Underline)),
    (FONT, "Зачеркнутый", Look::Face(Face::Strike)),
    (FONT, "Увеличить", Key("+", CMD)),
    (FONT, "Уменьшить", Key("-", CMD)),
    (TEXT, "Выровнять по левому краю", Icon("text.alignleft")),
    (TEXT, "Выровнять по левому краю", Key("{", CMD)),
    (TEXT, "Выровнять по центру", Icon("text.aligncenter")),
    (TEXT, "Выровнять по центру", Key("|", CMD)),
    (TEXT, "Выровнять по правому краю", Icon("text.alignright")),
    (TEXT, "Выровнять по правому краю", Key("}", CMD)),
    (TEXT, "Выровнять по ширине", Icon("text.justify")),
    (TEXT, "Выровнять по ширине", Key("|", CMD | ALT)),
    (TEXT, "Автовыровнять ячейки таблицы", Key("u", CMD | ALT)),
    (TEXT, "Увеличить отступ", Key("]", CMD)),
    (TEXT, "Уменьшить отступ", Key("[", CMD)),
    (&["Файл"], "Закрыть все", Look::Alternate),
    (&["Файл"], "Новый…", Look::NextAlternate),
    (&["Справка"], "Справка MyKeynote", Icon("lightbulb")),
    (SPELLING, "Показать правописание и грамматику", Key(":", CMD)),
    (SPELLING, "Проверить документ", Key(";", CMD)),
    (&["Правка", "Речь"], "Начать проговаривание", Key("s", CMD | ALT | SHIFT)),
    (VIEW, "Показать заметки докладчика", Key("p", CMD | SHIFT)),
    (VIEW, "Показать список объектов", Key("l", CMD | SHIFT)),
    (VIEW, "Показать линейки", Key("r", CMD)),
    (VIEW, "Показать цвета", Icon("paintpalette")),
    (COMMENTS, "Следующий комментарий", Key("k", CMD | ALT)),
    (COMMENTS, "Предыдущий комментарий", Key("k", CMD | ALT | SHIFT)),
    (ZOOM, "Увеличить масштаб", Key(">", CMD)),
    (ZOOM, "Уменьшить масштаб", Key("<", CMD)),
    (INSERT, "Импортировать с iPhone или iPad", Icon("ipad.and.iphone")),
    (INSERT, "Уравнение…", Key("e", CMD | ALT)),
    // Цвета квадратиков — как они видны на экране Keynote 14 (замер 04.12). Жёлтый и зелёный закрывало
    // системное окно: они рассчитаны из снимка меню Keynote с тем же осветлением, что у остальных восьми.
    (AUTHOR_COLOR, "Желтый", Swatch(0xd3c589)),
    (AUTHOR_COLOR, "Зеленый", Swatch(0x9dc787)),
    (AUTHOR_COLOR, "Синий", Swatch(0x5589c4)),
    (AUTHOR_COLOR, "Розовый", Swatch(0xd991d5)),
    (AUTHOR_COLOR, "Пурпурный", Swatch(0xaf92e9)),
    (AUTHOR_COLOR, "Бирюзовый", Swatch(0x86c8b6)),
    (AUTHOR_COLOR, "Оранжевый", Swatch(0xeea562)),
    (AUTHOR_COLOR, "Красный", Swatch(0xeb637a)),
    (AUTHOR_COLOR, "Коричневый", Swatch(0xb27e73)),
    (AUTHOR_COLOR, "Серо-голубой", Swatch(0x9caedc)),
];
/// Квадратик «Авторского цвета» у Keynote — 25×12 pt.
const SWATCH_SIZE: (f64, f64) = (25.0, 12.0);

/// Ярлыки, заданные здесь, для окна «Сочетания клавиш»: (меню верхнего уровня, пункт, значки).
pub fn keys() -> impl Iterator<Item = (&'static str, &'static str, String)> {
    LOOKS.iter().filter_map(|(menu, title, look)| match look {
        Key(key, mods) => {
            let mut s = String::new();
            if mods & ALT != 0 {
                s.push('⌥');
            }
            if mods & SHIFT != 0 {
                s.push('⇧');
            }
            if mods & CMD != 0 {
                s.push('⌘');
            }
            s.push_str(&key.to_uppercase());
            Some((menu[0], *title, s))
        }
        _ => None,
    })
}

/// Применить вид ко всем пунктам [`LOOKS`]. Только на главном потоке, после установки меню.
pub fn apply() {
    // SAFETY: вызывается на главном потоке (run_on_main_thread), объекты AppKit живут в строке меню.
    unsafe {
        for (menu, title, look) in LOOKS {
            if let Some(item) = find(menu, title).as_ref() {
                decorate(item, title, *look);
            }
        }
        for (menu, title, action) in crate::menu::native_items() {
            if let Some(item) = find(&menu, title).as_ref() {
                set_native(item, action);
            }
        }
        // Continuity Camera macOS для пункта «Вставить › Импортировать с iPhone или iPad».
        if let Some(item) = find(INSERT, "Импортировать с iPhone или iPad").as_ref() {
            crate::windows::media_library::enable_continuity_menu_item(item);
        }
    }
    // Пока окно не сказало, что у выбранного есть ссылка, — «Добавить ссылку».
    show_link_edit(false);
}

/// Пункты «Открыть недавние», как у Keynote: значок файла слева, у одноимённых —
/// «План.mykey — [значок папки] Работа». Пункты идут первыми, по порядку `entries`.
/// Только на главном потоке.
pub fn set_recent_looks(menu: &[&str], entries: &[mk_agent::recent::RecentEntry]) {
    // SAFETY: главный поток (run_on_main_thread), пункты живут в строке меню.
    let Some((last, path)) = menu.split_last() else { return };
    unsafe {
        let item = find(path, last);
        let Some(item) = item.as_ref() else { return };
        let submenu: *mut AnyObject = msg_send![item, submenu];
        let Some(submenu) = submenu.as_ref() else { return };
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        let Some(workspace) = workspace.as_ref() else { return };
        let icon = |p: &str, side: f64| -> *mut AnyObject {
            // iconForFile отдаёт общий значок: размер меняем у своей копии.
            let shared: *mut AnyObject = msg_send![workspace, iconForFile: &*NSString::from_str(p)];
            let Some(shared) = shared.as_ref() else { return std::ptr::null_mut() };
            let icon: *mut AnyObject = msg_send![shared, copy];
            if let Some(icon) = icon.as_ref() {
                let _: () = msg_send![icon, setSize: objc2_foundation::NSSize::new(side, side)];
                let _: *mut AnyObject = msg_send![icon, autorelease];
            }
            icon
        };
        let items: isize = msg_send![submenu, numberOfItems];
        for (i, e) in entries.iter().enumerate().take(rows_with_items(entries.len(), items)) {
            let entry: *mut AnyObject = msg_send![submenu, itemAtIndex: i as isize];
            let Some(entry) = entry.as_ref() else { continue };
            if let Some(file_icon) = icon(&e.path, 16.0).as_ref() {
                let _: () = msg_send![entry, setImage: file_icon];
            }
            let (Some(folder), Some(dir)) = (&e.folder, std::path::Path::new(&e.path).parent().and_then(|d| d.to_str())) else { continue };
            let Some(folder_icon) = icon(dir, 14.0).as_ref() else { continue };
            let font: *mut AnyObject = msg_send![class!(NSFont), menuFontOfSize: 0.0f64];
            let attachment: *mut AnyObject = msg_send![class!(NSTextAttachment), new];
            let Some(attachment) = attachment.as_ref() else { continue };
            let _: () = msg_send![attachment, setImage: folder_icon];
            let bounds = objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(0.0, -2.0), objc2_foundation::NSSize::new(14.0, 14.0));
            let _: () = msg_send![attachment, setBounds: bounds];
            let text: *mut AnyObject = msg_send![class!(NSMutableAttributedString), alloc];
            let text: *mut AnyObject = msg_send![text, initWithString: &*NSString::from_str(&format!("{} — ", e.name))];
            let pictured: *mut AnyObject = msg_send![class!(NSAttributedString), attributedStringWithAttachment: attachment];
            let tail: *mut AnyObject = msg_send![class!(NSAttributedString), alloc];
            let tail: *mut AnyObject = msg_send![tail, initWithString: &*NSString::from_str(&format!(" {folder}"))];
            let (Some(text), Some(pictured), Some(tail)) = (text.as_ref(), pictured.as_ref(), tail.as_ref()) else { continue };
            let _: () = msg_send![text, appendAttributedString: pictured];
            let _: () = msg_send![text, appendAttributedString: tail];
            if let Some(font) = font.as_ref() {
                let len: usize = msg_send![text, length];
                let key = NSString::from_str("NSFont");
                let _: () = msg_send![text, addAttribute: &*key, value: font, range: objc2_foundation::NSRange::new(0, len)];
            }
            let _: () = msg_send![entry, setAttributedTitle: text];
            let _: () = msg_send![text, release];
            let _: () = msg_send![tail, release];
            let _: () = msg_send![attachment, release];
        }
    }
}

/// Сколько недавних можно оформить: не больше, чем пунктов в подменю
/// (за пределами `itemAtIndex:` бросает NSRangeException).
fn rows_with_items(entries: usize, items: isize) -> usize {
    entries.min(items.max(0) as usize)
}

/// Послать действие первому, кто его умеет (поле ввода окна в фокусе). Только на главном потоке.
pub fn send_action(action: &str) {
    let Ok(name) = std::ffi::CString::new(action) else { return };
    let sel = objc2::runtime::Sel::register(&name);
    // SAFETY: главный поток (run_on_main_thread); NSApp живёт всё время работы приложения.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        if let Some(app) = app.as_ref() {
            let _: bool = msg_send![app, sendAction: sel, to: std::ptr::null::<AnyObject>(), from: std::ptr::null::<AnyObject>()];
        }
    }
}

/// Разрешить системные вкладки окон (NSWindow.allowsAutomaticWindowTabbing) и кнопку «+»
/// на панели вкладок, как у Keynote: она есть, когда окно отвечает на `newWindowForTab:`.
/// `new_tab` — что делает «+» (новая презентация). Только на главном потоке.
pub fn allow_window_tabs(new_tab: impl Fn() + Send + Sync + 'static) {
    let _ = NEW_TAB.set(Box::new(new_tab));
    // SAFETY: главный поток; классы окон живут всё время работы приложения. class_addMethod
    // не заменяет уже добавленный метод, поэтому повторный вызов безвреден.
    unsafe {
        let _: () = msg_send![class!(NSWindow), setAllowsAutomaticWindowTabbing: true];
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let Some(app) = app.as_ref() else { return };
        let windows: *mut AnyObject = msg_send![app, windows];
        let Some(windows) = windows.as_ref() else { return };
        let count: usize = msg_send![windows, count];
        for i in 0..count {
            let w: *mut AnyObject = msg_send![windows, objectAtIndex: i];
            let Some(w) = w.as_ref() else { continue };
            let cls = objc2::ffi::object_getClass(w as *const AnyObject) as *mut objc2::runtime::AnyClass;
            let imp: objc2::runtime::Imp = std::mem::transmute(new_window_for_tab as extern "C-unwind" fn(*mut AnyObject, objc2::runtime::Sel, *mut AnyObject));
            objc2::ffi::class_addMethod(cls, objc2::sel!(newWindowForTab:), imp, c"v@:@".as_ptr());
        }
    }
}

static NEW_TAB: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();

extern "C-unwind" fn new_window_for_tab(_this: *mut AnyObject, _cmd: objc2::runtime::Sel, _sender: *mut AnyObject) {
    if let Some(f) = NEW_TAB.get() {
        let _ = crate::appkit_guard::catch("вкладки: «+»", f);
    }
}

/// Свой пункт в меню значка Dock (`applicationDockMenu:` у делегата приложения), как
/// «Новый…» у Keynote. Недавние файлы macOS ставит в это меню сама.
/// Только на главном потоке. Вернёт `false`, если делегата приложения ещё нет — тогда
/// пункт не поставлен и звать надо позже; `true` — пункт стоит (или уже стоял).
pub fn set_dock_menu(title: &str, action: impl Fn() + Send + Sync + 'static) -> bool {
    if DOCK_ACTION.get().is_some() {
        return true;
    }
    // SAFETY: главный поток; делегат приложения и меню живут всё время работы (меню
    // удерживается навсегда). class_addMethod не заменяет уже добавленный метод.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let Some(app) = app.as_ref() else { return false };
        let delegate: *mut AnyObject = msg_send![app, delegate];
        let Some(delegate) = delegate.as_ref() else { return false };
        let cls = objc2::ffi::object_getClass(delegate as *const AnyObject) as *mut objc2::runtime::AnyClass;
        let dock_menu: objc2::runtime::Imp = std::mem::transmute(application_dock_menu as extern "C-unwind" fn(*mut AnyObject, objc2::runtime::Sel, *mut AnyObject) -> *mut AnyObject);
        objc2::ffi::class_addMethod(cls, objc2::sel!(applicationDockMenu:), dock_menu, c"@@:@".as_ptr());
        let pressed: objc2::runtime::Imp = std::mem::transmute(dock_item_pressed as extern "C-unwind" fn(*mut AnyObject, objc2::runtime::Sel, *mut AnyObject));
        objc2::ffi::class_addMethod(cls, objc2::sel!(mkDockMenuItem:), pressed, c"v@:@".as_ptr());
        let menu: *mut AnyObject = msg_send![class!(NSMenu), alloc];
        let menu: *mut AnyObject = msg_send![menu, initWithTitle: &*NSString::from_str("")];
        let item: *mut AnyObject = msg_send![class!(NSMenuItem), alloc];
        let item: *mut AnyObject = msg_send![item, initWithTitle: &*NSString::from_str(title), action: objc2::sel!(mkDockMenuItem:), keyEquivalent: &*NSString::from_str("")];
        let (Some(menu), Some(item)) = (menu.as_ref(), item.as_ref()) else { return false };
        let _: () = msg_send![item, setTarget: delegate];
        let _: () = msg_send![menu, addItem: item];
        let _: () = msg_send![item, release];
        DOCK_MENU.store(menu as *const AnyObject as *mut AnyObject, std::sync::atomic::Ordering::SeqCst);
    }
    let _ = DOCK_ACTION.set(Box::new(action));
    true
}

static DOCK_ACTION: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();
static DOCK_MENU: std::sync::atomic::AtomicPtr<AnyObject> = std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());

extern "C-unwind" fn application_dock_menu(_this: *mut AnyObject, _cmd: objc2::runtime::Sel, _app: *mut AnyObject) -> *mut AnyObject {
    DOCK_MENU.load(std::sync::atomic::Ordering::SeqCst)
}

extern "C-unwind" fn dock_item_pressed(_this: *mut AnyObject, _cmd: objc2::runtime::Sel, _sender: *mut AnyObject) {
    if let Some(f) = DOCK_ACTION.get() {
        let _ = crate::appkit_guard::catch("меню Dock: пункт", f);
    }
}

/// Позвать `opened`, когда открывают меню строки меню с заголовком `title` (`menuWillOpen:`
/// у делегата меню muda). Только на главном потоке; `opened` не должен трогать диск.
pub fn on_menu_open(title: &str, opened: impl Fn() + Send + Sync + 'static) {
    MENU_OPENED.lock().push((title.to_string(), Box::new(opened)));
    // SAFETY: главный поток; класс делегата muda живёт всё время работы приложения,
    // class_addMethod не заменяет уже добавленный метод.
    unsafe {
        let Some(cls) = objc2::runtime::AnyClass::get(c"MudaMenuDelegate") else { return };
        let imp: objc2::runtime::Imp = std::mem::transmute(menu_will_open as extern "C-unwind" fn(*mut AnyObject, objc2::runtime::Sel, *mut AnyObject));
        objc2::ffi::class_addMethod(cls as *const _ as *mut objc2::runtime::AnyClass, objc2::sel!(menuWillOpen:), imp, c"v@:@".as_ptr());
    }
}

type MenuOpened = Vec<(String, Box<dyn Fn() + Send + Sync>)>;
static MENU_OPENED: parking_lot::Mutex<MenuOpened> = parking_lot::Mutex::new(Vec::new());

extern "C-unwind" fn menu_will_open(_this: *mut AnyObject, _cmd: objc2::runtime::Sel, menu: *mut AnyObject) {
    let _ = crate::appkit_guard::catch("меню: открывается", || menu_opened(menu));
}

fn menu_opened(menu: *mut AnyObject) {
    // SAFETY: AppKit зовёт с живым меню на главном потоке.
    let title = unsafe {
        let Some(menu) = menu.as_ref() else { return };
        let title: *mut NSString = msg_send![menu, title];
        match title.as_ref() {
            Some(t) => t.to_string(),
            None => return,
        }
    };
    for (t, f) in MENU_OPENED.lock().iter() {
        if *t == title {
            f();
        }
    }
}

/// Пункты вкладок «Вида» по окну в фокусе, как у Keynote. Только на главном потоке.
/// macOS при включённых вкладках вставляет в «Вид» свои копии (у них «Показать все вкладки»
/// серая, у Keynote — нет): их убираем, наши остаются. Подпись — «Показать/Скрыть панель вкладок».
pub fn sync_tab_items() {
    use crate::menu::{TAB_BAR_HIDE, TAB_BAR_SHOW};
    // SAFETY: главный поток; окно и строка меню живут, пока работает приложение.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let Some(app) = app.as_ref() else { return };
        let bar: *mut AnyObject = msg_send![app, mainMenu];
        let view = child(bar, "Вид");
        let Some(view) = view.as_ref() else { return };
        let submenu: *mut AnyObject = msg_send![view, submenu];
        let Some(menu) = submenu.as_ref() else { return };
        remove_system_tab_items(menu);
        let mut item = child(submenu, TAB_BAR_SHOW);
        if item.is_null() {
            item = child(submenu, TAB_BAR_HIDE);
        }
        let Some(item) = item.as_ref() else { return };
        let window: *mut AnyObject = msg_send![app, keyWindow];
        let mut visible = false;
        if let Some(window) = window.as_ref() {
            let group: *mut AnyObject = msg_send![window, tabGroup];
            if let Some(group) = group.as_ref() {
                visible = msg_send![group, isTabBarVisible];
            }
        }
        let title = if visible { TAB_BAR_HIDE } else { TAB_BAR_SHOW };
        let _: () = msg_send![item, setTitle: &*NSString::from_str(title)];
    }
}

/// Убрать пункты вкладок, которые вставила macOS (действия toggleTabBar: и toggleTabOverview:),
/// и разделитель, оставшийся после них первым.
unsafe fn remove_system_tab_items(menu: &AnyObject) {
    let tab_actions = [objc2::sel!(toggleTabBar:), objc2::sel!(toggleTabOverview:)];
    let count: isize = msg_send![menu, numberOfItems];
    let mut removed = false;
    for index in (0..count).rev() {
        let item: *mut AnyObject = msg_send![menu, itemAtIndex: index];
        let Some(item) = item.as_ref() else { continue };
        let action: Option<objc2::runtime::Sel> = msg_send![item, action];
        if action.is_some_and(|a| tab_actions.contains(&a)) {
            let _: () = msg_send![menu, removeItemAtIndex: index];
            removed = true;
        }
    }
    if removed {
        let first: *mut AnyObject = msg_send![menu, itemAtIndex: 0isize];
        if let Some(first) = first.as_ref() {
            let separator: bool = msg_send![first, isSeparatorItem];
            if separator {
                let _: () = msg_send![menu, removeItemAtIndex: 0isize];
            }
        }
    }
}

/// Пункт шлёт действие системы первому, кто его умеет (поле ввода в фокусе), как у Keynote.
/// Подменю таких пунктов само ставит им галочку и серость: спрашивает поле ввода.
unsafe fn set_native(item: &AnyObject, action: &str) {
    let menu: *mut AnyObject = msg_send![item, menu];
    if let Some(menu) = menu.as_ref() {
        let _: () = msg_send![menu, setAutoenablesItems: true];
    }
    let _: () = msg_send![item, setTarget: std::ptr::null::<AnyObject>()];
    if action.is_empty() {
        // Пустое действие: такого у нас нет — пункт серый.
        let _: () = msg_send![item, setAction: None::<objc2::runtime::Sel>];
    } else {
        let sel = objc2::runtime::Sel::register(&std::ffi::CString::new(action).expect("действие без нулей"));
        let _: () = msg_send![item, setAction: Some(sel)];
    }
}

unsafe fn find(menu: &[&str], title: &str) -> *mut AnyObject {
    let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
    let Some(app) = app.as_ref() else { return std::ptr::null_mut() };
    let mut current: *mut AnyObject = msg_send![app, mainMenu];
    for name in menu {
        let item = child(current, name);
        let Some(item) = item.as_ref() else { return std::ptr::null_mut() };
        current = msg_send![item, submenu];
    }
    child(current, title)
}

/// «Формат»: у объекта со ссылкой виден «Редактировать ссылку», иначе подменю «Добавить ссылку».
/// Спрятанный пункт и его ярлык (Cmd‑K у обоих) не срабатывают. Только на главном потоке.
pub fn show_link_edit(edit: bool) {
    // SAFETY: главный поток (run_on_main_thread), пункты живут в строке меню.
    unsafe {
        for (title, hidden) in [("Добавить ссылку", edit), ("Редактировать ссылку", !edit)] {
            if let Some(item) = find(&["Формат"], title).as_ref() {
                let _: () = msg_send![item, setHidden: hidden];
            }
        }
    }
}

/// Пункт меню `menu` с подписью `title` (или null).
unsafe fn child(menu: *mut AnyObject, title: &str) -> *mut AnyObject {
    let Some(menu) = menu.as_ref() else { return std::ptr::null_mut() };
    msg_send![menu, itemWithTitle: &*NSString::from_str(title)]
}

/// Значок пункта (null — пункт как был).
unsafe fn set_image(item: &AnyObject, image: *mut AnyObject) {
    if image.is_null() {
        return;
    }
    let _: () = msg_send![item, setImage: image];
    // С macOS 27 меню само прячет значки пунктов; Keynote их показывает —
    // просим показать (NSMenuItemImageVisibilityVisible = 1). На старых macOS свойства нет.
    let visibility = objc2::sel!(setPreferredImageVisibility:);
    let can: bool = msg_send![item, respondsToSelector: visibility];
    if can {
        let _: () = msg_send![item, setPreferredImageVisibility: 1isize];
    }
}

unsafe fn decorate(item: &AnyObject, title: &str, look: Look) {
    match look {
        Icon(symbol) => {
            let image: *mut AnyObject = msg_send![class!(NSImage), imageWithSystemSymbolName: &*NSString::from_str(symbol), accessibilityDescription: std::ptr::null::<AnyObject>()];
            set_image(item, image);
        }
        Swatch(rgb) => {
            let size = objc2_foundation::NSSize::new(SWATCH_SIZE.0, SWATCH_SIZE.1);
            let image: *mut AnyObject = msg_send![class!(NSImage), alloc];
            let image: *mut AnyObject = msg_send![image, initWithSize: size];
            let Some(image) = image.as_ref() else { return };
            let [r, g, b] = [(rgb >> 16) & 0xff, (rgb >> 8) & 0xff, rgb & 0xff].map(|c| c as f64 / 255.0);
            let color: *mut AnyObject = msg_send![class!(NSColor), colorWithDisplayP3Red: r, green: g, blue: b, alpha: 1.0f64];
            let _: () = msg_send![image, lockFocus];
            if let Some(color) = color.as_ref() {
                let _: () = msg_send![color, setFill];
                let rect = objc2_foundation::NSRect::new(objc2_foundation::NSPoint::new(0.0, 0.0), size);
                let _: () = msg_send![class!(NSBezierPath), fillRect: rect];
            }
            let _: () = msg_send![image, unlockFocus];
            set_image(item, image as *const AnyObject as *mut AnyObject);
            // Картинку держит пункт меню; своя ссылка от alloc/init не нужна — при перестройке меню квадратики не копятся.
            let _: () = msg_send![image, release];
        }
        Key(key, mods) => {
            let _: () = msg_send![item, setKeyEquivalent: &*NSString::from_str(key)];
            let _: () = msg_send![item, setKeyEquivalentModifierMask: mods];
        }
        // Работает, только пока у пункта та же клавиша, что у соседа сверху: «Закрыть» ⌘W и «Закрыть все» ⌥⌘W.
        Look::Alternate => {
            let _: () = msg_send![item, setAlternate: true];
        }
        Look::NextAlternate => {
            let menu: *mut AnyObject = msg_send![item, menu];
            let Some(menu) = menu.as_ref() else { return };
            let at: isize = msg_send![menu, indexOfItem: item];
            let count: isize = msg_send![menu, numberOfItems];
            if at >= 0 && at + 1 < count {
                let next: *mut AnyObject = msg_send![menu, itemAtIndex: at + 1];
                if let Some(next) = next.as_ref() {
                    let _: () = msg_send![next, setAlternate: true];
                }
            }
        }
        Look::Face(face) => {
            let mut font: *mut AnyObject = msg_send![class!(NSFont), menuFontOfSize: 0.0f64];
            let attrs: *mut AnyObject = msg_send![class!(NSMutableDictionary), dictionary];
            let Some(attrs) = attrs.as_ref() else { return };
            let one: *mut AnyObject = msg_send![class!(NSNumber), numberWithInteger: 1isize];
            match face {
                // NSBoldFontMask = 2, NSItalicFontMask = 1.
                Face::Bold | Face::Italic => {
                    let fm: *mut AnyObject = msg_send![class!(NSFontManager), sharedFontManager];
                    let mask: usize = if matches!(face, Face::Bold) { 2 } else { 1 };
                    font = msg_send![fm, convertFont: font, toHaveTrait: mask];
                }
                Face::Underline => {
                    let _: () = msg_send![attrs, setObject: one, forKey: &*NSString::from_str("NSUnderline")];
                }
                Face::Strike => {
                    let _: () = msg_send![attrs, setObject: one, forKey: &*NSString::from_str("NSStrikethrough")];
                }
            }
            // nil в словарь — NSInvalidArgumentException: без шрифта остаётся системный.
            if !font.is_null() {
                let _: () = msg_send![attrs, setObject: font, forKey: &*NSString::from_str("NSFont")];
            }
            let text: *mut AnyObject = msg_send![class!(NSAttributedString), alloc];
            // +1 от alloc/init: одна строка на пункт на всё время работы приложения.
            let text: *mut AnyObject = msg_send![text, initWithString: &*NSString::from_str(title), attributes: attrs];
            let _: () = msg_send![item, setAttributedTitle: text];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_rows_stay_within_menu_items() {
        assert_eq!(rows_with_items(5, 3), 3);
        assert_eq!(rows_with_items(2, 3), 2);
        assert_eq!(rows_with_items(4, 0), 0);
        assert_eq!(rows_with_items(4, -1), 0);
    }

    /// Каждый путь вида ведёт к пункту, который есть в дереве меню (`menu.rs`).
    #[test]
    fn вид_только_у_существующих_пунктов() {
        assert!(!crate::menu::native_items().is_empty());
        let src = include_str!("menu.rs");
        for (menu, title, _) in LOOKS {
            for name in menu.iter().chain(std::iter::once(title)) {
                assert!(src.contains(&format!("\"{name}\"")), "нет пункта «{name}» в menu.rs");
            }
        }
    }
}
