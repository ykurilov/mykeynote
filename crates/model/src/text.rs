use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Color, DashStyle, Insets, ListNumberFormat, MediaId};

/// Стиль символов. Все поля необязательны: пустое поле берётся из стиля
/// выше по каскаду (абзац → роль текста в теме → тема по умолчанию).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CharStyle {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub font_family: Option<String>,
    /// Кегль в точках слайда.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub font_size: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub underline: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub strikethrough: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub color: Option<Color>,
    /// Межбуквенный интервал в точках.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub letter_spacing: Option<f64>,
    /// Насыщенность начертания: 100..900 (400 — обычный, 700 — жирный).
    /// Если задана, главнее `bold`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub font_weight: Option<u16>,
    /// Смещение базовой линии в точках, вверх — плюс.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub baseline_shift: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub capitalization: Option<Capitalization>,
    /// «Базовая линия»: надстрочная или подстрочная.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub script: Option<TextScript>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ligatures: Option<Ligatures>,
    /// «Контурный».
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub outline: Option<TextOutline>,
    /// «С тенью».
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text_shadow: Option<TextShadow>,
    /// «Фон текста»; прозрачный — без фона.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub highlight: Option<Color>,
}

/// «Базовая линия» в шестерёнке Keynote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TextScript {
    /// «По умолчанию».
    #[default]
    None,
    /// «Надстрочная».
    Superscript,
    /// «Подстрочная».
    Subscript,
}

/// Кегль надстрочных и подстрочных знаков к кеглю текста и их сдвиг в долях кегля
/// (вверх — плюс), по замеру Keynote 14 (30.11): две трети кегля, подъём 0,24, опускание 0,07.
/// Одни числа для mk-render и поля ввода; textHtml.ts повторяет их.
pub const SCRIPT_SCALE: f64 = 2.0 / 3.0;
pub const SUPERSCRIPT_RISE: f64 = 0.24;
pub const SUBSCRIPT_DROP: f64 = 0.07;

impl TextScript {
    /// (доля кегля, сдвиг вверх в долях исходного кегля).
    pub fn metrics(self) -> (f64, f64) {
        match self {
            TextScript::None => (1.0, 0.0),
            TextScript::Superscript => (SCRIPT_SCALE, SUPERSCRIPT_RISE),
            TextScript::Subscript => (SCRIPT_SCALE, -SUBSCRIPT_DROP),
        }
    }
}

/// «Лигатуры» в шестерёнке Keynote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Ligatures {
    /// «По умолчанию»: обычные лигатуры шрифта.
    #[default]
    Default,
    /// «Не применять».
    None,
    /// «Использовать все»: и редкие (dlig).
    All,
}

/// «Контурный»: обводка букв поверх заливки. Выключенный контур хранит свои настройки, как Keynote.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextOutline {
    pub on: bool,
    pub color: Color,
    pub width: f64,
    #[serde(default)]
    pub dash: DashStyle,
}

impl Default for TextOutline {
    /// Как Keynote при включении флажка: чёрная сплошная 1 пт.
    fn default() -> Self {
        TextOutline { on: true, color: Color::BLACK, width: 1.0, dash: DashStyle::Solid }
    }
}

/// «С тенью»: тень букв. «Непрозрачность» — прозрачность цвета.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextShadow {
    pub on: bool,
    pub color: Color,
    /// Сдвиг в пт, вниз — плюс.
    pub offset_x: f64,
    pub offset_y: f64,
    /// «Размывание», пт.
    pub blur: f64,
}

impl Default for TextShadow {
    /// Как Keynote при включении флажка: размывание 1 пт, сдвиг 5 пт, угол 45°, чёрная.
    fn default() -> Self {
        let d = 5.0 * std::f64::consts::FRAC_1_SQRT_2;
        TextShadow { on: true, color: Color::BLACK, offset_x: d, offset_y: -d, blur: 1.0 }
    }
}

impl TextShadow {
    /// «Угол» в градусах, как у тени фигур: 0 — вправо, 90 — вверх.
    pub fn angle(&self) -> f64 {
        if self.offset_x == 0.0 && self.offset_y == 0.0 {
            return 270.0;
        }
        (-self.offset_y).atan2(self.offset_x).to_degrees().rem_euclid(360.0)
    }

