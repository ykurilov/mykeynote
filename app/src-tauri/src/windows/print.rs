//! «Напечатать…» (⌘P), как у Keynote: системное окно печати листом на окне документа,
//! по странице на слайд, и свой раздел «MyKeynote» с галочками — как раздел «Keynote».
//! Галочка поменялась — PDF строится заново, предпросмотр обновляется.
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use mk_interop::{ImageQuality, PdfOptions, PrintSheet};
use mk_model::{Size, SlideId};
use mk_render::BuildStage;

/// Галочки раздела «MyKeynote». Как у Keynote, держатся до выхода из программы.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrintChoices {
    /// «Включить заметки докладчика».
    pub notes: bool,
    /// «Включить пропущенные слайды».
    pub skipped: bool,
    /// «Напечатать каждую стадию анимации».
    pub stages: bool,
    /// «Напечатать фон слайда».
    pub background: bool,
    /// «Напечатать изображения чернового качества».
    pub draft: bool,
    /// «Использовать поля страницы».
    pub margins: bool,
    /// «Включить номера слайдов».
    pub numbers: bool,
    /// «Включить комментарии».
    pub comments: bool,
    /// «Включить имя и дату».
    pub name_date: bool,
    /// «Страницы: Выбранное в приложении»: только слайды, выбранные в навигаторе.
    /// Не галочка раздела и не запоминается: каждая печать начинается со «Все».
    pub selection: bool,
}

const FIRST_CHOICES: PrintChoices =
    PrintChoices { notes: false, skipped: false, stages: false, background: true, draft: false, margins: false, numbers: false, comments: false, name_date: false, selection: false };

/// Лист печати: бумага, повёрнутая по слайду, и подпись «Имя - 30 ноября 2026 г.».
#[derive(Clone, Debug, PartialEq)]
pub struct Paper {
    pub size: Size,
    pub name_date: String,
}

impl Default for PrintChoices {
    fn default() -> Self {
        FIRST_CHOICES
    }
}

/// Галочка раздела; число — тег её кнопки.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintOption {
    Notes = 1,
    Skipped = 2,
    Stages = 3,
    Background = 4,
    Draft = 5,
    Margins = 6,
    Numbers = 7,
    Comments = 8,
    NameDate = 9,
}

impl PrintOption {
    pub const ALL: [Self; 9] = [Self::Notes, Self::Skipped, Self::Stages, Self::Background, Self::Draft, Self::Margins, Self::Numbers, Self::Comments, Self::NameDate];

    pub fn from_tag(tag: isize) -> Option<Self> {
        Self::ALL.into_iter().find(|o| *o as isize == tag)
    }
}

impl PrintChoices {
    pub fn get(self, option: PrintOption) -> bool {
        match option {
            PrintOption::Notes => self.notes,
            PrintOption::Skipped => self.skipped,
            PrintOption::Stages => self.stages,
            PrintOption::Background => self.background,
            PrintOption::Draft => self.draft,
            PrintOption::Margins => self.margins,
            PrintOption::Numbers => self.numbers,
            PrintOption::Comments => self.comments,
            PrintOption::NameDate => self.name_date,
        }
    }

    pub fn set(&mut self, option: PrintOption, on: bool) {
        let field = match option {
            PrintOption::Notes => &mut self.notes,
            PrintOption::Skipped => &mut self.skipped,
            PrintOption::Stages => &mut self.stages,
            PrintOption::Background => &mut self.background,
            PrintOption::Draft => &mut self.draft,
            PrintOption::Margins => &mut self.margins,
            PrintOption::Numbers => &mut self.numbers,
            PrintOption::Comments => &mut self.comments,
            PrintOption::NameDate => &mut self.name_date,
        };
        *field = on;
    }

    /// Параметры PDF для печати. Без «чернового качества» картинки как есть, как у Keynote.
    /// Поля, номера и подпись делают страницу листом `paper`. «Выбранное» — только слайды
    /// `selected`, пропущенные среди них тоже, с прежними номерами, как у Keynote.
    pub fn pdf_options(self, stages: &HashMap<SlideId, Vec<BuildStage>>, paper: &Paper, selected: &HashSet<SlideId>) -> PdfOptions {
        PdfOptions {
            with_notes: self.notes,
            include_skipped: self.skipped,
            quality: if self.draft { ImageQuality::Good } else { ImageQuality::Best },
            build_stages: if self.stages { stages.clone() } else { HashMap::new() },
            tagged: false,
            without_background: !self.background,
            comments: self.comments,
            sheet: Some(PrintSheet { paper: paper.size, margins: self.margins, slide_numbers: self.numbers, name_date: self.name_date.then(|| paper.name_date.clone()) }),
            only_slides: (self.selection && !selected.is_empty()).then(|| selected.clone()),
        }
    }

    /// Строка раздела в сводке окна печати.
    pub fn summary(self) -> String {
        let mut on: Vec<&str> = Vec::new();
        on.push(if self.background { "Фон слайда" } else { "Без фона слайда" });
        if self.margins {
            on.push("Поля страницы");
        }
        if self.notes {
            on.push("Заметки докладчика");
        }
        if self.numbers {
            on.push("Номера слайдов");
        }
        if self.comments {
            on.push("Комментарии");
        }
        if self.name_date {
            on.push("Имя и дата");
        }
        if self.stages {
            on.push("Стадии анимации");
        }
        if self.skipped {
            on.push("Пропущенные слайды");
        }
        if self.draft {
            on.push("Черновое качество");
        }
        on.join(" • ")
    }
}

/// Пересборка предпросмотра по галочкам: одна сборка за раз, щелчки во время
/// сборки схлопываются, устаревший итог отбрасывается по номеру запроса.
#[derive(Debug)]
pub struct Rebuilds {
    /// Галочки страниц в предпросмотре.
    shown: PrintChoices,
    /// Галочки последнего щелчка.
    wanted: PrintChoices,
    /// Номер последнего запроса.
    request: u64,
    building: bool,
}

