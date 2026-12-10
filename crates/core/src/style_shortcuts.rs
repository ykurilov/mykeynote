//! «Сочетание клавиш» стилей абзацев, символов и списков, как у Keynote: F1–F8.
//! Клавиша, занятая другим стилем (любого вида), у Keynote в подменю серая — здесь ошибка.
use std::sync::Arc;

use mk_model::*;

use crate::CoreError;

/// Есть ли в теме стиль `style` вида `kind`.
pub fn style_exists(theme: &Theme, kind: StyleKind, style: &str) -> bool {
    match kind {
        StyleKind::Paragraph => theme.paragraph_style(style).is_some(),
        StyleKind::Character => theme.char_style(style).is_some(),
        StyleKind::List => theme.list_style(style).is_some(),
    }
}

pub(crate) fn set_style_shortcut(p: &mut Presentation, kind: StyleKind, style: &str, key: Option<u8>) -> Result<(), CoreError> {
    if !style_exists(&p.theme, kind, style) {
        return Err(CoreError::Invalid(format!("нет стиля «{style}»")));
    }
    if let Some(k) = key {
        if !STYLE_SHORTCUT_KEYS.contains(&k) {
            return Err(CoreError::Invalid(format!("клавиша стиля — F1–F8, а не F{k}")));
        }
        if let Some(other) = p.theme.style_for_shortcut(k).filter(|s| !(s.kind == kind && s.style == style)) {
            return Err(CoreError::Invalid(format!("F{k} уже у стиля «{}»: сначала снимите её там", other.style)));
        }
    }
    let theme = Arc::make_mut(&mut p.theme);
    theme.style_shortcuts.retain(|s| !(s.kind == kind && s.style == style));
    if let Some(key) = key {
        theme.style_shortcuts.push(StyleShortcut { key, kind, style: style.to_string() });
        theme.style_shortcuts.sort_by_key(|s| s.key);
    }
    Ok(())
}

/// Клавиши стилей, которых больше нет в теме, снимаются.
pub(crate) fn drop_lost_shortcuts(theme: &mut Theme) {
    let lost: Vec<usize> = (0..theme.style_shortcuts.len()).filter(|&i| {
        let s = &theme.style_shortcuts[i];
        !style_exists(theme, s.kind, &s.style)
    }).collect();
    for i in lost.into_iter().rev() {
        theme.style_shortcuts.remove(i);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn presentation() -> Presentation {
        mk_themes::new_presentation(mk_themes::default_theme())
    }

    #[test]
    fn one_key_one_style_of_any_kind() {
        let mut p = presentation();
        let bold = p.theme.char_styles[0].name.clone();
        set_style_shortcut(&mut p, StyleKind::Paragraph, paragraph_style_names::TITLE, Some(1)).unwrap();
        assert_eq!(p.theme.style_shortcut(StyleKind::Paragraph, paragraph_style_names::TITLE), Some(1));
        let err = set_style_shortcut(&mut p, StyleKind::Character, &bold, Some(1)).unwrap_err();
        assert!(err.to_string().contains("F1"), "чужую клавишу не перехватить: {err}");
        // Своя клавиша меняется на другую, прежняя освобождается.
        set_style_shortcut(&mut p, StyleKind::Paragraph, paragraph_style_names::TITLE, Some(2)).unwrap();
        set_style_shortcut(&mut p, StyleKind::Character, &bold, Some(1)).unwrap();
        assert_eq!(p.theme.style_for_shortcut(1).map(|s| s.kind), Some(StyleKind::Character));
        // «Нет» снимает клавишу.
        set_style_shortcut(&mut p, StyleKind::Paragraph, paragraph_style_names::TITLE, None).unwrap();
        assert_eq!(p.theme.style_shortcut(StyleKind::Paragraph, paragraph_style_names::TITLE), None);
        assert!(set_style_shortcut(&mut p, StyleKind::List, "Пункт", Some(9)).is_err(), "только F1–F8");
        assert!(set_style_shortcut(&mut p, StyleKind::List, "Нет такого", Some(3)).is_err(), "стиль должен быть");
    }
}
