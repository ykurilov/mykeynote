//! «Стили абзацев» и «Стили символов» темы, как в окнах Keynote: замена списка, перенос ссылок
//! на новое имя («Переименовать стиль», «Удалить стиль…» с заменой) и «Заново определить из выбранного».
use std::sync::Arc;

use mk_model::*;

use crate::{CoreError, ListStyleRename};

pub(crate) fn set_paragraph_styles(p: &mut Presentation, styles: Vec<NamedParagraphStyle>, renames: &[ListStyleRename]) -> Result<(), CoreError> {
    check_names(styles.iter().map(|s| s.name.as_str()), "абзаца")?;
    // Ссылки текста переходят на `to`: стиль с этим именем должен остаться, иначе текст сошлётся в никуда.
    if let Some(r) = renames.iter().find(|r| !styles.iter().any(|s| s.name == r.to)) {
        return Err(CoreError::Invalid(format!("стиль абзаца «{}» заменяется на «{}», а его нет в списке", r.from, r.to)));
    }
    let mut next = (*p.theme).clone();
    let theme = &mut next;
    let old = std::mem::take(&mut theme.paragraph_styles);
    let old_style = |name: &str| old.iter().find(|s| s.name == name).map(|s| &s.style);
    let new_style = |name: &str| styles.iter().find(|s| s.name == name).map(|s| &s.style);
    let was = |name: &str| old.iter().any(|s| s.name == name);
    for role in TextRole::ALL {
        let shown = theme.role_style_name(role).to_string();
        let rename = renames.iter().find(|r| r.from == shown);
        let name = rename.map_or(shown.clone(), |r| r.to.clone());
        let Some(new) = new_style(&name) else {
            // «Надпись» фигур в списке окна нет — её и не удалить.
            if was(&shown) {
                return Err(CoreError::Invalid(format!("стиль абзаца «{shown}» у текста темы удаляется только с заменой")));
            }
            continue;
        };
        // Стиль роли — вид заполнителей: правки стиля (и замена удалённого) ложатся и на него.
        let before = match rename {
            Some(r) if was(&r.to) => old_style(&r.from),
            _ => old_style(&shown),
        };
        if let Some(before) = before {
            apply_delta(theme.text_styles.for_role_mut(role), before, new);
        }
        theme.role_style_names.retain(|r| r.role != role);
        if name != role.style_name() {
            theme.role_style_names.push(RoleStyleName { role, name });
        }
    }
    move_shortcuts(theme, StyleKind::Paragraph, renames, |n| was(n));
    theme.paragraph_styles = styles;
    crate::style_shortcuts::drop_lost_shortcuts(theme);
    p.theme = Arc::new(next);
    if !renames.is_empty() {
        each_text_part(p, &mut |part| {
            if let TextPart::Paragraph(s) = part {
                if let Some(r) = s.style_name.as_ref().and_then(|n| renames.iter().find(|r| &r.from == n)) {
                    s.style_name = Some(r.to.clone());
                }
            }
        });
    }
    Ok(())
}

pub(crate) fn set_char_styles(p: &mut Presentation, styles: Vec<NamedCharStyle>, renames: &[ListStyleRename]) -> Result<(), CoreError> {
    check_names(styles.iter().map(|s| s.name.as_str()), "символов")?;
    let theme = Arc::make_mut(&mut p.theme);
    let was: Vec<String> = theme.char_styles.iter().map(|c| c.name.clone()).collect();
    move_shortcuts(theme, StyleKind::Character, renames, |n| was.iter().any(|w| w == n));
    theme.char_styles = styles;
    crate::style_shortcuts::drop_lost_shortcuts(theme);
    // Удалённый без замены («Нет») стиль снимается с текста.
    let names: Vec<String> = theme.char_styles.iter().map(|c| c.name.clone()).collect();
    each_text_part(p, &mut |part| {
        let TextPart::Run(r) = part else { return };
        let Some(n) = r.char_style_name.clone() else { return };
        if let Some(to) = renames.iter().find(|x| x.from == n) {
            r.char_style_name = names.contains(&to.to).then(|| to.to.clone());
        } else if !names.contains(&n) {
            r.char_style_name = None;
        }
    });
    Ok(())
}