/// Что делать, когда сборка закончилась.
#[derive(Debug, PartialEq, Eq)]
pub enum Built {
    /// Показать новые страницы, затем сказать `shown`, получилось ли.
    Show,
    /// Итог устарел: собрать заново по этим галочкам.
    Rebuild(u64, PrintChoices),
    /// Сборка не удалась: вернуть галочки к показанным.
    Revert(PrintChoices),
}

impl Rebuilds {
    pub fn new(shown: PrintChoices) -> Self {
        Self { shown, wanted: shown, request: 0, building: false }
    }

    /// Галочки нынешнего запроса.
    pub fn wanted(&self) -> PrintChoices {
        self.wanted
    }

    /// Галочка изменилась. `Some` — начать сборку с этим номером.
    pub fn toggled(&mut self, wanted: PrintChoices) -> Option<(u64, PrintChoices)> {
        self.wanted = wanted;
        self.request += 1;
        if self.building {
            return None;
        }
        self.building = true;
        Some((self.request, wanted))
    }

    /// Сборка номера `request` закончилась (`ok` — страницы есть).
    pub fn finished(&mut self, request: u64, ok: bool) -> Built {
        if request != self.request {
            return Built::Rebuild(self.request, self.wanted);
        }
        self.building = false;
        if ok {
            Built::Show
        } else {
            self.wanted = self.shown;
            Built::Revert(self.shown)
        }
    }

    /// Новые страницы после `Built::Show` легли в предпросмотр (`ok`) или нет —
    /// тогда галочки возвращаются к прежним страницам.
    pub fn shown(&mut self, ok: bool) -> Built {
        if ok {
            self.shown = self.wanted;
            Built::Show
        } else {
            self.wanted = self.shown;
            Built::Revert(self.shown)
        }
    }
}

static LAST: Mutex<PrintChoices> = Mutex::new(FIRST_CHOICES);

/// Галочки прошлой печати; страницы — снова «Все».
pub fn last_choices() -> PrintChoices {
    PrintChoices { selection: false, ..*LAST.lock().unwrap_or_else(|e| e.into_inner()) }
}

fn remember(choices: PrintChoices) {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = choices;
}