    /// «Сдвиг»: длина сдвига тени, пт.
    pub fn distance(&self) -> f64 {
        self.offset_x.hypot(self.offset_y)
    }

    pub fn set_polar(&mut self, angle: f64, distance: f64) {
        let a = angle.to_radians();
        let round = |v: f64| (v * 1e6).round() / 1e6;
        self.offset_x = round(distance * a.cos());
        self.offset_y = round(-distance * a.sin());
    }
}

/// Регистр букв (меню-шестерёнка в Keynote).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Capitalization {
    #[default]
    None,
    AllCaps,
    SmallCaps,
    /// «Для заголовков (англ. формат)»: служебные слова остаются строчными.
    TitleCase,
    /// «Каждое слово с прописной».
    StartCase,
}

/// Служебные английские слова, которые «Для заголовков (англ. формат)» оставляет строчными.
const TITLE_CASE_MINOR: &[&str] = &["a", "an", "the", "and", "but", "or", "nor", "for", "so", "yet", "as", "at", "by", "in", "of", "off", "on", "per", "to", "up", "via", "vs"];

/// Заглавные в начале слов через куски одного абзаца: помнит, где кончилось прошлое слово.
#[derive(Clone, Copy, Debug)]
pub struct WordCaps {
    word_start: bool,
    first_word: bool,
}

impl Default for WordCaps {
    fn default() -> Self {
        WordCaps { word_start: true, first_word: true }
    }
}

