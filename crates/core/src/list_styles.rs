//! «Стили списков» темы: замена списка и перенос ссылок абзацев на новое имя.
use std::sync::Arc;

use mk_model::*;

use crate::{CoreError, ListStyleRename};

pub(crate) fn set_list_styles(p: &mut Presentation, styles: Vec<NamedListStyle>, renames: &[ListStyleRename]) -> Result<(), CoreError> {
    if styles.is_empty() {
        return Err(CoreError::Invalid("в теме должен остаться хотя бы один стиль списка".into()));
    }
    for (i, s) in styles.iter().enumerate() {
        if s.name.trim().is_empty() {
            return Err(CoreError::Invalid("у стиля списка должно быть имя".into()));
        }
        if styles[..i].iter().any(|o| o.name == s.name) {
            return Err(CoreError::Invalid(format!("стиль списка «{}» уже есть", s.name)));
        }
    }
    // «Нет» у Keynote не переименовать и не удалить.
    let fixed = list_style_names::NONE;
    if p.theme.list_styles.iter().any(|s| s.name == fixed) && (!styles.iter().any(|s| s.name == fixed) || renames.iter().any(|r| r.from == fixed)) {
        return Err(CoreError::Invalid(format!("стиль списка «{fixed}» не переименовать и не удалить")));
    }
    let styles = styles.into_iter().map(|s| NamedListStyle { style: s.style.list_part(), ..s }).collect();
    let theme = Arc::make_mut(&mut p.theme);
    // «Переименовать стиль» уносит клавишу с собой; «Удалить стиль…» (замена — стиль, что уже был) её снимает.
    let was: Vec<String> = theme.list_styles.iter().map(|s| s.name.clone()).collect();
    for sc in theme.style_shortcuts.iter_mut().filter(|s| s.kind == StyleKind::List) {
        if let Some(r) = renames.iter().find(|r| r.from == sc.style && !was.contains(&r.to)) {
            sc.style = r.to.clone();
        }
    }
    theme.list_styles = styles;
    crate::style_shortcuts::drop_lost_shortcuts(theme);
    if renames.is_empty() {
        return Ok(());
    }
    let rename = |s: &mut ParagraphStyle| {
        if let Some(r) = s.list_style.as_ref().and_then(|n| renames.iter().find(|r| &r.from == n)) {
            s.list_style = Some(r.to.clone());
        }
    };
    let text = |t: &mut TextContent| {
        rename(&mut t.paragraph_style);
        t.body.paragraphs.iter_mut().for_each(|p| rename(&mut p.style));
    };
    let ts = &mut theme.text_styles;
    for role in [&mut ts.default, &mut ts.title, &mut ts.subtitle, &mut ts.body, &mut ts.caption, &mut ts.label, &mut ts.text_box] {
        rename(&mut role.paragraph_style);
    }
    for o in theme.layouts.iter_mut().flat_map(|l| l.objects.iter_mut()) {
        crate::fonts::texts_mut(o, &mut |t| text(t));
    }
    for slide in &mut p.slides {
        let slide = Arc::make_mut(slide);
        slide.notes_body.iter_mut().flat_map(|b| b.paragraphs.iter_mut()).for_each(|p| rename(&mut p.style));
        for o in &mut slide.objects {
            crate::fonts::texts_mut(o, &mut |t| text(t));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn presentation() -> Presentation {
        mk_themes::new_presentation(mk_themes::default_theme())
    }

    #[test]
    fn none_style_cannot_be_renamed_or_deleted() {
        let mut p = presentation();
        let styles = p.theme.list_styles.clone();
        let without: Vec<_> = styles.iter().filter(|s| s.name != list_style_names::NONE).cloned().collect();
        assert!(set_list_styles(&mut p, without, &[]).is_err(), "удалить «Нет» нельзя");
        let renamed: Vec<_> = styles.iter().map(|s| if s.name == list_style_names::NONE { NamedListStyle { name: "Пусто".into(), ..s.clone() } } else { s.clone() }).collect();
        let rename = [ListStyleRename { from: list_style_names::NONE.into(), to: "Пусто".into() }];
        assert!(set_list_styles(&mut p, renamed, &rename).is_err(), "переименовать «Нет» нельзя");
        assert!(set_list_styles(&mut p, styles.clone(), &[]).is_ok(), "прочие правки проходят");
        let others: Vec<_> = styles.iter().filter(|s| s.name != list_style_names::BULLET).cloned().collect();
        assert!(set_list_styles(&mut p, others, &[ListStyleRename { from: list_style_names::BULLET.into(), to: list_style_names::NONE.into() }]).is_ok(), "«Пункт» удаляется");
    }

    #[test]
    fn rename_keeps_the_shortcut_and_delete_drops_it() {
        let mut p = presentation();
        crate::style_shortcuts::set_style_shortcut(&mut p, StyleKind::List, list_style_names::BULLET, Some(3)).unwrap();
        let renamed: Vec<_> = p.theme.list_styles.iter().map(|s| if s.name == list_style_names::BULLET { NamedListStyle { name: "Маркер".into(), ..s.clone() } } else { s.clone() }).collect();
        set_list_styles(&mut p, renamed, &[ListStyleRename { from: list_style_names::BULLET.into(), to: "Маркер".into() }]).unwrap();
        assert_eq!(p.theme.style_shortcut(StyleKind::List, "Маркер"), Some(3), "клавиша ушла с новым именем");
        let without: Vec<_> = p.theme.list_styles.iter().filter(|s| s.name != "Маркер").cloned().collect();
        set_list_styles(&mut p, without, &[ListStyleRename { from: "Маркер".into(), to: list_style_names::NONE.into() }]).unwrap();
        assert!(p.theme.style_shortcuts.is_empty(), "у удалённого стиля клавиши нет, и замене она не достаётся: {:?}", p.theme.style_shortcuts);
    }
}