#[cfg(target_os = "macos")]
pub mod panel {
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, OnceLock};

    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, AnyProtocol, Bool, ClassBuilder, Sel};
    use objc2::{class, msg_send, sel};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

    use super::{remember, Built, PrintChoices, PrintOption, Rebuilds};
    use crate::appkit_guard::catch;

    #[link(name = "PDFKit", kind = "framework")]
    extern "C" {}

    #[link(name = "AppKit", kind = "framework")]
    extern "C" {
        static NSPrintPanelAccessorySummaryItemNameKey: *const AnyObject;
        static NSPrintPanelAccessorySummaryItemDescriptionKey: *const AnyObject;
    }

    /// kPDFPrintPageScaleToFit: страница слайда вписывается в лист бумаги.
    const SCALE_TO_FIT: isize = 1;
    /// NSPaperOrientationLandscape / Portrait.
    const LANDSCAPE: isize = 1;
    const PORTRAIT: isize = 0;
    /// NSPrintPanelShowsPageSetupAccessory | ShowsPreview: свёрнутый раздел
    /// «Атрибуты страницы» (бумага, ориентация, масштаб), как у Keynote.
    const PAGE_ATTRIBUTES: usize = (1 << 8) | (1 << 17);
    /// NSPrintPanelShowsPrintSelection: «Выбранное в приложении «MyKeynote»» в «Страницах».
    const PRINT_SELECTION: usize = 1 << 5;
    /// Как часто смотреть, не выбрана ли «Выбранное»: окно печати об этом не сообщает.
    const SELECTION_POLL: f64 = 0.25;
    /// Кегль подписей, как у раздела «Keynote» и строк самого окна печати.
    const FONT_SIZE: f64 = 13.0;

    /// PDF по галочкам раздела; строится вне главной нити.
    pub type Render = Arc<dyn Fn(PrintChoices) -> Result<Vec<u8>, String> + Send + Sync>;
    /// Отдать задачу главной нити.
    pub type ToMain = Arc<dyn Fn(Box<dyn FnOnce() + Send>) + Send + Sync>;

    /// Как печать связана с программой.
    pub struct Hooks {
        pub render: Render,
        pub to_main: ToMain,
        /// Сказать человеку, что щелчок по галочке не удался.
        pub tell_failure: Arc<dyn Fn() + Send + Sync>,
    }

    /// Нынешняя печать: страницы предпросмотра и как их построить заново.
    struct Job {
        id: u64,
        document: Retained<AnyObject>,
        controller: Retained<AnyObject>,
        rebuilds: Rebuilds,
        hooks: Hooks,
        /// PDF последних страниц: вставленные страницы рисуются из него, пока он жив.
        source: Option<Retained<AnyObject>>,
        /// Настройки печати операции: в них окно отмечает «Выбранное».
        info: Option<Retained<AnyObject>>,
        /// Опрос «Выбранного»; держит раздел, пока его не остановят.
        timer: Option<Retained<AnyObject>>,
    }

    thread_local! {
        static JOB: RefCell<Option<Job>> = const { RefCell::new(None) };
    }

    static JOBS: AtomicU64 = AtomicU64::new(0);

    /// Только из главного потока; `window` — живой `NSWindow`. Лист — по форме слайда,
    /// слайд целиком посередине, как у Keynote.
    /// `selectable` — в навигаторе выбраны слайды: в «Страницах» есть «Выбранное».
    pub unsafe fn present(window: *mut c_void, pdf: &[u8], title: &str, landscape: bool, selectable: bool, choices: PrintChoices, hooks: Hooks) -> Result<(), &'static str> {
        let document = pdf_document(pdf).ok_or("PDFKit не открыл страницы")?;
        let shared: *mut AnyObject = msg_send![class!(NSPrintInfo), sharedPrintInfo];
        let copied: *mut AnyObject = msg_send![shared, copy];
        let Some(info) = Retained::from_raw(copied) else { return Err("нет настроек печати") };
        let _: () = msg_send![&*info, setOrientation: if landscape { LANDSCAPE } else { PORTRAIT }];
        let _: () = msg_send![&*info, setHorizontallyCentered: true];
        let _: () = msg_send![&*info, setVerticallyCentered: true];
        let operation: *mut AnyObject = msg_send![&*document, printOperationForPrintInfo: &*info, scalingMode: SCALE_TO_FIT, autoRotate: false];
        if operation.is_null() {
            return Err("нет операции печати");
        }
        let _: () = msg_send![operation, setJobTitle: &*NSString::from_str(title)];
        let panel: *mut AnyObject = msg_send![operation, printPanel];
        let mut delegate: *mut AnyObject = std::ptr::null_mut();
        let mut did_run: Option<Sel> = None;
        if !panel.is_null() {
            let options: usize = msg_send![panel, options];
            let _: () = msg_send![panel, setOptions: options | PAGE_ATTRIBUTES | if selectable { PRINT_SELECTION } else { 0 }];
            let controller = accessory(choices).ok_or("нет раздела MyKeynote")?;
            let _: () = msg_send![panel, addAccessoryController: &*controller];
            // Лист закрылся — печать забывается (printOperationDidRun:…).
            delegate = Retained::as_ptr(&controller) as *mut AnyObject;
            did_run = Some(sel!(printOperationDidRun:success:contextInfo:));
            let info: *mut AnyObject = msg_send![operation, printInfo];
            let timer = if selectable { Some(selection_timer(&controller)) } else { None };
            start_job(document.clone(), controller, choices, hooks);
            JOB.with_borrow_mut(|job| {
                if let Some(job) = job.as_mut() {
                    job.info = Retained::retain(info);
                    job.timer = timer.flatten();
                }
            });
        }
        let _: () = msg_send![operation, runOperationModalForWindow: window as *mut AnyObject, delegate: delegate, didRunSelector: did_run, contextInfo: std::ptr::null_mut::<c_void>()];
        Ok(())
    }

    /// Бумага общих настроек печати, пункты; нет или пустая — `None`. Только главный поток.
    pub unsafe fn paper_size() -> Option<(f64, f64)> {
        let shared: *mut AnyObject = msg_send![class!(NSPrintInfo), sharedPrintInfo];
        if shared.is_null() {
            return None;
        }
        let size: NSSize = msg_send![shared, paperSize];
        (size.width > 1.0 && size.height > 1.0).then_some((size.width, size.height))
    }

    fn start_job(document: Retained<AnyObject>, controller: Retained<AnyObject>, choices: PrintChoices, hooks: Hooks) {
        let id = JOBS.fetch_add(1, Ordering::Relaxed) + 1;
        let previous = JOB.with_borrow_mut(|job| job.replace(Job { id, document, controller, rebuilds: Rebuilds::new(choices), hooks, source: None, info: None, timer: None }));
        forget_later(previous);
    }

    /// Объекты AppKit прежней печати отпускаются после возврата в цикл событий:
    /// метод, который их отпускает, может быть методом самого раздела.
    fn forget_later(job: Option<Job>) {
        if let Some(job) = job {
            if let Some(timer) = job.timer {
                // SAFETY: NSTimer; таймеры живут на главной нити, как и печать.
                let _: () = unsafe { msg_send![&*timer, invalidate] };
            }
            if let Some(info) = job.info {
                let _ = Retained::autorelease_ptr(info);
            }
            let _ = Retained::autorelease_ptr(job.controller);
            let _ = Retained::autorelease_ptr(job.document);
            if let Some(source) = job.source {
                let _ = Retained::autorelease_ptr(source);
            }
        }
    }

    /// Повторяющийся таймер `checkSelection:` раздела во всех режимах цикла событий:
    /// лист печати крутит цикл в своём.
    unsafe fn selection_timer(controller: &AnyObject) -> Option<Retained<AnyObject>> {
        let none: *mut AnyObject = std::ptr::null_mut();
        let raw: *mut AnyObject = msg_send![class!(NSTimer), timerWithTimeInterval: SELECTION_POLL, target: controller, selector: sel!(checkSelection:), userInfo: none, repeats: true];
        let timer = Retained::retain(raw)?;
        let run_loop: *mut AnyObject = msg_send![class!(NSRunLoop), mainRunLoop];
        let _: () = msg_send![run_loop, addTimer: &*timer, forMode: &*NSString::from_str("kCFRunLoopCommonModes")];
        Some(timer)
    }

    unsafe extern "C-unwind" fn check_selection(this: *mut AnyObject, _: Sel, _timer: *mut AnyObject) {
        let _ = catch("печать: выбранное", || unsafe { selection_changed(this) });
    }

    /// «Выбранное» в окне печати теперь не как в предпросмотре — пересобрать.
    unsafe fn selection_changed(controller: *mut AnyObject) {
        let represented: *mut AnyObject = msg_send![controller, representedObject];
        let info = JOB.with_borrow(|job| job.as_ref().and_then(|j| j.info.clone()));
        let is_info: bool = !represented.is_null() && msg_send![represented, isKindOfClass: class!(NSPrintInfo)];
        let info: *mut AnyObject = if is_info {
            represented
        } else if let Some(info) = &info {
            Retained::as_ptr(info) as *mut AnyObject
        } else {
            return;
        };
        let only: bool = msg_send![info, isSelectionOnly];
        if current().is_some_and(|c| c.selection != only) {
            change(|c| c.selection = only);
        }
    }

    unsafe fn pdf_document(pdf: &[u8]) -> Option<Retained<AnyObject>> {
        let data: *mut AnyObject = msg_send![class!(NSData), dataWithBytes: pdf.as_ptr() as *const c_void, length: pdf.len()];
        let empty: *mut AnyObject = msg_send![class!(PDFDocument), alloc];
        let raw: *mut AnyObject = msg_send![empty, initWithData: data];
        // init отдаёт объект во владение: Retained освободит его, когда лист печати его отпустит.
        Retained::from_raw(raw)
    }

    /// Класс раздела: NSViewController с NSPrintPanelAccessorizing. Каждый метод —
    /// вход из AppKit: исключение внутри ловится и пишется в журнал.
    pub(super) fn controller_class() -> &'static AnyClass {
        static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
        CLASS.get_or_init(|| {
            let mut builder = ClassBuilder::new(c"MKPrintOptionsController", class!(NSViewController)).expect("класс раздела печати заводится один раз");
            // SAFETY: подписи функций совпадают с селекторами.
            unsafe {
                builder.add_method(sel!(toggle:), toggle as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject));
                builder.add_method(sel!(choices), choices_value as unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> *mut AnyObject);
                builder.add_method(sel!(localizedSummaryItems), summary_items as unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> *mut AnyObject);
                builder.add_method(sel!(keyPathsForValuesAffectingPreview), preview_key_paths as unsafe extern "C-unwind" fn(*mut AnyObject, Sel) -> *mut AnyObject);
                builder.add_method(sel!(printOperationDidRun:success:contextInfo:), print_did_run as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, Bool, *mut c_void));
                builder.add_method(sel!(checkSelection:), check_selection as unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject));
            }
            if let Some(protocol) = AnyProtocol::get(c"NSPrintPanelAccessorizing") {
                builder.add_protocol(protocol);
            }
            builder.register()
        })
    }

    /// Раздел без вида — для проверок.
    #[cfg(test)]
    pub(super) unsafe fn new_controller() -> Option<Retained<AnyObject>> {
        let raw: *mut AnyObject = msg_send![controller_class(), alloc];
        let raw: *mut AnyObject = msg_send![raw, initWithNibName: std::ptr::null_mut::<AnyObject>(), bundle: std::ptr::null_mut::<AnyObject>()];
        Retained::from_raw(raw)
    }

    #[cfg(test)]
    pub(super) unsafe fn start_job_for_test(controller: Retained<AnyObject>) {
        start_job_with(controller, Arc::new(|_| Err("нет".into())), Arc::new(|task| task()));
    }

    #[cfg(test)]
    pub(super) unsafe fn start_job_with(controller: Retained<AnyObject>, render: Render, to_main: ToMain) {
        let raw: *mut AnyObject = msg_send![class!(PDFDocument), new];
        let document = Retained::from_raw(raw).expect("пустой PDFDocument");
        start_job(document, controller, PrintChoices::default(), Hooks { render, to_main, tell_failure: Arc::new(|| {}) });
    }

    /// Как щелчок по галочке «Заметки»: сборка по новым галочкам.
    #[cfg(test)]
    pub(super) fn toggle_notes_for_test() {
        change(|c| c.notes = !c.notes);
    }

    #[cfg(test)]
    pub(super) fn has_job() -> bool {
        JOB.with_borrow(|job| job.is_some())
    }

    fn current() -> Option<PrintChoices> {
        JOB.with_borrow(|job| job.as_ref().map(|j| j.rebuilds.wanted()))
    }

    unsafe extern "C-unwind" fn print_did_run(_this: *mut AnyObject, _: Sel, _operation: *mut AnyObject, _success: Bool, _context: *mut c_void) {
        let _ = catch("печать: лист закрыт", || forget_later(JOB.with_borrow_mut(Option::take)));
    }

    /// Галочка раздела: сборка PDF вне главной нити, пока она идёт — прежний предпросмотр.
    unsafe extern "C-unwind" fn toggle(_this: *mut AnyObject, _: Sel, sender: *mut AnyObject) {
        if catch("печать: галочка раздела", || unsafe { toggle_choice(sender) }).is_none() {
            let tell = JOB.with_borrow(|job| job.as_ref().map(|j| j.hooks.tell_failure.clone()));
            if let Some(tell) = tell {
                tell();
            }
        }
    }

    unsafe fn toggle_choice(sender: *mut AnyObject) {
        let tag: isize = msg_send![sender, tag];
        let state: isize = msg_send![sender, state];
        let Some(option) = PrintOption::from_tag(tag) else { return };
        change(|c| c.set(option, state != 0));
    }

    /// Выбор в окне печати поменялся: запомнить его и пересобрать предпросмотр.
    fn change(edit: impl FnOnce(&mut PrintChoices)) {
        let start = JOB.with_borrow_mut(|job| {
            let j = job.as_mut()?;
            let mut wanted = j.rebuilds.wanted();
            edit(&mut wanted);
            remember(wanted);
            j.rebuilds.toggled(wanted).map(|(request, choices)| (j.id, request, choices))
        });
        if let Some((job, request, choices)) = start {
            build(job, request, choices);
        }
    }

    /// Собрать PDF в своём потоке, итог — на главную нить.
    fn build(job: u64, request: u64, choices: PrintChoices) {
        let Some((render, to_main)) = JOB.with_borrow(|j| j.as_ref().filter(|j| j.id == job).map(|j| (j.hooks.render.clone(), j.hooks.to_main.clone()))) else { return };
        std::thread::spawn(move || {
            // Паника сборки — тоже итог: иначе пересборка «идёт» навсегда.
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| render(choices))).unwrap_or_else(|_| Err("сборка PDF прервалась".into()));
            to_main(Box::new(move || {
                // SAFETY: на главной нити.
                let _ = catch("печать: предпросмотр", || unsafe { built(job, request, made) });
            }));
        });
    }

    unsafe fn built(job: u64, request: u64, made: Result<Vec<u8>, String>) {
        let fresh = match &made {
            Ok(pdf) => pdf_document(pdf),
            Err(why) => {
                eprintln!("печать: не удалось построить страницы: {why}");
                None
            }
        };
        let Some((step, document, controller)) = JOB.with_borrow_mut(|j| {
            let j = j.as_mut().filter(|j| j.id == job)?;
            Some((j.rebuilds.finished(request, fresh.is_some()), j.document.clone(), j.controller.clone()))
        }) else {
            return;
        };
        match step {
            Built::Show => {
                let Some(fresh) = fresh else { return };
                let key = NSString::from_str("choices");
                let _: () = msg_send![&*controller, willChangeValueForKey: &*key];
                // Исключение при замене страниц не разрывает пару will/did.
                let replaced = catch("печать: замена страниц", || unsafe { replace_pages(&document, &fresh) }).is_some();
                let after = JOB.with_borrow_mut(|j| {
                    let j = j.as_mut().filter(|j| j.id == job)?;
                    if replaced {
                        j.source = Some(fresh);
                    }
                    Some(j.rebuilds.shown(replaced))
                });
                let _: () = msg_send![&*controller, didChangeValueForKey: &*key];
                if let Some(Built::Revert(shown)) = after {
                    revert(&controller, shown);
                }
            }
            Built::Rebuild(request, choices) => build(job, request, choices),
            Built::Revert(shown) => revert(&controller, shown),
        }
    }

    /// Галочки и предпросмотр не расходятся: галочки — как у показанных страниц.
    unsafe fn revert(controller: &AnyObject, shown: PrintChoices) {
        remember(shown);
        let view: *mut AnyObject = msg_send![controller, view];
        for option in PrintOption::ALL {
            let button: *mut AnyObject = msg_send![view, viewWithTag: option as isize];
            if !button.is_null() {
                let _: () = msg_send![button, setState: isize::from(shown.get(option))];
            }
        }
    }

    /// Страницы предпросмотра заменяются новыми: операция печати держит тот же документ.
    unsafe fn replace_pages(document: &AnyObject, fresh: &AnyObject) {
        let old: usize = msg_send![document, pageCount];
        for _ in 0..old {
            let _: () = msg_send![document, removePageAtIndex: 0usize];
        }
        let count: usize = msg_send![fresh, pageCount];
        for index in 0..count {
            let page: *mut AnyObject = msg_send![fresh, pageAtIndex: index];
            let _: () = msg_send![document, insertPage: page, atIndex: index];
        }
    }

    unsafe extern "C-unwind" fn choices_value(_this: *mut AnyObject, _: Sel) -> *mut AnyObject {
        catch("печать: choices", || {
            let text = current().map(|c| format!("{c:?}")).unwrap_or_default();
            Retained::autorelease_return(NSString::from_str(&text)).cast()
        })
        .unwrap_or(std::ptr::null_mut())
    }

    unsafe extern "C-unwind" fn summary_items(_this: *mut AnyObject, _: Sel) -> *mut AnyObject {
        catch("печать: сводка", || unsafe { summary() }).unwrap_or(std::ptr::null_mut())
    }

    unsafe fn summary() -> *mut AnyObject {
        let name = NSString::from_str("MyKeynote");
        let description = NSString::from_str(&current().unwrap_or_default().summary());
        let objects: [*const AnyObject; 2] = [(&*name as *const NSString).cast(), (&*description as *const NSString).cast()];
        let keys: [*const AnyObject; 2] = [NSPrintPanelAccessorySummaryItemNameKey, NSPrintPanelAccessorySummaryItemDescriptionKey];
        let item: *mut AnyObject = msg_send![class!(NSDictionary), dictionaryWithObjects: objects.as_ptr(), forKeys: keys.as_ptr(), count: 2usize];
        msg_send![class!(NSArray), arrayWithObject: item]
    }

    unsafe extern "C-unwind" fn preview_key_paths(_this: *mut AnyObject, _: Sel) -> *mut AnyObject {
        catch("печать: предпросмотр зависит от", || {
            let key = NSString::from_str("choices");
            let set: *mut AnyObject = unsafe { msg_send![class!(NSSet), setWithObject: &*key] };
            set
        })
        .unwrap_or(std::ptr::null_mut())
    }

    /// Как раздел «Keynote» (Keynote 14): ряд значков макета, под ним
    /// «Макет слайда:» и «Параметры:» с колонками галочек. Чего у нас пока нет — серым.
    const LEFT: [(&str, Option<PrintOption>); 5] = [
        ("Использовать поля страницы", Some(PrintOption::Margins)),
        ("Включить заметки докладчика", Some(PrintOption::Notes)),
        ("Включить номера слайдов", Some(PrintOption::Numbers)),
        ("Включить комментарии", Some(PrintOption::Comments)),
        ("Включить имя и дату", Some(PrintOption::NameDate)),
    ];
    const RIGHT: [(&str, PrintOption); 4] = [
        ("Напечатать фон слайда", PrintOption::Background),
        ("Напечатать каждую стадию анимации", PrintOption::Stages),
        ("Включить пропущенные слайды", PrintOption::Skipped),
        ("Напечатать изображения чернового качества", PrintOption::Draft),
    ];

    /// Макеты печати по порядку Keynote; у нас пока только «Слайд».
    #[derive(Clone, Copy)]
    enum Layout {
        Slide,
        Grid,
        Handout,
        Outline,
    }
    const LAYOUTS: [(&str, Layout); 4] =
        [("Слайд", Layout::Slide), ("Сетка", Layout::Grid), ("Обзорный слайд", Layout::Handout), ("Структура", Layout::Outline)];

    /// Ширина раздела, как у Keynote 14: она же сужает колонку предпросмотра.
    const WIDTH: f64 = 490.0;
    const COLUMN: f64 = 240.0;
    const ROW: f64 = 24.0;
    /// Длинная подпись — в две строки, как у Keynote.
    const TALL_ROW: f64 = 40.0;
    const LONG: usize = 30;
    /// Рамка со значками макетов и плитки в ней (замер Keynote 14, pt).
    const SHELF: (f64, f64) = (475.0, 107.0);
    const TILE: (f64, f64) = (95.0, 61.0);
    const TILE_STEP: f64 = 116.0;
    const TILE_LEFT: f64 = 14.0;
    const TILE_TOP: f64 = 12.0;
    /// Подписи колонок и первая строка галочек от верха раздела.
    const HEADERS: f64 = 118.0;
    const ROWS: f64 = 141.0;

    unsafe fn accessory(choices: PrintChoices) -> Option<Retained<AnyObject>> {
        let raw: *mut AnyObject = msg_send![controller_class(), alloc];
        let raw: *mut AnyObject = msg_send![raw, initWithNibName: std::ptr::null_mut::<AnyObject>(), bundle: std::ptr::null_mut::<AnyObject>()];
        let controller = Retained::from_raw(raw)?;
        let row_height = |title: &str| if title.chars().count() > LONG { TALL_ROW } else { ROW };
        let left: f64 = LEFT.iter().map(|(t, _)| row_height(t)).sum();
        let right: f64 = RIGHT.iter().map(|(t, _)| row_height(t)).sum::<f64>();
        let height = ROWS + left.max(right) + 8.0;
        let view: *mut AnyObject = msg_send![class!(NSView), alloc];
        let view: *mut AnyObject = msg_send![view, initWithFrame: rect(0.0, 0.0, WIDTH, height)];
        let view = Retained::from_raw(view)?;
        // Сверху вниз: у NSView начало координат внизу.
        let top = |y: f64, h: f64| height - y - h;

        layout_shelf(&view, rect(0.0, top(0.0, SHELF.1), SHELF.0, SHELF.1));
        add(&view, header("Макет слайда:"), rect(0.0, top(HEADERS, ROW), COLUMN, ROW));
        add(&view, header("Параметры:"), rect(COLUMN + 7.0, top(HEADERS, ROW), COLUMN, ROW));

        let mut y = ROWS;
        for (title, option) in LEFT {
            let h = row_height(title);
            add(&view, checkbox(title, option, choices, &controller), rect(0.0, top(y, h), COLUMN, h));
            y += h;
        }
        let mut y = ROWS;
        for (title, option) in RIGHT {
            let h = row_height(title);
            add(&view, checkbox(title, Some(option), choices, &controller), rect(COLUMN + 7.0, top(y, h), COLUMN, h));
            y += h;
        }

        let _: () = msg_send![&*controller, setView: &*view];
        let _: () = msg_send![&*controller, setTitle: &*NSString::from_str("MyKeynote")];
        Some(controller)
    }

    fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
    }

    unsafe fn system_font() -> Retained<AnyObject> {
        let font: *mut AnyObject = msg_send![class!(NSFont), systemFontOfSize: FONT_SIZE];
        Retained::retain(font).expect("системный шрифт есть всегда")
    }

    unsafe fn add(view: &AnyObject, control: *mut AnyObject, frame: NSRect) {
        if control.is_null() {
            return;
        }
        let _: () = msg_send![control, setFrame: frame];
        let _: () = msg_send![view, addSubview: control];
    }

    unsafe fn label(text: &str) -> *mut AnyObject {
        let label: *mut AnyObject = msg_send![class!(NSTextField), labelWithString: &*NSString::from_str(text)];
        let _: () = msg_send![label, setFont: &*system_font()];
        label
    }

    /// Серая рамка с плитками макетов; выбран «Слайд», прочих у нас пока нет — бледные.
    unsafe fn layout_shelf(view: &AnyObject, frame: NSRect) {
        let Some(shelf) = block(frame, gray(0.0, 0.04), Some(gray(0.0, 0.12)), 6.0) else { return };
        let h = frame.size.height;
        for (index, (title, layout)) in LAYOUTS.into_iter().enumerate() {
            let x = TILE_LEFT + TILE_STEP * index as f64;
            let tile_y = h - TILE_TOP - TILE.1;
            let Some(tile) = block(rect(x, tile_y, TILE.0, TILE.1), gray(1.0, 1.0), Some(gray(0.0, 0.15)), 0.0) else { continue };
            draw_layout(&tile, layout);
            let selected = matches!(layout, Layout::Slide);
            let caption = label(title);
            let size: NSSize = msg_send![caption, fittingSize];
            let center = x + TILE.0 / 2.0;
            let caption_y = tile_y - 23.0;
            if selected {
                let accent: *mut AnyObject = msg_send![class!(NSColor), controlAccentColor];
                let pill_w = size.width + 26.0;
                if let Some(pill) = block(rect(center - pill_w / 2.0, caption_y, pill_w, 17.0), accent, None, 8.5) {
                    let _: () = msg_send![&*shelf, addSubview: &*pill];
                }
                let white: *mut AnyObject = msg_send![class!(NSColor), whiteColor];
                let _: () = msg_send![caption, setTextColor: white];
                let bold: *mut AnyObject = msg_send![class!(NSFont), boldSystemFontOfSize: FONT_SIZE];
                let _: () = msg_send![caption, setFont: bold];
            } else {
                let _: () = msg_send![&*tile, setAlphaValue: 0.45f64];
                let _: () = msg_send![caption, setAlphaValue: 0.45f64];
            }
            let size: NSSize = msg_send![caption, fittingSize];
            let _: () = msg_send![&*shelf, addSubview: &*tile];
            add(&shelf, caption, rect(center - size.width / 2.0, caption_y + (17.0 - size.height) / 2.0, size.width, size.height));
        }
        let _: () = msg_send![view, addSubview: &*shelf];
    }

    /// Свой рисунок макета на плитке 95×61: слайды — серые рамки, текст — полоски.
    unsafe fn draw_layout(tile: &AnyObject, layout: Layout) {
        let line = gray(0.0, 0.3);
        let fill = gray(0.0, 0.18);
        let put = |x: f64, y: f64, w: f64, h: f64, color: *mut AnyObject, border: Option<*mut AnyObject>| {
            // y — сверху плитки.
            if let Some(part) = block(rect(x, TILE.1 - y - h, w, h), color, border, 0.0) {
                let _: () = msg_send![tile, addSubview: &*part];
            }
        };
        let paper = gray(1.0, 1.0);
        match layout {
            Layout::Slide => {
                put(6.0, 6.0, 83.0, 49.0, paper, Some(line));
                put(30.0, 13.0, 35.0, 26.0, fill, Some(line));
            }
            Layout::Grid => {
                for (cx, cy) in [(6.0, 6.0), (51.0, 6.0), (6.0, 34.0), (51.0, 34.0)] {
                    put(cx, cy, 38.0, 22.0, paper, Some(line));
                    put(cx + 13.0, cy + 6.0, 12.0, 9.0, fill, None);
                }
            }
            Layout::Handout => {
                for cy in [5.0, 23.0, 41.0] {
                    put(10.0, cy, 24.0, 15.0, paper, Some(line));
                    put(17.0, cy + 4.0, 10.0, 7.0, fill, None);
                    for row in 0..4 {
                        put(42.0, cy + 2.0 + row as f64 * 3.5, 44.0, 1.0, fill, None);
                    }
                }
            }
            Layout::Outline => {
                for (indent, cy) in [(8.0, 8.0), (16.0, 16.0), (16.0, 22.0), (8.0, 32.0), (16.0, 40.0), (16.0, 46.0)] {
                    put(indent, cy, 3.0, 3.0, line, None);
                    put(indent + 6.0, cy + 1.0, if indent < 10.0 { 30.0 } else { 26.0 }, 1.5, line, None);
                }
            }
        }
    }

    unsafe fn gray(white: f64, alpha: f64) -> *mut AnyObject {
        msg_send![class!(NSColor), colorWithWhite: white, alpha: alpha]
    }

    /// Прямоугольник с заливкой и рамкой (NSBox своего вида).
    unsafe fn block(frame: NSRect, fill: *mut AnyObject, border: Option<*mut AnyObject>, radius: f64) -> Option<Retained<AnyObject>> {
        let raw: *mut AnyObject = msg_send![class!(NSBox), alloc];
        let raw: *mut AnyObject = msg_send![raw, initWithFrame: frame];
        let block = Retained::from_raw(raw)?;
        // NSBoxCustom, NSNoTitle.
        let _: () = msg_send![&*block, setBoxType: 4usize];
        let _: () = msg_send![&*block, setTitlePosition: 0usize];
        let _: () = msg_send![&*block, setContentViewMargins: NSSize::new(0.0, 0.0)];
        let _: () = msg_send![&*block, setFillColor: fill];
        let _: () = msg_send![&*block, setCornerRadius: radius];
        match border {
            Some(color) => {
                let _: () = msg_send![&*block, setBorderColor: color];
                let _: () = msg_send![&*block, setBorderWidth: 1.0f64];
            }
            None => {
                let _: () = msg_send![&*block, setBorderWidth: 0.0f64];
            }
        }
        Some(block)
    }

    unsafe fn header(text: &str) -> *mut AnyObject {
        let label = label(text);
        let bold: *mut AnyObject = msg_send![class!(NSFont), boldSystemFontOfSize: FONT_SIZE];
        let _: () = msg_send![label, setFont: bold];
        label
    }

    unsafe fn checkbox(title: &str, option: Option<PrintOption>, choices: PrintChoices, controller: &AnyObject) -> *mut AnyObject {
        let target: *const AnyObject = option.map_or(std::ptr::null(), |_| controller as *const AnyObject);
        let action: Option<Sel> = option.map(|_| sel!(toggle:));
        let button: *mut AnyObject = msg_send![class!(NSButton), checkboxWithTitle: &*NSString::from_str(title), target: target, action: action];
        let _: () = msg_send![button, setFont: &*system_font()];
        let cell: *mut AnyObject = msg_send![button, cell];
        let _: () = msg_send![cell, setWraps: true];
        // NSLineBreakByWordWrapping.
        let _: () = msg_send![cell, setLineBreakMode: 0usize];
        match option {
            Some(option) => {
                let _: () = msg_send![button, setTag: option as isize];
                let _: () = msg_send![button, setState: isize::from(choices.get(option))];
            }
            None => {
                let _: () = msg_send![button, setEnabled: false];
            }
        }
        button
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_print_has_slide_background_and_nothing_else_like_keynote() {
        let c = PrintChoices::default();
        assert!(c.background && !c.notes && !c.skipped && !c.stages && !c.draft);
        assert!(!c.margins && !c.numbers && !c.comments && !c.name_date);
        let o = c.pdf_options(&HashMap::new(), &a4(), &HashSet::new());
        assert!(o.only_slides.is_none(), "страницы — «Все»");
        assert!(!o.without_background && !o.with_notes && !o.include_skipped && !o.comments);
        assert!(o.sheet.as_ref().is_some_and(PrintSheet::is_plain), "без полей, номеров и подписи слайд просто вписан в лист");
        assert_eq!(o.quality, ImageQuality::Best, "без черновика картинки как есть");
    }

    #[test]
    fn each_checkbox_goes_to_its_pdf_option() {
        let stages: HashMap<SlideId, Vec<BuildStage>> = [(SlideId::from("s1"), vec![BuildStage::default()])].into();
        let mut c = PrintChoices::default();
        assert!(c.pdf_options(&stages, &a4(), &HashSet::new()).build_stages.is_empty(), "стадии — только с галочкой");
        for tag in 1..=9 {
            let option = PrintOption::from_tag(tag).unwrap();
            c.set(option, !c.get(option));
        }
        assert!(PrintOption::from_tag(10).is_none());
        let o = c.pdf_options(&stages, &a4(), &HashSet::new());
        assert!(o.with_notes && o.include_skipped && o.without_background && o.comments);
        assert_eq!(o.quality, ImageQuality::Good);
        assert_eq!(o.build_stages.len(), 1);
        let sheet = o.sheet.expect("лист");
        assert!(sheet.margins && sheet.slide_numbers && sheet.paper == Size::new(842.0, 595.0));
        assert_eq!(sheet.name_date.as_deref(), Some("Доклад - 30 ноября 2026 г."));
        assert_eq!(
            c.summary(),
            "Без фона слайда • Поля страницы • Заметки докладчика • Номера слайдов • Комментарии • Имя и дата • Стадии анимации • Пропущенные слайды • Черновое качество"
        );
    }

    #[test]
    fn selection_prints_only_the_navigator_slides_and_is_not_remembered() {
        let picked: HashSet<SlideId> = [SlideId::from("s2")].into();
        let mut c = PrintChoices::default();
        assert!(c.pdf_options(&HashMap::new(), &a4(), &picked).only_slides.is_none(), "«Все N страниц» — все слайды");
        c.selection = true;
        assert_eq!(c.pdf_options(&HashMap::new(), &a4(), &picked).only_slides, Some(picked));
        assert!(c.pdf_options(&HashMap::new(), &a4(), &HashSet::new()).only_slides.is_none(), "ничего не выбрано — все");
        c.notes = true;
        remember(c);
        let next = last_choices();
        assert!(next.notes && !next.selection, "галочки держатся, «Выбранное» — нет");
        remember(PrintChoices::default());
    }

    fn a4() -> Paper {
        Paper { size: Size::new(842.0, 595.0), name_date: "Доклад - 30 ноября 2026 г.".into() }
    }

    fn with(option: PrintOption) -> PrintChoices {
        let mut c = PrintChoices::default();
        c.set(option, !c.get(option));
        c
    }

    #[test]
    fn clicks_during_a_build_collapse_into_one_rebuild_of_the_latest_choices() {
        let mut r = Rebuilds::new(PrintChoices::default());
        let first = with(PrintOption::Notes);
        let (n1, c1) = r.toggled(first).expect("свободно — сборка сразу");
        assert_eq!(c1, first);
        let mut latest = first;
        latest.set(PrintOption::Draft, true);
        assert_eq!(r.toggled(with(PrintOption::Skipped)), None, "идёт сборка — ждём");
        assert_eq!(r.toggled(latest), None, "второй щелчок тоже ждёт");
        let Built::Rebuild(n2, c2) = r.finished(n1, true) else { panic!("итог устарел — собрать заново") };
        assert!(n2 > n1);
        assert_eq!(c2, latest, "только последние галочки");
        assert_eq!(r.finished(n2, true), Built::Show);
        assert_eq!(r.wanted(), latest);
        let (n3, _) = r.toggled(PrintChoices::default()).expect("после показа — снова сразу");
        assert!(n3 > n2);
    }

    #[test]
    fn failed_build_puts_the_checkboxes_back_to_the_shown_pages() {
        let mut r = Rebuilds::new(PrintChoices::default());
        let (n, _) = r.toggled(with(PrintOption::Background)).unwrap();
        assert_eq!(r.finished(n, false), Built::Revert(PrintChoices::default()));
        assert_eq!(r.wanted(), PrintChoices::default(), "галочки и предпросмотр не расходятся");
        assert!(r.toggled(with(PrintOption::Notes)).is_some());
    }

    #[test]
    fn pages_that_fail_to_go_into_the_preview_put_the_checkboxes_back() {
        let mut r = Rebuilds::new(PrintChoices::default());
        let (n, _) = r.toggled(with(PrintOption::Notes)).unwrap();
        assert_eq!(r.finished(n, true), Built::Show);
        assert_eq!(r.shown(false), Built::Revert(PrintChoices::default()));
        assert_eq!(r.wanted(), PrintChoices::default());
        let (n, _) = r.toggled(with(PrintOption::Draft)).unwrap();
        r.finished(n, true);
        assert_eq!(r.shown(true), Built::Show);
        assert_eq!(r.wanted(), with(PrintOption::Draft));
    }

    #[test]
    fn failed_stale_build_is_rebuilt_not_reverted() {
        let mut r = Rebuilds::new(PrintChoices::default());
        let (n, _) = r.toggled(with(PrintOption::Notes)).unwrap();
        r.toggled(with(PrintOption::Draft));
        assert_eq!(r.finished(n, false), Built::Rebuild(n + 1, with(PrintOption::Draft)));
    }

    #[cfg(target_os = "macos")]
    mod appkit {
        use objc2::runtime::{AnyObject, Bool};
        use objc2::{class, msg_send, sel};

        use super::super::panel;

        #[test]
        fn options_controller_class_answers_the_print_panel() {
            let class = panel::controller_class();
            for selector in [sel!(toggle:), sel!(choices), sel!(localizedSummaryItems), sel!(keyPathsForValuesAffectingPreview), sel!(printOperationDidRun:success:contextInfo:), sel!(checkSelection:)] {
                assert!(class.instance_method(selector).is_some(), "нет {selector:?}");
            }
        }

        #[test]
        fn exception_inside_a_checkbox_click_does_not_escape_into_appkit() {
            objc2::rc::autoreleasepool(|_| unsafe {
                let controller = panel::new_controller().expect("раздел создаётся");
                // NSObject не знает `tag`: AppKit бросает NSInvalidArgumentException.
                let stranger: *mut AnyObject = msg_send![class!(NSObject), new];
                let escaped = objc2::exception::catch(std::panic::AssertUnwindSafe(|| {
                    let _: () = msg_send![&*controller, toggle: stranger];
                    let _: *mut AnyObject = msg_send![&*controller, choices];
                    let _: *mut AnyObject = msg_send![&*controller, localizedSummaryItems];
                    let _: *mut AnyObject = msg_send![&*controller, keyPathsForValuesAffectingPreview];
                }));
                assert!(escaped.is_ok(), "исключение вышло наружу");
                let _: () = msg_send![stranger, release];
            });
        }

        #[test]
        fn crashed_pdf_build_still_reports_back_to_the_main_thread() {
            let (tx, rx) = std::sync::mpsc::channel();
            let tx = std::sync::Mutex::new(tx);
            objc2::rc::autoreleasepool(|_| unsafe {
                let controller = panel::new_controller().unwrap();
                panel::start_job_with(controller, std::sync::Arc::new(|_| panic!("сборка PDF упала")), std::sync::Arc::new(move |_task| {
                    let _ = tx.lock().unwrap().send(());
                }));
                panel::toggle_notes_for_test();
            });
            assert!(rx.recv_timeout(std::time::Duration::from_secs(10)).is_ok(), "итог не дошёл: сборка «идёт» навсегда, галочки больше не строят страниц");
        }

        #[test]
        fn finished_print_sheet_forgets_its_job() {
            objc2::rc::autoreleasepool(|_| unsafe {
                let controller = panel::new_controller().unwrap();
                panel::start_job_for_test(controller.clone());
                assert!(panel::has_job());
                let none: *mut AnyObject = std::ptr::null_mut();
                let _: () = msg_send![&*controller, printOperationDidRun: none, success: Bool::YES, contextInfo: std::ptr::null_mut::<std::ffi::c_void>()];
                assert!(!panel::has_job(), "лист закрыт — печать забыта");
            });
        }
    }
}