impl WordCaps {
    /// Текст куска с регистром TitleCase/StartCase; другой регистр не меняет текст.
    pub fn apply(&mut self, text: &str, caps: Capitalization) -> String {
        let english = caps == Capitalization::TitleCase;
        if !english && caps != Capitalization::StartCase {
            self.word_start = text.chars().last().map_or(self.word_start, |c| !c.is_alphanumeric());
            self.first_word &= !text.chars().any(char::is_alphanumeric);
            return text.to_string();
        }
        let mut out = String::with_capacity(text.len());
        for (i, ch) in text.char_indices() {
            if self.word_start && ch.is_alphabetic() {
                let word = text[i..].chars().take_while(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
                if english && !self.first_word && TITLE_CASE_MINOR.contains(&word.as_str()) {
                    out.push(ch);
                } else {
                    out.extend(ch.to_uppercase());
                }
                self.first_word = false;
            } else {
                out.push(ch);
            }
            self.word_start = !ch.is_alphanumeric();
        }
        out
    }
}

impl CharStyle {
    /// Поля `over` поверх `self`.
    pub fn merged(&self, over: &CharStyle) -> CharStyle {
        CharStyle {
            font_family: over.font_family.clone().or_else(|| self.font_family.clone()),
            font_size: over.font_size.or(self.font_size),
            bold: over.bold.or(self.bold),
            italic: over.italic.or(self.italic),
            underline: over.underline.or(self.underline),
            strikethrough: over.strikethrough.or(self.strikethrough),
            color: over.color.or(self.color),
            letter_spacing: over.letter_spacing.or(self.letter_spacing),
            font_weight: over.font_weight.or(self.font_weight),
            baseline_shift: over.baseline_shift.or(self.baseline_shift),
            capitalization: over.capitalization.or(self.capitalization),
            script: over.script.or(self.script),
            ligatures: over.ligatures.or(self.ligatures),
            outline: over.outline.clone().or_else(|| self.outline.clone()),
            text_shadow: over.text_shadow.clone().or_else(|| self.text_shadow.clone()),
            highlight: over.highlight.or(self.highlight),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TextAlign {
    Left,
    Center,
    Right,
    Justify,
    /// «Автовыровнять», как в Keynote: число — по правому краю, остальное — по левому.
    Auto,
}

impl TextAlign {
    /// Выравнивание для этого текста: «Авто» становится левым или правым.
    pub fn for_text(self, text: &str) -> TextAlign {
        match self {
            TextAlign::Auto if crate::cell_amount(text).is_some() => TextAlign::Right,
            TextAlign::Auto => TextAlign::Left,
            other => other,
        }
    }
}

/// Направление письма абзаца («Изменить направление текста» Keynote).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum TextDirection {
    /// Слева направо.
    #[serde(rename = "ltr")]
    LeftToRight,
    /// Справа налево: строки, маркер и отступы идут от правого края.
    #[serde(rename = "rtl")]
    RightToLeft,
}

impl TextDirection {
    /// Направление по тексту, как у Keynote для абзаца без своего: по первой букве с
    /// направлением (иврит, арабский — справа налево); без таких букв — слева направо.
    pub fn of_text(text: &str) -> TextDirection {
        Self::of_text_decided(text).0
    }

    /// То же направление и где оно решилось: конец (в байтах) первой буквы с направлением.
    /// Текст с тем же началом до этой буквы — того же направления, что бы ни шло дальше.
    /// Без такой буквы — слева направо и `None`: решит следующая набранная буква.
    pub fn of_text_decided(text: &str) -> (TextDirection, Option<usize>) {
        for (i, c) in text.char_indices() {
            if let Some(d) = unicode_direction(c) {
                return (d, Some(i + c.len_utf8()));
            }
        }
        (TextDirection::LeftToRight, None)
    }

    pub fn reversed(self) -> TextDirection {
        match self {
            TextDirection::LeftToRight => TextDirection::RightToLeft,
            TextDirection::RightToLeft => TextDirection::LeftToRight,
        }
    }
}

/// Направление буквы: справа налево (R, AL), слева направо (L) или нет (цифры, знаки, пробелы).
fn unicode_direction(c: char) -> Option<TextDirection> {
    use unicode_bidi::BidiClass::*;
    match unicode_bidi::bidi_class(c) {
        R | AL => Some(TextDirection::RightToLeft),
        L => Some(TextDirection::LeftToRight),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum VerticalAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

/// Маркер списка.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Bullet {
    None,
    /// Символ маркера, например «•».
    Char { char: String },
    /// Нумерация, как «Цифры» у Keynote.
    Numbered {
        /// «Начать с»: номер первого абзаца списка (и абзаца с `restart`).
        start: u32,
        /// Вид номера: цифры, римские, буквы; точка или скобки.
        #[serde(default)]
        format: ListNumberFormat,
        /// «Многоуровневая нумерация»: перед номером — номера предков («1.1.»).
        #[serde(default)]
        tiered: bool,
        /// «Начать с:» вместо «Продолжать с предыдущей»: абзац начинает счёт заново.
        #[serde(default)]
        restart: bool,
    },
    /// «Пункты‑картинки»: картинка из галереи или своя. Сторона квадрата под картинку —
    /// «Размер» × высота шрифта (подъём + спуск), середина — на середине шрифта, как у Keynote.
    Image { picture: BulletPicture },
}

/// Картинка маркера. Галерею Keynote не копируем: свои рисунки вектором и своя картинка из файла.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BulletPicture {
    /// Чёрный квадрат — первая картинка галереи, её Keynote ставит при выборе «Пункты‑картинки».
    #[default]
    Square,
    SquareWhite,
    SquareGray,
    /// Чёрное кольцо — стиль «Изображение».
    Ring,
    RingWhite,
    Diamond,
    /// «Пользовательская картинка…».
    Custom { media: MediaId },
}

impl BulletPicture {
    /// Рисунки галереи по порядку (без своей картинки).
    pub const GALLERY: [BulletPicture; 6] =
        [BulletPicture::Square, BulletPicture::SquareWhite, BulletPicture::SquareGray, BulletPicture::Ring, BulletPicture::RingWhite, BulletPicture::Diamond];

    /// Имя рисунка для агента и отчётов: `square`, `ring`… (`custom` — своя картинка).
    pub fn name(&self) -> &'static str {
        match self {
            BulletPicture::Square => "square",
            BulletPicture::SquareWhite => "squareWhite",
            BulletPicture::SquareGray => "squareGray",
            BulletPicture::Ring => "ring",
            BulletPicture::RingWhite => "ringWhite",
            BulletPicture::Diamond => "diamond",
            BulletPicture::Custom { .. } => "custom",
        }
    }

    pub fn from_name(name: &str) -> Option<BulletPicture> {
        BulletPicture::GALLERY.into_iter().find(|p| p.name() == name)
    }
}

impl ParagraphStyle {
    /// Своя картинка маркера («Пользовательская картинка…»): её файл нужен документу.
    pub fn bullet_media(&self) -> Option<&MediaId> {
        match &self.bullet {
            Some(Bullet::Image { picture: BulletPicture::Custom { media } }) => Some(media),
            _ => None,
        }
    }
}

/// Кегль после смены размера слайда: `round` — до целого пункта, как в темах Keynote.
fn scaled(v: &mut Option<f64>, r: f64, round: bool) {
    if let Some(x) = v {
        *x = if round { (*x * r).round().max(1.0) } else { *x * r };
    }
}

impl CharStyle {
    /// Кегль ×`r` (смена размера слайда).
    pub fn scale_size(&mut self, r: f64, round: bool) {
        scaled(&mut self.font_size, r, round);
    }
}

impl ParagraphStyle {
    /// Интервалы и отступы абзаца в точках ×`r` (смена размера слайда).
    pub fn scale_spacing(&mut self, r: f64) {
        for v in [&mut self.space_before, &mut self.space_after, &mut self.indent_per_level, &mut self.first_line_indent, &mut self.left_indent, &mut self.right_indent, &mut self.bullet_indent, &mut self.text_indent, &mut self.bullet_shift] {
            scaled(v, r, false);
        }
        if self.line_spacing_rule.is_some_and(|rule| rule != LineSpacingRule::Multiple) {
            scaled(&mut self.line_spacing, r, false);
        }
    }
}

impl crate::TextStyle {
    /// Кегль, интервалы и отступы стиля ×`r`.
    pub fn scale(&mut self, r: f64, round: bool) {
        self.char_style.scale_size(r, round);
        self.paragraph_style.scale_spacing(r);
    }
}

impl TextContent {
    /// Кегли текста (у объекта и у кусков), интервалы и отступы абзацев ×`r`: смена размера слайда.
    pub fn scale_sizes(&mut self, r: f64, round: bool) {
        self.map_sizes(|x| if round { (x * r).round().max(1.0) } else { x * r }, r);
    }

