use serde::{Deserialize, Serialize};
use ts_rs::TS;

use mk_model::*;

/// Новое положение объекта (для перетаскивания и выравнивания).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ObjectFrame {
    pub id: ObjectId,
    pub frame: Frame,
}

/// Ссылки на стиль (списка, абзаца, символов) `from` становятся ссылками на `to`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ListStyleRename {
    pub from: String,
    pub to: String,
}

/// Край или середина для «Выровнять».
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AlignEdge {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

/// Направление для «Распределить».
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DistributeAxis {
    Horizontal,
    Vertical,
}

/// Команда изменения документа. Каждая команда атомарна: либо применяется
/// целиком, либо документ не меняется и возвращается ошибка.
///
/// Индексы (`index`, `to_index`) — позиция в итоговом списке; `None` — в конец.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Command {
    // --- Документ
    SetTitle { title: String },
    SetSlideSize { size: Size },
    /// Заменить тему целиком. Слайды с макетом, которого нет в новой теме,
    /// рисуются по первому макету темы.
    SetTheme { theme: Theme },
    /// Свои «Стили изображений» документа (после шести стилей Keynote) — весь список.
    SetImageStyles { styles: Vec<ObjectStyle> },
    /// Свои «Стили линии» документа (после стилей цветами акцента) — весь список.
    SetLineStyles { styles: Vec<ObjectStyle> },
    /// Стили сетки `grid` — весь список: своих стилей документа (`own`) или стилей темы
    /// («Вновь определить стиль из выбранного», «Удалить стиль» у стиля темы).
    SetObjectStyles { grid: ObjectStyleGrid, own: bool, styles: Vec<ObjectStyle> },
    /// «Стили списков» темы — весь список. `renames` — ссылки абзацев со старого имени
    /// на новое во всём документе: «Переименовать стиль», «Удалить стиль…» с заменой.
    SetListStyles {
        styles: Vec<NamedListStyle>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<ListStyleRename>>")]
        renames: Vec<ListStyleRename>,
    },
    /// «Стили абзацев» темы — весь список. `renames` — ссылки на стиль со старого имени на новое:
    /// «Переименовать стиль», «Удалить стиль…» с заменой. Правка стиля ложится и на стиль ролей с этим именем.
    SetParagraphStyles {
        styles: Vec<NamedParagraphStyle>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<ListStyleRename>>")]
        renames: Vec<ListStyleRename>,
    },
    /// «Стили символов» темы — весь список. Удалённый стиль снимается с текста, если нет замены в `renames`.
    SetCharStyles {
        styles: Vec<NamedCharStyle>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[ts(optional, as = "Option<Vec<ListStyleRename>>")]
        renames: Vec<ListStyleRename>,
    },
    /// «Сочетание клавиш» стиля: F1–F8 (`key` 1–8) или «Нет» (`None`). Клавиша другого стиля — ошибка.
    SetStyleShortcut {
        kind: StyleKind,
        style: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        key: Option<u8>,
    },
    /// «Настройки слайд-шоу» и «Тип презентации».
    SetShowSettings { settings: ShowSettings },
    /// «Язык и регион…»: язык и регион презентации.
    SetLocale { locale: DocumentLocale },
    /// «Записать слайд-шоу» (`Some`) и «Очистить запись» (`None`). Голос
    /// добавляют заранее медиафайлом (`add_audio`).
    SetRecording {
        #[serde(default)]
        recording: Option<ShowRecording>,
    },
    /// Вид окна документа (лента слайдов). Пишется в файл, но в историю отмены не встаёт.
    SetView { view: ViewSettings },

    // --- Слайды
    /// Новый слайд по макету темы (с копиями заполнителей).
    InsertSlide {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        index: Option<u32>,
        layout: LayoutId,
    },
    /// Готовый слайд целиком (агент, импорт, вставка из буфера). Id слайда
    /// не должен совпадать с существующим.
    AddSlide {
        slide: Slide,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        index: Option<u32>,
    },
    /// Копии слайдов сразу после оригиналов, с новыми id.
    DuplicateSlides { slides: Vec<SlideId> },
    DeleteSlides { slides: Vec<SlideId> },
    /// Переставить слайды (сохраняя их взаимный порядок) так, чтобы первый
    /// из них оказался на позиции `to_index` итогового списка.
    MoveSlides { slides: Vec<SlideId>, to_index: u32 },
    SetSlideLayout { slide: SlideId, layout: LayoutId },
    /// «Повторно применить макет слайда»: заполнители — на место и к оформлению макета, текст остаётся.
    /// `objects` — только эти заполнители («…к выбранному»), без него — все.
    ReapplySlideLayout {
        slide: SlideId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        objects: Option<Vec<ObjectId>>,
    },
    SetSlideBackground {
        slide: SlideId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        background: Option<Fill>,
    },
    /// Заметки докладчика: `body` — с оформлением (тогда `notes` берётся из него), без него — простой текст.
    SetNotes {
        slide: SlideId,
        notes: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        body: Option<TextBody>,
    },
    SetTransition {
        slide: SlideId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        transition: Option<Transition>,
    },
    /// Заменить весь список шагов появления объектов.
    SetBuilds { slide: SlideId, builds: Vec<Build> },
    SetSlideSkipped { slide: SlideId, skipped: bool },
    /// Группа слайдов: сдвиг вправо (подравнивается к соседям, см. [`mk_model::MAX_SLIDE_INDENT`]).
    SetSlideIndent { slide: SlideId, indent: u8 },
    /// Свернуть или развернуть группу под слайдом в навигаторе.
    SetSlideCollapsed { slide: SlideId, collapsed: bool },
    /// «Структура», Tab на заголовке: слайд становится пунктом предыдущего слайда
    /// (заголовок — пунктом верхнего уровня, его пункты — на уровень глубже).
    DemoteSlide { slide: SlideId },
    /// «Структура», Tab на пункте: абзац тела `paragraph` (с нуля) на уровень глубже.
    DemoteItem { slide: SlideId, paragraph: u32 },
    /// «Структура», ⇧Tab на пункте: на уровень выше; пункт верхнего уровня становится
    /// новым слайдом сразу за этим, пункты под ним переходят на новый слайд.
    PromoteItem { slide: SlideId, paragraph: u32 },
    /// «Структура», перетаскивание пункта: абзац тела `paragraph` (с нуля) с подпунктами
    /// встаёт в тело слайда `to_slide` перед абзацем `before` (номер до переноса);
    /// `level` — уровень пункта (нет — свой), не глубже шага от пункта над местом.
    /// `as_slide` — бросок левее верхнего уровня: пункт становится новым слайдом сразу
    /// за `to_slide`, пункты ниже места уходят под него, свои подпункты — на уровень выше.
    MoveItems {
        slide: SlideId,
        paragraph: u32,
        to_slide: SlideId,
        before: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        level: Option<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        as_slide: Option<bool>,
    },
    /// Заменить все комментарии слайда.
    SetComments { slide: SlideId, comments: Vec<SlideComment> },
    /// «Вид › Комментарии › Авторский цвет»: цвет стикеров автора `author`.
    SetAuthorColor { author: String, color: CommentColor },
    /// Заменить все свои направляющие слайда (на макете — через `EditLayout`).
    SetGuides { slide: SlideId, guides: Vec<SlideGuide> },
    /// «Оформление»: показать заполнитель (копия из макета, если его нет на
    /// слайде) или убрать его со слайда вместе с шагами появления.
    SetSlidePlaceholder { slide: SlideId, kind: PlaceholderKind, visible: bool },

    // --- Объекты
    InsertObjects {
        slide: SlideId,
        objects: Vec<SlideObject>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        index: Option<u32>,
    },
    /// Заменить объекты целиком (по id). Частичные правки собирает вызывающий.
    UpdateObjects { slide: SlideId, objects: Vec<SlideObject> },
    /// В таблице `table` вставили, удалили или переставили строки (столбцы): ссылки на неё
    /// по имени («Цены::B2») во всех таблицах слайда едут за ячейками. Идёт в одной пачке
    /// с правкой самой таблицы.
    ShiftTableReferences { slide: SlideId, table: ObjectId, shifts: Vec<RefShift> },
    SetObjectFrames { slide: SlideId, frames: Vec<ObjectFrame> },
    /// Удалить объекты и их шаги появления.
    DeleteObjects { slide: SlideId, objects: Vec<ObjectId> },
    /// Поставить картинку в заполнитель-картинку или вместо картинки: рамка та же,
    /// картинка её заполняет с обрезкой, как «Заменить изображение» в Keynote.
    ReplaceImage { slide: SlideId, object: ObjectId, media: MediaId },
    /// «Вставить стиль»: стиль, снятый «Скопировать стиль», на объекты слайда.
    /// Закреплённые, картинки, таблицы и группы не меняются.
    PasteStyle { slide: SlideId, objects: Vec<ObjectId>, style: ObjectStyle },
    /// «Заменить шрифты…»: каждое начертание `from` на своё `to` во всех текстах
    /// слайдов и макетов, все замены разом.
    ReplaceFonts { replacements: Vec<crate::FontReplacement> },
    /// Цвет `from` на `to` во всём документе: текст, заливки, обводки, тени,
    /// таблицы, фоны слайдов, макетов и темы.
    ReplaceColor { from: Color, to: Color },
    /// «Вставить анимацию»: шаги объекта-образца на каждый объект; прежние шаги
    /// этих объектов заменяются, новые идут в конец порядка анимации.
    PasteAnimation { slide: SlideId, objects: Vec<ObjectId>, builds: Vec<Build> },
    /// Порядок слоёв: первый объект окажется на позиции `to_index` (0 — самый низ).
    MoveObjects { slide: SlideId, objects: Vec<ObjectId>, to_index: u32 },

    /// «Выровнять»: по границам выделения; один объект — по слайду.
    AlignObjects { slide: SlideId, objects: Vec<ObjectId>, edge: AlignEdge },
    /// «Распределить»: равные промежутки, крайние объекты на месте. От трёх объектов.
    DistributeObjects { slide: SlideId, objects: Vec<ObjectId>, axis: DistributeAxis },
    /// Сгруппировать (от двух объектов). Группа встаёт на место верхнего из
    /// них; шаги появления членов переходят на группу. Id группы — в
    /// `created_objects`. `id` — заранее выбранный id группы (нужен агенту,
    /// чтобы ссылаться на группу в той же пачке операций).
    GroupObjects {
        slide: SlideId,
        objects: Vec<ObjectId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        id: Option<ObjectId>,
    },
    /// Разгруппировать: члены встают на место группы с учётом её поворота и
    /// отражения. Их id — в `created_objects`.
    UngroupObjects { slide: SlideId, groups: Vec<ObjectId> },

    // --- Макеты слайдов (режим «Редактировать макеты»)
    /// Правка макета как слайда: вложенные команды объектов и фона
    /// (`insertObjects`, `updateObjects`, `setObjectFrames`, `deleteObjects`,
    /// `moveObjects`, `alignObjects`, `distributeObjects`, `groupObjects`,
    /// `ungroupObjects`, `setSlideBackground`, `batch`) применяются к макету;
    /// поле `slide` в них не важно. Слайды макета берут из него всё, что на
    /// них не меняли (см. `layouts.rs`).
    EditLayout { layout: LayoutId, commands: Vec<Command> },
    /// Новый макет (в том числе копия существующего).
    AddLayout {
        layout: Layout,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        index: Option<u32>,
    },
    SetLayoutName { layout: LayoutId, name: String },
    MoveLayout { layout: LayoutId, to_index: u32 },
    /// Удалить макет; его слайды переходят на `replacement`. Последний макет не удаляется.
    DeleteLayout { layout: LayoutId, replacement: LayoutId },

    /// Несколько команд как один шаг отмены. Все или ни одной.
    Batch { label: String, commands: Vec<Command> },
}

