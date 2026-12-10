use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{CharStyle, Color, Fill, LayoutId, ObjectContent, ObjectStyle, ParagraphStyle, PlaceholderKind, SlideGuide, SlideObject, TableStyle, TextRole, ThemeId};

/// Стиль текста для одной роли.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextStyle {
    #[serde(default)]
    pub char_style: CharStyle,
    #[serde(default)]
    pub paragraph_style: ParagraphStyle,
}

/// Стили текста темы по ролям.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ThemeTextStyles {
    /// База для всех ролей.
    pub default: TextStyle,
    pub title: TextStyle,
    pub subtitle: TextStyle,
    pub body: TextStyle,
    pub caption: TextStyle,
    pub label: TextStyle,
    /// Текстовый блок с кнопки «Текст». В старых документах стиля нет — пустой, берётся база темы.
    #[serde(default)]
    pub text_box: TextStyle,
    /// Текст фигуры, как «Надпись» Keynote: стиль абзаца с этим именем. В старых документах его нет —
    /// текст фигуры берёт стиль роли `label`, общий с ячейками таблиц.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shape: Option<TextStyle>,
}

impl ThemeTextStyles {
    pub fn all(&self) -> Vec<&TextStyle> {
        [&self.default, &self.title, &self.subtitle, &self.body, &self.caption, &self.label, &self.text_box].into_iter().chain(&self.shape).collect()
    }

    pub fn all_mut(&mut self) -> Vec<&mut TextStyle> {
        let Self { default, title, subtitle, body, caption, label, text_box, shape } = self;
        [default, title, subtitle, body, caption, label, text_box].into_iter().chain(shape.as_mut()).collect()
    }

    pub fn for_role(&self, role: TextRole) -> &TextStyle {
        match role {
            TextRole::Title => &self.title,
            TextRole::Subtitle => &self.subtitle,
            TextRole::Body => &self.body,
            TextRole::Caption => &self.caption,
            TextRole::Label => &self.label,
            TextRole::TextBox => &self.text_box,
        }
    }

    pub fn for_role_mut(&mut self, role: TextRole) -> &mut TextStyle {
        match role {
            TextRole::Title => &mut self.title,
            TextRole::Subtitle => &mut self.subtitle,
            TextRole::Body => &mut self.body,
            TextRole::Caption => &mut self.caption,
            TextRole::Label => &mut self.label,
            TextRole::TextBox => &mut self.text_box,
        }
    }
}

/// Палитра темы: предлагается в инспекторе.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ThemePalette {
    pub background: Color,
    pub text: Color,
    pub accents: Vec<Color>,
    /// Именованные цвета документа: имя подходит в любое поле цвета у агента.
    #[serde(default)]
    pub named: Vec<NamedColor>,
    /// Цвета серий диаграмм по умолчанию (как у стиля диаграммы темы Keynote); пусто — акценты.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Color>>", optional)]
    pub chart_colors: Vec<Color>,
}

impl ThemePalette {
    /// Цвета серий диаграмм: свои у темы или акценты.
    pub fn chart_colors(&self) -> &[Color] {
        if self.chart_colors.is_empty() { &self.accents } else { &self.chart_colors }
    }
}

/// Цвет палитры документа под своим именем.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NamedColor {
    pub name: String,
    pub color: Color,
}

/// Макет слайда (мастер-слайд): фон, декоративные объекты и заполнители.
/// Заполнители (`placeholder: Some(..)`) копируются на слайд при создании;
/// остальные объекты макета рисуются под объектами слайда.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub id: LayoutId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub background: Option<Fill>,
    #[serde(default)]
    pub objects: Vec<SlideObject>,
    /// Скрытые заполнители, как у мастеров Keynote: на слайде их нет, пока не
    /// включат галочку «Заголовок» или «Основной текст» (у «Пустого» — в левой половине).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<SlideObject>>", optional)]
    pub hidden_placeholders: Vec<SlideObject>,
    /// Направляющие макета («Показать направляющие на макете слайда» у Keynote).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<SlideGuide>>", optional)]
    pub guides: Vec<SlideGuide>,
}