    /// Кегли текста — через `size`, интервалы и отступы абзацев ×`spacing`.
    pub fn map_sizes(&mut self, size: impl Fn(f64) -> f64, spacing: f64) {
        let set = |v: &mut Option<f64>| {
            if let Some(x) = v {
                *x = size(*x);
            }
        };
        set(&mut self.char_style.font_size);
        self.paragraph_style.scale_spacing(spacing);
        for p in &mut self.body.paragraphs {
            p.style.scale_spacing(spacing);
            for run in &mut p.runs {
                set(&mut run.style.font_size);
            }
        }
    }

    /// Свои картинки маркеров текста: у объекта и у абзацев.
    pub fn bullet_media(&self) -> impl Iterator<Item = &MediaId> {
        std::iter::once(&self.paragraph_style).chain(self.body.paragraphs.iter().map(|p| &p.style)).filter_map(ParagraphStyle::bullet_media)
    }
}

/// Доля кегля у стороны картинки маркера при «Размере» 100 %: высота шрифта (подъём + спуск).
/// Замер Keynote 14.5: Helvetica Neue 48 пт, 80 % — квадрат 44,5 пт.
pub const BULLET_PICTURE_EM: f64 = 1.16;

/// «Размер» картинки, который Keynote ставит при выборе «Пункты‑картинки».
pub const BULLET_PICTURE_DEFAULT_SIZE: f64 = 0.8;

impl Bullet {
    /// Нумерация с номером 1 и видом «1.», как «Цифры» у Keynote.
    pub fn numbered() -> Self {
        Bullet::Numbered { start: 1, format: ListNumberFormat::default(), tiered: false, restart: false }
    }
}

/// Отступ текста от маркера, пока он не задан: 1,1 кегля первого куска. Так рисуются
/// заполнители тем и документы без явного отступа — после маркера есть промежуток.
pub fn default_text_indent(font_size: f64) -> f64 {
    font_size * 1.1
}

/// Отступ текста от маркера у нового текстового блока, как у Keynote: 0 пт («Отступ: Текст», замер knQ14-box).
pub const TEXT_BOX_TEXT_INDENT: f64 = 0.0;

/// Стиль абзаца. Все поля необязательны, как в [`CharStyle`].
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ParagraphStyle {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub align: Option<TextAlign>,
    /// Множитель межстрочного интервала (1.0 — по метрикам шрифта).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub line_spacing: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub space_before: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub space_after: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bullet: Option<Bullet>,
    /// Отступ на каждый уровень вложенности, в точках.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub indent_per_level: Option<f64>,
    /// Как понимать `line_spacing`: множитель или точки.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub line_spacing_rule: Option<LineSpacingRule>,
    /// Отступы абзаца в точках (вкладка «Макет»).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub first_line_indent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub left_indent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub right_indent: Option<f64>,
    /// Списки: отступ маркера от края и текста от маркера, в точках.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bullet_indent: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text_indent: Option<f64>,
    /// Цвет маркера («Маркеры › цвет»); нет — цвет текста абзаца.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bullet_color: Option<Color>,
    /// Размер маркера относительно текста («Пункт › Размер» Keynote): 1 — 100 %.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bullet_size: Option<f64>,
    /// Смещение маркера вверх от базовой линии в точках («Пункт › Выровнять» Keynote); минус — вниз.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bullet_shift: Option<f64>,
    /// Буквица: на сколько строк опускается первая буква (0 — нет).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub drop_cap_lines: Option<u8>,
    /// Имя «Стиля списка» темы ([`crate::NamedListStyle`]): поля списка берутся из него,
    /// свои поля списка абзаца — поверх («*» у имени).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub list_style: Option<String>,
    /// Имя «Стиля абзаца» темы ([`crate::NamedParagraphStyle`]); нет — стиль роли текста
    /// (у роли своё имя в окне, [`TextRole::style_name`]). Свои поля абзаца — поверх («*» у имени).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub style_name: Option<String>,
    /// «Границы абзаца» (Текст › Макет); нет — без линий.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub border: Option<ParagraphBorder>,
    /// «Фон абзаца»: заливка под абзацем; нет — без фона.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub background: Option<Color>,
    /// Направление письма; нет — по первой букве текста, как у Keynote.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub direction: Option<TextDirection>,
}

/// «Границы абзаца» Keynote: линия одного типа по выбранным сторонам абзаца.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ParagraphBorder {
    /// «Тип обводки», цвет и «Толщина обводки».
    pub stroke: crate::Stroke,
    /// «Линия над текстом» / «под текстом» / «слева» / «справа».
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
    /// «Сдвиг границы»: зазор между текстом и линией, пт.
    pub offset: f64,
    /// «Закругленные углы»: только когда включены все четыре стороны.
    pub rounded: bool,
}

impl Default for ParagraphBorder {
    /// Как в Keynote при выборе типа линии: чёрная сплошная 1 пт над текстом, сдвиг 6 пт.
    fn default() -> Self {
        Self {
            stroke: crate::Stroke { color: Color::BLACK, width: 1.0, dash: DashStyle::Solid },
            top: true,
            bottom: false,
            left: false,
            right: false,
            offset: 6.0,
            rounded: false,
        }
    }
}

impl ParagraphBorder {
    /// Все четыре стороны — рамка вокруг абзаца.
    pub fn is_box(&self) -> bool {
        self.top && self.bottom && self.left && self.right
    }
}

/// Правило межстрочного интервала, как в списке «Интервалы» Keynote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LineSpacingRule {
    /// `line_spacing` — множитель высоты строки.
    #[default]
    Multiple,
    /// Ровно `line_spacing` точек.
    Exactly,
    /// Не менее `line_spacing` точек.
    AtLeast,
}

