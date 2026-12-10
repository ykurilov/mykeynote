//! «Стили абзацев» темы, как в окне Keynote: именованные стили со шрифтом и абзацем.
//! Стили ролей текста ([`ThemeTextStyles`]) остаются видом заполнителей; окно показывает их
//! под именами Keynote ([`TextRole::style_name`]), а остальные стили выводятся из них в пропорциях Keynote.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{CharStyle, ParagraphStyle, TextAlign, TextRole, TextStyle, Theme, ThemeTextStyles};

/// Имена стилей абзаца Keynote (тема «Основная белая»), порядок — как в окне.
pub mod paragraph_style_names {
    pub const TITLE: &str = "Заголовок";
    pub const TITLE_SMALL: &str = "Заголовок, мелкий";
    pub const SUBTITLE: &str = "Подзаголовок";
    pub const SUBTITLE_ALT: &str = "Подзаголовок (вариант)";
    pub const BODY: &str = "Основной текст";
    pub const CAPTION: &str = "Подпись";
    pub const QUOTE: &str = "Цитата";
    pub const ATTRIBUTION: &str = "Авторство";
    pub const HEADING: &str = "Рубрика";
    pub const AGENDA: &str = "Повестка дня";
    pub const STATEMENT: &str = "Информационное сообщение";
    pub const SECTION: &str = "Раздел";
    pub const FACT: &str = "Факт";
    /// Стиль текста фигур: показан в карточке, но в списке окна его нет, как у Keynote.
    pub const LABEL: &str = "Надпись";
}

/// Стиль абзаца темы под своим именем: шрифт и абзац целиком, поверх базы темы.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NamedParagraphStyle {
    pub name: String,
    pub style: TextStyle,
}

/// Своё имя стиля абзаца у роли текста — после «Переименовать стиль» или «Удалить стиль…» с заменой.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RoleStyleName {
    pub role: TextRole,
    pub name: String,
}

impl Theme {
    /// Имя стиля абзаца, которым показан текст роли без своего стиля.
    pub fn role_style_name(&self, role: TextRole) -> &str {
        self.role_style_names.iter().find(|r| r.role == role).map(|r| r.name.as_str()).unwrap_or(role.style_name())
    }

    pub fn paragraph_style(&self, name: &str) -> Option<&NamedParagraphStyle> {
        self.paragraph_styles.iter().find(|s| s.name == name)
    }

    /// У документа без стилей абзаца (старые файлы, импорт) — стили Keynote из стилей ролей:
    /// текст выглядит как прежде, окно показывает полный список.
    pub fn ensure_paragraph_styles(&mut self) {
        if self.paragraph_styles.is_empty() {
            self.paragraph_styles = paragraph_styles_from_roles(&self.text_styles);
            // Клавиши F1–F8 стилей абзаца до именованных стилей были на ролях (`title`…).
            for i in 0..self.style_shortcuts.len() {
                let sc = &self.style_shortcuts[i];
                if sc.kind == crate::StyleKind::Paragraph {
                    if let Some(role) = TextRole::ALL.into_iter().find(|r| r.id() == sc.style) {
                        self.style_shortcuts[i].style = self.role_style_name(role).to_string();
                    }
                }
            }
        }
    }
}

/// Стили абзаца Keynote для темы: стили ролей — под их именами, остальные — в пропорциях
/// темы Keynote «Основная белая» (заголовок 116 пт, основной текст 48 пт).
pub fn paragraph_styles_from_roles(ts: &ThemeTextStyles) -> Vec<NamedParagraphStyle> {
    use paragraph_style_names::*;
    let size = |s: &TextStyle| ts.default.char_style.merged(&s.char_style).font_size.unwrap_or(24.0);
    let (title, body) = (size(&ts.title), size(&ts.text_box));
    let k_title = title / 116.0;
    let k_body = body / 48.0;
    let named = |name: &str, style: TextStyle| NamedParagraphStyle { name: name.to_string(), style };
    let with = |base: &TextStyle, char: CharStyle, para: ParagraphStyle| TextStyle {
        char_style: base.char_style.merged(&char),
        paragraph_style: base.paragraph_style.merged(&para),
    };
    let sized = |pt: f64| CharStyle { font_size: Some(round(pt)), ..Default::default() };
    let weight = |pt: f64, w: u16| CharStyle { font_size: Some(round(pt)), font_weight: Some(w), bold: Some(w >= 600), ..Default::default() };
    let align = |a: TextAlign| ParagraphStyle { align: Some(a), ..Default::default() };
    let none = ParagraphStyle::default;
    vec![
        named(TITLE, ts.title.clone()),
        named(TITLE_SMALL, with(&ts.title, sized(85.0 * k_title), none())),
        named(SUBTITLE, ts.subtitle.clone()),
        named(SUBTITLE_ALT, with(&ts.subtitle, CharStyle::default(), align(TextAlign::Center))),
        named(BODY, ts.text_box.clone()),
        named(CAPTION, ts.caption.clone()),
        named(QUOTE, with(&ts.text_box, weight(85.0 * k_title, 500), ParagraphStyle { space_before: Some(0.0), ..none() })),
        named(ATTRIBUTION, with(&ts.text_box, weight(36.0 * k_body, 700), ParagraphStyle { space_before: Some(0.0), line_spacing: Some(1.0), ..none() })),
        named(HEADING, with(&ts.text_box, weight(36.0 * k_body, 700), ParagraphStyle { space_before: Some(0.0), line_spacing: Some(1.0), ..none() })),
        named(AGENDA, with(&ts.text_box, sized(55.0 * k_body), ParagraphStyle { space_before: Some(round(18.0 * k_body)), line_spacing: Some(1.0), ..none() })),
        named(STATEMENT, with(&ts.title, weight(116.0 * k_title, 500), align(TextAlign::Center))),
        named(SECTION, with(&ts.title, weight(116.0 * k_title, 500), none())),
        named(FACT, with(&ts.title, weight(250.0 * k_title, 700), align(TextAlign::Center))),
    ]
}

/// Стили абзаца темы, которую Keynote 14.5 строит при открытии чужого PPTX: английские имена
/// без перевода. Заголовок — «Title», основной текст и подзаголовок — «Bullets», текстовый блок
/// и текст фигуры — «Caption» (замеры K по h0-dot). Вид стилей — стили ролей, текст не меняется.
pub fn pptx_paragraph_styles(ts: &ThemeTextStyles) -> (Vec<NamedParagraphStyle>, Vec<RoleStyleName>) {
    let named = |name: &str, style: &TextStyle| NamedParagraphStyle { name: name.to_string(), style: style.clone() };
    let styles = vec![
        named("Title", &ts.title),
        named("Body", &ts.body),
        named("Bullets", &ts.body),
        named("Caption", &ts.text_box),
        named("Label", &ts.label),
    ];
    let role = |role: TextRole, name: &str| RoleStyleName { role, name: name.to_string() };
    let roles = vec![
        role(TextRole::Title, "Title"),
        role(TextRole::Subtitle, "Bullets"),
        role(TextRole::Body, "Bullets"),
        role(TextRole::Caption, "Caption"),
        role(TextRole::Label, "Caption"),
        role(TextRole::TextBox, "Caption"),
    ];
    (styles, roles)
}

fn round(pt: f64) -> f64 {
    pt.round().max(1.0)
}