impl Layout {
    /// Декоративные объекты (не заполнители).
    pub fn decorations(&self) -> impl Iterator<Item = &SlideObject> {
        self.objects.iter().filter(|o| o.placeholder.is_none())
    }
    pub fn placeholders(&self) -> impl Iterator<Item = &SlideObject> {
        self.objects.iter().filter(|o| o.placeholder.is_some())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    pub id: ThemeId,
    pub name: String,
    pub palette: ThemePalette,
    pub background: Fill,
    pub text_styles: ThemeTextStyles,
    pub layouts: Vec<Layout>,
    /// «Стили символов» темы.
    #[serde(default)]
    pub char_styles: Vec<NamedCharStyle>,
    /// Готовые стили фигур (сетка вверху вкладки «Стиль»).
    #[serde(default)]
    pub shape_styles: Vec<ObjectStyle>,
    /// Готовые стили текстовых блоков.
    #[serde(default)]
    pub text_box_styles: Vec<ObjectStyle>,
    /// Готовые стили таблиц (сетка вверху вкладки «Таблица»).
    #[serde(default)]
    pub table_styles: Vec<TableStyle>,
    /// Свои «Стили изображений» документа — после шести стилей Keynote ([`builtin_image_styles`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<ObjectStyle>>")]
    pub image_styles: Vec<ObjectStyle>,
    /// Свои «Стили линии» документа — после стилей цветами акцента ([`Theme::line_style_grid`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<ObjectStyle>>")]
    pub line_styles: Vec<ObjectStyle>,
    /// Свои «Стили фигуры» документа — после стилей темы ([`Theme::style_grid`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<ObjectStyle>>")]
    pub own_shape_styles: Vec<ObjectStyle>,
    /// Свои стили текстовых блоков документа — после стилей темы.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<ObjectStyle>>")]
    pub own_text_box_styles: Vec<ObjectStyle>,
    /// Стили изображений Keynote, вновь определённые или удалённые в документе; нет — шесть стилей Keynote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub keynote_image_styles: Option<Vec<ObjectStyle>>,
    /// Стили изображений самой темы, как у тем Keynote; пусто — набор «Простой белой».
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<ObjectStyle>>")]
    pub theme_image_styles: Vec<ObjectStyle>,
    /// Стили линии самой темы, как у тем Keynote; пусто — линии цветами акцента.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<ObjectStyle>>")]
    pub theme_line_styles: Vec<ObjectStyle>,
    /// Стили линии темы, вновь определённые или удалённые в документе; нет — стили темы.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub keynote_line_styles: Option<Vec<ObjectStyle>>,
    /// Стили фигур или текстовых блоков темы вновь определены или удалены в документе:
    /// при открытии файла их не дополняют наборами встроенной темы.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub style_grids_edited: bool,
    /// «Пользовательская тема», как у Keynote: тема пришла из чужого файла (PPTX не от нас), а не из набора тем.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub custom: bool,
    /// «Стили списков» темы; у старых документов — стили Keynote ([`crate::builtin_list_styles`]).
    #[serde(default = "crate::builtin_list_styles")]
    #[ts(optional, as = "Option<Vec<crate::NamedListStyle>>")]
    pub list_styles: Vec<crate::NamedListStyle>,
    /// «Стили абзацев» темы, порядок — как в окне; у старых документов собираются из стилей ролей
    /// ([`Theme::ensure_paragraph_styles`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<crate::NamedParagraphStyle>>")]
    pub paragraph_styles: Vec<crate::NamedParagraphStyle>,
    /// Имена стилей абзаца у ролей текста, отличные от имён Keynote ([`crate::TextRole::style_name`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<crate::RoleStyleName>>")]
    pub role_style_names: Vec<crate::RoleStyleName>,
    /// «Сочетание клавиш» стилей, как у Keynote: F1–F8, у каждой клавиши не больше одного стиля.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(optional, as = "Option<Vec<StyleShortcut>>")]
    pub style_shortcuts: Vec<StyleShortcut>,
    /// Заливка новой фигуры, как у темы Keynote; нет (старые документы, чужие темы) — первый акцент.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub new_shape_fill: Option<Fill>,
    /// Тень новой фигуры, как у темы Keynote 14.5; нет — без тени.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub new_shape_shadow: Option<crate::Shadow>,
}

/// Сетка стилей вверху вкладки «Стиль»: у фигур, текстовых блоков, картинок и линий своя.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ObjectStyleGrid {
    Shape,
    TextBox,
    Image,
    Line,
}

