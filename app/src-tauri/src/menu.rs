//! Неизменное меню приложения. Пункт меню шлёт окну редактора в фокусе
//! событие `menu` с id пункта, а окно вызывает обработчик, который зарегистрировал нужный этап
//! (`app/src/core/menu.ts`). Так этапам не нужно править этот файл.
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Runtime};

/// «Формат › Редактировать ссылку»: виден вместо «Добавить ссылку», когда он доступен.
pub const EDIT_LINK: &str = "format.editLink";
/// Имя события Tauri с id пункта меню.
pub const MENU_EVENT: &str = "menu";
/// Пункт «Завершить»: свой, а не системный, чтобы спросить про несохранённое.
pub const QUIT: &str = "app.quit";
/// «Файл › Закрыть все» (⌥⌘W): как у Keynote, виден вместо «Закрыть», пока нажат Option.
pub const CLOSE_ALL: &str = "file.closeAll";
/// «Файл › Новый…» (⌥⌘N): как у Keynote, виден вместо «Новый…» ⌘N, пока нажат Option. У Keynote с выбором темы
/// для новых презентаций (как у нас всегда) открывает то же окно «Выбрать тему» (замер Keynote 14.5).
pub const NEW_ALT: &str = "file.newAlt";

/// Действия, которые окно может послать полю ввода (`window_text_action`).
pub const TEXT_ACTIONS: &[&str] = &["pasteAsPlainText:", "paste:", "cut:", "copy:"];

