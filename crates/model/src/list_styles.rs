//! «Стили списков» темы, как у Keynote: «Нет», «Пункт», «Изображение», «С буквами», «С числами».
//! Стиль задаёт только поля списка абзаца (маркер, отступы, размер, цвет, смещение);
//! абзац ссылается на него по имени, свои поля списка поверх стиля дают «*».
//! Тот же смысл в редакторе — app/src/editor/logic/listStyles.ts.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Bullet, ListNumberFormat, NumberKind, ParagraphStyle};

/// Именованный стиль списка темы.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NamedListStyle {
    pub name: String,
    /// Только поля списка ([`ParagraphStyle::list_part`]).
    pub style: ParagraphStyle,
}

/// Имена стилей Keynote 14.5 («Простая белая»), в порядке всплывающего окна.
pub mod list_style_names {
    pub const NONE: &str = "Нет";
    pub const BULLET: &str = "Пункт";
    pub const IMAGE: &str = "Изображение";
    pub const LETTERED: &str = "С буквами";
    pub const NUMBERED: &str = "С числами";
}

/// Стили списков новой темы, замер Keynote 14.5 при тексте 48 пт.
pub fn builtin_list_styles() -> Vec<NamedListStyle> {
    use list_style_names as n;
    let list = |name: &str, bullet: Bullet, text: f64, step: f64, size: f64| NamedListStyle {
        name: name.into(),
        style: ParagraphStyle {
            bullet: Some(bullet),
            indent_per_level: Some(step),
            bullet_indent: Some(0.0),
            text_indent: Some(text),
            bullet_size: Some(size),
            bullet_shift: Some(0.0),
            ..Default::default()
        },
    };
    let numbered = |kind| Bullet::Numbered { start: 1, format: ListNumberFormat { kind, ..Default::default() }, tiered: false, restart: false };
    vec![
        NamedListStyle {
            name: n::NONE.into(),
            style: ParagraphStyle { bullet: Some(Bullet::None), text_indent: Some(crate::TEXT_BOX_TEXT_INDENT), ..Default::default() },
        },
        list(n::BULLET, Bullet::Char { char: "•".into() }, 48.0, 48.0, 1.23),
        list(n::IMAGE, Bullet::Image { picture: crate::BulletPicture::Ring }, 48.0, 48.0, 0.4),
        list(n::LETTERED, numbered(NumberKind::UpperAlpha), 70.0, 70.0, 1.0),
        list(n::NUMBERED, numbered(NumberKind::Decimal), 70.0, 70.0, 1.0),
    ]
}

impl ParagraphStyle {
    /// Только поля, которые задаёт стиль списка.
    pub fn list_part(&self) -> ParagraphStyle {
        ParagraphStyle {
            bullet: self.bullet.clone(),
            indent_per_level: self.indent_per_level,
            bullet_indent: self.bullet_indent,
            text_indent: self.text_indent,
            bullet_color: self.bullet_color,
            bullet_size: self.bullet_size,
            bullet_shift: self.bullet_shift,
            ..Default::default()
        }
    }

    /// Убрать свои поля списка: абзац снова выглядит, как его стиль списка («Очистить замену»).
    /// Только список: поля списка и ссылка на стиль списка.
    pub fn list_only(&self) -> ParagraphStyle {
        ParagraphStyle { list_style: self.list_style.clone(), ..self.list_part() }
    }

    pub fn clear_list_part(&mut self) {
        self.bullet = None;
        self.indent_per_level = None;
        self.bullet_indent = None;
        self.text_indent = None;
        self.bullet_color = None;
        self.bullet_size = None;
        self.bullet_shift = None;
    }
}

impl crate::ResolvedParagraphStyle {
    /// Поля списка этого абзаца целиком — новый стиль списка или «Заново определить из выбранного».
    pub fn list_fields(&self) -> ParagraphStyle {
        ParagraphStyle {
            bullet: Some(self.bullet.clone()),
            indent_per_level: Some(self.indent_per_level),
            bullet_indent: self.bullet_indent,
            text_indent: self.text_indent,
            bullet_color: self.bullet_color,
            bullet_size: Some(self.bullet_size),
            bullet_shift: Some(self.bullet_shift),
            ..Default::default()
        }
    }

    /// Отличается ли список абзаца от стиля списка: «*» у имени.
    /// Сравниваются только поля, которые стиль задаёт.
    pub fn list_differs_from(&self, list: &ParagraphStyle) -> bool {
        let num = |mine: f64, theirs: Option<f64>| theirs.is_some_and(|t| (mine - t).abs() > 1e-6);
        let opt = |mine: Option<f64>, theirs: Option<f64>| theirs.is_some_and(|t| mine.is_none_or(|m| (m - t).abs() > 1e-6));
        // Без маркера отступ текста не рисуется: незаданный — 0, как в инспекторе (заполнители тем, Keynote 14.5).
        let no_marker_indent = matches!(self.bullet, Bullet::None).then_some(0.0);
        list.bullet.as_ref().is_some_and(|b| *b != self.bullet)
            || num(self.indent_per_level, list.indent_per_level)
            || opt(self.bullet_indent, list.bullet_indent)
            || opt(self.text_indent.or(no_marker_indent), list.text_indent)
            || list.bullet_color.is_some_and(|c| self.bullet_color != Some(c))
            || num(self.bullet_size, list.bullet_size)
            || num(self.bullet_shift, list.bullet_shift)
    }
}

/// Стиль списка абзаца, как его показывает Keynote: имя и «*», если свои поля списка
/// расходятся со стилем. Без явного имени — первый совпадающий стиль, иначе «Нет*».
#[derive(Clone, Debug, PartialEq)]
pub struct ListStyleShown {
    pub name: String,
    pub modified: bool,
}

impl crate::Theme {
    pub fn list_style(&self, name: &str) -> Option<&NamedListStyle> {
        self.list_styles.iter().find(|s| s.name == name)
    }

    /// Какой стиль списка показать для абзаца с явным именем `named` и окончательным стилем `resolved`.
    pub fn list_style_shown(&self, named: Option<&str>, resolved: &crate::ResolvedParagraphStyle) -> Option<ListStyleShown> {
        if let Some(s) = named.and_then(|n| self.list_style(n)) {
            return Some(ListStyleShown { name: s.name.clone(), modified: resolved.list_differs_from(&s.style) });
        }
        if let Some(s) = self.list_styles.iter().find(|s| !resolved.list_differs_from(&s.style)) {
            return Some(ListStyleShown { name: s.name.clone(), modified: false });
        }
        // Ни имени, ни совпадения (список из pptx): Keynote 14.5 показывает «Нет*» при любом маркере.
        let none = self.list_style(list_style_names::NONE).or(self.list_styles.first())?;
        Some(ListStyleShown { name: none.name.clone(), modified: true })
    }
}