impl ObjectStyleGrid {
    /// Сетка объекта; у таблиц, групп и прочего такой сетки нет. Заполнитель макета
    /// (заголовок, основной текст) в Keynote берёт стили фигуры.
    pub fn of(o: &SlideObject) -> Option<Self> {
        match &o.content {
            ObjectContent::Text(_) if o.placeholder.is_some() => Some(Self::Shape),
            ObjectContent::Text(_) => Some(Self::TextBox),
            ObjectContent::Image(_) | ObjectContent::Video(_) | ObjectContent::WebVideo(_) | ObjectContent::LiveVideo(_) => Some(Self::Image),
            ObjectContent::Shape(_) if o.is_line_like() => Some(Self::Line),
            ObjectContent::Shape(_) => Some(Self::Shape),
            _ => None,
        }
    }
}

/// Вид стиля, которому назначают клавишу.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum StyleKind {
    Paragraph,
    Character,
    List,
}

/// Клавиша F1–F8 (`key` 1–8) у стиля `style` вида `kind`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct StyleShortcut {
    pub key: u8,
    pub kind: StyleKind,
    pub style: String,
}

/// Клавиши стилей: F1–F8.
pub const STYLE_SHORTCUT_KEYS: std::ops::RangeInclusive<u8> = 1..=8;

/// Именованный стиль символов темы.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NamedCharStyle {
    pub name: String,
    pub style: CharStyle,
}

/// Макет, чьи заголовок и текст служат образцом для макетов без них.
pub const TITLE_BODY_LAYOUT: &str = "title-body";

impl Theme {
    /// Заливка новой фигуры: своя у темы, иначе первый акцент (нет акцентов — цвет текста).
    pub fn shape_fill(&self) -> Fill {
        self.new_shape_fill.clone().unwrap_or_else(|| Fill::solid(self.palette.accents.first().copied().unwrap_or(self.palette.text)))
    }

    /// Образцы заполнителя `kind` для слайда с макетом `layout`: свои у макета, иначе его
    /// скрытые (подзаголовок «Градиента»), а заголовок и текст — иначе из «Заголовка и пунктов».
    /// Так у мастеров Keynote: заголовок и текст есть у каждого, только скрыты,
    /// и на «Пустом» галочки «Заголовок» и «Основной текст» тоже работают.
    pub fn placeholder_templates<'a>(&'a self, layout: Option<&'a Layout>, kind: PlaceholderKind) -> Vec<&'a SlideObject> {
        let own: Vec<_> = layout.into_iter().flat_map(|l| l.placeholders()).filter(|o| o.placeholder == Some(kind)).collect();
        if !own.is_empty() {
            return own;
        }
        let hidden: Vec<_> = layout.into_iter().flat_map(|l| &l.hidden_placeholders).filter(|o| o.placeholder == Some(kind)).take(1).collect();
        if !hidden.is_empty() || !matches!(kind, PlaceholderKind::Title | PlaceholderKind::Body) {
            return hidden;
        }
        self.layout(&TITLE_BODY_LAYOUT.into()).into_iter().flat_map(|l| l.placeholders()).filter(|o| o.placeholder == Some(kind)).take(1).collect()
    }

    /// Образец заполнителя `object` на слайде: заполнитель того же вида и номера в макете слайда.
    /// Его шрифт и абзац Keynote считает видом стиля, а не правкой («*» в «Стилях абзацев»).
    pub fn placeholder_text_base(&self, slide: &crate::Slide, object: &crate::ObjectId) -> Option<&crate::TextContent> {
        let o = slide.objects.iter().find(|o| &o.id == object)?;
        let kind = o.placeholder?;
        let nth = slide.objects.iter().filter(|x| x.placeholder == Some(kind)).position(|x| x.id == o.id)?;
        self.placeholder_templates(self.layout(&slide.layout), kind).get(nth)?.text_content()
    }

    /// Сетка «Стили изображений»: шесть стилей Keynote, затем свои стили документа.
    pub fn image_style_grid(&self) -> Vec<ObjectStyle> {
        self.style_grid(ObjectStyleGrid::Image)
    }