impl ParagraphStyle {
    pub fn merged(&self, over: &ParagraphStyle) -> ParagraphStyle {
        ParagraphStyle {
            align: over.align.or(self.align),
            line_spacing: over.line_spacing.or(self.line_spacing),
            space_before: over.space_before.or(self.space_before),
            space_after: over.space_after.or(self.space_after),
            bullet: over.bullet.clone().or_else(|| self.bullet.clone()),
            indent_per_level: over.indent_per_level.or(self.indent_per_level),
            line_spacing_rule: over.line_spacing_rule.or(self.line_spacing_rule),
            first_line_indent: over.first_line_indent.or(self.first_line_indent),
            left_indent: over.left_indent.or(self.left_indent),
            right_indent: over.right_indent.or(self.right_indent),
            bullet_indent: over.bullet_indent.or(self.bullet_indent),
            text_indent: over.text_indent.or(self.text_indent),
            bullet_color: over.bullet_color.or(self.bullet_color),
            bullet_size: over.bullet_size.or(self.bullet_size),
            bullet_shift: over.bullet_shift.or(self.bullet_shift),
            drop_cap_lines: over.drop_cap_lines.or(self.drop_cap_lines),
            list_style: over.list_style.clone().or_else(|| self.list_style.clone()),
            style_name: over.style_name.clone().or_else(|| self.style_name.clone()),
            border: over.border.clone().or_else(|| self.border.clone()),
            background: over.background.or(self.background),
            direction: over.direction.or(self.direction),
        }
    }

