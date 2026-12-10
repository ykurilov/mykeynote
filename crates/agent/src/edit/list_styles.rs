//! «Стили списков» темы, как во всплывающем окне Keynote: «+» (новый стиль из выбранного),
//! «Обновить» / «Заново определить из выбранного», «Переименовать стиль», «Удалить стиль…».
use mk_core::{Command, ListStyleRename};
use mk_model::*;

use super::EditCtx;
use crate::output::{AResult, AgentError};
use crate::values::Fields;

impl EditCtx<'_> {
    /// `addListStyle {name, object, slide?}`: список первого абзаца объекта — новым стилем; объект на него ссылается.
    pub(super) fn add_list_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "object", "slide"])?;
        let name = f.req_str("name")?.trim().to_string();
        if self.theme().list_style(&name).is_some() {
            return Err(AgentError::new(format!("list style '{name}' already exists; updateListStyle redefines it")));
        }
        let (slide, o) = self.list_object(f)?;
        let mut styles = self.theme().list_styles.clone();
        styles.push(NamedListStyle { name: name.clone(), style: self.first_paragraph_list(&o)? });
        self.push(Command::SetListStyles { styles, renames: vec![] })?;
        self.use_list_style(slide, o, &name)
    }

    /// `updateListStyle {object, name?, slide?}`: стиль (по умолчанию — показанный у объекта) берёт список
    /// первого абзаца объекта; свои поля списка у объекта снимаются.
    pub(super) fn update_list_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "object", "slide"])?;
        let (slide, o) = self.list_object(f)?;
        let theme = self.theme();
        let name = match f.str("name")? {
            Some(n) => n.to_string(),
            None => {
                let t = o.text_content().expect("list_object проверил текст");
                let cascade = TextStyleCascade::new(&theme, t);
                let first = t.body.paragraphs.first().map(|p| p.style.clone()).unwrap_or_default();
                let named = cascade.paragraph_partial(&first).list_style;
                theme.list_style_shown(named.as_deref(), &cascade.paragraph(&first)).map(|s| s.name).ok_or_else(|| AgentError::new("the theme has no list styles"))?
            }
        };
        let style = self.first_paragraph_list(&o)?;
        let mut styles = theme.list_styles.clone();
        let Some(slot) = styles.iter_mut().find(|s| s.name == name) else { return Err(self.no_list_style(&name)) };
        slot.style = style;
        self.push(Command::SetListStyles { styles, renames: vec![] })?;
        self.use_list_style(slide, o, &name)
    }

    /// `renameListStyle {name, to}`: новое имя; абзацы со старым именем ссылаются на новое.
    pub(super) fn rename_list_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "to"])?;
        let (name, to) = (f.req_str("name")?.to_string(), f.req_str("to")?.trim().to_string());
        fixed_list_style(&name)?;
        let mut styles = self.theme().list_styles.clone();
        if name != to && styles.iter().any(|s| s.name == to) {
            return Err(AgentError::new(format!("list style '{to}' already exists")));
        }
        let Some(slot) = styles.iter_mut().find(|s| s.name == name) else { return Err(self.no_list_style(&name)) };
        slot.name = to.clone();
        self.push(Command::SetListStyles { styles, renames: vec![ListStyleRename { from: name, to }] }).map(drop)
    }

    /// `deleteListStyle {name, replaceWith}`: убрать стиль; его абзацы переходят на `replaceWith`, как «Удалить стиль…» Keynote.
    pub(super) fn delete_list_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "replaceWith"])?;
        let name = f.req_str("name")?.to_string();
        fixed_list_style(&name)?;
        let mut styles = self.theme().list_styles.clone();
        let Some(i) = styles.iter().position(|s| s.name == name) else { return Err(self.no_list_style(&name)) };
        let others: Vec<&str> = styles.iter().filter(|s| s.name != name).map(|s| s.name.as_str()).collect();
        if others.is_empty() {
            return Err(AgentError::new(format!("'{name}' is the only list style and stays")));
        }
        let to = f.str("replaceWith")?.ok_or_else(|| AgentError::new(format!("'replaceWith' is required: the style its paragraphs get ({})", others.join(", "))))?.to_string();
        if !others.contains(&to.as_str()) {
            return Err(AgentError::new(format!("bad replaceWith '{to}': one of {}", others.join(", "))));
        }
        styles.remove(i);
        self.push(Command::SetListStyles { styles, renames: vec![ListStyleRename { from: name, to }] }).map(drop)
    }

    fn list_object(&self, f: &Fields) -> AResult<(SlideId, SlideObject)> {
        let v = f.get("object").ok_or_else(|| AgentError::new("'object' is required: the text whose list becomes the style"))?;
        let (slide, o) = self.object(v, f.get("slide"))?;
        if o.text_content().is_none() {
            return Err(AgentError::new(format!("list styles take a text, not {}", super::kind_name(&o.content))));
        }
        Ok((slide, o))
    }

    fn first_paragraph_list(&self, o: &SlideObject) -> AResult<ParagraphStyle> {
        let t = o.text_content().ok_or_else(|| AgentError::new("list styles take a text"))?;
        let first = t.body.paragraphs.first().map(|p| p.style.clone()).unwrap_or_default();
        Ok(TextStyleCascade::new(&self.theme(), t).paragraph(&first).list_fields())
    }

    /// Объект ссылается на стиль, свои поля списка у объекта и абзацев снимаются.
    fn use_list_style(&mut self, slide: SlideId, mut o: SlideObject, name: &str) -> AResult<()> {
        let t = o.text_content_mut().expect("list_object проверил текст");
        t.paragraph_style.clear_list_part();
        t.paragraph_style.list_style = Some(name.to_string());
        for p in &mut t.body.paragraphs {
            p.style.clear_list_part();
            p.style.list_style = None;
        }
        self.push(Command::UpdateObjects { slide, objects: vec![o] }).map(drop)
    }

    fn no_list_style(&self, name: &str) -> AgentError {
        let names: Vec<String> = self.theme().list_styles.iter().map(|s| s.name.clone()).collect();
        AgentError::new(format!("no list style '{name}': {}", names.join(", ")))
    }
}

/// «Нет» у Keynote не переименовать и не удалить: в меню «>» эти пункты серые.
fn fixed_list_style(name: &str) -> AResult<()> {
    if name == list_style_names::NONE {
        return Err(AgentError::new(format!("list style '{name}' can't be renamed or deleted")));
    }
    Ok(())
}