    /// Сетка «Стили линии», как у Keynote: сплошные линии 1 пт шестью первыми цветами акцента
    /// (без акцентов — цветом текста), затем свои стили документа. Та же таблица — `lineStyles` в styles.ts.
    pub fn line_style_grid(&self) -> Vec<ObjectStyle> {
        self.style_grid(ObjectStyleGrid::Line)
    }

    /// Сетка стилей вида `grid`: стили темы, затем свои стили документа.
    pub fn style_grid(&self, grid: ObjectStyleGrid) -> Vec<ObjectStyle> {
        let mut all = self.theme_styles(grid);
        all.extend(self.own_styles(grid).iter().cloned());
        all
    }

    /// Стили темы — первые страницы сетки (у картинок и линий — стили Keynote, если документ их не менял).
    pub fn theme_styles(&self, grid: ObjectStyleGrid) -> Vec<ObjectStyle> {
        match grid {
            ObjectStyleGrid::Shape => self.shape_styles.clone(),
            ObjectStyleGrid::TextBox => self.text_box_styles.clone(),
            ObjectStyleGrid::Image => self.keynote_image_styles.clone().unwrap_or_else(|| {
                if self.theme_image_styles.is_empty() { crate::builtin_image_styles() } else { self.theme_image_styles.clone() }
            }),
            ObjectStyleGrid::Line => self.keynote_line_styles.clone().unwrap_or_else(|| self.accent_lines()),
        }
    }

    /// Свои стили документа («Новый набор параметров стиля»).
    pub fn own_styles(&self, grid: ObjectStyleGrid) -> &[ObjectStyle] {
        match grid {
            ObjectStyleGrid::Shape => &self.own_shape_styles,
            ObjectStyleGrid::TextBox => &self.own_text_box_styles,
            ObjectStyleGrid::Image => &self.image_styles,
            ObjectStyleGrid::Line => &self.line_styles,
        }
    }

    /// Заменить стили темы (`own` = false) или свои стили документа сетки `grid`.
    pub fn set_styles(&mut self, grid: ObjectStyleGrid, own: bool, styles: Vec<ObjectStyle>) {
        match (grid, own) {
            (ObjectStyleGrid::Shape, false) => (self.shape_styles, self.style_grids_edited) = (styles, true),
            (ObjectStyleGrid::Shape, true) => self.own_shape_styles = styles,
            (ObjectStyleGrid::TextBox, false) => (self.text_box_styles, self.style_grids_edited) = (styles, true),
            (ObjectStyleGrid::TextBox, true) => self.own_text_box_styles = styles,
            (ObjectStyleGrid::Image, false) => self.keynote_image_styles = Some(styles),
            (ObjectStyleGrid::Image, true) => self.image_styles = styles,
            (ObjectStyleGrid::Line, false) => self.keynote_line_styles = Some(styles),
            (ObjectStyleGrid::Line, true) => self.line_styles = styles,
        }
    }

    /// Стили линии темы; у темы без своих — сплошные 1 пт шестью первыми цветами акцента (без акцентов — цветом текста).
    fn accent_lines(&self) -> Vec<ObjectStyle> {
        if !self.theme_line_styles.is_empty() {
            return self.theme_line_styles.clone();
        }
        let accents = &self.palette.accents;
        let colors: Vec<Color> = if accents.is_empty() { vec![self.palette.text] } else { accents.iter().take(6).copied().collect() };
        colors
            .into_iter()
            .map(|color| ObjectStyle { fill: Fill::None, stroke: Some(crate::Stroke { color, width: 1.0, dash: crate::DashStyle::Solid }), ..Default::default() })
            .collect()
    }

    pub fn layout(&self, id: &LayoutId) -> Option<&Layout> {
        self.layouts.iter().find(|l| &l.id == id)
    }

    /// Клавиша стиля (1–8 — F1–F8).
    pub fn style_shortcut(&self, kind: StyleKind, style: &str) -> Option<u8> {
        self.style_shortcuts.iter().find(|s| s.kind == kind && s.style == style).map(|s| s.key)
    }

    /// Стиль, которому назначена клавиша.
    pub fn style_for_shortcut(&self, key: u8) -> Option<&StyleShortcut> {
        self.style_shortcuts.iter().find(|s| s.key == key)
    }

    pub fn char_style(&self, name: &str) -> Option<&CharStyle> {
        self.char_styles.iter().find(|c| c.name == name).map(|c| &c.style)
    }
}