/// (id, подпись, сочетание клавиш)
type Item = (&'static str, &'static str, Option<&'static str>);

// «Файл» — как у Keynote. «Открыть недавние» встаёт под «Открыть…» при сборке меню.
// «Сохранить…» с многоточием всегда — и у черновика, и у сохранённого файла, как у Keynote.
const FILE: &[Node] = &[
    On("file.new", "Новый…", Some("CmdOrCtrl+N")),
    On(NEW_ALT, "Новый…", Some("CmdOrCtrl+Alt+N")),
    On("file.open", "Открыть…", Some("CmdOrCtrl+O")),
    Sep,
    Sys("Закрыть"),
    On(CLOSE_ALL, "Закрыть все", Some("CmdOrCtrl+Alt+W")),
    On("file.save", "Сохранить…", Some("CmdOrCtrl+S")),
    On("file.saveAs", "Сохранить как…", None),
    On("file.duplicate", "Дублировать", Some("CmdOrCtrl+Shift+S")),
    On("file.rename", "Переименовать…", None),
    On("file.moveTo", "Переместить в…", None),
    Sub("Вернуть к версии", &[On("file.browseVersions", "Просмотреть все версии…", None)]),
    Sep,
    On("file.share", "Поделиться…", None),
    Off("Настройки действий…"),
    Sep,
    Sub("Экспортировать в", &[On("file.exportPdf", "PDF…", None), On("file.exportPptx", "PowerPoint…", None), On("file.exportMovie", "Фильм…", None), On("file.exportImages", "Изображения…", None)]),
    Sep,
    On("file.reduceSize", "Уменьшить размер файла…", None),
    // Галочку у нынешнего типа файла ставит окно (`set_state`), как Keynote.
    Sub(
        "Дополнения",
        &[Sub("Изменить тип файла", &[Check("file.typeSingle", "Один файл", None), Check("file.typePackage", "Пакет", None)]), On("file.languageRegion", "Язык и регион…", None)],
    ),
    Sep,
    On(crate::password::MENU_ITEM, "Задать пароль…", None),
    Sep,
    On("file.changeTheme", "Изменить тему…", None),
    On("file.saveTheme", "Сохранить тему…", None),
    Sep,
    On("file.print", "Напечатать…", Some("CmdOrCtrl+P")),
];
// «Вставить» — как у Keynote 14.5 (снимки kn-none, kn-text, kn-sub-*): состав, порядок, разделители, подменю.
// Серые пункты — возможностей, которых у нас нет (список отличий от Keynote).
const INSERT: &[Node] = &[
    On("insert.lineBreak", "Разрыв строки", None),
    Off("Разрыв столбца"),
    Sep,
    Sub("Таблица", &[On("insert.table.headers", "С заголовками", None), On("insert.table.basic", "Обычная", None), On("insert.table.plain", "Простая", None), Off("Сводная")]),
    Sub(
        "Диаграмма",
        &[
            On("insert.chart.column", "2D‑столбчатая", None),
            On("insert.chart.stackedColumn", "2D‑столбчатая (сложенная)", None),
            On("insert.chart.bar", "2D‑полосчатая", None),
            On("insert.chart.stackedBar", "2D‑полосчатая (сложенная)", None),
            On("insert.chart.line", "2D‑линейная", None),
            On("insert.chart.area", "2D‑площадная", None),
            On("insert.chart.stackedArea", "2D‑площадная (сложенная)", None),
            Off("2D‑лепестковая"),
            On("insert.chart.pie", "2D‑круговая", None),
            On("insert.chart.donut", "2D-кольцевая", None),
            On("insert.chart.scatter", "2D‑рассеивания", None),
            On("insert.chart.bubble", "2D‑пузырьковая", None),
            On("insert.chart.mixed", "2D‑смешанная", None),
            On("insert.chart.twoAxis", "2D‑двухосная", None),
            Sep,
            Off("3D‑столбчатая"),
            Off("3D‑столбчатая (сложенная)"),
            Off("3D‑полосчатая"),
            Off("3D‑полосчатая (сложенная)"),
            Off("3D‑линейная"),
            Off("3D‑площадная"),
            Off("3D‑площадная (сложенная)"),
            Off("3D‑круговая"),
            Sep,
            Off("Интерактивная столбчатая"),
            Off("Интерактивная полосчатая"),
            Off("Интерактивная рассеивания"),
            Off("Интерактивная пузырьковая"),
        ],
    ),
    On("insert.text", "Текстовый блок", None),
    Sub(
        "Фигура",
        &[
            On("insert.shape.rectangle", "Прямоугольник", None),
            On("insert.shape.roundedRectangle", "Закругленный прямоугольник", None),
            On("insert.shape.ellipse", "Овал", None),
            On("insert.shape.triangle", "Треугольник", None),
            On("insert.shape.rightTriangle", "Прямоугольный треугольник", None),
            On("insert.shape.arrow", "Стрелка", None),
            On("insert.shape.doubleArrow", "Двойная стрелка", None),
            On("insert.shape.diamond", "Ромб", None),
            On("insert.shape.quoteBubble", "Облачко с цитатой", None),
            On("insert.shape.callout", "Прямоугольный комментарий", None),
            On("insert.shape.pentagon", "Многоугольник", None),
            On("insert.shape.star", "Звезда", None),
        ],
    ),
    Sub(
        "Линия",
        &[
            On("insert.line", "Линия", None),
            On("insert.arrowLine", "Линия со стрелкой", None),
            On("insert.doubleArrowLine", "Линия с двумя стрелками", None),
            On("insert.connectionLine", "Соединительная прямая", None),
            On("insert.connectionCurve", "Соединительная кривая", None),
            On("insert.connectionElbow", "Угловая соединительная линия", None),
            Sep,
            On("insert.pen", "Рисовать пером", Some("CmdOrCtrl+Alt+Shift+P")),
        ],
    ),
    Off("Выделение"),
    On("insert.comment", "Комментарий", Some("CmdOrCtrl+Shift+K")),
    // «Image Playground…» Keynote прячет, когда Image Playground на Mac недоступен; у нас его нет — пункта нет (список отличий от Keynote).
    On("insert.imageGallery", "Галерея изображений", None),
    On("insert.webVideo", "Видео из интернета…", None),
    On("insert.liveVideo", "Видеотрансляция", None),
    // Камера iPhone или iPad (Continuity) у нас не работает: пункты серые, см. список отличий от Keynote.
    Sub("Импортировать с iPhone или iPad", &[Off("Снять фото"), Off("Отсканировать документы"), Off("Добавить зарисовку")]),
    On("insert.recordAudio", "Запись звука", None),
    Sep,
    Sub(
        "Формула",
        &[
            On("insert.formula.sum", "Сумма", None),
            On("insert.formula.average", "Среднее", None),
            On("insert.formula.min", "Минимум", None),
            On("insert.formula.max", "Максимум", None),
            On("insert.formula.count", "Количество", None),
            On("insert.formula.product", "Произведение", None),
            Sep,
            On("insert.formula.edit", "Редактировать формулу…", None),
        ],
    ),
    // Сочетание ⌥⌘E у серого пункта, как у Keynote, ставит `menu_look`.
    Off("Уравнение…"),
    Sep,
    On("insert.choose", "Выбрать…", Some("CmdOrCtrl+Shift+V")),
];
// «Слайд», «Формат», «Расстановка», «Справка» — точно как у Keynote: названия, порядок,
// разделители, ярлыки (по MainMenu.nib Keynote). `On` — действие редактора, `Off` —
// чего у нас ещё нет: пункт всегда серый (список отличий от Keynote).
enum Node {
    On(&'static str, &'static str, Option<&'static str>),
    /// Пункт с галочкой: её ставит окно (`set_state`, `checked`), как Keynote у текущего выравнивания.
    Check(&'static str, &'static str, Option<&'static str>),
    Off(&'static str),
    /// Системный пункт macOS (его сочетание и действие задаёт система) — подпись из `SYSTEM_KEYS`.
    Sys(&'static str),
    /// Пункт с действием системы для текста («Правописание», «Замены», «Речь»): AppKit шлёт его
    /// полю ввода в фокусе и само ставит галочку и серость. Пустое действие — пункт всегда серый.
    Native(&'static str, &'static str),
    Sep,
    Sub(&'static str, &'static [Node]),
}
use Node::{Check, Native, Off, On, Sep, Sub, Sys};

// «Правка» и «Вид» — как у Keynote (MainMenu.nib, подписи из ru.lproj/MainMenu.strings).
const EDIT: &[Node] = &[
    On("edit.undo", "Отменить", Some("CmdOrCtrl+Z")),
    On("edit.redo", "Повторить", Some("CmdOrCtrl+Shift+Z")),
    Sep,
    On("edit.cut", "Вырезать", Some("CmdOrCtrl+X")),
    On("edit.copy", "Скопировать", Some("CmdOrCtrl+C")),
    Sys("Вставить"),
    On("edit.pasteMatchStyle", "Вставить в текущем стиле", Some("CmdOrCtrl+Alt+Shift+V")),
    Off("Вставить результаты формулы"),
    On("edit.delete", "Удалить", None),
    On("edit.clearAll", "Очистить все", None),
    Sep,
    On("edit.duplicate", "Дублировать выбранное", Some("CmdOrCtrl+D")),
    Sep,
    Sys("Выбрать все"),
    On("edit.deselectAll", "Отменить выбор", Some("CmdOrCtrl+Shift+A")),
    On("edit.selectParent", "Выбрать родительский объект", Some("CmdOrCtrl+Enter")),
    Sep,
    Off("Удалить выделения и комментарии"),
    Sep,
    Sub(
        "Поиск",
        &[
            On("edit.find", "Найти…", Some("CmdOrCtrl+F")),
            On("edit.findNext", "Найти следующее", Some("CmdOrCtrl+G")),
            On("edit.findPrevious", "Найти предыдущее", Some("CmdOrCtrl+Shift+G")),
            Sep,
            On("edit.findHide", "Скрыть панель поиска", None),
            Sep,
            On("edit.findSelection", "Найти выбранное", Some("CmdOrCtrl+E")),
            On("edit.useSelectionForReplace", "Использовать выбранное для замены", None),
            Sep,
            On("edit.jumpToSelection", "Перейти к выбранному", Some("CmdOrCtrl+J")),
        ],
    ),
    Sub(
        "Правописание и грамматика",
        &[
            Native("Показать правописание и грамматику", "showGuessPanel:"),
            Native("Проверить документ", "checkSpelling:"),
            Sep,
            Native("Проверять правописание при вводе", "toggleContinuousSpellChecking:"),
            Native("Проверять грамматику и правописание", "toggleGrammarChecking:"),
            Native("Автоматически исправлять ошибки", "toggleAutomaticSpellingCorrection:"),
        ],
    ),
    Sub(
        "Замены",
        &[
            Native("Показать замены", "orderFrontSubstitutionsPanel:"),
            Sep,
            Native("Смарт\u{2011}кавычки", "toggleAutomaticQuoteSubstitution:"),
            Native("Смарт\u{2011}тире", "toggleAutomaticDashSubstitution:"),
            Native("Смарт-ссылки на веб\u{2011}страницы и адреса e\u{2011}mail", "toggleAutomaticLinkDetection:"),
            Native("Смарт-ссылки на номера телефонов", ""),
            Native("Замена текста", "toggleAutomaticTextReplacement:"),
        ],
    ),
    Sub(
        "Преобразования",
        &[
            Native("Верхний регистр", "uppercaseWord:"),
            Native("Нижний регистр", "lowercaseWord:"),
            Native("С заглавной буквы", "capitalizeWord:"),
            Native("Поворот горизонтально", ""),
            Native("Полноширинные", ""),
        ],
    ),
    Sub("Речь", &[Native("Начать проговаривание", "startSpeaking:"), Native("Остановить проговаривание", "stopSpeaking:")]),
];
pub const TAB_BAR: &str = "view.tabBar";
pub const TAB_OVERVIEW: &str = "view.tabOverview";
pub const TAB_BAR_SHOW: &str = "Показать панель вкладок";
pub const TAB_BAR_HIDE: &str = "Скрыть панель вкладок";

/// Действие окна для пунктов вкладок «Вида».
pub fn window_tab_action(id: &str) -> Option<&'static str> {
    match id {
        TAB_BAR => Some("toggleTabBar:"),
        TAB_OVERVIEW => Some("toggleTabOverview:"),
        _ => None,
    }
}

const VIEW: &[Node] = &[
    // Системные вкладки окон документов, как у Keynote: действие и подпись — в windows::route_menu.
    On(TAB_BAR, TAB_BAR_SHOW, None),
    On(TAB_OVERVIEW, "Показать все вкладки", None),
    Sep,
    Sub(
        "Инспектор",
        &[
            Check("view.inspectorFormat", "Формат", None),
            Check("view.inspectorAnimate", "Анимация", None),
            Check("view.inspectorDocument", "Документ", None),
            Sep,
            On("view.inspectorNext", "Показать следующую вкладку инспектора", Some("Ctrl+Backquote")),
            On("view.inspectorPrevious", "Показать предыдущую вкладку инспектора", Some("Ctrl+Shift+Backquote")),
            Sep,
            On("view.inspectorToggle", "Скрыть окно Инспектора", Some("CmdOrCtrl+Alt+I")),
        ],
    ),
    Sep,
    Check("view.navigator", "Навигатор", None),
    Check("view.slideOnly", "Только слайд", None),
    Check("view.lightTable", "Световой стол", None),
    Check("view.outline", "Структура", None),
    Sep,
    On("view.editLayouts", "Редактировать макеты слайдов", Some("CmdOrCtrl+Shift+E")),
    On("view.notes", "Показать заметки докладчика", Some("CmdOrCtrl+Shift+P")),
    Sep,
    On("view.objectList", "Показать список объектов", Some("CmdOrCtrl+Shift+L")),
    Sep,
    On("view.rulers", "Показать линейки", Some("CmdOrCtrl+R")),
    // Как у Keynote 14.5 (k100): подписи меняются («Показать направляющие», «Скрыть направляющие на макете слайда»), клавиш нет.
    Sub("Направляющие", &[On("view.guides", "Скрыть направляющие", None), On("view.layoutGuides", "Показать направляющие на макете слайда", None), Sep, On("view.clearGuides", "Очистить все направляющие на слайде", None)]),
    Sep,
    Sub("Комментарии", &[On("view.comments", "Скрыть комментарии", None), Sep, On("view.nextComment", "Следующий комментарий", None), On("view.previousComment", "Предыдущий комментарий", None), Sep, Sub("Авторский цвет", &[Check("view.authorColor.yellow", "Желтый", None), Check("view.authorColor.green", "Зеленый", None), Check("view.authorColor.blue", "Синий", None), Check("view.authorColor.pink", "Розовый", None), Check("view.authorColor.purple", "Пурпурный", None), Check("view.authorColor.turquoise", "Бирюзовый", None), Check("view.authorColor.orange", "Оранжевый", None), Check("view.authorColor.red", "Красный", None), Check("view.authorColor.brown", "Коричневый", None), Check("view.authorColor.blueGray", "Серо-голубой", None)])]),
    Sep,
    Off("Скрыть курсоры участников"),
    Off("Показать панель «Действия»"),
    Sep,
    Off("Показать инструменты расстановки"),
    Off("Показать порядок анимации"),
    On("view.showColors", "Показать цвета", Some("CmdOrCtrl+Shift+C")),
    Off("Показать настройку изображения"),
    Off("Показать браузер музыки"),
    Off("Показать браузер фото и видео"),
    On("view.liveVideoPreview", "Показать предпросмотр видеотрансляции", None),
    Sep,
    Sub(
        "Изменение масштаба",
        &[
            // Ярлыки ⌘> и ⌘< — в menu_look: Tauri их не задаёт.
            On("view.zoomIn", "Увеличить масштаб", None),
            On("view.zoomOut", "Уменьшить масштаб", None),
            On("view.actualSize", "Реальный размер", Some("CmdOrCtrl+0")),
            Sep,
            Check("view.fitSlide", "Подогнать размер слайда", Some("CmdOrCtrl+Alt+0")),
            Check("view.autoCenter", "Автоцентрировать", None),
            Sep,
            On("view.zoomSelection", "Изменить масштаб до выбранного", Some("CmdOrCtrl+Shift+0")),
            On("view.zoomContent", "Изменить масштаб под размер содержимого", Some("CmdOrCtrl+Alt+Shift+0")),
        ],
    ),
    Sep,
    Off("Показать предупреждения"),
    Off("Показать статус синхронизации"),
    Sep,
    Sys("Перейти в полноэкранный режим"),
    Sep,
    On("view.toolbar", "Скрыть панель инструментов", Some("CmdOrCtrl+Alt+T")),
    On("view.customizeToolbar", "Настроить панель инструментов…", None),
];

const HEADER_ROWS: &[Node] = &[Check("table.headerRows.0", "0", None), Check("table.headerRows.1", "1", None), Check("table.headerRows.2", "2", None), Check("table.headerRows.3", "3", None), Check("table.headerRows.4", "4", None), Check("table.headerRows.5", "5", None)];
const HEADER_COLUMNS: &[Node] = &[Check("table.headerColumns.0", "0", None), Check("table.headerColumns.1", "1", None), Check("table.headerColumns.2", "2", None), Check("table.headerColumns.3", "3", None), Check("table.headerColumns.4", "4", None), Check("table.headerColumns.5", "5", None)];
const FOOTER_ROWS: &[Node] = &[Check("table.footerRows.0", "0", None), Check("table.footerRows.1", "1", None), Check("table.footerRows.2", "2", None), Check("table.footerRows.3", "3", None), Check("table.footerRows.4", "4", None), Check("table.footerRows.5", "5", None)];
const SLIDE: &[Node] = &[
    On("insert.slide", "Новый слайд", Some("CmdOrCtrl+Shift+N")),
    Sep,
    On("slide.skip", "Пропустить", Some("CmdOrCtrl+Shift+H")),
    Sep,
    On("slide.expand", "Развернуть", None),
    On("slide.expandAll", "Развернуть все", None),
    On("slide.collapse", "Свернуть", None),
    On("slide.collapseAll", "Свернуть все", None),
    Sep,
    On("slide.numbersOnAll", "Показывать номера слайдов на всех слайдах", None),
    Sep,
    Off("Скопировать направляющие"),
    Off("Вставить направляющие"),
    Sep,
    Sub(
        "Переход",
        &[
            On("slide.goNext", "Следующий слайд", None),
            On("slide.goPrevious", "Предыдущий слайд", None),
            Sep,
            On("slide.goFirst", "Первый слайд", None),
            On("slide.goLast", "Последний слайд", None),
            Sep,
            On("slide.goTo", "Слайд…", Some("CmdOrCtrl+Ctrl+G")),
        ],
    ),
];
const FORMAT: &[Node] = &[
    Sub(
        "Шрифт",
        &[
            On("format.showFonts", "Показать шрифты", None),
            Sep,
            Check("format.bold", "Жирный", Some("CmdOrCtrl+B")),
            Check("format.italic", "Курсив", Some("CmdOrCtrl+I")),
            Check("format.underline", "Подчеркнутый", Some("CmdOrCtrl+U")),
            Check("format.strikethrough", "Зачеркнутый", None),
            Sep,
            On("format.fontBigger", "Увеличить", Some("CmdOrCtrl+=")),
            On("format.fontSmaller", "Уменьшить", Some("CmdOrCtrl+-")),
            Sep,
            On("format.replaceFonts", "Заменить шрифты…", None),
            Sep,
            Sub("Межзнаковый интервал", &[On("format.spacing.none", "Не применять", None), On("format.spacing.tighter", "Уменьшить", Some("Alt+CmdOrCtrl+[")), On("format.spacing.looser", "Увеличить", Some("Alt+CmdOrCtrl+]"))]),
            Sub(
                "Лигатура",
                &[Check("format.ligature.default", "По умолчанию", None), Check("format.ligature.none", "Не применять", None), Check("format.ligature.all", "Использовать все", None)],
            ),
            Sub(
                "Базовая линия",
                &[
                    Check("format.baseline.default", "По умолчанию", None),
                    Check("format.baseline.super", "Надстрочная", Some("Ctrl+CmdOrCtrl+NumpadAdd")),
                    Check("format.baseline.sub", "Подстрочная", Some("Ctrl+CmdOrCtrl+-")),
                    On("format.baseline.raise", "Поднять", None),
                    On("format.baseline.lower", "Опустить", None),
                ],
            ),
            Sub(
                "Прописные",
                &[
                    Check("format.caps.none", "Нет", None),
                    Check("format.caps.all", "Все прописные", None),
                    Check("format.caps.small", "Малые прописные", None),
                    Check("format.caps.title", "Для заголовков (англ. формат)", None),
                    Check("format.caps.start", "Каждое слово с прописной", None),
                ],
            ),
        ],
    ),
    Sub(
        "Текст",
        &[
            Check("format.alignLeft", "Выровнять по левому краю", None),
            Check("format.alignCenter", "Выровнять по центру", None),
            Check("format.alignRight", "Выровнять по правому краю", None),
            Check("format.alignJustify", "Выровнять по ширине", None),
            Check("format.alignAuto", "Автовыровнять ячейки таблицы", None),
            Sep,
            On("format.indentMore", "Увеличить отступ", None),
            On("format.indentLess", "Уменьшить отступ", None),
            // Только с языком справа налево в системе (`RIGHT_TO_LEFT_ONLY`).
            On(REVERSE_DIRECTION, "Изменить направление текста", None),
        ],
    ),
    Sep,
    Sub(
        "Таблица",
        &[
            On("table.addRowAbove", "Добавить строку выше", None),
            On("table.addRowBelow", "Добавить строку ниже", None),
            Sep,
            On("table.addColumnBefore", "Добавить столбец слева", None),
            On("table.addColumnAfter", "Добавить столбец справа", None),
            Sep,
            On("table.deleteRows", "Удалить строку", None),
            On("table.deleteColumns", "Удалить столбец", None),
            Sep,
            Sub("Строки заголовков", HEADER_ROWS),
            Sub("Столбцы заголовков", HEADER_COLUMNS),
            Sub("Строки итогов", FOOTER_ROWS),
            Sep,
            On("table.fitRows", "Подогнать размер строки под размер содержимого", None),
            On("table.fitColumns", "Подогнать размер столбца под размер содержимого", None),
            Sep,
            On("table.distributeRows", "Выровнять высоту строк", None),
            On("table.distributeColumns", "Выровнять ширину столбцов", None),
            Sep,
            Sub(
                "Выбрать",
                &[
                    On("table.selectRow", "Строку", None),
                    On("table.selectColumn", "Столбец", None),
                    Sep,
                    On("table.selectFirstInRow", "Первое значение в строке", None),
                    On("table.selectLastInRow", "Последнее значение в строке", None),
                    Sep,
                    On("table.selectFirstInColumn", "Первое значение в столбце", None),
                    On("table.selectLastInColumn", "Последнее значение в столбце", None),
                    Sep,
                    On("table.selectToFirstInRow", "Всю область до первого значения в строке", None),
                    On("table.selectToLastInRow", "Всю область до последнего значения в строке", None),
                    Sep,
                    On("table.selectToFirstInColumn", "Всю область до первого значения в столбце", None),
                    On("table.selectToLastInColumn", "Всю область до последнего значения в столбце", None),
                ],
            ),
            Sep,
            Sub(
                "Автозаполнение ячейки",
                &[
                    Off("Автозаполнить…"),
                    Sep,
                    Off("Автозаполнить вправо"),
                    Off("Автозаполнить влево"),
                    Off("Автозаполнить вниз"),
                    Off("Автозаполнить вверх"),
                    Sep,
                    Off("Автозаполнить из строки выше"),
                    Off("Автозаполнить из предыдущего столбца"),
                ],
            ),
            Sep,
            On("table.merge", "Объединить ячейки", None),
            On("table.unmerge", "Разъединить ячейки", None),
            Sep,
            On("table.toText", "Преобразовать в текст", None),
        ],
    ),
    Sub(
        "Диаграмма",
        &[
            Sub(
                "Тип диаграммы",
                &[
                    Off("2D‑столбчатая"),
                    Off("2D‑столбчатая (сложенная)"),
                    Off("2D‑полосчатая"),
                    Off("2D‑полосчатая (сложенная)"),
                    Off("2D‑линейная"),
                    Off("2D‑площадная"),
                    Off("2D‑площадная (сложенная)"),
                    Off("2D‑лепестковая"),
                    Off("2D‑круговая"),
                    Off("2D-кольцевая"),
                    Off("2D‑рассеивания"),
                    Off("2D‑пузырьковая"),
                    Off("2D‑смешанная"),
                    Off("2D‑двухосная"),
                    Sep,
                    Off("3D‑столбчатая"),
                    Off("3D‑столбчатая (сложенная)"),
                    Off("3D‑полосчатая"),
                    Off("3D‑полосчатая (сложенная)"),
                    Off("3D‑линейная"),
                    Off("3D‑площадная"),
                    Off("3D‑площадная (сложенная)"),
                    Off("3D‑круговая"),
                    Sep,
                    Off("Интерактивная столбчатая"),
                    Off("Интерактивная полосчатая"),
                    Off("Интерактивная рассеивания"),
                    Off("Интерактивная пузырьковая"),
                ],
            ),
            Sep,
            Off("Показать Редактор данных диаграммы"),
            Sep,
            Off("Показать заголовок"),
            Off("Показать легенду"),
            Off("Показать границы"),
            Sep,
            Off("Показать название оси Y"),
            Off("Показать метки оси Y"),
            Off("Показать заголовок оси Y 2"),
            Off("Показать метки оси Y 2"),
            Sep,
            Off("Показать название оси X"),
            Off("Показать метки оси X"),
            Sep,
            Off("Показать названия серий данных"),
            Off("Показать метки значений серий"),
        ],
    ),
    Sub(
        "Фигуры и линии",
        &[
            On("format.editPoints", "Разрешить изменения", None),
            Off("Создать траекторию из формы"),
            On("format.resetHandles", "Сбросить манипуляторы текста и объекта", None),
            On("format.breakApart", "Разъединить", None),
            On("format.saveToMyShapes", "Сохранить в Моих фигурах", None),
            Sep,
            On("format.combine.unite", "Объединить фигуры", None),
            On("format.combine.intersect", "Пересечение фигур", None),
            On("format.combine.subtract", "Вычесть фигуры", None),
            On("format.combine.exclude", "Исключить фигуры", None),
            Sep,
            On("format.pointSharp", "Сделать острой вершиной", None),
            On("format.pointRound", "Сделать округлой вершиной", None),
            On("format.pointBezier", "Сделать вершиной Безье", None),
            Sep,
            On("format.toggleLineType", "Переключить тип линии", None),
        ],
    ),
    Sub(
        "Изображение",
        &[
            On("format.editMask", "Править маску", None),
            On("format.resetMask", "Сбросить маску", None),
            Sub(
                "Маскировать фигурой",
                &[
                    On("format.maskShape.rectangle", "Прямоугольник", None),
                    On("format.maskShape.roundedRectangle", "Закругленный прямоугольник", None),
                    On("format.maskShape.ellipse", "Овал", None),
                    On("format.maskShape.triangle", "Треугольник", None),
                    On("format.maskShape.rightTriangle", "Прямоугольный треугольник", None),
                    On("format.maskShape.arrow", "Стрелка", None),
                    On("format.maskShape.doubleArrow", "Двойная стрелка", None),
                    On("format.maskShape.diamond", "Ромб", None),
                    On("format.maskShape.quoteBubble", "Облачко с цитатой", None),
                    On("format.maskShape.callout", "Прямоугольный комментарий", None),
                    On("format.maskShape.star", "Звезда", None),
                    On("format.maskShape.polygon", "Многоугольник", None),
                ],
            ),
            Sep,
            On("format.removeBackground", "Удалить фон", None),
            On("format.resetBackground", "Сбросить фон", None),
        ],
    ),
    Sub("Фильм", &[On("format.optimizeMovie", "Оптимизировать для iPhone и iPad", None)]),
    Sep,
    On("format.copyStyle", "Скопировать стиль", Some("CmdOrCtrl+Alt+C")),
    On("format.pasteStyle", "Вставить стиль", Some("CmdOrCtrl+Alt+V")),
    On("format.copyAnimation", "Скопировать анимацию", None),
    On("format.pasteAnimation", "Вставить анимацию", None),
    Sep,
    On("format.highlightRules", "Выделение по условию…", None),
    Sep,
    // У объекта со ссылкой вместо «Добавить ссылку» — «Редактировать ссылку» (прячет menu_look::show_link_edit).
    // Cmd‑K, как у Keynote, ставит ссылку «Следующий слайд»; у объекта со ссылкой — открывает её окно.
    Sub("Добавить ссылку", &[On("format.link.slide", "Слайд", Some("CmdOrCtrl+K")), On("format.link.web", "Веб‑страница", None), On("format.link.email", "E‑mail", None), On("format.link.phone", "Номер телефона", None)]),
    On(EDIT_LINK, "Редактировать ссылку", Some("CmdOrCtrl+K")),
    On("format.removeLink", "Удалить ссылку", None),
    Sep,
    On("format.reapplyLayout", "Повторно применить макет к слайду", None),
    Sub(
        "Дополнения",
        &[
            Off("Создать стиль"),
            Sep,
            Off("Определить как заполнитель текста"),
            Off("Определить как заполнитель для медиафайлов"),
            Sep,
            Off("Сделать оформлением текстового блока по умолчанию"),
        ],
    ),
];
const ARRANGE: &[Node] = &[
    On("arrange.forward", "Вперед", Some("CmdOrCtrl+Alt+Shift+F")),
    On("arrange.front", "На передний план", Some("CmdOrCtrl+Shift+F")),
    On("arrange.backward", "Назад", Some("CmdOrCtrl+Alt+Shift+B")),
    On("arrange.back", "На задний план", Some("CmdOrCtrl+Shift+B")),
    Sep,
    Sub(
        "Выравнивание объектов",
        &[
            On("arrange.alignLeft", "Слева", None),
            On("arrange.alignCenter", "По центру", None),
            On("arrange.alignRight", "Справа", None),
            Sep,
            On("arrange.alignTop", "Сверху", None),
            On("arrange.alignMiddle", "По середине", None),
            On("arrange.alignBottom", "Снизу", None),
        ],
    ),
    Sub(
        "Распределение объектов",
        &[
            On("arrange.distributeH", "Горизонтально", None),
            On("arrange.distributeV", "Вертикально", None),
            On("arrange.distributeEven", "Равномерно", None),
        ],
    ),
    Sep,
    On("arrange.flipH", "Перевернуть горизонтально", None),
    On("arrange.flipV", "Перевернуть вертикально", None),
    Sep,
    On("arrange.lock", "Закрепить", Some("CmdOrCtrl+L")),
    On("arrange.unlock", "Открепить", Some("CmdOrCtrl+Alt+L")),
    Sep,
    On("arrange.group", "Сгруппировать", Some("CmdOrCtrl+Alt+G")),
    On("arrange.ungroup", "Разгруппировать", Some("CmdOrCtrl+Alt+Shift+G")),
];
const HELP: &[Node] = &[
    Off("Справка MyKeynote"),
    On("help.shortcuts", "Сочетания клавиш", None),
    Off("Справка по формулам и функциям"),
    Sep,
    Off("Что нового в MyKeynote"),
    Sep,
    Off("Сервис и поддержка"),
];

/// «Изменить направление текста» Keynote.
pub const REVERSE_DIRECTION: &str = "format.reverseDirection";

/// Пункты, которых, как у Keynote, нет без языка справа налево в системе.
const RIGHT_TO_LEFT_ONLY: &[&str] = &[REVERSE_DIRECTION];

/// Пункт виден в меню: пункты письма справа налево — только с таким языком в системе.
fn shown(n: &Node, right_to_left: bool) -> bool {
    right_to_left || !matches!(n, On(id, _, _) | Check(id, _, _) if RIGHT_TO_LEFT_ONLY.contains(id))
}

/// Пункты меню из дерева. `Off` — серые и без ярлыка: чужие сочетания не перехватываем.
fn build<R: Runtime>(app: &AppHandle<R>, nodes: &[Node]) -> tauri::Result<Vec<MenuItemKind<R>>> {
    let right_to_left = crate::windows::writing_direction::right_to_left_languages();
    nodes
        .iter()
        .filter(|n| shown(n, right_to_left))
        .map(|n| {
            Ok(match n {
                On(id, label, accel) => MenuItem::with_id(app, *id, *label, true, *accel)?.kind(),
                Check(id, label, accel) => CheckMenuItem::with_id(app, *id, *label, true, false, *accel)?.kind(),
                Off(label) => MenuItem::new(app, *label, false, None::<&str>)?.kind(),
                Sys(label) => system_item(app, label)?.kind(),
                // Действие ставит `menu_look::apply` после установки меню.
                Native(label, _) => MenuItem::new(app, *label, true, None::<&str>)?.kind(),
                Sep => PredefinedMenuItem::separator(app)?.kind(),
                Sub(label, children) => submenu(app, label, children)?.kind(),
            })
        })
        .collect()
}

/// Системный пункт macOS по подписи из `SYSTEM_KEYS`.
fn system_item<R: Runtime>(app: &AppHandle<R>, label: &'static str) -> tauri::Result<PredefinedMenuItem<R>> {
    let text = Some(system_label(label));
    match label {
        "Вырезать" => PredefinedMenuItem::cut(app, text),
        "Скопировать" => PredefinedMenuItem::copy(app, text),
        "Вставить" => PredefinedMenuItem::paste(app, text),
        "Выбрать все" => PredefinedMenuItem::select_all(app, text),
        // Закрывает окно в фокусе тем же путём, что кнопка окна (вопросы черновика — `windows::logic`).
        "Закрыть" => PredefinedMenuItem::close_window(app, text),
        "Перейти в полноэкранный режим" => PredefinedMenuItem::fullscreen(app, text),
        _ => unreachable!("нет системного пункта «{label}»"),
    }
}

/// Пункты с действием системы для текста: (путь подменю от строки меню, подпись, действие).
pub(crate) fn native_items() -> Vec<(Vec<&'static str>, &'static str, &'static str)> {
    fn walk(path: &mut Vec<&'static str>, nodes: &[Node], out: &mut Vec<(Vec<&'static str>, &'static str, &'static str)>) {
        for n in nodes {
            match n {
                Native(label, action) => out.push((path.clone(), label, action)),
                Sub(label, children) => {
                    path.push(label);
                    walk(path, children, out);
                    path.pop();
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for (menu, tree) in [("Правка", EDIT), ("Вид", VIEW)] {
        walk(&mut vec![menu], tree, &mut out);
    }
    out
}

fn submenu<R: Runtime>(app: &AppHandle<R>, label: &str, nodes: &[Node]) -> tauri::Result<Submenu<R>> {
    let items = build(app, nodes)?;
    let refs: Vec<&dyn IsMenuItem<R>> = items.iter().map(|i| i as &dyn IsMenuItem<R>).collect();
    Submenu::with_items(app, label, true, &refs)
}

/// Пункт меню по id в любом подменю (`Menu::get` ищет только в самой строке меню).
pub fn find_item<R: Runtime>(app: &AppHandle<R>, id: &str) -> Option<MenuItemKind<R>> {
    fn walk<R: Runtime>(items: Vec<MenuItemKind<R>>, id: &str) -> Option<MenuItemKind<R>> {
        items.into_iter().find_map(|i| {
            if i.id() == id {
                return Some(i);
            }
            i.as_submenu().and_then(|s| walk(s.items().ok()?, id))
        })
    }
    walk(app.menu()?.items().ok()?, id)
}

/// Окно в фокусе сообщает, какие пункты сейчас доступны и как они называются
/// («Пропустить» / «Не пропускать»), — как Keynote гасит пункты без выделения.
pub fn set_state<R: Runtime>(
    app: &AppHandle<R>,
    enabled: &std::collections::HashMap<String, bool>,
    titles: &std::collections::HashMap<String, String>,
    checked: &std::collections::HashMap<String, bool>,
) {
    for (id, on) in checked {
        if let Some(MenuItemKind::Check(i)) = find_item(app, id) {
            let _ = i.set_checked(*on);
        }
    }
    for (id, on) in enabled {
        match find_item(app, id) {
            Some(MenuItemKind::MenuItem(i)) => {
                let _ = i.set_enabled(*on);
            }
            Some(MenuItemKind::Check(i)) => {
                let _ = i.set_enabled(*on);
            }
            _ => {}
        }
    }
    for (id, title) in titles {
        if let Some(MenuItemKind::MenuItem(i)) = find_item(app, id) {
            let _ = i.set_text(title);
        }
    }
}

/// id всех пунктов-действий дерева.
#[cfg(test)]
fn ids(nodes: &[Node], out: &mut Vec<(&'static str, &'static str)>) {
    for n in nodes {
        match n {
            On(id, label, _) | Check(id, label, _) => out.push((id, label)),
            Sub(_, children) => ids(children, out),
            _ => {}
        }
    }
}

const PLAY: &[Item] = &[
    (crate::show::PLAY_START, "Воспроизвести слайд-шоу", Some("CmdOrCtrl+Alt+P")),
    (crate::show::PLAY_RECORDING, "Воспроизвести запись слайд-шоу", None),
];

fn refs<R: Runtime>(items: &[MenuItem<R>]) -> Vec<&dyn IsMenuItem<R>> {
    items.iter().map(|i| i as &dyn IsMenuItem<R>).collect()
}

pub fn install<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let items = |list: &[Item]| -> tauri::Result<Vec<MenuItem<R>>> {
        list.iter().map(|(id, label, accel)| MenuItem::with_id(app, *id, *label, true, *accel)).collect()
    };

    let app_menu = Submenu::with_items(
        app,
        "MyKeynote",
        true,
        &[
            &PredefinedMenuItem::about(app, Some("О MyKeynote"), None)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "app.settings", "Настройки…", true, Some("CmdOrCtrl+Comma"))?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::hide(app, Some(system_label("Скрыть MyKeynote")))?,
            &MenuItem::with_id(app, QUIT, "Завершить MyKeynote", true, Some("CmdOrCtrl+Q"))?,
        ],
    )?;
    let file = build(app, FILE)?;
    // «Открыть недавние» — сразу под «Открыть…», как у Keynote.
    let recent = crate::recent::submenu(app)?;
    let mut file_items: Vec<&dyn IsMenuItem<R>> = file.iter().map(|i| i as &dyn IsMenuItem<R>).collect();
    file_items.insert(2, &recent);
    let file_menu = Submenu::with_items(app, "Файл", true, &file_items)?;

    let edit_menu = submenu(app, "Правка", EDIT)?;

    let insert_menu = submenu(app, "Вставить", INSERT)?;

    let slide_menu = submenu(app, "Слайд", SLIDE)?;
    let format_menu = submenu(app, "Формат", FORMAT)?;
    let arrange_menu = submenu(app, "Расстановка", ARRANGE)?;

    // Порядок меню — как в Keynote.
    let view_menu = submenu(app, "Вид", VIEW)?;
    let play = items(PLAY)?;
    // Режим показа — настройка приложения, как в Keynote: «В полноэкранном режиме» или «В окне».
    let windowed = crate::show::windowed_mode(app);
    let mode_full = CheckMenuItem::with_id(app, crate::show::MODE_FULLSCREEN, "В полноэкранном режиме", true, !windowed, None::<&str>)?;
    let mode_window = CheckMenuItem::with_id(app, crate::show::MODE_WINDOW, "В окне", true, windowed, None::<&str>)?;
    let play_sep = PredefinedMenuItem::separator(app)?;
    let rehearse_sep = PredefinedMenuItem::separator(app)?;
    let record_sep = PredefinedMenuItem::separator(app)?;
    let rehearse = MenuItem::with_id(app, crate::show::PLAY_REHEARSE, "Опробовать слайд-шоу", true, None::<&str>)?;
    let record = MenuItem::with_id(app, crate::show::PLAY_RECORD, "Записать слайд-шоу…", true, None::<&str>)?;
    let clear_recording = MenuItem::with_id(app, crate::show::PLAY_CLEAR_RECORDING, "Очистить запись…", false, None::<&str>)?;
    // Докладчик при показе «В окне», как в Keynote: пункт сам говорит «Показать» или «Скрыть».
    let presenter_sep = PredefinedMenuItem::separator(app)?;
    let presenter_title = crate::show::presenter_menu_title(crate::show::presenter_in_window(app));
    let presenter_item = MenuItem::with_id(app, crate::show::PRESENTER_IN_WINDOW, presenter_title, true, None::<&str>)?;
    let customize = MenuItem::with_id(app, crate::show::PLAY_CUSTOMIZE_PRESENTER, "Настроить экран докладчика…", true, None::<&str>)?;
    // Состав и порядок — как в Keynote.
    let mut play_items = refs(&play);
    play_items.extend([&play_sep as &dyn IsMenuItem<R>, &mode_full, &mode_window, &record_sep, &record, &clear_recording, &rehearse_sep, &rehearse, &presenter_sep, &presenter_item, &customize]);
    let play_menu = Submenu::with_items(app, "Воспроизведение", true, &play_items)?;
    let window_menu = Submenu::with_items(app, "Окно", true, &[&PredefinedMenuItem::minimize(app, Some(system_label("Свернуть")))?])?;

    let help_menu = submenu(app, "Справка", HELP)?;

    let menu = Menu::with_items(
        app,
        &[&app_menu, &file_menu, &edit_menu, &insert_menu, &slide_menu, &format_menu, &arrange_menu, &view_menu, &play_menu, &window_menu, &help_menu],
    )?;
    app.set_menu(menu)?;
    // Меню «Окно» и «Справка» назначаются системными после установки строки меню:
    // раньше у подменю ещё нет своего NSMenu. У «Справки» macOS сама добавляет поле «Поиск».
    // Ставим следом за строкой меню, в той же очереди главного потока.
    #[cfg(target_os = "macos")]
    app.run_on_main_thread(crate::appkit_guard::guarded("menu::install", move || {
        let _ = window_menu.set_as_windows_menu_for_nsapp();
        let _ = help_menu.set_as_help_menu_for_nsapp();
        crate::menu_look::apply();
    }))?;
    // Пункты записи без записи серые с самого начала.
    crate::show::refresh_play_menu(app);
    // Пункт получает окно редактора в фокусе (см. `windows::route_menu`).
    app.on_menu_event(|app, event| {
        let _ = crate::appkit_guard::catch("меню", || crate::windows::route_menu(app, event.id().as_ref()));
    });
    Ok(())
}

/// Строка окна «Сочетания клавиш»: меню верхнего уровня, пункт и его сочетание значками macOS.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Shortcut {
    pub menu: &'static str,
    pub item: &'static str,
    pub keys: String,
}

/// Системные пункты (их сочетания задаёт macOS) — по меню.
const SYSTEM_KEYS: &[(&str, &str, &str)] = &[
    ("MyKeynote", "Настройки…", "⌘,"),
    ("MyKeynote", "Скрыть MyKeynote", "⌘H"),
    ("MyKeynote", "Завершить MyKeynote", "⌘Q"),
    ("Правка", "Вырезать", "⌘X"),
    ("Правка", "Скопировать", "⌘C"),
    ("Правка", "Вставить", "⌘V"),
    ("Правка", "Выбрать все", "⌘A"),
    ("Файл", "Закрыть", "⌘W"),
    ("Окно", "Свернуть", "⌘M"),
    ("Вид", "Перейти в полноэкранный режим", "⌃⌘F"),
];

/// Подпись системного пункта по-русски, как у Keynote: без неё Tauri пишет английскую («Cut», «Copy»).
/// Берётся из `SYSTEM_KEYS`, чтобы меню и окно «Сочетания клавиш» не разошлись.
fn system_label(item: &'static str) -> &'static str {
    SYSTEM_KEYS.iter().find(|(_, i, _)| *i == item).map(|(_, i, _)| *i).expect("системный пункт есть в SYSTEM_KEYS")
}

/// Сочетание Tauri («CmdOrCtrl+Shift+N») значками, как его пишет меню macOS: «⇧⌘N».
pub fn key_glyphs(accel: &str) -> String {
    let mut parts: Vec<&str> = accel.split('+').collect();
    let key = parts.pop().unwrap_or_default();
    let has = |m: &[&str]| parts.iter().any(|p| m.contains(p));
    let mut out = String::new();
    for (names, glyph) in [(&["Ctrl", "Control"][..], "⌃"), (&["Alt", "Option"][..], "⌥"), (&["Shift"][..], "⇧"), (&["CmdOrCtrl", "Cmd", "Command", "Super"][..], "⌘")] {
        if has(names) {
            out.push_str(glyph);
        }
    }
    out.push_str(match key {
        "Period" => ".",
        "Comma" => ",",
        "Plus" | "NumpadAdd" => "+",
        "Minus" => "-",
        "Enter" => "↩",
        "Backquote" => "`",
        k => k,
    });
    out.to_uppercase()
}

/// Все сочетания клавиш строки меню — в порядке меню, как в справке Keynote.
pub fn shortcuts() -> Vec<Shortcut> {
    fn tree(menu: &'static str, nodes: &[Node], out: &mut Vec<Shortcut>) {
        let right_to_left = crate::windows::writing_direction::right_to_left_languages();
        for n in nodes.iter().filter(|n| shown(n, right_to_left)) {
            match n {
                On(_, item, Some(accel)) | Check(_, item, Some(accel)) => out.push(Shortcut { menu, item, keys: key_glyphs(accel) }),
                // Пункты без своего ярлыка — место для ярлыка из `menu_look`.
                On(_, item, None) | Check(_, item, None) => out.push(Shortcut { menu, item, keys: String::new() }),
                Sys(item) => out.extend(SYSTEM_KEYS.iter().filter(|(m, i, _)| *m == menu && i == item).map(|(m, item, keys)| Shortcut { menu: m, item, keys: (*keys).to_string() })),
                Native(item, _) => out.push(Shortcut { menu, item, keys: String::new() }),
                Sub(_, children) => tree(menu, children, out),
                _ => {}
            }
        }
    }
    let flat = |menu: &'static str, list: &[Item], out: &mut Vec<Shortcut>| {
        out.extend(list.iter().map(|(_, item, accel)| Shortcut { menu, item, keys: accel.map(key_glyphs).unwrap_or_default() }));
    };
    let system = |menu: &str, out: &mut Vec<Shortcut>| {
        out.extend(SYSTEM_KEYS.iter().filter(|(m, ..)| *m == menu).map(|(m, item, keys)| Shortcut { menu: m, item, keys: (*keys).to_string() }));
    };
    let mut out = Vec::new();
    system("MyKeynote", &mut out);
    tree("Файл", FILE, &mut out);
    tree("Правка", EDIT, &mut out);
    tree("Вставить", INSERT, &mut out);
    tree("Слайд", SLIDE, &mut out);
    tree("Формат", FORMAT, &mut out);
    tree("Расстановка", ARRANGE, &mut out);
    tree("Вид", VIEW, &mut out);
    flat("Воспроизведение", PLAY, &mut out);
    system("Окно", &mut out);
    #[cfg(target_os = "macos")]
    for (menu, item, keys) in crate::menu_look::keys() {
        if let Some(s) = out.iter_mut().find(|s| s.menu == menu && s.item == item && s.keys.is_empty()) {
            s.keys = keys;
        }
    }
    out.retain(|s| !s.keys.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn направление_текста_только_с_языком_справа_налево() {
        let item = On(REVERSE_DIRECTION, "Изменить направление текста", None);
        assert!(!shown(&item, false), "без языка справа налево пункта нет, как у Keynote");
        assert!(shown(&item, true));
        assert!(shown(&On("format.indentLess", "Уменьшить отступ", None), false));
        // Последний в «Формат › Текст», после «Уменьшить отступ», как у Keynote.
        let Some(Sub(_, text)) = FORMAT.iter().find(|n| matches!(n, Sub("Текст", _))) else { panic!("нет «Текст»") };
        let ids: Vec<&str> = text.iter().filter_map(|n| if let On(id, ..) | Check(id, ..) = n { Some(*id) } else { None }).collect();
        assert_eq!(ids[ids.len() - 2..], ["format.indentLess", REVERSE_DIRECTION]);
    }

    #[test]
    fn системные_пункты_подписаны_по_русски() {
        for item in ["Скрыть MyKeynote", "Вырезать", "Скопировать", "Вставить", "Выбрать все", "Свернуть", "Перейти в полноэкранный режим"] {
            assert_eq!(system_label(item), item);
        }
    }

    #[test]
    fn сочетание_пишется_значками_macos() {
        assert_eq!(key_glyphs("CmdOrCtrl+Shift+N"), "⇧⌘N");
        // «Надстрочная» — ⌃⌘+, как у Keynote.
        assert!(shortcuts().iter().any(|s| s.item == "Надстрочная" && s.keys == "⌃⌘+"));
        assert_eq!(key_glyphs("CmdOrCtrl+Alt+Shift+G"), "⌥⇧⌘G");
        assert_eq!(key_glyphs("CmdOrCtrl+Ctrl+G"), "⌃⌘G");
        assert_eq!(key_glyphs("CmdOrCtrl+Shift+Period"), "⇧⌘.");
        assert_eq!(key_glyphs("CmdOrCtrl+0"), "⌘0");
        assert_eq!(key_glyphs("CmdOrCtrl+Enter"), "⌘↩");
        assert_eq!(key_glyphs("Ctrl+Shift+Backquote"), "⌃⇧`");
    }

    #[test]
    fn подменю_линия_как_у_keynote_перо_за_разделителем_с_сочетанием() {
        let Some(Sub(_, items)) = INSERT.iter().find(|n| matches!(n, Sub("Линия", _))) else { panic!("нет подменю «Линия»") };
        let pen = items.iter().position(|n| matches!(n, On("insert.pen", _, _))).expect("нет пера");
        assert!(matches!(items[pen - 1], Sep), "перед «Рисовать пером» — разделитель");
        assert!(matches!(items[pen], On(_, _, Some("CmdOrCtrl+Alt+Shift+P"))), "у пера — ⌥⇧⌘P");
    }

    #[test]
    fn список_сочетаний_по_меню() {
        let all = shortcuts();
        let has = |menu: &str, item: &str, keys: &str| all.iter().any(|s| s.menu == menu && s.item == item && s.keys == keys);
        assert!(has("Файл", "Сохранить…", "⌘S"));
        assert!(has("Слайд", "Новый слайд", "⇧⌘N"));
        assert!(has("Формат", "Жирный", "⌘B"));
        assert!(has("Правка", "Скопировать", "⌘C"));
        assert!(has("Формат", "Показать шрифты", "⌘T"));
        assert!(has("Формат", "Автовыровнять ячейки таблицы", "⌥⌘U"));
        assert!(all.iter().all(|s| !s.keys.is_empty()), "в списке только пункты с сочетанием");
        assert!(!all.iter().any(|s| s.item == "Сочетания клавиш"));
    }

    /// Каждый пункт меню известен окну: id есть в `MenuId` (`app/src/core/menu.ts`).
    #[test]
    fn пункты_меню_известны_окну() {
        let ts = include_str!("../../src/core/menu.ts");
        let mut all: Vec<(&str, &str)> = PLAY.iter().map(|(id, label, _)| (*id, *label)).collect();
        for tree in [FILE, EDIT, INSERT, SLIDE, FORMAT, ARRANGE, VIEW, HELP] {
            ids(tree, &mut all);
        }
        let mut seen = std::collections::HashSet::new();
        for (id, label) in all {
            assert!(ts.contains(&format!("\"{id}\"")), "пункт «{label}» ({id}) не описан в MenuId");
            assert!(seen.insert(id), "id {id} повторяется");
        }
    }

    fn labels(nodes: &[Node]) -> Vec<&'static str> {
        nodes
            .iter()
            .map(|n| match n {
                On(_, l, _) | Check(_, l, _) | Off(l) | Sys(l) | Native(l, _) | Sub(l, _) => *l,
                Sep => "—",
            })
            .collect()
    }

    /// «Файл» — как у Keynote: состав, порядок, разделители; пунктов, которых у нас ещё нет, нет вовсе.
    /// «Открыть недавние» встаёт третьим при сборке меню (`recent::submenu`).
    #[test]
    fn файл_как_у_keynote() {
        assert_eq!(
            labels(FILE).join("|"),
            "Новый…|Новый…|Открыть…|—|Закрыть|Закрыть все|Сохранить…|Сохранить как…|Дублировать|Переименовать…|Переместить в…|Вернуть к версии|—|Поделиться…|Настройки действий…|—|Экспортировать в|—|Уменьшить размер файла…|Дополнения|—|Задать пароль…|—|Изменить тему…|Сохранить тему…|—|Напечатать…"
        );
        let Some(Sub(_, export)) = FILE.iter().find(|n| matches!(n, Sub("Экспортировать в", _))) else { panic!("нет «Экспортировать в»") };
        assert_eq!(labels(export).join("|"), "PDF…|PowerPoint…|Фильм…|Изображения…");
        let Some(Sub(_, advanced)) = FILE.iter().find(|n| matches!(n, Sub("Дополнения", _))) else { panic!("нет «Дополнения»") };
        assert_eq!(labels(advanced).join("|"), "Изменить тип файла|Язык и регион…");
        let Some(Sub(_, kinds)) = advanced.iter().find(|n| matches!(n, Sub("Изменить тип файла", _))) else { panic!("нет «Изменить тип файла»") };
        assert_eq!(labels(kinds).join("|"), "Один файл|Пакет");
        let all = shortcuts();
        let has = |item: &str, keys: &str| all.iter().any(|s| s.menu == "Файл" && s.item == item && s.keys == keys);
        assert!(has("Новый…", "⌘N") && has("Новый…", "⌥⌘N") && has("Закрыть", "⌘W") && has("Закрыть все", "⌥⌘W") && has("Дублировать", "⇧⌘S") && has("Напечатать…", "⌘P"));
        assert!(!all.iter().any(|s| s.item == "Сохранить как…"), "у «Сохранить как…» нет сочетания: ⇧⌘S у «Дублировать»");
        assert!(matches!(FILE.iter().find(|n| matches!(n, Off("Настройки действий…"))), Some(_)), "«Настройки действий…» серый");
    }

    /// «Правка» и «Вид» — как у Keynote (MainMenu.nib): состав, порядок и разделители.
    #[test]
    fn правка_и_вид_как_у_keynote() {
        assert_eq!(
            labels(EDIT).join("|"),
            "Отменить|Повторить|—|Вырезать|Скопировать|Вставить|Вставить в текущем стиле|Вставить результаты формулы|Удалить|Очистить все|—|Дублировать выбранное|—|Выбрать все|Отменить выбор|Выбрать родительский объект|—|Удалить выделения и комментарии|—|Поиск|Правописание и грамматика|Замены|Преобразования|Речь"
        );
        assert_eq!(
            labels(VIEW).join("|"),
            "Показать панель вкладок|Показать все вкладки|—|Инспектор|—|Навигатор|Только слайд|Световой стол|Структура|—|Редактировать макеты слайдов|Показать заметки докладчика|—|Показать список объектов|—|Показать линейки|Направляющие|—|Комментарии|—|Скрыть курсоры участников|Показать панель «Действия»|—|Показать инструменты расстановки|Показать порядок анимации|Показать цвета|Показать настройку изображения|Показать браузер музыки|Показать браузер фото и видео|Показать предпросмотр видеотрансляции|—|Изменение масштаба|—|Показать предупреждения|Показать статус синхронизации|—|Перейти в полноэкранный режим|—|Скрыть панель инструментов|Настроить панель инструментов…"
        );
        let all = shortcuts();
        let has = |menu: &str, item: &str, keys: &str| all.iter().any(|s| s.menu == menu && s.item == item && s.keys == keys);
        assert!(has("Правка", "Вставить в текущем стиле", "⌥⇧⌘V"));
        assert!(has("Правка", "Отменить выбор", "⇧⌘A"));
        assert!(has("Вид", "Редактировать макеты слайдов", "⇧⌘E"));
        assert!(has("Вид", "Изменить масштаб до выбранного", "⇧⌘0"));
        assert!(has("Вид", "Перейти в полноэкранный режим", "⌃⌘F"));
        assert!(has("Вид", "Показать цвета", "⇧⌘C"));
        let natives = native_items();
        assert!(natives.iter().any(|(path, item, action)| path == &["Правка", "Речь"] && *item == "Начать проговаривание" && *action == "startSpeaking:"));
    }

    /// «Вставить» — как у Keynote 14.5 (снимки kn-none, kn-sub-*): состав, порядок, разделители, подменю, серые пункты.
    #[test]
    fn вставить_как_у_keynote() {
        assert_eq!(
            labels(INSERT).join("|"),
            "Разрыв строки|Разрыв столбца|—|Таблица|Диаграмма|Текстовый блок|Фигура|Линия|Выделение|Комментарий|Галерея изображений|Видео из интернета…|Видеотрансляция|Импортировать с iPhone или iPad|Запись звука|—|Формула|Уравнение…|—|Выбрать…"
        );
        let sub = |name: &str| match INSERT.iter().find(|n| matches!(n, Sub(l, _) if *l == name)) {
            Some(Sub(_, items)) => labels(items).join("|"),
            _ => panic!("нет подменю «{name}»"),
        };
        assert_eq!(sub("Таблица"), "С заголовками|Обычная|Простая|Сводная");
        assert_eq!(
            sub("Диаграмма"),
            "2D‑столбчатая|2D‑столбчатая (сложенная)|2D‑полосчатая|2D‑полосчатая (сложенная)|2D‑линейная|2D‑площадная|2D‑площадная (сложенная)|2D‑лепестковая|2D‑круговая|2D-кольцевая|2D‑рассеивания|2D‑пузырьковая|2D‑смешанная|2D‑двухосная|—|3D‑столбчатая|3D‑столбчатая (сложенная)|3D‑полосчатая|3D‑полосчатая (сложенная)|3D‑линейная|3D‑площадная|3D‑площадная (сложенная)|3D‑круговая|—|Интерактивная столбчатая|Интерактивная полосчатая|Интерактивная рассеивания|Интерактивная пузырьковая"
        );
        assert_eq!(
            sub("Фигура"),
            "Прямоугольник|Закругленный прямоугольник|Овал|Треугольник|Прямоугольный треугольник|Стрелка|Двойная стрелка|Ромб|Облачко с цитатой|Прямоугольный комментарий|Многоугольник|Звезда"
        );
        assert_eq!(sub("Линия"), "Линия|Линия со стрелкой|Линия с двумя стрелками|Соединительная прямая|Соединительная кривая|Угловая соединительная линия|—|Рисовать пером");
        assert_eq!(sub("Импортировать с iPhone или iPad"), "Снять фото|Отсканировать документы|Добавить зарисовку");
        assert_eq!(sub("Формула"), "Сумма|Среднее|Минимум|Максимум|Количество|Произведение|—|Редактировать формулу…");
        // Возможностей нет — пункт серый (список отличий от Keynote), а не пустышка.
        for off in ["Разрыв столбца", "Выделение", "Уравнение…"] {
            assert!(INSERT.iter().any(|n| matches!(n, Off(l) if *l == off)), "«{off}» серый");
        }
        let all = shortcuts();
        let has = |item: &str, keys: &str| all.iter().any(|s| s.menu == "Вставить" && s.item == item && s.keys == keys);
        assert!(has("Комментарий", "⇧⌘K") && has("Выбрать…", "⇧⌘V") && has("Рисовать пером", "⌥⇧⌘P"));
    }

    /// Верхний уровень меню — как у Keynote (снимки kn16m и MainMenu.nib).
    #[test]
    fn слайд_формат_расстановка_как_у_keynote() {
        assert_eq!(
            labels(SLIDE).join("|"),
            "Новый слайд|—|Пропустить|—|Развернуть|Развернуть все|Свернуть|Свернуть все|—|Показывать номера слайдов на всех слайдах|—|Скопировать направляющие|Вставить направляющие|—|Переход"
        );
        assert_eq!(
            labels(FORMAT).join("|"),
            "Шрифт|Текст|—|Таблица|Диаграмма|Фигуры и линии|Изображение|Фильм|—|Скопировать стиль|Вставить стиль|Скопировать анимацию|Вставить анимацию|—|Выделение по условию…|—|Добавить ссылку|Редактировать ссылку|Удалить ссылку|—|Повторно применить макет к слайду|Дополнения"
        );
        assert_eq!(
            labels(ARRANGE).join("|"),
            "Вперед|На передний план|Назад|На задний план|—|Выравнивание объектов|Распределение объектов|—|Перевернуть горизонтально|Перевернуть вертикально|—|Закрепить|Открепить|—|Сгруппировать|Разгруппировать"
        );
    }
}