    /// Стиль без полей, заданных в `given`: формат на весь объект, как у Keynote, снимает
    /// у абзацев их собственные значения этих полей.
    pub fn without(&self, given: &ParagraphStyle) -> ParagraphStyle {
        ParagraphStyle {
            align: if given.align.is_some() { None } else { self.align.clone() },
            line_spacing: if given.line_spacing.is_some() { None } else { self.line_spacing.clone() },
            space_before: if given.space_before.is_some() { None } else { self.space_before.clone() },
            space_after: if given.space_after.is_some() { None } else { self.space_after.clone() },
            bullet: if given.bullet.is_some() { None } else { self.bullet.clone() },
            indent_per_level: if given.indent_per_level.is_some() { None } else { self.indent_per_level.clone() },
            line_spacing_rule: if given.line_spacing_rule.is_some() { None } else { self.line_spacing_rule.clone() },
            first_line_indent: if given.first_line_indent.is_some() { None } else { self.first_line_indent.clone() },
            left_indent: if given.left_indent.is_some() { None } else { self.left_indent.clone() },
            right_indent: if given.right_indent.is_some() { None } else { self.right_indent.clone() },
            bullet_indent: if given.bullet_indent.is_some() { None } else { self.bullet_indent.clone() },
            text_indent: if given.text_indent.is_some() { None } else { self.text_indent.clone() },
            bullet_color: if given.bullet_color.is_some() { None } else { self.bullet_color.clone() },
            bullet_size: if given.bullet_size.is_some() { None } else { self.bullet_size.clone() },
            bullet_shift: if given.bullet_shift.is_some() { None } else { self.bullet_shift.clone() },
            drop_cap_lines: if given.drop_cap_lines.is_some() { None } else { self.drop_cap_lines.clone() },
            list_style: if given.list_style.is_some() { None } else { self.list_style.clone() },
            style_name: if given.style_name.is_some() { None } else { self.style_name.clone() },
            border: if given.border.is_some() { None } else { self.border.clone() },
            background: if given.background.is_some() { None } else { self.background.clone() },
            direction: if given.direction.is_some() { None } else { self.direction },
        }
    }
}

/// Кусок текста с одним стилем.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextRun {
    pub text: String,
    #[serde(default)]
    pub style: CharStyle,
    /// Имя стиля символов темы («Стили символов»). Поля `style` — поверх него.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub char_style_name: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Paragraph {
    pub runs: Vec<TextRun>,
    #[serde(default)]
    pub style: ParagraphStyle,
    /// Уровень вложенности списка, 0 — верхний.
    #[serde(default)]
    pub level: u8,
}

impl Paragraph {
    pub fn plain(text: impl Into<String>) -> Self {
        Self { runs: vec![TextRun { text: text.into(), ..Default::default() }], ..Default::default() }
    }
    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }
}

/// Текст с форматированием: список абзацев.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextBody {
    pub paragraphs: Vec<Paragraph>,
}

impl TextBody {
    /// Простой текст: каждая строка — отдельный абзац.
    pub fn plain(text: &str) -> Self {
        Self { paragraphs: text.split('\n').map(Paragraph::plain).collect() }
    }
    /// Весь текст, абзацы через `\n`.
    pub fn text(&self) -> String {
        self.paragraphs.iter().map(|p| p.text()).collect::<Vec<_>>().join("\n")
    }
    pub fn is_empty(&self) -> bool {
        self.paragraphs.iter().all(|p| p.runs.iter().all(|r| r.text.is_empty()))
    }
    /// Убрать текст, оставив стиль первого абзаца и первого куска:
    /// набранный потом текст получит тот же вид.
    pub fn clear_keeping_style(&mut self) {
        self.paragraphs.truncate(1);
        if let Some(p) = self.paragraphs.first_mut() {
            p.runs.truncate(1);
            p.runs.iter_mut().for_each(|r| r.text.clear());
        }
    }
}

/// Подсказка пустого текстового блока, как у Keynote: видна только на холсте редактора.
pub const TEXT_BOX_PROMPT: &str = "Текст";

