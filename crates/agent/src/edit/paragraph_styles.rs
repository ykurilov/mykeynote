//! «Стили абзацев» и «Стили символов» темы, как во всплывающих окнах Keynote: «+» (новый стиль из выбранного),
//! «Обновить» / «Заново определить из выбранного», «Переименовать стиль», «Удалить стиль…».
use mk_core::{Command, ListStyleRename};
use mk_model::*;

use super::EditCtx;
use crate::output::{AResult, AgentError};
use crate::values::Fields;

impl EditCtx<'_> {
    /// `addParagraphStyle {object, name?, slide?}`: шрифт и абзац первого абзаца объекта — новым стилем
    /// после показанного у объекта (имя по умолчанию «<стиль> 1», как «+» Keynote); объект на него ссылается.
    pub(super) fn add_paragraph_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "object", "slide"])?;
        let (slide, o) = self.styled_text(f, "paragraph styles")?;
        let theme = self.theme();
        let shown = self.shown_paragraph_style(&o);
        let name = match f.str("name")? {
            Some(n) => n.trim().to_string(),
            None => free_name(&shown, |n| theme.paragraph_style(n).is_some()),
        };
        if theme.paragraph_style(&name).is_some() {
            return Err(AgentError::new(format!("paragraph style '{name}' already exists; updateParagraphStyle redefines it")));
        }
        let mut styles = theme.paragraph_styles.clone();
        let at = styles.iter().position(|s| s.name == shown).map_or(styles.len(), |i| i + 1);
        styles.insert(at, NamedParagraphStyle { name: name.clone(), style: self.first_paragraph_look(&o) });
        self.push(Command::SetParagraphStyles { styles, renames: vec![] })?;
        self.restyle(slide, o, Some(name))
    }

    /// `updateParagraphStyle {object, name?=its style, slide?}`: стиль берёт шрифт и абзац первого абзаца объекта
    /// (и заполнители этого стиля); свои поля объекта снимаются.
    pub(super) fn update_paragraph_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "object", "slide"])?;
        let (slide, o) = self.styled_text(f, "paragraph styles")?;
        let name = f.str("name")?.map(str::to_string).unwrap_or_else(|| self.shown_paragraph_style(&o));
        let look = self.first_paragraph_look(&o);
        let mut styles = self.theme().paragraph_styles.clone();
        let Some(slot) = styles.iter_mut().find(|s| s.name == name) else { return Err(self.no_paragraph_style(&name)) };
        slot.style = look;
        self.push(Command::SetParagraphStyles { styles, renames: vec![] })?;
        self.restyle(slide, o, Some(name))
    }

    /// `renameParagraphStyle {name, to}`.
    pub(super) fn rename_paragraph_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "to"])?;
        let (name, to) = (f.req_str("name")?.to_string(), f.req_str("to")?.trim().to_string());
        let mut styles = self.theme().paragraph_styles.clone();
        if name != to && styles.iter().any(|s| s.name == to) {
            return Err(AgentError::new(format!("paragraph style '{to}' already exists")));
        }
        let Some(slot) = styles.iter_mut().find(|s| s.name == name) else { return Err(self.no_paragraph_style(&name)) };
        slot.name = to.clone();
        self.push(Command::SetParagraphStyles { styles, renames: vec![ListStyleRename { from: name, to }] }).map(drop)
    }

    /// `deleteParagraphStyle {name, replaceWith?}`: стиль, которым набран текст (или текст темы), удаляется только с заменой.
    pub(super) fn delete_paragraph_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "replaceWith"])?;
        let name = f.req_str("name")?.to_string();
        let theme = self.theme();
        let mut styles = theme.paragraph_styles.clone();
        let Some(i) = styles.iter().position(|s| s.name == name) else { return Err(self.no_paragraph_style(&name)) };
        styles.remove(i);
        if styles.is_empty() {
            return Err(AgentError::new(format!("'{name}' is the only paragraph style and stays")));
        }
        let others: Vec<&str> = styles.iter().map(|s| s.name.as_str()).collect();
        let renames = match f.str("replaceWith")? {
            Some(to) if others.contains(&to) => vec![ListStyleRename { from: name, to: to.to_string() }],
            Some(to) => return Err(AgentError::new(format!("bad replaceWith '{to}': one of {}", others.join(", ")))),
            None if paragraph_style_used(self.p(), &name) => {
                return Err(AgentError::new(format!("'{name}' is used in the document: 'replaceWith' is required ({})", others.join(", "))))
            }
            None => vec![],
        };
        self.push(Command::SetParagraphStyles { styles, renames }).map(drop)
    }

    /// `addCharStyle {object, name?, slide?}`: свой шрифт первого куска объекта — новым стилем символов;
    /// куски объекта на него ссылаются.
    pub(super) fn add_char_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "object", "slide"])?;
        let (slide, o) = self.styled_text(f, "character styles")?;
        let theme = self.theme();
        let shown = first_run(&o).and_then(|r| r.char_style_name.clone());
        let name = match f.str("name")? {
            Some(n) => n.trim().to_string(),
            None => free_name(shown.as_deref().unwrap_or("Стиль символов"), |n| theme.char_style(n).is_some()),
        };
        if theme.char_style(&name).is_some() {
            return Err(AgentError::new(format!("character style '{name}' already exists; updateCharStyle redefines it")));
        }
        let mut styles = theme.char_styles.clone();
        let at = shown.and_then(|s| styles.iter().position(|c| c.name == s)).map_or(styles.len(), |i| i + 1);
        styles.insert(at, NamedCharStyle { name: name.clone(), style: own_char_look(&o) });
        self.push(Command::SetCharStyles { styles, renames: vec![] })?;
        self.use_char_style(slide, o, &name)
    }

    /// `updateCharStyle {object, name?=its first run's style, slide?}`.
    pub(super) fn update_char_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "object", "slide"])?;
        let (slide, o) = self.styled_text(f, "character styles")?;
        let name = match f.str("name")? {
            Some(n) => n.to_string(),
            None => first_run(&o).and_then(|r| r.char_style_name.clone()).ok_or_else(|| AgentError::new("the object's text has no character style: give 'name'"))?,
        };
        let mut styles = self.theme().char_styles.clone();
        let Some(slot) = styles.iter_mut().find(|s| s.name == name) else { return Err(self.no_char_style(&name)) };
        let named = slot.style.clone();
        slot.style = named.merged(&own_char_look(&o));
        self.push(Command::SetCharStyles { styles, renames: vec![] })?;
        self.use_char_style(slide, o, &name)
    }

    /// `renameCharStyle {name, to}`.
    pub(super) fn rename_char_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "to"])?;
        let (name, to) = (f.req_str("name")?.to_string(), f.req_str("to")?.trim().to_string());
        let mut styles = self.theme().char_styles.clone();
        if name != to && styles.iter().any(|s| s.name == to) {
            return Err(AgentError::new(format!("character style '{to}' already exists")));
        }
        let Some(slot) = styles.iter_mut().find(|s| s.name == name) else { return Err(self.no_char_style(&name)) };
        slot.name = to.clone();
        self.push(Command::SetCharStyles { styles, renames: vec![ListStyleRename { from: name, to }] }).map(drop)
    }

    /// `deleteCharStyle {name, replaceWith?}`: без замены («Нет») стиль снимается с текста.
    pub(super) fn delete_char_style(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "replaceWith"])?;
        let name = f.req_str("name")?.to_string();
        let mut styles = self.theme().char_styles.clone();
        let Some(i) = styles.iter().position(|s| s.name == name) else { return Err(self.no_char_style(&name)) };
        styles.remove(i);
        let renames = match f.str("replaceWith")? {
            None => vec![],
            Some(n) if n.eq_ignore_ascii_case("none") => vec![],
            Some(to) if styles.iter().any(|s| s.name == to) => vec![ListStyleRename { from: name, to: to.to_string() }],
            Some(to) => {
                let names: Vec<&str> = styles.iter().map(|s| s.name.as_str()).collect();
                return Err(AgentError::new(format!("bad replaceWith '{to}': one of {} or none", names.join(", "))));
            }
        };
        self.push(Command::SetCharStyles { styles, renames }).map(drop)
    }

    fn styled_text(&self, f: &Fields, what: &str) -> AResult<(SlideId, SlideObject)> {
        let v = f.get("object").ok_or_else(|| AgentError::new("'object' is required: the text the style is taken from"))?;
        let (slide, o) = self.object(v, f.get("slide"))?;
        if o.text_content().is_none() {
            return Err(AgentError::new(format!("{what} take a text, not {}", super::kind_name(&o.content))));
        }
        Ok((slide, o))
    }

    fn shown_paragraph_style(&self, o: &SlideObject) -> String {
        let t = o.text_content().expect("styled_text проверил текст");
        let first = t.body.paragraphs.first().map(|p| p.style.clone()).unwrap_or_default();
        TextStyleCascade::new(&self.theme(), t).style_name(&first)
    }

    /// Шрифт и абзац первого абзаца объекта (без стиля символов и без списка — у него свой стиль).
    fn first_paragraph_look(&self, o: &SlideObject) -> TextStyle {
        let t = o.text_content().expect("styled_text проверил текст");
        let cascade = TextStyleCascade::new(&self.theme(), t);
        let first = t.body.paragraphs.first();
        let para = first.map(|p| p.style.clone()).unwrap_or_default();
        let run = first.and_then(|p| p.runs.first()).map(|r| r.style.clone()).unwrap_or_default();
        let mut paragraph_style = cascade.paragraph_partial(&para);
        paragraph_style.clear_list_part();
        paragraph_style.list_style = None;
        paragraph_style.style_name = None;
        TextStyle { char_style: cascade.char_partial_in(&para, &run), paragraph_style }
    }

    fn restyle(&mut self, slide: SlideId, mut o: SlideObject, name: Option<String>) -> AResult<()> {
        let t = o.text_content_mut().expect("styled_text проверил текст");
        crate::values::use_paragraph_style(t, name);
        self.push(Command::UpdateObjects { slide, objects: vec![o] }).map(drop)
    }

    /// Куски объекта ссылаются на стиль символов, их свой шрифт снимается.
    fn use_char_style(&mut self, slide: SlideId, mut o: SlideObject, name: &str) -> AResult<()> {
        let t = o.text_content_mut().expect("styled_text проверил текст");
        for r in t.body.paragraphs.iter_mut().flat_map(|p| p.runs.iter_mut()) {
            r.char_style_name = Some(name.to_string());
            r.style = CharStyle::default();
        }
        self.push(Command::UpdateObjects { slide, objects: vec![o] }).map(drop)
    }

    fn no_paragraph_style(&self, name: &str) -> AgentError {
        let names: Vec<String> = self.theme().paragraph_styles.iter().map(|s| s.name.clone()).collect();
        AgentError::new(format!("no paragraph style '{name}': {}", names.join(", ")))
    }

    fn no_char_style(&self, name: &str) -> AgentError {
        let names: Vec<String> = self.theme().char_styles.iter().map(|s| s.name.clone()).collect();
        AgentError::new(format!("no character style '{name}': {}", names.join(", ")))
    }
}