fn check_names<'a>(names: impl Iterator<Item = &'a str>, kind: &str) -> Result<(), CoreError> {
    let mut seen: Vec<&str> = Vec::new();
    for n in names {
        if n.trim().is_empty() {
            return Err(CoreError::Invalid(format!("у стиля {kind} должно быть имя")));
        }
        if seen.contains(&n) {
            return Err(CoreError::Invalid(format!("стиль {kind} «{n}» уже есть")));
        }
        seen.push(n);
    }
    if kind == "абзаца" && seen.is_empty() {
        return Err(CoreError::Invalid("в теме должен остаться хотя бы один стиль абзаца".into()));
    }
    Ok(())
}

/// «Переименовать стиль» уносит клавишу с собой; «Удалить стиль…» (замена — стиль, что уже был) её снимает.
fn move_shortcuts(theme: &mut Theme, kind: StyleKind, renames: &[ListStyleRename], was: impl Fn(&str) -> bool) {
    for sc in theme.style_shortcuts.iter_mut().filter(|s| s.kind == kind) {
        if let Some(r) = renames.iter().find(|r| r.from == sc.style && !was(&r.to)) {
            sc.style = r.to.clone();
        }
    }
}

/// Поля, которыми `new` отличается от `old`, ложатся на `target`; прочие поля `target` (пункты роли и т. п.) остаются.
fn apply_delta(target: &mut TextStyle, old: &TextStyle, new: &TextStyle) {
    if old == new {
        return;
    }
    let (old, new) = (to_map(old), to_map(new));
    let mut t = to_map(target);
    for part in ["charStyle", "paragraphStyle"] {
        let empty = serde_json::Map::new();
        let (o, n) = (obj(&old, part).unwrap_or(&empty), obj(&new, part).unwrap_or(&empty));
        let tp = t.entry(part).or_insert_with(|| serde_json::Value::Object(Default::default()));
        let serde_json::Value::Object(tp) = tp else { continue };
        for key in o.keys().chain(n.keys()) {
            if o.get(key) != n.get(key) {
                match n.get(key) {
                    Some(v) => tp.insert(key.clone(), v.clone()),
                    None => tp.remove(key),
                };
            }
        }
    }
    if let Ok(style) = serde_json::from_value(serde_json::Value::Object(t)) {
        *target = style;
    }
}

fn to_map(s: &TextStyle) -> serde_json::Map<String, serde_json::Value> {
    match serde_json::to_value(s) {
        Ok(serde_json::Value::Object(m)) => m,
        _ => Default::default(),
    }
}

fn obj<'a>(m: &'a serde_json::Map<String, serde_json::Value>, key: &str) -> Option<&'a serde_json::Map<String, serde_json::Value>> {
    m.get(key).and_then(|v| v.as_object())
}