impl TextContent {
    /// Пустой текст текстового блока с подсказкой «Текст» тем же видом, что и набранный потом
    /// текст (стиль первого абзаца и куска): так блок виден на холсте и так меряется его размер.
    /// Для непустого текста и других ролей — `None`.
    pub fn with_text_box_prompt(&self) -> Option<TextContent> {
        if self.role != TextRole::TextBox || !self.body.is_empty() {
            return None;
        }
        let mut paragraph = self.body.paragraphs.first().cloned().unwrap_or_default();
        paragraph.runs.truncate(1);
        match paragraph.runs.first_mut() {
            Some(run) => run.text = TEXT_BOX_PROMPT.to_string(),
            None => paragraph.runs.push(TextRun { text: TEXT_BOX_PROMPT.to_string(), ..Default::default() }),
        }
        Some(TextContent { body: TextBody { paragraphs: vec![paragraph] }, ..self.clone() })
    }
}

/// Роль текста: по ней берётся стиль из темы.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TextRole {
    Title,
    Subtitle,
    #[default]
    Body,
    Caption,
    /// Текст в фигурах и ячейках таблиц.
    Label,
    /// Текстовый блок с кнопки «Текст» (в Keynote — стиль «Основной текст»).
    TextBox,
}

impl TextRole {
    pub const ALL: [TextRole; 6] = [TextRole::Title, TextRole::Subtitle, TextRole::Body, TextRole::Caption, TextRole::Label, TextRole::TextBox];

    /// Имя роли в файле (`title`, `textBox`…).
    pub fn id(self) -> &'static str {
        match self {
            TextRole::Title => "title",
            TextRole::Subtitle => "subtitle",
            TextRole::Body => "body",
            TextRole::Caption => "caption",
            TextRole::Label => "label",
            TextRole::TextBox => "textBox",
        }
    }

    /// Имя стиля абзаца, которым роль показана в окне «Стили абзацев», как у Keynote:
    /// у заполнителя основного текста и у текстового блока — «Основной текст», у текста фигуры — «Надпись».
    pub fn style_name(self) -> &'static str {
        match self {
            TextRole::Title => crate::paragraph_style_names::TITLE,
            TextRole::Subtitle => crate::paragraph_style_names::SUBTITLE,
            TextRole::Body | TextRole::TextBox => crate::paragraph_style_names::BODY,
            TextRole::Caption => crate::paragraph_style_names::CAPTION,
            TextRole::Label => crate::paragraph_style_names::LABEL,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AutoFit {
    /// Текст может выйти за рамку.
    #[default]
    None,
    /// Уменьшать кегль, чтобы текст поместился.
    ShrinkText,
    /// Рамка растёт по высоте под текст.
    GrowHeight,
}

/// Текстовое содержимое объекта: сам текст и как его раскладывать в рамке.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextContent {
    pub body: TextBody,
    #[serde(default)]
    pub role: TextRole,
    /// Стиль по умолчанию для всего текста объекта (поверх стиля роли).
    #[serde(default)]
    pub char_style: CharStyle,
    #[serde(default)]
    pub paragraph_style: ParagraphStyle,
    #[serde(default)]
    pub insets: Insets,
    #[serde(default)]
    pub vertical_align: VerticalAlign,
    #[serde(default)]
    pub autofit: AutoFit,
    /// Колонки текста (вкладка «Макет»), 1 — без колонок.
    #[serde(default = "one_column")]
    pub columns: u32,
    /// Промежуток между колонками, в точках.
    #[serde(default = "column_gap")]
    pub column_gap: f64,
    /// Ширина по тексту, как у нового текстового блока Keynote: рамка облегает строки
    /// (не шире края слайда). Ручная смена ширины снимает.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub auto_width: Option<bool>,
}

fn one_column() -> u32 {
    1
}

fn column_gap() -> f64 {
    18.0
}

impl Default for TextContent {
    fn default() -> Self {
        Self {
            body: TextBody::default(),
            role: TextRole::default(),
            char_style: CharStyle::default(),
            paragraph_style: ParagraphStyle::default(),
            insets: Insets::default(),
            vertical_align: VerticalAlign::default(),
            autofit: AutoFit::default(),
            columns: one_column(),
            column_gap: column_gap(),
            auto_width: None,
        }
    }
}

impl TextContent {
    pub fn new(role: TextRole, text: &str) -> Self {
        Self { body: TextBody::plain(text), role, ..Default::default() }
    }
}