impl Command {
    /// «Вид › Направляющие › Очистить все направляющие на слайде»: одна команда
    /// со своим названием отмены, как в Keynote, — даже если линия была одна.
    pub fn clear_guides(slide: SlideId) -> Command {
        Command::Batch { label: "очистку всех направляющих".into(), commands: vec![Command::SetGuides { slide, guides: Vec::new() }] }
    }

    /// Название шага с оглядкой на документ до него: у своих направляющих Keynote 14.5 (k100, k101) называет,
    /// что случилось, — добавление, перемещение или удаление направляющей.
    pub fn label_in(&self, before: &Presentation) -> String {
        if let Command::SetGuides { slide, guides } = self {
            let old = before.slide(slide).map_or(0, |s| s.guides.len());
            // Как в Keynote 14.5 (k101): по тому, сколько линий стало.
            return match guides.len().cmp(&old) {
                std::cmp::Ordering::Greater => "добавление направляющей",
                std::cmp::Ordering::Less => "удаление направляющей",
                std::cmp::Ordering::Equal => "перемещение направляющей",
            }
            .into();
        }
        self.label()
    }

    /// Название шага в меню «Отменить …» / «Повторить …», как у Keynote:
    /// со строчной буквы и в той форме, что встаёт после глагола («Отменить вставку»).
    pub fn label(&self) -> String {
        let slides = |n: usize| if n > 1 { "перемещение слайдов" } else { "перемещение слайда" };
        match self {
            Command::SetTitle { .. } => "изменение названия",
            Command::SetSlideSize { .. } => "изменение размера слайда",
            Command::SetTheme { .. } => "смену темы",
            Command::SetImageStyles { .. } => "изменение стилей изображений",
            Command::SetLineStyles { .. } => "изменение стилей линии",
            Command::SetObjectStyles { grid, .. } => match grid {
                ObjectStyleGrid::Shape | ObjectStyleGrid::TextBox => "изменение стилей фигуры",
                ObjectStyleGrid::Image => "изменение стилей изображений",
                ObjectStyleGrid::Line => "изменение стилей линии",
            },
            Command::SetListStyles { .. } => "изменение стилей списков",
            Command::SetParagraphStyles { .. } => "изменение стилей абзацев",
            Command::SetCharStyles { .. } => "изменение стилей символов",
            Command::SetStyleShortcut { .. } => "изменение сочетания клавиш",
            Command::SetShowSettings { .. } => "изменение настроек показа",
            Command::SetLocale { .. } => "изменение языка и региона",
            Command::SetRecording { recording: Some(_) } => "запись слайд-шоу",
            Command::SetRecording { recording: None } => "очистку записи",
            Command::SetView { .. } => "изменение вида",
            Command::SetSlidePlaceholder { .. } => "изменение оформления слайда",
            Command::AlignObjects { edge, .. } => match edge {
                AlignEdge::Left => "выравнивание по левому краю",
                AlignEdge::Center => "выравнивание по центру",
                AlignEdge::Right => "выравнивание по правому краю",
                AlignEdge::Top => "выравнивание по верхнему краю",
                AlignEdge::Middle => "выравнивание по середине",
                AlignEdge::Bottom => "выравнивание по нижнему краю",
            },
            Command::DistributeObjects { axis, .. } => match axis {
                DistributeAxis::Horizontal => "горизонтальное распределение",
                DistributeAxis::Vertical => "вертикальное распределение",
            },
            Command::GroupObjects { .. } => "группирование",
            Command::UngroupObjects { .. } => "разгруппировку",
            Command::InsertSlide { .. } | Command::AddSlide { .. } => "добавление слайда",
            Command::DuplicateSlides { .. } => "дублирование",
            Command::DeleteSlides { .. } => "удаление",
            Command::MoveSlides { slides: moved, .. } => slides(moved.len()),
            Command::SetSlideLayout { .. } => "смену макета",
            Command::ReapplySlideLayout { .. } => "повторное применение макета",
            Command::SetSlideBackground { .. } => "изменение фона",
            Command::SetNotes { .. } => "изменение заметок",
            Command::SetTransition { .. } => "изменение перехода",
            Command::SetBuilds { .. } => "изменение анимации",
            Command::SetSlideSkipped { .. } => "пропуск слайда",
            // Tab в ленте у Keynote — «перемещение слайда».
            Command::SetSlideIndent { .. } => slides(1),
            Command::SetSlideCollapsed { .. } => "сворачивание группы",
            // Tab на заголовке в «Структуре» у Keynote 14 — «ввод текста» (сверено 04.12).
            Command::DemoteSlide { .. } => "ввод текста",
            Command::DemoteItem { .. } | Command::PromoteItem { .. } | Command::MoveItems { .. } => "перемещение пунктов",
            Command::SetComments { .. } => "изменение комментария",
            Command::SetAuthorColor { .. } => "установку авторского цвета",
            Command::SetGuides { .. } => "изменение направляющих",
            Command::InsertObjects { .. } => "вставку",
            Command::UpdateObjects { .. } => "изменение объекта",
            Command::ShiftTableReferences { .. } => "изменение таблицы",
            Command::SetObjectFrames { .. } => "перемещение",
            Command::DeleteObjects { .. } => "удаление",
            Command::ReplaceImage { .. } => "замену изображения",
            Command::PasteStyle { .. } => "вставку стиля",
            Command::ReplaceFonts { .. } => "замену шрифтов",
            Command::ReplaceColor { .. } => "замену цвета",
            Command::PasteAnimation { .. } => "вставку анимации",
            Command::MoveObjects { .. } => "изменение порядка слоёв",
            Command::EditLayout { .. } => "изменение макета",
            Command::AddLayout { .. } => "добавление макета",
            Command::SetLayoutName { .. } => "переименование макета",
            Command::MoveLayout { .. } => "перемещение макета",
            Command::DeleteLayout { .. } => "удаление макета",
            Command::Batch { label, .. } => return label.clone(),
        }
        .to_string()
    }
}

/// Кто инициировал изменение.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// Интерфейс приложения.
    User,
    /// Агентский пульт (MCP, командная строка).
    Agent,
    /// Само приложение (открытие файла, импорт).
    System,
}

/// Как выполнить команду.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExecOptions {
    pub origin: Origin,
    /// Команды с одинаковым ключом подряд сливаются в один шаг отмены
    /// (перетаскивание, ввод текста). Шаг закрывает `seal_coalescing`
    /// или любая команда без этого ключа.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub coalesce_key: Option<String>,
}

impl ExecOptions {
    pub fn new(origin: Origin) -> Self {
        Self { origin, coalesce_key: None }
    }
    pub fn coalesce(mut self, key: impl Into<String>) -> Self {
        self.coalesce_key = Some(key.into());
        self
    }
}

/// Что создала команда.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CommandResult {
    pub revision: u64,
    pub created_slides: Vec<SlideId>,
    pub created_objects: Vec<ObjectId>,
}