fn first_run(o: &SlideObject) -> Option<&TextRun> {
    o.text_content()?.body.paragraphs.first()?.runs.first()
}

/// Свой шрифт первого куска поверх шрифта объекта — то, чем он отличается от стиля абзаца.
fn own_char_look(o: &SlideObject) -> CharStyle {
    let t = o.text_content().expect("styled_text проверил текст");
    t.char_style.merged(&first_run(o).map(|r| r.style.clone()).unwrap_or_default())
}

/// «<имя> 1», «<имя> 2»… — первое свободное, как у «+» Keynote.
fn free_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    (1..).map(|i| format!("{base} {i}")).find(|n| !taken(n)).expect("свободное имя есть всегда")
}

/// Набран ли стилем текст документа: ссылка у объекта или абзаца, либо стиль показан у текста темы.
fn paragraph_style_used(p: &Presentation, name: &str) -> bool {
    if TextRole::ALL.iter().any(|&r| p.theme.role_style_name(r) == name) {
        return true;
    }
    let mut used = false;
    let mut look = |t: &TextContent| {
        used |= t.paragraph_style.style_name.as_deref() == Some(name) || t.body.paragraphs.iter().any(|p| p.style.style_name.as_deref() == Some(name));
    };
    for o in p.theme.layouts.iter().flat_map(|l| l.objects.iter()).chain(p.slides.iter().flat_map(|s| s.objects.iter())) {
        texts(o, &mut look);
    }
    used
}

fn texts(o: &SlideObject, f: &mut impl FnMut(&TextContent)) {
    match &o.content {
        ObjectContent::Text(t) => f(&t.text),
        ObjectContent::Shape(s) => s.text.iter().for_each(|t| f(t)),
        ObjectContent::Table(t) => t.rows.iter().flat_map(|r| r.cells.iter()).for_each(|c| f(&c.text)),
        ObjectContent::Group(g) => g.objects.iter().for_each(|o| texts(o, f)),
        ObjectContent::Image(_) | ObjectContent::Video(_) | ObjectContent::WebVideo(_) | ObjectContent::LiveVideo(_) | ObjectContent::Gallery(_) | ObjectContent::Audio(_) | ObjectContent::Chart(_) => {}
    }
}