enum TextPart<'a> {
    Paragraph(&'a mut ParagraphStyle),
    Run(&'a mut TextRun),
}

/// Все абзацы и куски документа: макеты темы, слайды, заметки.
fn each_text_part(p: &mut Presentation, f: &mut dyn FnMut(TextPart)) {
    fn body(b: &mut TextBody, f: &mut dyn FnMut(TextPart)) {
        for p in &mut b.paragraphs {
            f(TextPart::Paragraph(&mut p.style));
            p.runs.iter_mut().for_each(|r| f(TextPart::Run(r)));
        }
    }
    let theme = Arc::make_mut(&mut p.theme);
    for o in theme.layouts.iter_mut().flat_map(|l| l.objects.iter_mut()) {
        crate::fonts::texts_mut(o, &mut |t| {
            f(TextPart::Paragraph(&mut t.paragraph_style));
            body(&mut t.body, f);
        });
    }
    for slide in &mut p.slides {
        let slide = Arc::make_mut(slide);
        for o in &mut slide.objects {
            crate::fonts::texts_mut(o, &mut |t| {
                f(TextPart::Paragraph(&mut t.paragraph_style));
                body(&mut t.body, f);
            });
        }
        slide.notes_body.iter_mut().for_each(|b| body(b, f));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mk_model::paragraph_style_names::*;

    fn presentation() -> Presentation {
        let mut p = mk_themes::new_presentation(mk_themes::default_theme());
        let mut named = TextContent::new(TextRole::TextBox, "цитата");
        named.paragraph_style.style_name = Some(SUBTITLE.into());
        named.body.paragraphs[0].runs[0].char_style_name = Some(p.theme.char_styles[0].name.clone());
        let slide = Arc::make_mut(&mut p.slides[0]);
        slide.objects.push(SlideObject::text(Frame::new(0.0, 0.0, 400.0, 100.0), named));
        p
    }

    fn named_text(p: &Presentation) -> &TextContent {
        p.slides[0].objects.iter().rev().find_map(|o| o.text_content()).unwrap()
    }

    fn renamed(p: &Presentation, from: &str, to: &str) -> Vec<NamedParagraphStyle> {
        p.theme.paragraph_styles.iter().map(|s| if s.name == from { NamedParagraphStyle { name: to.into(), ..s.clone() } } else { s.clone() }).collect()
    }

    fn rename(from: &str, to: &str) -> Vec<ListStyleRename> {
        vec![ListStyleRename { from: from.into(), to: to.into() }]
    }

    #[test]
    fn rename_moves_references_role_name_and_shortcut() {
        let mut p = presentation();
        crate::style_shortcuts::set_style_shortcut(&mut p, StyleKind::Paragraph, TITLE, Some(2)).unwrap();
        let title_look = p.theme.text_styles.title.clone();
        let s = renamed(&p, TITLE, "Шапка");
        set_paragraph_styles(&mut p, s, &rename(TITLE, "Шапка")).unwrap();
        assert_eq!(p.theme.role_style_name(TextRole::Title), "Шапка", "заполнитель заголовка показан под новым именем");
        assert_eq!(p.theme.text_styles.title, title_look, "вид заголовка не меняется");
        assert_eq!(p.theme.style_shortcut(StyleKind::Paragraph, "Шапка"), Some(2), "клавиша ушла с новым именем");
        let s = renamed(&p, SUBTITLE, "Второй");
        set_paragraph_styles(&mut p, s, &rename(SUBTITLE, "Второй")).unwrap();
        assert_eq!(named_text(&p).paragraph_style.style_name.as_deref(), Some("Второй"), "ссылка текста — на новое имя");
        // Обратно к имени Keynote — своего имени у роли больше нет.
        let s = renamed(&p, "Шапка", TITLE);
        set_paragraph_styles(&mut p, s, &rename("Шапка", TITLE)).unwrap();
        assert!(p.theme.role_style_names.iter().all(|r| r.role != TextRole::Title), "{:?}", p.theme.role_style_names);
    }

    #[test]
    fn rename_to_a_missing_style_is_refused() {
        let mut p = presentation();
        let before = p.theme.clone();
        let without: Vec<_> = p.theme.paragraph_styles.iter().filter(|s| s.name != SUBTITLE).cloned().collect();
        let err = set_paragraph_styles(&mut p, without, &rename(SUBTITLE, "Нет такого")).unwrap_err();
        assert!(err.to_string().contains("Нет такого"), "{err}");
        assert_eq!(p.theme, before, "тема не тронута");
        assert_eq!(named_text(&p).paragraph_style.style_name.as_deref(), Some(SUBTITLE), "ссылка текста не тронута");
    }

    #[test]
    fn delete_with_replacement_restyles_texts_and_placeholders() {
        let mut p = presentation();
        crate::style_shortcuts::set_style_shortcut(&mut p, StyleKind::Paragraph, SUBTITLE, Some(4)).unwrap();
        let caption = p.theme.paragraph_style(CAPTION).unwrap().style.clone();
        let without: Vec<_> = p.theme.paragraph_styles.iter().filter(|s| s.name != SUBTITLE).cloned().collect();
        set_paragraph_styles(&mut p, without, &rename(SUBTITLE, CAPTION)).unwrap();
        assert_eq!(named_text(&p).paragraph_style.style_name.as_deref(), Some(CAPTION));
        assert_eq!(p.theme.role_style_name(TextRole::Subtitle), CAPTION, "заполнитель подзаголовка — в стиле замены");
        let sub = TextStyleCascade::new(&p.theme, &TextContent::new(TextRole::Subtitle, "x"));
        let want = TextStyleCascade::new(&p.theme, &{
            let mut t = TextContent::new(TextRole::TextBox, "x");
            t.paragraph_style.style_name = Some(CAPTION.into());
            t
        });
        let run = TextRun::default();
        assert_eq!(sub.text_run(&run), want.text_run(&run), "подзаголовок выглядит как «{CAPTION}»");
        assert_eq!(sub.paragraph(&ParagraphStyle::default()).align, want.paragraph(&ParagraphStyle::default()).align);
        assert_eq!(caption.char_style.color, p.theme.text_styles.subtitle.char_style.color);
        assert!(p.theme.style_shortcuts.is_empty(), "клавиша удалённого стиля снята: {:?}", p.theme.style_shortcuts);
    }

    #[test]
    fn redefine_changes_placeholders_of_that_style_and_keeps_their_bullets() {
        let mut p = presentation();
        let bullet = p.theme.text_styles.body.paragraph_style.bullet.clone();
        let mut styles = p.theme.paragraph_styles.clone();
        let body = styles.iter_mut().find(|s| s.name == BODY).unwrap();
        body.style.char_style.font_size = Some(61.0);
        body.style.char_style.italic = Some(true);
        set_paragraph_styles(&mut p, styles, &[]).unwrap();
        for role in [TextRole::Body, TextRole::TextBox] {
            let c = TextStyleCascade::new(&p.theme, &TextContent::new(role, "x")).text_run(&TextRun::default());
            assert_eq!((c.font_size, c.italic), (61.0, true), "{role:?}");
        }
        assert_eq!(p.theme.text_styles.body.paragraph_style.bullet, bullet, "пункты заполнителя остались");
        let title = TextStyleCascade::new(&p.theme, &TextContent::new(TextRole::Title, "x")).text_run(&TextRun::default());
        assert!(!title.italic, "заголовок не тронут");
    }

    #[test]
    fn style_of_theme_text_is_deleted_only_with_replacement() {
        let mut p = presentation();
        let without: Vec<_> = p.theme.paragraph_styles.iter().filter(|s| s.name != BODY).cloned().collect();
        assert!(set_paragraph_styles(&mut p, without.clone(), &[]).is_err());
        let quote: Vec<_> = p.theme.paragraph_styles.iter().filter(|s| s.name != QUOTE).cloned().collect();
        assert!(set_paragraph_styles(&mut p, quote, &[]).is_ok(), "стиль без текста темы удаляется и без замены");
        let mut dup = p.theme.paragraph_styles.clone();
        dup.push(dup[0].clone());
        assert!(set_paragraph_styles(&mut p, dup, &[]).is_err(), "имена не повторяются");
        assert!(set_paragraph_styles(&mut p, vec![], &[]).is_err());
    }

    #[test]
    fn char_styles_rename_and_delete_move_or_drop_references() {
        let mut p = presentation();
        let first = p.theme.char_styles[0].name.clone();
        crate::style_shortcuts::set_style_shortcut(&mut p, StyleKind::Character, &first, Some(5)).unwrap();
        let mut styles = p.theme.char_styles.clone();
        styles[0].name = "Мой".into();
        set_char_styles(&mut p, styles, &rename(&first, "Мой")).unwrap();
        assert_eq!(named_text(&p).body.paragraphs[0].runs[0].char_style_name.as_deref(), Some("Мой"));
        assert_eq!(p.theme.style_shortcut(StyleKind::Character, "Мой"), Some(5));
        let rest: Vec<_> = p.theme.char_styles.iter().filter(|s| s.name != "Мой").cloned().collect();
        set_char_styles(&mut p, rest, &[]).unwrap();
        assert_eq!(named_text(&p).body.paragraphs[0].runs[0].char_style_name, None, "удалённый стиль снят с текста");
        assert!(p.theme.style_shortcuts.is_empty());
    }
}
