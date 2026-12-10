//! Инструмент `edit`: операции агента → команды ядра одним пакетом.
//!
//! Операции по очереди применяются к копии документа (`Session` над
//! снимком): так каждая следующая видит результат предыдущих, а ошибка
//! указывает на конкретную операцию. Затем весь список уходит в окно одной
//! командой `Batch` — один шаг отмены, всё или ничего.
use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;

use mk_core::{Command, DocId, ExecOptions, Origin, Session, Workspace};
use mk_model::*;
use mk_render::FontLibrary;

use crate::output::{AResult, AgentError, ToolCall};
use crate::values::*;

mod arrange;
mod cell_style;
mod chart;
mod comments;
mod copy_style;
mod gallery;
mod guides;

pub(crate) use chart::summary as chart_summary;
mod image;
mod image_styles;
mod line_styles;
mod object_styles;
mod labels;
mod links;
mod list_styles;
mod media;
mod paragraph_styles;
mod style_shortcuts;
mod table;

pub(crate) const OP_NAMES: &[&str] = &[
    "addSlide",
    "duplicateSlide",
    "deleteSlides",
    "moveSlide",
    "demoteSlide",
    "demoteItem",
    "promoteItem",
    "moveItem",
    "setSlide",
    "setBuilds",
    "addComment",
    "updateComment",
    "deleteComment",
    "setAuthorColor",
    "addGuide",
    "moveGuide",
    "removeGuide",
    "clearGuides",
    "setShow",
    "clearRecording",
    "setView",
    "addText",
    "addShape",
    "addMyShape",
    "saveMyShape",
    "renameMyShape",
    "deleteMyShape",
    "addImage",
    "replaceImage",
    "addVideo",
    "addWebVideo",
    "addLiveVideo",
    "addGallery",
    "addAudio",
    "addTable",
    "addChart",
    "extractRows",
    "extractColumns",
    "update",
    "deleteObjects",
    "setLink",
    "copyStyle",
    "pasteStyle",
    "pasteAnimation",
    "replaceFont",
    "replaceColor",
    "fitHeight",
    "replaceText",
    "arrange",
    "align",
    "distribute",
    "group",
    "ungroup",
    "combineShapes",
    "breakApart",
    "resetHandles",
    "toggleLineType",
    "setTheme",
    "setColors",
    "addImageStyle",
    "deleteImageStyle",
    "updateImageStyle",
    "addLineStyle",
    "deleteLineStyle",
    "updateLineStyle",
    "addStyle",
    "redefineStyle",
    "deleteStyle",
    "addListStyle",
    "updateListStyle",
    "renameListStyle",
    "deleteListStyle",
    "setStyleShortcut",
    "addParagraphStyle",
    "updateParagraphStyle",
    "renameParagraphStyle",
    "deleteParagraphStyle",
    "addCharStyle",
    "updateCharStyle",
    "renameCharStyle",
    "deleteCharStyle",
    "setTitle",
    "setSize",
    "setLocale",
    "addLayout",
    "setLayout",
    "deleteLayout",
];

/// Префикс «слайда»-макета: `layout:ID` в операциях объектов правит макет.
const LAYOUT_PREFIX: &str = "layout:";

/// Задержки «Автовоспроизведения» по умолчанию, как в Keynote.
const DEFAULT_TRANSITION_DELAY_MS: u32 = 3000;
const DEFAULT_BUILD_DELAY_MS: u32 = 1000;

/// Подпись шага отмены по умолчанию (видна в меню «Правка» окна).
const DEFAULT_LABEL: &str = "правку агента";

pub(crate) struct EditOutcome {
    pub revision: u64,
    pub slide_count: usize,
    /// Созданные слайды и объекты: `$ref=id` или просто id.
    pub created: Vec<String>,
    /// Что сделано не буквально, как просили (например, объединение расширено).
    pub notes: Vec<String>,
    /// Проверка раскладки тронутых объектов: только предупреждения.
    pub warnings: Vec<String>,
}

#[derive(Clone)]
enum Ref {
    Slide(SlideId),
    Object(SlideId, ObjectId),
}

struct EditCtx<'a> {
    call: &'a ToolCall,
    /// Для своих тем («user:…»): их документы лежат в папке тем программы.
    workspace: &'a Workspace,
    fonts: &'a FontLibrary,
    scratch: Session,
    commands: Vec<Command>,
    refs: HashMap<String, Ref>,
    created: Vec<String>,
    notes: Vec<String>,
    /// Картинки и музыка этого вызова: в документ — только вместе с пакетом.
    media: Vec<PlannedMedia>,
    /// Правки «Моих фигур»: в библиотеку — только после удачного пакета.
    my_shapes: Vec<MyShapeChange>,
}

/// Правка библиотеки «Мои фигуры» (она общая для программы и не отменяется).
pub(crate) enum MyShapeChange {
    Save { object: Box<SlideObject>, media: Vec<MediaEntry>, name: Option<String> },
    Rename { id: String, name: String },
    Delete { id: String },
}

/// Файл, который войдёт в документ вместе с пакетом.
pub(crate) enum PlannedMedia {
    /// Медиафайл уже подготовлен на черновике (картинка, видео, аудио) — переносится как есть.
    Picture(MediaEntry),
}

pub(crate) fn run_edit(workspace: &Workspace, fonts: &FontLibrary, doc: &DocId, call: &ToolCall) -> AResult<EditOutcome> {
    let plan = plan_edit(workspace, fonts, doc, call)?;
    let before = workspace.read(doc, |s| s.presentation().clone())?;
    for m in plan.media {
        match m {
            PlannedMedia::Picture(entry) => drop(workspace.add_prepared_media(doc, entry)?),
        }
    }
    let batch = Command::Batch { label: plan.label, commands: plan.commands };
    let result = workspace
        .execute(doc, batch, &ExecOptions::new(Origin::Agent))
        .map_err(|e| AgentError::new(format!("the presentation changed while editing ({}); call read and retry", AgentError::from(e))))?;
    for change in plan.my_shapes {
        match change {
            MyShapeChange::Save { object, media, name } => drop(workspace.add_user_shape(&object, &media, name.as_deref())?),
            MyShapeChange::Rename { id, name } => drop(workspace.rename_user_shape(&id, &name)?),
            MyShapeChange::Delete { id } => workspace.delete_user_shape(&id)?,
        }
    }
    let slide_count = workspace.summary(doc)?.slide_count as usize;
    let after = workspace.read(doc, |s| s.presentation().clone())?;
    let warnings = crate::layout_check::check_edit(&before, &after, fonts);
    Ok(EditOutcome { revision: result.revision, slide_count, created: plan.created, notes: plan.notes, warnings })
}

/// Команды ядра, в которые превращается вызов `edit`, без применения.
pub(crate) struct EditPlan {
    pub label: String,
    pub commands: Vec<Command>,
    pub media: Vec<PlannedMedia>,
    pub my_shapes: Vec<MyShapeChange>,
    pub created: Vec<String>,
    pub notes: Vec<String>,
}

pub(crate) fn plan_edit(workspace: &Workspace, fonts: &FontLibrary, doc: &DocId, call: &ToolCall) -> AResult<EditPlan> {
    // Формулы в правке (сортировка, структура таблицы) считаются в миг этого документа,
    // текст сортируется по его языку.
    let (moment, quotes, locale) = workspace.read(doc, |s| (s.presentation().formula_moment, s.presentation().stock_quotes.clone(), s.presentation().locale.clone()))?;
    moment.run(|| quotes.run(|| locale.run(|| plan_edit_now(workspace, fonts, doc, call))))
}

fn plan_edit_now(workspace: &Workspace, fonts: &FontLibrary, doc: &DocId, call: &ToolCall) -> AResult<EditPlan> {
    let args = Fields::of(&call.args, "arguments")?;
    args.allow(&["doc", "ops", "label"])?;
    let ops = args.array("ops")?.ok_or_else(|| AgentError::new("'ops' is required: a list of operations"))?;
    if ops.is_empty() {
        return Err(AgentError::new("'ops' is empty"));
    }
    let mut ctx = EditCtx {
        call,
        workspace,
        fonts,
        scratch: Session::new(workspace.snapshot(doc)?),
        commands: Vec::new(),
        refs: HashMap::new(),
        created: Vec::new(),
        notes: Vec::new(),
        media: Vec::new(),
        my_shapes: Vec::new(),
    };
    for (i, op) in ops.iter().enumerate() {
        let name = op.get("op").and_then(Value::as_str).unwrap_or("?");
        let before = ctx.p().slides.clone();
        ctx.op(op).and_then(|()| ctx.grow_formula_rows_changed_since(&before)).map_err(|e| e.context(format!("ops[{i}] ({name})")))?;
    }
    let label = args.str("label")?.unwrap_or(DEFAULT_LABEL).to_string();
    Ok(EditPlan { label, commands: ctx.commands, media: ctx.media, my_shapes: ctx.my_shapes, created: ctx.created, notes: ctx.notes })
}

impl MediaSink for EditCtx<'_> {
    fn add_image(&mut self, path: &str) -> AResult<MediaInfo> {
        self.add_image_with(path, mk_core::MediaInsertOptions::default())
    }
}

impl EditCtx<'_> {
    pub(super) fn note_conversion(&mut self, note: Option<mk_core::ConversionNote>) {
        if let Some(n) = note {
            let entry = format!("converted: {}", n.text);
            if !self.notes.contains(&entry) {
                self.notes.push(entry);
            }
        }
    }

    fn add_image_with(&mut self, path: &str, opts: mk_core::MediaInsertOptions) -> AResult<MediaInfo> {
        let full = self.call.resolve(path);
        let bytes = std::fs::read(&full).map_err(|e| AgentError::new(format!("cannot read image {}: {e}", full.display())))?;
        let (info, note) = self
            .scratch
            .add_media_with(bytes, opts)
            .map_err(|e| AgentError::new(format!("{}: {}", full.display(), AgentError::from(e))))?;
        self.note_conversion(note);
        self.plan_picture(&info);
        Ok(info)
    }

    /// Картинка, сделанная по ходу правки (вырез «Удалить фон»).
    pub(super) fn add_image_bytes(&mut self, bytes: Vec<u8>) -> AResult<MediaInfo> {
        let info = self.scratch.add_media(bytes).map_err(AgentError::from)?;
        self.plan_picture(&info);
        Ok(info)
    }

    /// В настоящий документ картинка попадёт вместе с пакетом, только если все операции прошли.
    fn plan_picture(&mut self, info: &MediaInfo) {
        let entry = self.scratch.document().media.get(&info.id).expect("только что добавлена").clone();
        self.media.push(PlannedMedia::Picture(entry));
    }

    /// Звуковой файл для саундтрека: как картинка, попадает в документ вместе с пакетом.
    fn add_audio(&mut self, path: &str) -> AResult<MediaInfo> {
        let full = self.call.resolve(path);
        let bytes = std::fs::read(&full).map_err(|e| AgentError::new(format!("cannot read sound {}: {e}", full.display())))?;
        if sniff_audio_mime(&bytes).is_none() {
            return Err(AgentError::new(format!("{} is not an MP3, M4A, WAV, AIFF, CAF or FLAC sound", full.display())));
        }
        let (info, note) = self
            .scratch
            .add_soundtrack_audio_with(bytes, mk_core::MediaInsertOptions::default())
            .map_err(|e| AgentError::new(format!("{}: {}", full.display(), AgentError::from(e))))?;
        self.note_conversion(note);
        let entry = self.scratch.document().media.get(&info.id).expect("только что добавлено").clone();
        self.media.push(PlannedMedia::Picture(entry));
        Ok(info)
    }
}

impl EditCtx<'_> {
    fn p(&self) -> &Presentation {
        self.scratch.presentation()
    }

    fn theme(&self) -> Arc<Theme> {
        self.p().theme.clone()
    }

    /// `setColors {colors: {name: color | null}}`: задать, сменить или убрать
    /// именованные цвета документа; цвет может ссылаться на уже заданное имя.
    fn set_colors(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "colors"])?;
        let usage = || AgentError::new("setColors needs colors: {name: \"#rrggbb\" | null}; a name is latin letters, digits, - or _, starts with a letter, not a color or theme name (accent1, text, ...)");
        let Some(Value::Object(colors)) = f.get("colors") else { return Err(usage()) };
        let mut theme = (*self.theme()).clone();
        for (name, v) in colors {
            if !color_name_ok(name) {
                return Err(AgentError::new(format!("setColors: bad name '{name}'; {}", usage().to_string().trim_start_matches("setColors "))));
            }
            let at = theme.palette.named.iter().position(|c| c.name.eq_ignore_ascii_case(name));
            match v {
                Value::Null => {
                    if let Some(i) = at {
                        theme.palette.named.remove(i);
                    }
                }
                v => {
                    let color = parse_color(v, &theme).map_err(|e| e.context(format!("setColors {name}")))?;
                    match at {
                        Some(i) => theme.palette.named[i] = NamedColor { name: name.clone(), color },
                        None => theme.palette.named.push(NamedColor { name: name.clone(), color }),
                    }
                }
            }
        }
        self.push(Command::SetTheme { theme }).map(drop)
    }

    fn push(&mut self, cmd: Command) -> AResult<mk_core::CommandResult> {
        let cmd = on_surface(cmd);
        let applied = self.scratch.execute(cmd.clone(), &ExecOptions::new(Origin::Agent))?;
        self.commands.push(cmd);
        Ok(applied.result)
    }

    fn remember(&mut self, f: &Fields, r: Ref) -> AResult<()> {
        let id = match &r {
            Ref::Slide(s) => s.0.clone(),
            Ref::Object(_, o) => o.0.clone(),
        };
        match f.str("ref")? {
            Some(name) => {
                let name = name.trim_start_matches('$').to_string();
                self.created.push(format!("${name}={id}"));
                self.refs.insert(name, r);
            }
            None => self.created.push(id),
        }
        Ok(())
    }

    // ---------- Поиск слайдов и объектов

    fn slide(&self, v: &Value) -> AResult<SlideId> {
        let p = self.p();
        let n = p.slides.len();
        let range = || if n == 0 { "the presentation has no slides".to_string() } else { format!("the presentation has {n} slides (1..{n})") };
        match v {
            Value::Number(num) => {
                let i = num.as_u64().filter(|i| *i >= 1).ok_or_else(|| AgentError::new(format!("slide numbers start at 1; {}", range())))?;
                p.slides.get(i as usize - 1).map(|s| s.id.clone()).ok_or_else(|| AgentError::new(format!("slide {i} not found: {}", range())))
            }
            Value::String(s) if s.starts_with('$') => match self.refs.get(&s[1..]) {
                Some(Ref::Slide(id)) => Ok(id.clone()),
                Some(Ref::Object(..)) => Err(AgentError::new(format!("{s} is an object, not a slide"))),
                None => Err(AgentError::new(format!("unknown ref {s}: set ref:\"{}\" on an earlier op of this edit", &s[1..]))),
            },
            Value::String(s) => {
                if let Ok(i) = s.parse::<u64>() {
                    return self.slide(&Value::from(i));
                }
                if s.starts_with(LAYOUT_PREFIX) {
                    let id = self.layout_id(&Value::from(s.as_str()))?;
                    return Ok(SlideId(format!("{LAYOUT_PREFIX}{id}")));
                }
                let id = SlideId::from(s.as_str());
                p.slide(&id).map(|_| id).ok_or_else(|| AgentError::new(format!("no slide '{s}': use a slide number or an id from read ({})", range())))
            }
            _ => Err(AgentError::new("slide must be a number (1-based) or a slide id")),
        }
    }

    fn slide_field(&self, f: &Fields) -> AResult<SlideId> {
        self.slide(f.get("slide").ok_or_else(|| AgentError::new("'slide' is required"))?)
    }

    fn slides_field(&self, f: &Fields, key: &str) -> AResult<Vec<SlideId>> {
        match (f.get(key), f.get("slide")) {
            (Some(Value::Array(a)), _) => a.iter().map(|v| self.slide(v)).collect(),
            (Some(v), _) | (None, Some(v)) => Ok(vec![self.slide(v)?]),
            (None, None) => Err(AgentError::new(format!("'{key}' is required"))),
        }
    }

    fn object(&self, v: &Value, slide_hint: Option<&Value>) -> AResult<(SlideId, SlideObject)> {
        let s = v.as_str().ok_or_else(|| AgentError::new("object must be an id string"))?;
        let p = self.p();
        let hint = slide_hint.map(|h| self.slide(h)).transpose()?;
        let find = |slide: &SlideId, obj: &ObjectId| -> AResult<(SlideId, SlideObject)> {
            let sl = self.surface(slide).ok_or_else(|| AgentError::new(format!("no slide {slide}")))?;
            find_deep(&sl.objects, obj).map(|o| (slide.clone(), o.clone())).ok_or_else(|| AgentError::new(format!("no object '{obj}' on slide {slide}; objects there: {}", slide_object_list(&sl.objects))))
        };
        if let Some(name) = s.strip_prefix('$') {
            return match self.refs.get(name) {
                Some(Ref::Object(sl, o)) => find(sl, o),
                Some(Ref::Slide(_)) => Err(AgentError::new(format!("{s} is a slide, not an object"))),
                None => Err(AgentError::new(format!("unknown ref {s}: set ref:\"{name}\" on an earlier op of this edit"))),
            };
        }
        let kind = match s {
            "title" => Some(PlaceholderKind::Title),
            "subtitle" => Some(PlaceholderKind::Subtitle),
            "body" => Some(PlaceholderKind::Body),
            _ => None,
        };
        if let Some(kind) = kind {
            let slide = hint.ok_or_else(|| AgentError::new(format!("object \"{s}\" means the {s} placeholder: add slide")))?;
            let sl = self.surface(&slide).expect("слайд найден выше");
            let number = p.slide_index(&slide).map(|i| (i + 1).to_string()).unwrap_or_else(|| slide.0.clone());
            if let Some(o) = sl.objects.iter().find(|o| o.placeholder == Some(kind)) {
                return Ok((slide.clone(), o.clone()));
            }
            // Без заполнителя (пустой макет): единственный объект с таким именем
            // или единственный текст роли title/subtitle (addText role:"title").
            // У body роли нет: её получает любая обычная надпись.
            let role = match kind {
                PlaceholderKind::Title => Some(TextRole::Title),
                PlaceholderKind::Subtitle => Some(TextRole::Subtitle),
                _ => None,
            };
            let by_name: Vec<&SlideObject> = sl.objects.iter().filter(|o| o.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(s))).collect();
            let found: Vec<&SlideObject> = match role {
                Some(role) if by_name.is_empty() => sl.objects.iter().filter(|o| matches!(&o.content, ObjectContent::Text(t) if t.text.role == role)).collect(),
                _ => by_name,
            };
            return match found.as_slice() {
                [o] => Ok((slide.clone(), (*o).clone())),
                [] => Err(AgentError::new(format!("slide {number} has no {s} placeholder and no object named {s}{}; use an object id from read", if role.is_some() { format!(" or {s} text") } else { String::new() }))),
                many => Err(AgentError::new(format!(
                    "slide {number} has no {s} placeholder, and several {s} texts ({}); use an id",
                    many.iter().map(|o| o.id.0.as_str()).collect::<Vec<_>>().join(", ")
                ))),
            };
        }
        let id = ObjectId::from(s);
        let by_id = match &hint {
            Some(slide) => find(slide, &id),
            None => p
                .slides
                .iter()
                .find_map(|sl| find_deep(&sl.objects, &id).map(|o| (sl.id.clone(), o.clone())))
                .ok_or_else(|| AgentError::new(format!("no object '{s}'; call read to see object ids"))),
        };
        if by_id.is_ok() {
            return by_id;
        }
        // Имя объекта (name) тоже годится, если оно одно такое.
        let slides: Vec<Slide> = match &hint {
            Some(slide) => self.surface(slide).into_iter().collect(),
            None => p.slides.iter().map(|sl| (**sl).clone()).collect(),
        };
        let mut named = Vec::new();
        for sl in &slides {
            find_named(&sl.objects, s, &mut |o| named.push((sl.id.clone(), o.clone())));
        }
        match named.len() {
            1 => Ok(named.remove(0)),
            0 => by_id,
            _ => Err(AgentError::new(format!(
                "name '{s}' matches several objects ({}); use an id",
                named.iter().map(|(_, o)| o.id.0.as_str()).collect::<Vec<_>>().join(", ")
            ))),
        }
    }

    /// `connect: [от, к]` — соединительная линия между двумя объектами слайда; `null` — снять.
    fn connect_field(&self, f: &Fields, slide: &SlideId, is_line: bool) -> AResult<Option<LineConnection>> {
        let Some(v) = f.get("connect") else { return Ok(None) };
        if !is_line {
            return Err(AgentError::new("'connect' needs a line: shape \"line\", \"curve\" or \"elbow\""));
        }
        let [a, b] = v.as_array().map(|a| a.as_slice()).unwrap_or(&[]) else {
            return Err(AgentError::new("'connect' is [from, to]: two object ids or refs, or null"));
        };
        let (sa, a) = self.object(a, None)?;
        let (sb, b) = self.object(b, None)?;
        if sa != *slide || sb != *slide || a.id == b.id {
            return Err(AgentError::new("'connect' joins two different objects on the line's slide"));
        }
        Ok(Some(LineConnection::new(a.id, b.id)))
    }

    fn object_field(&self, f: &Fields) -> AResult<(SlideId, SlideObject)> {
        self.object(f.get("object").ok_or_else(|| AgentError::new("'object' is required"))?, f.get("slide"))
    }

    // ---------- Операции

    /// «Пункты‑картинки › Пользовательская картинка…»: `bulletImage` (путь к файлу) в любом стиле операции
    /// кладёт картинку в документ и становится `bullet: "image:media:<id>"`.
    fn bullet_images(&mut self, v: &mut Value) -> AResult<()> {
        match v {
            Value::Object(m) => {
                if let Some(path) = m.remove("bulletImage") {
                    let path = path.as_str().ok_or_else(|| AgentError::new("'bulletImage' is a path to an image file"))?;
                    if m.contains_key("bullet") {
                        return Err(AgentError::new("give either 'bullet' or 'bulletImage'"));
                    }
                    let info = self.add_image(path)?;
                    m.insert("bullet".into(), Value::String(format!("{}{}", crate::values::BULLET_IMAGE_MEDIA, info.id.0)));
                }
                // Своя картинка по id — только из медиатеки документа.
                if let Some(id) = m.get("bullet").and_then(Value::as_str).and_then(|b| b.strip_prefix(crate::values::BULLET_IMAGE_MEDIA)) {
                    if self.scratch.document().media.get(&MediaId(id.to_string())).is_none() {
                        return Err(AgentError::new(format!("no media '{id}' for bullet image: give bulletImage with a file path")));
                    }
                }
                for x in m.values_mut() {
                    self.bullet_images(x)?;
                }
            }
            Value::Array(a) => {
                for x in a {
                    self.bullet_images(x)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn op(&mut self, op: &Value) -> AResult<()> {
        let mut op = op.clone();
        self.bullet_images(&mut op)?;
        let op = &op;
        let f = Fields::of(op, "op")?;
        let name = f.str("op")?.ok_or_else(|| AgentError::new(format!("'op' is required: one of {}", OP_NAMES.join(", "))))?;
        match name {
            "addSlide" => self.add_slide(&f),
            "duplicateSlide" => {
                f.allow(&["op", "slide", "ref"])?;
                let slide = self.slide_field(&f)?;
                let r = self.push(Command::DuplicateSlides { slides: vec![slide] })?;
                self.remember(&f, Ref::Slide(r.created_slides[0].clone()))
            }
            "deleteSlides" => {
                f.allow(&["op", "slides", "slide"])?;
                let slides = self.slides_field(&f, "slides")?;
                self.push(Command::DeleteSlides { slides }).map(drop)
            }
            "moveSlide" => {
                f.allow(&["op", "slide", "slides", "to"])?;
                let slides = self.slides_field(&f, "slides")?;
                let unique: std::collections::HashSet<_> = slides.iter().collect();
                if unique.len() != slides.len() {
                    return Err(AgentError::new("a slide is listed twice in 'slides'"));
                }
                let to = f.uint("to")?.ok_or_else(|| AgentError::new("'to' is required: the new position, 1-based"))?;
                let max = (self.p().slides.len() + 1).saturating_sub(slides.len());
                if to < 1 || to as usize > max {
                    return Err(AgentError::new(format!("'to' must be 1..={max}")));
                }
                self.push(Command::MoveSlides { slides, to_index: to - 1 }).map(drop)
            }
            "demoteSlide" => {
                f.allow(&["op", "slide"])?;
                let slide = self.slide_field(&f)?;
                self.push(Command::DemoteSlide { slide }).map(drop)
            }
            "demoteItem" | "promoteItem" => {
                f.allow(&["op", "slide", "paragraph", "ref"])?;
                let slide = self.slide_field(&f)?;
                let n = f.uint("paragraph")?.ok_or_else(|| AgentError::new("'paragraph' is required: 1-based paragraph of the slide's body placeholder"))?;
                if n < 1 {
                    return Err(AgentError::new("'paragraph' is 1-based"));
                }
                let paragraph = n - 1;
                let cmd = if name == "demoteItem" { Command::DemoteItem { slide, paragraph } } else { Command::PromoteItem { slide, paragraph } };
                let r = self.push(cmd)?;
                match r.created_slides.first() {
                    Some(created) => self.remember(&f, Ref::Slide(created.clone())),
                    None => Ok(()),
                }
            }
            "moveItem" => {
                f.allow(&["op", "slide", "paragraph", "to", "before", "level", "asSlide", "ref"])?;
                let slide = self.slide_field(&f)?;
                let n = f.uint("paragraph")?.ok_or_else(|| AgentError::new("'paragraph' is required: 1-based paragraph of the slide's body placeholder"))?;
                if n < 1 {
                    return Err(AgentError::new("'paragraph' is 1-based"));
                }
                let to_slide = match f.get("to") {
                    Some(v) => self.slide(v)?,
                    None => slide.clone(),
                };
                let before = match f.uint("before")? {
                    Some(0) => return Err(AgentError::new("'before' is 1-based")),
                    Some(b) => b - 1,
                    // В конец: число абзацев тела сейчас (пустое тело — подсказка макета, место 0).
                    None => self
                        .p()
                        .slide(&to_slide)
                        .and_then(|s| s.objects.iter().find(|o| o.placeholder == Some(PlaceholderKind::Body)).and_then(|o| o.text_content()))
                        .filter(|t| !t.body.is_empty())
                        .map_or(0, |t| t.body.paragraphs.len() as u32),
                };
                let level = f.uint("level")?.map(|l| l.min(8) as u8);
                let as_slide = f.bool("asSlide")?.filter(|b| *b);
                let r = self.push(Command::MoveItems { slide, paragraph: n - 1, to_slide, before, level, as_slide })?;
                match r.created_slides.first() {
                    Some(created) => self.remember(&f, Ref::Slide(created.clone())),
                    None => Ok(()),
                }
            }
            "setSlide" => self.set_slide(&f),
            "setBuilds" => self.set_builds(&f),
            "addComment" => self.add_comment(&f),
            "updateComment" => self.update_comment(&f),
            "deleteComment" => self.delete_comment(&f),
            "setAuthorColor" => self.set_author_color(&f),
            "addGuide" => self.add_guide(&f),
            "moveGuide" => self.move_guide(&f),
            "removeGuide" => self.remove_guide(&f),
            "clearGuides" => self.clear_guides(&f),
            "setShow" => self.set_show(&f),
            "setLocale" => self.set_locale(&f),
            "clearRecording" => self.clear_recording(&f),
            "setView" => self.set_view(&f),
            "addText" => self.add_text(&f),
            "addShape" => self.add_shape(&f),
            "addImage" => self.add_image_op(&f),
            "addVideo" => self.add_video_op(&f),
            "addWebVideo" => self.add_web_video_op(&f),
            "addLiveVideo" => self.add_live_video_op(&f),
            "addGallery" => self.add_gallery_op(&f),
            "addAudio" => self.add_audio_op(&f),
            "replaceImage" => {
                f.allow(&["op", "object", "slide", "path", "description"])?;
                let (slide, o) = self.object_field(&f)?;
                let info = self.add_image(f.req_str("path")?)?;
                self.push(Command::ReplaceImage { slide: slide.clone(), object: o.id.clone(), media: info.id })?;
                if let Some(d) = f.str("description")? {
                    let mut o = self.surface(&slide).and_then(|s| find_deep(&s.objects, &o.id).cloned()).ok_or_else(|| AgentError::new("image vanished"))?;
                    if let ObjectContent::Image(i) = &mut o.content {
                        i.description = d.to_string();
                    }
                    self.push(Command::UpdateObjects { slide, objects: vec![o] })?;
                }
                Ok(())
            }
            "addTable" => self.add_table(&f),
            "addChart" => self.add_chart(&f),
            "extractRows" | "extractColumns" => self.extract_table_lines(&f, name == "extractRows"),
            "update" => self.update(&f),
            "deleteObjects" => self.delete_objects(&f),
            "setLink" => self.set_link(&f),
            "pasteStyle" => self.paste_from(&f, false),
            "pasteAnimation" => self.paste_from(&f, true),
            "replaceFont" => {
                f.allow(&["op", "from", "to"])?;
                let face = |k: &str| -> AResult<mk_core::UsedFont> {
                    let v = f.get(k).ok_or_else(|| AgentError::new(format!("'{k}' is required: {{font,weight?,italic?}}")))?;
                    let g = Fields::of(v, k)?;
                    g.allow(&["font", "weight", "italic"])?;
                    Ok(mk_core::UsedFont {
                        family: g.req_str("font")?.to_string(),
                        weight: g.num_in("weight", 100.0, 900.0)?.map_or(400, |w| w.round() as u16),
                        italic: g.bool("italic")?.unwrap_or(false),
                    })
                };
                let (from, to) = (face("from")?, face("to")?);
                self.push(Command::ReplaceFonts { replacements: vec![mk_core::FontReplacement { from, to }] }).map(drop)
            }
            "replaceColor" => {
                f.allow(&["op", "from", "to"])?;
                let theme = self.theme();
                let color = |k: &str| -> AResult<Color> {
                    let v = f.get(k).ok_or_else(|| AgentError::new(format!("'{k}' is required: a color")))?;
                    crate::values::parse_color(v, &theme)
                };
                let (from, to) = (color("from")?, color("to")?);
                self.push(Command::ReplaceColor { from, to }).map(drop)
            }
            "fitHeight" => self.fit_height(&f),
            "replaceText" => {
                f.allow(&["op", "find", "with", "matchCase", "wholeWords"])?;
                let q = mk_core::SearchQuery {
                    text: f.req_str("find")?.to_string(),
                    match_case: f.bool("matchCase")?.unwrap_or(false),
                    whole_words: f.bool("wholeWords")?.unwrap_or(false),
                };
                if q.text.is_empty() || q.text.contains('\n') {
                    return Err(AgentError::new("'find' must be non-empty text within one paragraph"));
                }
                let with = f.str("with")?.ok_or_else(|| AgentError::new("'with' is required (\"\" deletes the matches)"))?.to_string();
                let (cmd, _) = mk_core::replace_text(self.p(), &q, &with, None).ok_or_else(|| AgentError::new(format!("'{}' is not found in the presentation", q.text)))?;
                self.push(cmd).map(drop)
            }
            "addMyShape" => self.add_my_shape(&f),
            "saveMyShape" => self.save_my_shape(&f),
            "renameMyShape" => {
                f.allow(&["op", "shape", "name"])?;
                let id = self.my_shape_id(f.req_str("shape")?)?;
                let name = f.req_str("name")?.trim();
                if name.is_empty() {
                    return Err(AgentError::new("'name' must not be empty"));
                }
                if name.chars().count() > mk_core::user_shapes::MAX_SHAPE_NAME_CHARS {
                    return Err(AgentError::new(format!("'name' is longer than {} characters", mk_core::user_shapes::MAX_SHAPE_NAME_CHARS)));
                }
                self.my_shapes.push(MyShapeChange::Rename { id, name: name.to_string() });
                Ok(())
            }
            "deleteMyShape" => {
                f.allow(&["op", "shape"])?;
                let id = self.my_shape_id(f.req_str("shape")?)?;
                self.my_shapes.push(MyShapeChange::Delete { id });
                Ok(())
            }
            "arrange" => self.arrange(&f),
            "align" => self.align(&f),
            "copyStyle" => self.copy_style(&f),
            "distribute" => self.distribute(&f),
            "group" => self.group(&f),
            "ungroup" => self.ungroup(&f),
            "combineShapes" => self.combine_shapes(&f),
            "breakApart" => self.break_apart(&f),
            "resetHandles" => self.reset_handles(&f),
            "toggleLineType" => self.toggle_line_type(&f),
            "setTheme" => {
                f.allow(&["op", "theme"])?;
                let id = f.req_str("theme")?;
                let (theme, theme_size) = if mk_core::user_themes::is_user_theme(id) {
                    // Своя тема: её картинки (фоны макетов и прочее) входят в документ вместе с пакетом.
                    let theme_doc = self.workspace.user_theme_document(id).map_err(|_| AgentError::new(format!("unknown theme '{id}': {}", theme_ids_with(self.workspace))))?;
                    for entry in theme_doc.media.iter() {
                        self.scratch.add_prepared_media(entry.clone());
                        self.media.push(PlannedMedia::Picture(entry.clone()));
                    }
                    ((*theme_doc.presentation.theme).clone(), theme_doc.presentation.slide_size)
                } else {
                    let theme = mk_themes::theme_by_id(id).ok_or_else(|| AgentError::new(format!("unknown theme '{id}': {}", theme_ids_with(self.workspace))))?;
                    // Картинки новой темы входят в документ вместе с пакетом, как у своей темы.
                    for entry in mk_themes::theme_media(&theme) {
                        self.scratch.add_prepared_media(entry.clone());
                        self.media.push(PlannedMedia::Picture(entry));
                    }
                    (theme, mk_themes::DEFAULT_SLIDE_SIZE)
                };
                // Как окно «Изменить тему…»: настройки документа остаются, нетронутые
                // заполнители встают по новой теме, акценты перекрашиваются.
                let command = mk_core::theme_change_command_sized(self.p(), theme, theme_size, mk_core::ThemeChange::default());
                self.push(command).map(drop)
            }
            "setColors" => self.set_colors(&f),
            "addImageStyle" => self.add_image_style(&f),
            "deleteImageStyle" => self.delete_image_style(&f),
            "updateImageStyle" => self.update_image_style(&f),
            "addLineStyle" => self.add_line_style(&f),
            "deleteLineStyle" => self.delete_line_style(&f),
            "updateLineStyle" => self.update_line_style(&f),
            "addStyle" => self.add_style(&f),
            "redefineStyle" => self.redefine_style(&f),
            "deleteStyle" => self.delete_style(&f),
            "addListStyle" => self.add_list_style(&f),
            "updateListStyle" => self.update_list_style(&f),
            "renameListStyle" => self.rename_list_style(&f),
            "deleteListStyle" => self.delete_list_style(&f),
            "setStyleShortcut" => self.set_style_shortcut(&f),
            "addParagraphStyle" => self.add_paragraph_style(&f),
            "updateParagraphStyle" => self.update_paragraph_style(&f),
            "renameParagraphStyle" => self.rename_paragraph_style(&f),
            "deleteParagraphStyle" => self.delete_paragraph_style(&f),
            "addCharStyle" => self.add_char_style(&f),
            "updateCharStyle" => self.update_char_style(&f),
            "renameCharStyle" => self.rename_char_style(&f),
            "deleteCharStyle" => self.delete_char_style(&f),
            "setSize" => {
                f.allow(&["op", "width", "height"])?;
                let (w, h) = (f.num_in("width", 100.0, 20000.0)?, f.num_in("height", 100.0, 20000.0)?);
                let (Some(width), Some(height)) = (w, h) else { return Err(AgentError::new("setSize needs width and height in points (100..20000), e.g. 1920 and 1080")) };
                self.push(Command::SetSlideSize { size: Size { width, height } }).map(drop)
            }
            "setTitle" => {
                f.allow(&["op", "title"])?;
                self.push(Command::SetTitle { title: f.req_str("title")?.to_string() }).map(drop)
            }
            "addLayout" => self.add_layout(&f),
            "setLayout" => {
                f.allow(&["op", "layout", "name", "to"])?;
                let layout = self.layout_field(&f, "layout")?;
                if let Some(name) = f.str("name")? {
                    self.push(Command::SetLayoutName { layout: layout.clone(), name: name.to_string() })?;
                }
                if let Some(to) = f.uint("to")? {
                    let max = self.p().theme.layouts.len() as u32;
                    if to < 1 || to > max {
                        return Err(AgentError::new(format!("'to' must be 1..={max}")));
                    }
                    self.push(Command::MoveLayout { layout, to_index: to - 1 })?;
                }
                Ok(())
            }
            "deleteLayout" => {
                f.allow(&["op", "layout", "replacement"])?;
                let layout = self.layout_field(&f, "layout")?;
                if !f.has("replacement") {
                    return Err(AgentError::new(format!("'replacement' is required: the layout for its slides ({})", layout_ids(&self.theme()))));
                }
                let replacement = self.layout_field(&f, "replacement")?;
                self.push(Command::DeleteLayout { layout, replacement }).map(drop)
            }
            other => Err(AgentError::new(format!("unknown op '{other}': {}", OP_NAMES.join(", ")))),
        }
    }

    fn add_slide(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "layout", "at", "title", "subtitle", "body", "images", "notes", "background", "transition", "ref"])?;
        let theme = self.theme();
        let layout_id = match f.get("layout") {
            Some(v) => self.layout_id(v)?,
            None => LayoutId::from(mk_themes::layout_ids::TITLE_BODY),
        };
        let layout = theme.layout(&layout_id).ok_or_else(|| AgentError::new(format!("unknown layout '{layout_id}': {}", layout_ids(&theme))))?;
        let mut slide = Slide::from_layout(layout);
        let mut texts = Vec::new();
        for o in std::mem::take(&mut slide.objects) {
            let key = match o.placeholder {
                Some(PlaceholderKind::Title) => "title",
                Some(PlaceholderKind::Subtitle) => "subtitle",
                Some(PlaceholderKind::Body) => "body",
                _ => {
                    slide.objects.push(o);
                    continue;
                }
            };
            texts.push(key);
            // Как новый слайд Keynote: заполнители макета остаются, незаполненные пусты;
            // `false` выключает заполнитель, как галочка «Оформления».
            let mut o = o;
            match f.get(key) {
                Some(Value::Bool(false)) => continue,
                Some(v) => {
                    if let Some(t) = o.text_content_mut() {
                        let mut body = parse_text(v, &theme).map_err(|e| e.context(key))?;
                        keep_text_look(&t.body, &mut body);
                        t.body = body;
                    }
                }
                None => {}
            }
            slide.objects.push(o);
        }
        for (key, kind) in [("title", PlaceholderKind::Title), ("subtitle", PlaceholderKind::Subtitle), ("body", PlaceholderKind::Body)] {
            let Some(v) = f.get(key).filter(|v| !texts.contains(&key) && *v != &Value::Bool(false)) else { continue };
            // У макета свои поля («Информационное сообщение», «Цитата»…): текст мимо них
            // лёг бы чужим заголовком сверху, а свой заполнитель остался бы пустым. Скрытый
            // заполнитель макета («Подзаголовок» у слайдов с пунктами) включается, как галочкой.
            let hidden = layout.hidden_placeholders.iter().any(|o| o.placeholder == Some(kind));
            if !texts.is_empty() && !hidden {
                return Err(AgentError::new(format!("layout '{layout_id}' has no {key}; its fields: {}", layout_fields(layout))));
            }
            // Как галочка «Заголовок» / «Основной текст» на «Пустом»: заполнитель по образцу темы.
            let Some(template) = theme.placeholder_templates(Some(layout), kind).first().map(|o| o.placeholder_copy()) else {
                return Err(AgentError::new(format!("layout '{layout_id}' has no {key}; layouts: {}", layout_ids(&theme))));
            };
            let mut o = template;
            o.id = ObjectId::random();
            if let Some(t) = o.text_content_mut() {
                let mut body = parse_text(v, &theme).map_err(|e| e.context(key))?;
                keep_text_look(&t.body, &mut body);
                t.body = body;
            }
            slide.objects.push(o);
        }
        if let Some(paths) = f.array("images")? {
            let mut holders = slide.objects.iter_mut().filter(|o| o.placeholder == Some(PlaceholderKind::Media));
            for (i, path) in paths.iter().enumerate() {
                let path = path.as_str().ok_or_else(|| AgentError::new(format!("images[{i}] must be a file path")))?;
                let Some(o) = holders.next() else {
                    return Err(AgentError::new(format!("layout '{layout_id}' has fewer image placeholders than images; photo layouts: title-photo, title-photo-alt, title-bullets-photo, photo-3up (3), photo")));
                };
                let info = self.add_image(path)?;
                o.place_image(info.id, info.pixel_size);
            }
        }
        if let Some(v) = f.get("notes") {
            let (notes, body) = notes_of(v, &theme).map_err(|e| e.context("notes"))?;
            slide.notes = notes;
            slide.notes_body = body;
        }
        if let Some(v) = f.get("background") {
            slide.background = Some(parse_background(v, &theme, self)?);
        }
        if f.has("transition") {
            slide.transition = parse_transition(&f.map["transition"], &theme)?;
        }
        let index = match f.uint("at")? {
            None => None,
            Some(at) => {
                let max = self.p().slides.len() as u32 + 1;
                if at < 1 || at > max {
                    return Err(AgentError::new(format!("'at' must be 1..={max}")));
                }
                Some(at - 1)
            }
        };
        let id = slide.id.clone();
        self.push(Command::AddSlide { slide, index })?;
        self.remember(f, Ref::Slide(id))
    }

    fn set_slide(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "slide", "layout", "reapplyLayout", "background", "notes", "skipped", "indent", "collapsed", "transition", "title", "subtitle", "body", "images", "slideNumber", "allSlides"])?;
        if f.bool("allSlides")?.unwrap_or(false) {
            return self.to_all_slides(f);
        }
        let slide = self.slide_field(f)?;
        let theme = self.theme();
        let on_layout = slide.0.starts_with(LAYOUT_PREFIX);
        if on_layout {
            if let Some(k) = f.map.keys().find(|k| !["op", "slide", "background", "title", "body", "slideNumber"].contains(&k.as_str())) {
                return Err(AgentError::new(format!("'{k}' does not apply to a layout: setSlide on layout:ID takes background, title, body, slideNumber")));
            }
        }
        if let Some(v) = f.get("layout") {
            let layout = self.layout_id(v)?;
            self.push(Command::SetSlideLayout { slide: slide.clone(), layout })?;
        }
        // reapplyLayout: true — весь слайд; [объекты] — «Повторно применить макет к выбранному».
        match f.get("reapplyLayout") {
            None | Some(Value::Bool(false)) => {}
            Some(Value::Bool(true)) => {
                self.push(Command::ReapplySlideLayout { slide: slide.clone(), objects: None })?;
            }
            Some(Value::Array(list)) => {
                let hint = f.get("slide");
                let objects = list.iter().map(|v| self.object(v, hint).map(|(_, o)| o.id)).collect::<AResult<Vec<_>>>().map_err(|e| e.context("reapplyLayout"))?;
                self.push(Command::ReapplySlideLayout { slide: slide.clone(), objects: Some(objects) })?;
            }
            Some(_) => return Err(AgentError::new("reapplyLayout: true (whole slide) or a list of object ids")),
        }
        if f.has("background") {
            let background = match f.get("background") {
                None => None,
                Some(v) => Some(parse_background(v, &theme, self)?),
            };
            self.push(Command::SetSlideBackground { slide: slide.clone(), background })?;
        }
        // Текст заполнителя: показать его, если спрятан, и вписать текст.
        for (field, kind) in [("title", PlaceholderKind::Title), ("subtitle", PlaceholderKind::Subtitle), ("body", PlaceholderKind::Body)] {
            let Some(text) = f.get(field).filter(|v| !v.is_boolean()) else { continue };
            if on_layout {
                return Err(AgentError::new(format!("'{field}' on a layout is true/false (show or remove the placeholder)")));
            }
            let has = self.surface(&slide).is_some_and(|sl| sl.objects.iter().any(|o| o.placeholder == Some(kind)));
            if !has {
                self.push(Command::SetSlidePlaceholder { slide: slide.clone(), kind, visible: true }).map_err(|_| {
                    AgentError::new(format!("{field}: this slide's layout has no {field} placeholder; pass a layout that has one in the same setSlide, or use addText"))
                })?;
            }
            let args = serde_json::json!({ "op": "update", "object": field, "slide": slide.0, "text": text });
            self.update(&Fields::of(&args, field)?).map_err(|e| e.context(field))?;
        }
        // Картинки в заполнители-фото слайда по порядку, как images у addSlide.
        if let Some(paths) = f.array("images")? {
            if on_layout {
                return Err(AgentError::new("'images' does not apply to a layout"));
            }
            let holders: Vec<ObjectId> =
                self.surface(&slide).map(|sl| sl.objects.iter().filter(|o| o.placeholder == Some(PlaceholderKind::Media)).map(|o| o.id.clone()).collect()).unwrap_or_default();
            if paths.len() > holders.len() {
                return Err(AgentError::new(format!(
                    "images: this slide has {} image placeholder(s); pass a photo layout in the same setSlide (title-photo, title-photo-alt, title-bullets-photo, photo-3up (3), photo) or use addImage",
                    holders.len()
                )));
            }
            for (i, (path, object)) in paths.iter().zip(holders).enumerate() {
                let path = path.as_str().ok_or_else(|| AgentError::new(format!("images[{i}] must be a file path")))?;
                let media = self.add_image(path)?.id;
                self.push(Command::ReplaceImage { slide: slide.clone(), object, media })?;
            }
        }
        // «Оформление»: показать или убрать заполнители слайда.
        for (field, kind) in [("title", PlaceholderKind::Title), ("body", PlaceholderKind::Body), ("slideNumber", PlaceholderKind::SlideNumber)] {
            if f.get(field).is_some_and(|v| !v.is_boolean()) {
                continue;
            }
            if let Some(visible) = f.bool(field)? {
                if on_layout {
                    self.layout_placeholder(&slide, kind, visible).map_err(|e| e.context(field))?;
                } else {
                    self.push(Command::SetSlidePlaceholder { slide: slide.clone(), kind, visible }).map_err(|e| e.context(field))?;
                }
            }
        }
        if let Some(v) = f.get("notes") {
            let (notes, body) = notes_of(v, &self.theme()).map_err(|e| e.context("notes"))?;
            self.push(Command::SetNotes { slide: slide.clone(), notes, body })?;
        }
        if let Some(s) = f.bool("skipped")? {
            self.push(Command::SetSlideSkipped { slide: slide.clone(), skipped: s })?;
        }
        if let Some(n) = f.uint("indent")? {
            if n > MAX_SLIDE_INDENT as u32 {
                return Err(AgentError::new(format!("indent: 0..{MAX_SLIDE_INDENT}")));
            }
            self.push(Command::SetSlideIndent { slide: slide.clone(), indent: n as u8 })?;
        }
        if let Some(c) = f.bool("collapsed")? {
            self.push(Command::SetSlideCollapsed { slide: slide.clone(), collapsed: c })?;
        }
        if f.has("transition") {
            let transition = parse_transition(&f.map["transition"], &theme)?;
            self.push(Command::SetTransition { slide, transition })?;
        }
        Ok(())
    }

    /// На каждом слайде, как у Keynote: «Применить ко всем слайдам» у перехода и
    /// «Показывать номера слайдов на всех слайдах» в меню «Слайд».
    fn to_all_slides(&mut self, f: &Fields) -> AResult<()> {
        if let Some(k) = f.map.keys().find(|k| !["op", "slide", "transition", "slideNumber", "allSlides"].contains(&k.as_str())) {
            return Err(AgentError::new(format!("'{k}' does not go with allSlides: it applies only transition and slideNumber to every slide")));
        }
        if !f.has("transition") && !f.has("slideNumber") {
            return Err(AgentError::new("allSlides needs 'transition' or 'slideNumber'"));
        }
        let transition = if f.has("transition") { Some(parse_transition(&f.map["transition"], &self.theme())?) } else { None };
        let number = f.bool("slideNumber")?;
        let slides: Vec<SlideId> = self.p().slides.iter().map(|s| s.id.clone()).collect();
        for slide in slides {
            if let Some(transition) = &transition {
                self.push(Command::SetTransition { slide: slide.clone(), transition: transition.clone() })?;
            }
            if let Some(visible) = number {
                self.push(Command::SetSlidePlaceholder { slide, kind: PlaceholderKind::SlideNumber, visible }).map_err(|e| e.context("slideNumber"))?;
            }
        }
        Ok(())
    }

    /// Заполнитель на макете, как флажки режима правки макета в окне: новый
    /// берётся из другого макета темы, а если такого нет — по умолчанию.
    fn layout_placeholder(&mut self, layout: &SlideId, kind: PlaceholderKind, visible: bool) -> AResult<()> {
        let surface = self.surface(layout).ok_or_else(|| AgentError::new(format!("no layout {layout}")))?;
        let present: Vec<ObjectId> = surface.objects.iter().filter(|o| o.placeholder == Some(kind)).map(|o| o.id.clone()).collect();
        if !visible {
            if !present.is_empty() {
                self.push(Command::DeleteObjects { slide: layout.clone(), objects: present })?;
            }
            return Ok(());
        }
        if !present.is_empty() {
            return Ok(());
        }
        let size = self.p().slide_size;
        let template = self.theme().layouts.iter().flat_map(|l| l.objects.iter()).find(|o| o.placeholder == Some(kind)).cloned();
        let mut object = template.unwrap_or_else(|| {
            let (w, h) = (size.width, size.height);
            let (frame, role, text) = match kind {
                PlaceholderKind::Title => (Frame::new(160.0, 80.0, w - 320.0, 180.0), TextRole::Title, "Заголовок"),
                PlaceholderKind::Subtitle => (Frame::new(160.0, 640.0, w - 320.0, 140.0), TextRole::Subtitle, "Подзаголовок"),
                PlaceholderKind::SlideNumber => (Frame::new(w / 2.0 - 60.0, h - 90.0, 120.0, 50.0), TextRole::Caption, "#"),
                _ => (Frame::new(160.0, 300.0, w - 320.0, h - 400.0), TextRole::Body, "Текст"),
            };
            let mut text = TextContent::new(role, text);
            if kind == PlaceholderKind::SlideNumber {
                text.paragraph_style.align = Some(TextAlign::Center);
            }
            SlideObject::text(frame, text)
        });
        object.id = ObjectId::random();
        object.placeholder = Some(kind);
        self.push(Command::InsertObjects { slide: layout.clone(), objects: vec![object], index: None }).map(drop)
    }

    /// «Язык и регион…»: язык презентации («system» — язык системы) и регион.
    fn set_locale(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "language", "region"])?;
        let language = f.str("language")?.ok_or_else(|| AgentError::new("setLocale needs 'language': system or a code like en, de, zh-Hans"))?;
        let locale = if language == "system" {
            if f.has("region") {
                return Err(AgentError::new("region is taken from the system when language is system"));
            }
            DocumentLocale::default()
        } else {
            let Some((code, _)) = mk_model::LOCALE_LANGUAGES.iter().find(|(c, _)| c.eq_ignore_ascii_case(language)) else {
                let codes: Vec<&str> = mk_model::LOCALE_LANGUAGES.iter().map(|(c, _)| *c).collect();
                return Err(AgentError::new(format!("unknown language '{language}': system or one of {}", codes.join(", "))));
            };
            let region = match f.str("region")? {
                None => None,
                Some(r) if r.len() == 2 && r.chars().all(|c| c.is_ascii_alphabetic()) => Some(r.to_ascii_uppercase()),
                Some(r) => return Err(AgentError::new(format!("bad region '{r}': a two-letter country code like US, DE"))),
            };
            DocumentLocale { language: Some(code.to_string()), region }
        };
        self.push(Command::SetLocale { locale }).map(drop)
    }

    /// «Настройки слайд-шоу» и «Тип презентации»: названные поля меняются, остальные остаются.
    fn set_show(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "autoplay", "loop", "restartAfterIdle", "kind", "transitionDelay", "buildDelay", "soundtrack", "volume", "soundtrackFiles"])?;
        let mut show = self.p().show.clone();
        match f.str("soundtrack")? {
            None => {}
            Some("off") => show.soundtrack.mode = SoundtrackMode::Off,
            Some("once") => show.soundtrack.mode = SoundtrackMode::PlayOnce,
            Some("loop") => show.soundtrack.mode = SoundtrackMode::Loop,
            Some(o) => return Err(AgentError::new(format!("bad soundtrack '{o}': off, once or loop"))),
        }
        if let Some(v) = f.num("volume")? {
            if !(0.0..=1.0).contains(&v) {
                return Err(AgentError::new("volume must be 0..1"));
            }
            show.soundtrack.volume = v;
        }
        if let Some(files) = f.array("soundtrackFiles")? {
            let mut tracks = Vec::new();
            for file in files {
                let path = file.as_str().ok_or_else(|| AgentError::new("soundtrackFiles: a list of file paths"))?;
                let info = self.add_audio(path)?;
                let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
                tracks.push(SoundtrackTrack { media: info.id, name });
            }
            show.soundtrack.tracks = tracks;
        }
        if let Some(v) = f.bool("autoplay")? {
            show.autoplay_on_open = v;
        }
        if let Some(v) = f.bool("loop")? {
            show.loop_show = v;
        }
        if f.has("restartAfterIdle") {
            show.restart_after_idle_s = f.uint("restartAfterIdle")?;
        }
        let (old_transition, old_build) = match show.kind {
            PresentationKind::SelfPlaying { transition_delay_ms, build_delay_ms } => (transition_delay_ms, build_delay_ms),
            _ => (DEFAULT_TRANSITION_DELAY_MS, DEFAULT_BUILD_DELAY_MS),
        };
        let transition = f.uint("transitionDelay")?;
        let build = f.uint("buildDelay")?;
        match f.str("kind")? {
            None => {
                if transition.is_some() || build.is_some() {
                    if !matches!(show.kind, PresentationKind::SelfPlaying { .. }) {
                        return Err(AgentError::new("transitionDelay and buildDelay need kind selfPlaying"));
                    }
                    show.kind = PresentationKind::SelfPlaying { transition_delay_ms: transition.unwrap_or(old_transition), build_delay_ms: build.unwrap_or(old_build) };
                }
            }
            Some("normal") => show.kind = PresentationKind::Normal,
            Some("linksOnly") => show.kind = PresentationKind::LinksOnly,
            Some("selfPlaying") => show.kind = PresentationKind::SelfPlaying { transition_delay_ms: transition.unwrap_or(old_transition), build_delay_ms: build.unwrap_or(old_build) },
            Some(o) => return Err(AgentError::new(format!("bad kind '{o}': normal, linksOnly or selfPlaying"))),
        }
        self.push(Command::SetShowSettings { settings: show }).map(drop)
    }

    /// «Очистить запись»: убрать запись показа вместе с голосом.
    fn clear_recording(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op"])?;
        if self.p().recording.is_none() {
            return Err(AgentError::new("the presentation has no recording"));
        }
        self.push(Command::SetRecording { recording: None }).map(drop)
    }

    /// Вид окна документа: ширина ленты слайдов, спрятана ли она, масштаб холста, панель заметок докладчика. Названные поля меняются.
    fn set_view(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "navigatorWidth", "navigatorHidden", "commentsHidden", "guidesHidden", "layoutGuidesShown", "zoom", "notesShown", "notesHeight", "objectListShown", "lightTable", "lightTableScale", "skippedHidden", "outline", "outlineWidth"])?;
        let mut view = self.p().view.clone();
        if f.has("navigatorWidth") {
            view.navigator_width = f.uint("navigatorWidth")?;
            if let Some(w) = view.navigator_width {
                if !(NAVIGATOR_WIDTH_MIN..=NAVIGATOR_WIDTH_MAX).contains(&w) {
                    return Err(AgentError::new(format!("navigatorWidth must be {NAVIGATOR_WIDTH_MIN}..{NAVIGATOR_WIDTH_MAX} or null")));
                }
            }
        }
        if let Some(v) = f.bool("navigatorHidden")? {
            view.navigator_hidden = v;
        }
        if let Some(v) = f.bool("commentsHidden")? {
            view.comments_hidden = v;
        }
        if let Some(v) = f.bool("guidesHidden")? {
            view.guides_hidden = v;
        }
        if let Some(v) = f.bool("layoutGuidesShown")? {
            view.layout_guides_shown = v;
        }
        if f.has("zoom") {
            view.zoom = canvas_zoom(f)?;
        }
        if let Some(v) = f.bool("objectListShown")? {
            view.object_list_shown = v;
        }
        if let Some(v) = f.bool("notesShown")? {
            view.notes_shown = v;
        }
        if f.has("notesHeight") {
            view.notes_height = f.uint("notesHeight")?;
            if let Some(h) = view.notes_height {
                if !(NOTES_HEIGHT_MIN..=NOTES_HEIGHT_MAX).contains(&h) {
                    return Err(AgentError::new(format!("notesHeight must be {NOTES_HEIGHT_MIN}..{NOTES_HEIGHT_MAX} or null")));
                }
            }
        }
        if let Some(v) = f.bool("lightTable")? {
            view.light_table = v;
            view.outline &= !v;
        }
        if let Some(v) = f.bool("outline")? {
            if v && f.bool("lightTable")? == Some(true) {
                return Err(AgentError::new("outline and lightTable can't both be on"));
            }
            view.outline = v;
            view.light_table &= !v;
        }
        if f.has("outlineWidth") {
            view.outline_width = f.uint("outlineWidth")?;
            if let Some(w) = view.outline_width {
                if !(OUTLINE_WIDTH_MIN..=OUTLINE_WIDTH_MAX).contains(&w) {
                    return Err(AgentError::new(format!("outlineWidth must be {OUTLINE_WIDTH_MIN}..{OUTLINE_WIDTH_MAX} or null")));
                }
            }
        }
        if f.has("lightTableScale") {
            view.light_table_scale = light_table_scale(f)?;
        }
        if let Some(v) = f.bool("skippedHidden")? {
            view.skipped_hidden = v;
        }
        self.push(Command::SetView { view }).map(drop)
    }

    fn set_builds(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "slide", "builds"])?;
        let slide_v = f.get("slide").ok_or_else(|| AgentError::new("'slide' is required"))?;
        let slide = self.slide(slide_v)?;
        let list = f.array("builds")?.ok_or_else(|| AgentError::new("'builds' is required ([] clears)"))?;
        let mut builds = Vec::new();
        for (i, b) in list.iter().enumerate() {
            let bf = Fields::of(b, "build")?;
            let (on, obj) = self.object(bf.get("object").ok_or_else(|| AgentError::new(format!("builds[{i}]: 'object' is required")))?, Some(slide_v)).map_err(|e| e.context(format!("builds[{i}]")))?;
            debug_assert_eq!(on, slide);
            builds.push(parse_build(&bf, obj.id).map_err(|e| e.context(format!("builds[{i}]")))?);
        }
        self.push(Command::SetBuilds { slide, builds }).map(drop)
    }

    fn insert(&mut self, f: &Fields, slide: SlideId, mut object: SlideObject) -> AResult<()> {
        if let Some(n) = f.str("name")? {
            object.name = Some(n.to_string());
        }
        if let Some(r) = f.num("rotation")? {
            object.frame.rotation = r;
        }
        if let Some(o) = f.num("opacity")? {
            object.opacity = o.clamp(0.0, 1.0);
        }
        let id = object.id.clone();
        self.push(Command::InsertObjects { slide: slide.clone(), objects: vec![object], index: None })?;
        self.remember(f, Ref::Object(slide, id))
    }

    /// Рамка из `frame` или по умолчанию; без высоты — высота по тексту.
    fn text_frame(&self, f: &Fields, content: &TextContent, default_h: f64) -> AResult<Frame> {
        let size = self.p().slide_size;
        let (x, y, w, h) = match f.get("frame") {
            Some(v) => parse_frame(v, true)?,
            None => (120.0, f64::NAN, size.width - 240.0, None),
        };
        let h = h.unwrap_or_else(|| {
            let inner = (w - content.insets.left - content.insets.right).max(1.0);
            let measured = mk_render::measure_text(&self.p().theme, content, inner, self.fonts).height;
            (measured + content.insets.top + content.insets.bottom).max(default_h.min(40.0))
        });
        let y = if y.is_nan() { (size.height - h) / 2.0 } else { y };
        Ok(Frame::new(x, y, w, h))
    }

    fn add_text(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "slide", "text", "frame", "role", "style", "name", "rotation", "opacity", "ref"])?;
        let slide = self.slide_field(f)?;
        let theme = self.theme();
        let role = parse_role(f.str("role")?, TextRole::Body)?;
        let mut content = TextContent { body: parse_text(f.get("text").ok_or_else(|| AgentError::new("'text' is required"))?, &theme)?, role, ..Default::default() };
        // Текстовый блок, как в Keynote, без маркеров списка, пока их не попросили.
        content.paragraph_style.bullet = Some(Bullet::None);
        // «Текстовая вставка» нового блока у Keynote — 4 пт.
        content.insets = Insets::uniform(4.0);
        // Пункты, если их включат, — на 18 пт от маркера, как у нового блока Keynote.
        content.paragraph_style.text_indent = Some(mk_model::TEXT_BOX_TEXT_INDENT);
        if let Some(s) = f.get("style") {
            apply_text_style(&mut content, s, &theme, OwnParagraphValues::Keep)?;
        }
        if let Some(text) = f.get("text") {
            adopt_paragraph_list_looks(&mut content, text, &theme)?;
        }
        let frame = self.text_frame(f, &content, 60.0)?;
        self.insert(f, slide, SlideObject::text(frame, content))
    }

    fn add_shape(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "slide", "shape", "frame", "fill", "stroke", "text", "style", "name", "rotation", "opacity", "ref", "connect", "connectOffset"])?;
        let slide = self.slide_field(f)?;
        let theme = self.theme();
        let shape = f.get("shape").ok_or_else(|| AgentError::new("'shape' is required"))?;
        let mut geometry = parse_shape(shape)?;
        let is_line = matches!(geometry, ShapeGeometry::Line { .. });
        let connection = self.connect_field(f, &slide, is_line)?;
        // Соединительная угловая у Keynote обходит объекты через точку прохода у центра слайда;
        // без неё (задан middle) — три отрезка с поворотом посередине пути.
        let size = self.p().slide_size;
        if let (Some(_), ShapeGeometry::Line { elbow: Some(e), .. }) = (&connection, &mut geometry) {
            if shape.get("middle").is_none() {
                e.middle = 0.5;
                if e.via.is_none() {
                    e.via = Some(Elbow::default_via(size));
                }
            }
        }
        // Соединительной линии рамку ставит ядро — по объектам.
        let (x, y, w, h) = match f.get("frame") {
            None if connection.is_some() => (0.0, 0.0, 1.0, Some(LINE_BOX)),
            None if is_line => return Err(AgentError::new("'frame' is required for a line: [x, y, length] or [x, y, w, h]")),
            // Без рамки — как «Вставить › Фигура» Keynote: свой размер, посередине слайда.
            None => {
                let (w, h) = geometry.new_shape_size();
                ((size.width - w) / 2.0, (size.height - h) / 2.0, w, Some(h))
            }
            Some(frame) if is_line => line_frame(frame)?,
            Some(frame) => parse_frame(frame, false)?,
        };
        // Путь по точкам: ручки округлых вершин — в пунктах рамки.
        if matches!(geometry, ShapeGeometry::Path { .. }) && shape.get("nodes").is_some() {
            geometry = crate::values::parse_shape_in(shape, w, h.unwrap_or(w))?;
        }
        let fill = match f.get("fill") {
            Some(v) => parse_fill(v, &theme, self)?,
            None if is_line => Fill::None,
            // Как у Keynote 14.5: заливка новой фигуры — своя у каждой темы.
            None => theme.shape_fill(),
        };
        let stroke = match f.get("stroke") {
            Some(v) => parse_stroke(v, &theme)?,
            // Как Keynote 14 (замер k18): новая и соединительная линия — сплошная 2 пт цвета текста темы.
            None if is_line => Some(Stroke { color: theme.palette.text, width: 2.0, dash: DashStyle::Solid }),
            None => None,
        };
        let text = match f.get("text") {
            None => None,
            Some(v) => {
                let mut t = shape_text(parse_text(v, &theme)?);
                if let Some(s) = f.get("style") {
                    apply_text_style(&mut t, s, &theme, OwnParagraphValues::Keep)?;
                }
                adopt_paragraph_list_looks(&mut t, v, &theme)?;
                Some(t)
            }
        };
        if text.is_none() && f.get("style").is_some() {
            return Err(AgentError::new("style needs text"));
        }
        let mut shape = ShapeObject { geometry, fill, stroke, text, connection: None };
        if connection.is_some() {
            shape.set_connection(connection);
        }
        set_connect_offset(f, &mut shape)?;
        let mut object = SlideObject::new(Frame::new(x, y, w, h.unwrap()), ObjectContent::Shape(shape));
        // Как у Keynote 14.5: у новой фигуры тень темы (у «Портфолио», «Ремесла» и др.), у линии — нет.
        if !is_line {
            object.shadow = theme.new_shape_shadow.clone();
        }
        self.insert(f, slide, object)
    }

    /// «Мои фигуры», какими они станут после правок этого пакета: (id, имя) по порядку.
    fn planned_my_shapes(&self) -> Vec<(String, String)> {
        let mut all: Vec<(String, String)> = self.workspace.user_shapes().into_iter().map(|s| (s.id, s.name)).collect();
        for change in &self.my_shapes {
            match change {
                MyShapeChange::Rename { id, name } => all.iter_mut().filter(|(i, _)| i == id).for_each(|(_, n)| *n = name.clone()),
                MyShapeChange::Delete { id } => all.retain(|(i, _)| i != id),
                MyShapeChange::Save { .. } => {}
            }
        }
        all
    }

    /// Фигура «Моих фигур» по имени (или id): первая с таким именем, как в окне «Фигура»; с учётом правок пакета.
    fn my_shape_id(&self, shape: &str) -> AResult<String> {
        let all = self.planned_my_shapes();
        let found = all.iter().find(|(id, _)| id == shape).or_else(|| all.iter().find(|(_, name)| name == shape));
        found.map(|(id, _)| id.clone()).ok_or_else(|| {
            let names: Vec<&str> = all.iter().map(|(_, name)| name.as_str()).collect();
            AgentError::new(format!("no shape '{shape}' in My Shapes{}", if names.is_empty() { " (it is empty)".to_string() } else { format!(": {}", names.join(", ")) }))
        })
    }

    /// «Мои фигуры» → слайд: обычный объект с видом сохранённой фигуры, по умолчанию посередине.
    fn add_my_shape(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "slide", "shape", "frame", "name", "rotation", "opacity", "ref"])?;
        let slide = self.slide_field(f)?;
        let id = self.my_shape_id(f.req_str("shape")?)?;
        let (mut object, media) = self.workspace.user_shape(&id)?;
        for entry in media {
            self.scratch.add_prepared_media(entry.clone());
            self.media.push(PlannedMedia::Picture(entry));
        }
        object.id = ObjectId::random();
        let size = self.p().slide_size;
        object.frame = match f.get("frame") {
            None => Frame { x: (size.width - object.frame.width) / 2.0, y: (size.height - object.frame.height) / 2.0, ..object.frame },
            Some(v) => match parse_frame(v, true)? {
                (x, y, w, None) => Frame { x, y, width: w, height: w * object.frame.height / object.frame.width.max(1e-9), ..object.frame },
                (x, y, w, Some(h)) => Frame { x, y, width: w, height: h, ..object.frame },
            },
        };
        self.insert(f, slide, object)
    }

    /// «Сохранить в Моих фигурах»: фигура этого вызова или документа с её видом и картинками.
    fn save_my_shape(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "object", "slide", "name"])?;
        let (_, object) = self.object_field(f)?;
        if !matches!(object.content, ObjectContent::Shape(_)) {
            return Err(AgentError::new(format!("only a shape goes to My Shapes, this is {}", kind_name(&object.content))));
        }
        let media: Vec<MediaEntry> = object.media_refs().into_iter().filter_map(|id| self.scratch.document().media.get(id).cloned()).collect();
        let name = f.str("name")?.map(str::to_string);
        use mk_core::user_shapes::{MAX_SHAPE_MEDIA_BYTES, MAX_SHAPE_NAME_CHARS, MAX_USER_SHAPES};
        if name.as_deref().is_some_and(|n| n.trim().chars().count() > MAX_SHAPE_NAME_CHARS) {
            return Err(AgentError::new(format!("'name' is longer than {MAX_SHAPE_NAME_CHARS} characters")));
        }
        if media.iter().map(|m| m.bytes.len()).sum::<usize>() > MAX_SHAPE_MEDIA_BYTES {
            return Err(AgentError::new(format!("the shape's fill pictures are over {} MB", MAX_SHAPE_MEDIA_BYTES / (1024 * 1024))));
        }
        let saves = self.my_shapes.iter().filter(|c| matches!(c, MyShapeChange::Save { .. })).count();
        if self.planned_my_shapes().len() + saves >= MAX_USER_SHAPES {
            return Err(AgentError::new(format!("My Shapes is full ({MAX_USER_SHAPES} shapes): delete some first")));
        }
        self.my_shapes.push(MyShapeChange::Save { object: Box::new(object), media, name });
        Ok(())
    }

    fn add_image_op(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&[
            "op",
            "slide",
            "path",
            "frame",
            "fit",
            "description",
            "name",
            "rotation",
            "opacity",
            "optimizeForOlderDevices",
            "optimizeForIos",
            "ref",
        ])?;
        let slide = self.slide_field(f)?;
        let opts = mk_core::MediaInsertOptions {
            optimize_for_older_devices: f.bool("optimizeForOlderDevices")?.unwrap_or(false),
            optimize_for_ios: f.bool("optimizeForIos")?.unwrap_or(false),
        };
        let info = self.add_image_with(f.req_str("path")?, opts)?;
        let size = self.p().slide_size;
        let aspect = info.pixel_size.filter(|(w, h)| *w > 0 && *h > 0).map(|(w, h)| w as f64 / h as f64).unwrap_or(1.0);
        let mut crop = None;
        let frame = match f.get("frame") {
            None => {
                // Как Keynote: в натуральную величину в пунктах (по разрешению файла, 72 dpi — пиксель = пункт),
                // уменьшаем только до размера слайда.
                let pixels = info.pixel_size.filter(|(w, h)| *w > 0 && *h > 0).map(|(w, h)| (w as f64, h as f64));
                let (pw, ph) = info.point_size.filter(|(w, h)| *w > 0.0 && *h > 0.0).or(pixels).unwrap_or((size.width, size.height));
                let k = (size.width / pw).min(size.height / ph).min(1.0);
                let (w, h) = (pw * k, ph * k);
                Frame::new((size.width - w) / 2.0, (size.height - h) / 2.0, w, h)
            }
            Some(v) => match parse_frame(v, true)? {
                (x, y, w, None) => Frame::new(x, y, w, w / aspect),
                (x, y, w, Some(h)) => match f.str("fit")?.unwrap_or("cover") {
                    "stretch" => Frame::new(x, y, w, h),
                    "contain" => {
                        let (cw, ch) = if w / h > aspect { (h * aspect, h) } else { (w, w / aspect) };
                        Frame::new(x + (w - cw) / 2.0, y + (h - ch) / 2.0, cw, ch)
                    }
                    "cover" => {
                        let fa = w / h;
                        if (fa - aspect).abs() > 1e-3 {
                            crop = Some(if aspect > fa {
                                let cut = (1.0 - fa / aspect) / 2.0;
                                Crop { left: cut, top: 0.0, right: cut, bottom: 0.0 }
                            } else {
                                let cut = (1.0 - aspect / fa) / 2.0;
                                Crop { left: 0.0, top: cut, right: 0.0, bottom: cut }
                            });
                        }
                        Frame::new(x, y, w, h)
                    }
                    o => return Err(AgentError::new(format!("bad fit '{o}': cover, contain or stretch"))),
                },
            },
        };
        let object = SlideObject::new(
            frame,
            ObjectContent::Image(ImageObject { crop, description: f.str("description")?.unwrap_or_default().to_string(), file_name: image::file_name(f.req_str("path")?), ..ImageObject::new(info.id) }),
        );
        self.insert(f, slide, object)
    }

    fn add_table(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "slide", "rows", "frame", "header", "columns", "style", "preset", "name", "ref"])?;
        let slide = self.slide_field(f)?;
        let theme = self.theme();
        // Как плитка «Таблица» Keynote: стиль таблицы темы, по умолчанию первый — с толстой линией под заголовком.
        let grid = &theme.table_styles;
        let style = match f.uint("preset")? {
            Some(n) => Some(n.checked_sub(1).and_then(|i| grid.get(i as usize)).ok_or_else(|| AgentError::new(format!("'preset' must be 1..{} (the theme's table styles)", grid.len())))?),
            None => grid.first(),
        }
        .cloned();
        let rows_v = f.array("rows")?.ok_or_else(|| AgentError::new("'rows' is required: [[\"cell\", …], …]"))?;
        let mut cells: Vec<Vec<String>> = Vec::new();
        for (i, r) in rows_v.iter().enumerate() {
            let r = r.as_array().ok_or_else(|| AgentError::new(format!("rows[{i}] must be an array of cell texts")))?;
            cells.push(r.iter().map(cell_text).collect());
        }
        let ncols = cells.iter().map(Vec::len).max().unwrap_or(0);
        if cells.is_empty() || ncols == 0 {
            return Err(AgentError::new("table needs at least one row and one column"));
        }
        let size = self.p().slide_size;
        let (x, y, w, h) = match f.get("frame") {
            Some(v) => parse_frame(v, true)?,
            None => (120.0, 280.0, size.width - 240.0, None),
        };
        let h = h.unwrap_or(cells.len() as f64 * 80.0);
        let columns = match f.array("columns")? {
            Some(c) if c.len() == ncols => c.iter().map(|v| v.as_f64().filter(|n| *n > 0.0)).collect::<Option<Vec<_>>>().ok_or_else(|| AgentError::new("columns must be positive widths"))?,
            Some(c) => return Err(AgentError::new(format!("columns has {} widths, the table has {ncols} columns", c.len()))),
            None => vec![w / ncols as f64; ncols],
        };
        let row_h = h / cells.len() as f64;
        let rows = cells
            .into_iter()
            .map(|r| {
                let mut cs: Vec<TableCell> = r.iter().map(|t| TableCell::like_keynote(t)).collect();
                cs.resize_with(ncols, || TableCell::like_keynote(""));
                if let Some(s) = f.get("style") {
                    for c in &mut cs {
                        apply_text_style(&mut c.text, s, &theme, OwnParagraphValues::Keep)?;
                    }
                }
                Ok(TableRow { height: row_h, cells: cs })
            })
            .collect::<AResult<Vec<_>>>()?;
        // Как у Keynote: до 5 и хотя бы одна строка остаётся телом.
        let max = mk_model::max_edge_rows(rows.len(), 0);
        let header_rows = match f.get("header") {
            None | Some(Value::Bool(false)) => 0,
            Some(Value::Bool(true)) => 1.min(max),
            Some(v) => v.as_u64().filter(|n| *n <= max as u64).ok_or_else(|| AgentError::new(format!("header must be true/false or a row count 0..{max}")))? as u32,
        };
        let width: f64 = columns.iter().sum();
        let mut table = TableObject { columns, rows, border: Some(Stroke { color: theme.palette.text, width: 1.0, dash: DashStyle::Solid }), header_rows, ..TableObject::new(Vec::new(), Vec::new()) };
        if let Some(style) = &style {
            table.apply_style(style);
        }
        self.insert(f, slide, SlideObject::new(Frame::new(x, y, width, h), ObjectContent::Table(table)))
    }

    fn add_chart(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&[&["op", "slide", "frame", "name", "ref", "colorSet"][..], chart::CHART_FIELDS].concat())?;
        let slide = self.slide_field(f)?;
        let theme = self.theme();
        let kind = f.str("kind")?.map(chart::parse_kind).transpose()?.unwrap_or(ChartKind::Column);
        let mut c = ChartObject::sample(kind);
        if f.has("categories") || f.has("series") {
            c.categories.clear();
            c.series.clear();
        }
        chart::apply_chart_fields(&mut c, f, &theme)?;
        // Страница цветов окна «Диаграмма»: цвет каждой серии (у круговой — доли), как при вставке из окна.
        if let Some(v) = f.get("colorSet") {
            let set = chart::color_set(&theme, v.as_u64().unwrap_or(0))?;
            if !f.has("colors") {
                let count = if kind.round() { c.categories.len() } else { c.series.len() };
                c.colors = (0..count).map(|i| set[i % set.len()]).collect();
            }
        }
        let size = self.p().slide_size;
        let (x, y, w, h) = match f.get("frame") {
            Some(v) => parse_frame(v, true)?,
            // Место новой диаграммы как у Keynote: своё у каждого вида.
            // Круговая остаётся кругом и на слайде другой формы: квадрат по меньшему масштабу посередине.
            None if kind.round() => {
                let (_, y, side, _) = kind.new_frame();
                let side = (side * (size.width / 1920.0).min(size.height / 1080.0)).round();
                (((size.width - side) / 2.0).round(), (size.height * y / 1080.0).round(), side, Some(side))
            }
            None => {
                let (x, y, w, h) = kind.new_frame();
                ((size.width * x / 1920.0).round(), (size.height * y / 1080.0).round(), (size.width * w / 1920.0).round(), Some((size.height * h / 1080.0).round()))
            }
        };
        let h = h.unwrap_or(w * 0.6);
        self.insert(f, slide, SlideObject::new(Frame::new(x, y, w, h), ObjectContent::Chart(c)))
    }

    /// Строки (столбцы), вытянутые за таблицу на холст, — новая таблица, как в Keynote:
    /// они уходят из таблицы, новая встаёт поверх всех объектов слайда (позиционные имена
    /// «Таблица N» остальных не сдвигаются) — в `at` или под таблицей напротив своего места.
    fn extract_table_lines(&mut self, f: &Fields, rows: bool) -> AResult<()> {
        f.allow(&["op", "object", "slide", "from", "count", "at", "into", "to", "ref"])?;
        let key = if rows { "extractRows" } else { "extractColumns" };
        if f.get("into").is_some() && f.get("at").is_some() {
            return Err(AgentError::new(format!("{key}: give either 'into' (another table) or 'at' (a new table), not both")));
        }
        if f.get("to").is_some() && f.get("into").is_none() {
            return Err(AgentError::new(format!("{key}: 'to' is the place in the 'into' table; give 'into'")));
        }
        let usage = || AgentError::new(format!("{key} needs from and count?: 1 (0-based) inside the table, not all of its {} and not cutting merged cells", if rows { "rows" } else { "columns" }));
        let (slide, mut o) = self.object_field(f)?;
        // Повёрнутая таблица старого файла: в Keynote у неё нет линеек, тянуть строки нечем.
        let turned = |o: &SlideObject| o.frame.rotation != 0.0 || o.flip_horizontal || o.flip_vertical;
        if turned(&o) {
            return Err(AgentError::new(format!("{key}: the table is rotated or flipped; straighten it first with update rotation: 0, flipH/flipV: false")));
        }
        let from = f.uint("from")?.ok_or_else(usage)? as usize;
        let count = f.uint("count")?.unwrap_or(1) as usize;
        let ObjectContent::Table(t) = &mut o.content else { return Err(AgentError::new(format!("{key}: the object is not a table"))) };
        // Место вынесенного в таблице до выноса: по нему — новая таблица без `at`.
        let offset = if rows { 0.0 } else { t.columns[..from.min(t.columns.len())].iter().sum::<f64>() };
        let piece = if rows { t.extract_rows(from, count) } else { t.extract_columns(from, count) }.ok_or_else(usage)?;
        let (width, height) = (t.columns.iter().sum::<f64>(), t.rows.iter().map(|r| r.height).sum::<f64>());
        let size = (piece.columns.iter().sum::<f64>(), piece.rows.iter().map(|r| r.height).sum::<f64>());
        let (x, y) = match f.get("at") {
            Some(v) => match v.as_array().map(|a| a.iter().map(Value::as_f64).collect::<Option<Vec<f64>>>()) {
                Some(Some(p)) if p.len() == 2 => (p[0], p[1]),
                _ => return Err(AgentError::new(format!("{key}: 'at' must be [x, y] in points"))),
            },
            None => (o.frame.x + offset, o.frame.y + height + 24.0),
        };
        o.frame.width = width;
        o.frame.height = height;
        let deleted: Vec<RefShift> = (0..count).map(|_| if rows { RefShift::DeleteRow { at: from } } else { RefShift::DeleteColumn { at: from } }).collect();
        // Как в Keynote: отпущенные на другую таблицу встают в неё перед строкой (столбцом) `to`.
        if let Some(into) = f.get("into") {
            let (host_slide, mut host) = self.object(into, f.get("slide"))?;
            if host_slide != slide || host.id == o.id {
                return Err(AgentError::new(format!("{key}: 'into' must be another table on the same slide")));
            }
            if turned(&host) {
                return Err(AgentError::new(format!("{key}: the 'into' table is rotated or flipped; straighten it first with update rotation: 0, flipH/flipV: false")));
            }
            let ObjectContent::Table(ht) = &mut host.content else { return Err(AgentError::new(format!("{key}: 'into' is not a table"))) };
            let n = if rows { ht.rows.len() } else { ht.columns.len() };
            let to = f.uint("to")?.map(|v| v as usize).unwrap_or(n);
            let added = ht
                .insert_lines_from(rows, &piece, to)
                .ok_or_else(|| AgentError::new(format!("{key}: 'to' must be 0..={n} in the 'into' table and not cut merged cells")))?;
            host.frame.width = ht.columns.iter().sum::<f64>();
            host.frame.height = ht.rows.iter().map(|r| r.height).sum::<f64>();
            let (table, id) = (o.id.clone(), host.id.clone());
            self.push(Command::UpdateObjects { slide: slide.clone(), objects: vec![o, host] })?;
            self.push(Command::ShiftTableReferences { slide: slide.clone(), table, shifts: deleted })?;
            self.push(Command::ShiftTableReferences { slide: slide.clone(), table: id.clone(), shifts: added })?;
            return self.remember(f, Ref::Object(slide, id));
        }
        let mut new = o.clone();
        new.id = ObjectId::random();
        new.name = None;
        new.title = None;
        new.caption = None;
        new.placeholder = None;
        new.locked = false;
        new.flip_horizontal = false;
        new.flip_vertical = false;
        new.frame = Frame::new(x, y, size.0, size.1);
        new.content = ObjectContent::Table(piece);
        let (table, id) = (o.id.clone(), new.id.clone());
        self.push(Command::UpdateObjects { slide: slide.clone(), objects: vec![o] })?;
        self.push(Command::ShiftTableReferences { slide: slide.clone(), table, shifts: deleted })?;
        self.push(Command::InsertObjects { slide: slide.clone(), objects: vec![new], index: None })?;
        self.remember(f, Ref::Object(slide, id))
    }

    fn update(&mut self, f: &Fields) -> AResult<()> {
        let allowed: Vec<&str> = [
            &["op", "object", "slide", "text", "style", "frame", "rotation", "fill", "stroke", "opacity", "name", "description", "shape", "locked", "cells", "cellStyle", "lockAspect", "flipH", "flipV", "reflection", "preset", "shadow", "crop", "columns", "rowHeights", "distributeRows", "distributeColumns", "sortRows", "moveRows", "moveColumns", "copyCells", "clearCells", "wrapCells", "autofill", "fitRows", "fitColumns", "addHeaderRowAbove", "addHeaderRowBelow", "convertToHeaderRow", "toText", "header", "insertRow", "deleteRow", "insertColumn", "deleteColumn", "title", "caption", "image", "adjustments", "enhance", "instantAlpha", "removeBackground", "maskShape", "connect", "connectOffset"][..],
            table::TABLE_FIELDS,
            chart::CHART_FIELDS,
            media::MEDIA_FIELDS,
            gallery::GALLERY_FIELDS,
        ]
        .concat();
        f.allow(&allowed)?;
        let (slide, mut o) = self.object_field(f)?;
        let theme = self.theme();
        let before_width = o.frame.width;
        // Вставленные, удалённые и переставленные строки и столбцы таблицы: ссылки на неё
        // из других таблиц слайда («Имя::B2») едут следом.
        let mut shifts: Vec<RefShift> = Vec::new();
        // Как в Keynote: таблицу не поворачивают и не отражают («Угол» и «Зеркально» серые).
        // Повёрнутую таблицу старого файла можно выпрямить: rotation 0, flipH/flipV false.
        if matches!(o.content, ObjectContent::Table(_)) {
            let turned = [("rotation", f.num("rotation")?.is_some_and(|r| r != 0.0)), ("flipH", f.bool("flipH")? == Some(true)), ("flipV", f.bool("flipV")? == Some(true))];
            if let Some((field, _)) = turned.iter().find(|(_, on)| *on) {
                return Err(AgentError::new(format!("'{field}': a table can't be rotated or flipped (as in Keynote); rotation: 0 and flipH/flipV: false straighten a table from an older file")));
            }
        }
        self.update_arrange_fields(f, &mut o)?;
        self.update_label_fields(f, &mut o)?;
        self.update_image_fields(f, &mut o)?;
        self.update_media_fields(f, &slide, &mut o)?;
        self.update_gallery_fields(f, &mut o)?;
        if let Some(v) = f.get("frame") {
            match &o.content {
                // Линия, как при создании: [x,y,w] или высота 0 — ровно по y.
                ObjectContent::Shape(sh) if v.is_array() && matches!(sh.geometry, ShapeGeometry::Line { .. }) => {
                    let (x, y, w, h) = line_frame(v)?;
                    o.frame = Frame { x, y, width: w, height: h.unwrap_or(o.frame.height), rotation: o.frame.rotation };
                }
                _ => apply_frame(&mut o.frame, v)?,
            }
            // Как в Keynote: фиксированная маска «Видеотрансляции» всегда держит своё соотношение сторон
            // (даже если lockAspect снят) — при любом update с frame маска вписывается в заданный frame.
            if let ObjectContent::LiveVideo(lv) = &o.content {
                if let Some(ratio) = lv.mask.aspect_ratio() {
                    media::resize_frame_for_aspect(&mut o.frame, ratio);
                }
            }
            // Как в Keynote: заданная ширина больше не следует за текстом (style.autoWidth может вернуть).
            if (o.frame.width - before_width).abs() > 0.01 {
                if let ObjectContent::Text(t) = &mut o.content {
                    t.text.auto_width = None;
                }
            }
        }
        if let Some(r) = f.num("rotation")? {
            o.frame.rotation = r;
        }
        if let Some(v) = f.num("opacity")? {
            o.opacity = v.clamp(0.0, 1.0);
        }
        if f.has("name") {
            o.name = f.str("name")?.map(str::to_string);
        }
        if let Some(l) = f.bool("locked")? {
            o.locked = l;
        }
        let kind = kind_name(&o.content);
        let unsupported = |field: &str| AgentError::new(format!("'{field}' does not apply to a {kind} object"));
        if let Some(v) = f.get("text") {
            let mut body = parse_text(v, &theme)?;
            match &mut o.content {
                ObjectContent::Text(t) => {
                    keep_text_look(&t.text.body, &mut body);
                    t.text.body = body
                }
                ObjectContent::Shape(s) => match &mut s.text {
                    Some(t) => {
                        keep_text_look(&t.body, &mut body);
                        t.body = body
                    }
                    None => s.text = Some(shape_text(body)),
                },
                ObjectContent::Table(_) => return Err(AgentError::new("tables take text per cell: cells:[{row,col,text}]")),
                ObjectContent::Image(_) | ObjectContent::Video(_) | ObjectContent::WebVideo(_) | ObjectContent::LiveVideo(_) | ObjectContent::Gallery(_) | ObjectContent::Audio(_) | ObjectContent::Chart(_) | ObjectContent::Group(_) => return Err(unsupported("text")),
            }
        }
        if let Some(v) = f.get("style") {
            match &mut o.content {
                ObjectContent::Table(t) => {
                    for c in t.rows.iter_mut().flat_map(|r| r.cells.iter_mut()) {
                        apply_text_style(&mut c.text, v, &theme, OwnParagraphValues::Clear)?;
                    }
                }
                other => {
                    let t = match other {
                        ObjectContent::Text(t) => &mut t.text,
                        ObjectContent::Shape(ShapeObject { text: Some(t), .. }) => t,
                        ObjectContent::Shape(_) => return Err(AgentError::new("this shape has no text; set text first")),
                        _ => return Err(unsupported("style")),
                    };
                    apply_text_style(t, v, &theme, if f.has("text") { OwnParagraphValues::Keep } else { OwnParagraphValues::Clear })?;
                }
            }
        }
        if let Some(text) = f.get("text") {
            if let Some(t) = match &mut o.content {
                ObjectContent::Text(t) => Some(&mut t.text),
                ObjectContent::Shape(ShapeObject { text: Some(t), .. }) => Some(t),
                _ => None,
            } {
                adopt_paragraph_list_looks(t, text, &theme)?;
            }
        }
        if f.has("fill") {
            let fill = match f.get("fill") {
                None => Fill::None,
                Some(v) => parse_fill(v, &theme, self)?,
            };
            match &mut o.content {
                ObjectContent::Text(t) => t.fill = fill,
                ObjectContent::Shape(s) => s.fill = fill,
                _ => return Err(unsupported("fill")),
            }
        }
        if f.has("stroke") {
            let stroke = parse_stroke(&f.map["stroke"], &theme)?;
            match &mut o.content {
                ObjectContent::Text(t) => t.stroke = stroke,
                ObjectContent::Shape(s) => s.stroke = stroke,
                ObjectContent::Image(i) => i.stroke = stroke,
                ObjectContent::Video(v) => v.stroke = stroke,
                ObjectContent::WebVideo(wv) => wv.stroke = stroke,
                ObjectContent::LiveVideo(lv) => lv.stroke = stroke,
                ObjectContent::Table(t) => t.border = stroke,
                ObjectContent::Gallery(_) | ObjectContent::Audio(_) | ObjectContent::Chart(_) | ObjectContent::Group(_) => return Err(unsupported("stroke")),
            }
        }
        if let Some(d) = f.str("description")? {
            match &mut o.content {
                ObjectContent::Image(i) => i.description = d.to_string(),
                ObjectContent::Video(v) => v.description = d.to_string(),
                ObjectContent::WebVideo(wv) => wv.description = d.to_string(),
                ObjectContent::LiveVideo(lv) => lv.description = d.to_string(),
                ObjectContent::Audio(a) => a.description = d.to_string(),
                // У галереи — «Описание изображения» видимого кадра.
                ObjectContent::Gallery(g) => {
                    let i = g.current_index();
                    let img = g.images.get_mut(i).ok_or_else(|| AgentError::new("'description': the gallery has no images yet"))?;
                    img.description = d.to_string();
                }
                _ => return Err(unsupported("description")),
            }
        }
        if let Some(v) = f.get("shape") {
            match &mut o.content {
                ObjectContent::Shape(s) => {
                    // Новый вид линии не отменяет того, что она соединительная, и её «Сдвиг».
                    let kept = match &s.geometry {
                        ShapeGeometry::Line { connector, offsets, .. } => Some((*connector, *offsets)),
                        _ => None,
                    };
                    s.geometry = crate::values::parse_shape_in(v, o.frame.width, o.frame.height)?;
                    if let (Some((was, kept_offsets)), ShapeGeometry::Line { connector, offsets, .. }) = (kept, &mut s.geometry) {
                        *connector |= was;
                        *offsets = kept_offsets;
                    }
                }
                _ => return Err(unsupported("shape")),
            }
        }
        // У диаграммы `connect` — линии между точками (поле диаграммы), у остальных — соединительная линия.
        if f.has("connect") && !matches!(o.content, ObjectContent::Chart(_)) {
            let is_line = matches!(&o.content, ObjectContent::Shape(s) if matches!(s.geometry, ShapeGeometry::Line { .. }));
            let connection = self.connect_field(f, &slide, is_line)?;
            let ObjectContent::Shape(s) = &mut o.content else { return Err(unsupported("connect")) };
            s.set_connection(connection);
        }
        if f.has("connectOffset") {
            let ObjectContent::Shape(s) = &mut o.content else { return Err(unsupported("connectOffset")) };
            set_connect_offset(f, s)?;
        }
        if f.has("crop") {
            let ObjectContent::Image(img) = &mut o.content else { return Err(unsupported("crop")) };
            img.crop = parse_crop(f.get("crop"))?;
        }
        if ["columns", "rowHeights", "distributeRows", "distributeColumns", "sortRows", "moveRows", "moveColumns", "header", "insertRow", "deleteRow", "insertColumn", "deleteColumn"].iter().any(|k| f.has(k)) {
            let ObjectContent::Table(t) = &mut o.content else { return Err(unsupported("columns/rowHeights/header/insertRow/deleteRow/insertColumn/deleteColumn")) };
            // Формулы сортируются по результату: им видны другие таблицы слайда.
            let others: Vec<(ObjectId, String, TableObject)> = if !f.has("sortRows") {
                Vec::new()
            } else {
                self.p()
                .slides
                .iter()
                .find_map(|s| {
                    let tables = slide_tables(&s.objects);
                    tables.iter().any(|x| x.id == o.id).then(|| tables.into_iter().map(|x| (x.id, x.name, x.table.clone())).collect())
                })
                .unwrap_or_default()
            };
            let id = o.id.clone();
            let values = |t: &TableObject| {
                let tables: Vec<SlideTable> = others.iter().map(|(id, name, table)| SlideTable { id: id.clone(), name: name.clone(), table }).collect();
                t.values_on_slide(&id, &tables)
            };
            shifts.extend(edit_table_structure(t, f, values)?);
            o.frame.width = t.columns.iter().sum();
            o.frame.height = t.rows.iter().map(|r| r.height).sum();
        }
        // Пункты меню стрелки у буквы столбца и номера строки.
        if table::MENU_FIELDS.iter().any(|k| f.has(k)) {
            let ObjectContent::Table(t) = &mut o.content else { return Err(unsupported(&table::MENU_FIELDS.join("/"))) };
            let theme = self.theme();
            shifts.extend(table::apply_menu_edits(t, f, |text, w| mk_render::measure_cell_text(&theme, text, w, self.fonts))?);
            o.frame.width = t.columns.iter().sum();
            o.frame.height = t.rows.iter().map(|r| r.height).sum();
        }
        // «Формат › Таблица › Преобразовать в текст»: на месте таблицы — текстовый блок.
        if f.bool("toText")? == Some(true) {
            let ObjectContent::Table(t) = &o.content else { return Err(unsupported("toText")) };
            let text = t.as_text();
            let inner = (o.frame.width - text.insets.left - text.insets.right).max(1.0);
            o.frame.height = (mk_render::measure_text(&theme, &text, inner, self.fonts).height + text.insets.top + text.insets.bottom).max(20.0);
            o.content = ObjectContent::Text(TextObject { text, fill: Default::default(), stroke: None });
        }
        // «look» общий у таблицы и диаграммы: относится к тому, что выбрано.
        let is_chart = matches!(o.content, ObjectContent::Chart(_));
        let is_table = matches!(o.content, ObjectContent::Table(_));
        if f.has("look") && !is_chart && !is_table {
            return Err(unsupported("look"));
        }
        if chart::CHART_FIELDS.iter().any(|k| f.has(k) && (!matches!(*k, "look" | "connect") || is_chart)) {
            let ObjectContent::Chart(c) = &mut o.content else { return Err(unsupported(&chart::CHART_FIELDS.join("/"))) };
            chart::apply_chart_fields(c, f, &theme)?;
        }
        if table::TABLE_FIELDS.iter().any(|k| f.has(k) && (*k != "look" || is_table)) {
            let ObjectContent::Table(t) = &mut o.content else { return Err(unsupported(&table::TABLE_FIELDS.join("/"))) };
            table::apply_table_fields(t, f, &theme)?;
        }
        // Ячейки с новым текстом или шрифтом: их строки дорастают под текст, как в Keynote.
        let mut typed: Vec<(usize, usize)> = Vec::new();
        if let Some(v) = f.get("cellStyle") {
            let ObjectContent::Table(t) = &mut o.content else { return Err(unsupported("cellStyle")) };
            typed.extend(cell_style::apply_cell_style(t, v, &theme, self)?);
        }
        if let Some(list) = f.array("cells")? {
            let ObjectContent::Table(t) = &mut o.content else { return Err(unsupported("cells")) };
            for (i, c) in list.iter().enumerate() {
                let cf = Fields::of(c, "cell")?;
                cf.allow(&[&["row", "col", "text", "fill", "style", "colSpan", "rowSpan"][..], table::CELL_FIELDS].concat()).map_err(|e| e.context(format!("cells[{i}]")))?;
                let (r, col) = (cf.uint("row")?.unwrap_or(u32::MAX) as usize, cf.uint("col")?.unwrap_or(u32::MAX) as usize);
                let (nr, nc) = (t.rows.len(), t.columns.len());
                if r >= nr || col >= nc {
                    return Err(AgentError::new(format!("cells[{i}]: row and col are 0-based, the table is {nr} rows × {nc} cols")));
                }
                // Объединение: colSpan/rowSpan от этой клетки; 1 и 1 — разъединить.
                let spans = (cf.uint("colSpan")?, cf.uint("rowSpan")?);
                if spans != (None, None) {
                    let (r, col) = t.cell_owner(r, col).unwrap_or((r, col));
                    let cur = t.cell_at_mut(r, col).map(|c| (c.col_span, c.row_span)).unwrap_or((1, 1));
                    let (cs, rs) = (spans.0.unwrap_or(cur.0), spans.1.unwrap_or(cur.1));
                    for (key, n, max) in [("colSpan", cs, nc - col), ("rowSpan", rs, nr - r)] {
                        if n == 0 || n as usize > max {
                            return Err(AgentError::new(format!("cells[{i}]: {key} must be 1..{max} from row {r}, col {col} (1 = not merged)")));
                        }
                    }
                    t.unmerge_cells(r, col, r + cur.1 as usize - 1, col + cur.0 as usize - 1);
                    let want = (r, col, r + rs as usize - 1, col + cs as usize - 1);
                    if let Some(got) = t.merge_cells(want.0, want.1, want.2, want.3).filter(|got| *got != want) {
                        // Как в Keynote: задетые объединённые ячейки входят целиком.
                        let (r0, c0, r1, c1) = got;
                        self.notes.push(format!("cells[{i}]: merge widened to row {r0}, col {c0}, colSpan {}, rowSpan {} to include merged cells", c1 - c0 + 1, r1 - r0 + 1));
                    }
                }
                let cell = t.cell_at_mut(r, col).ok_or_else(|| AgentError::new(format!("cells[{i}]: no cell at row {r}, col {col}")))?;
                if cf.has("text") || cf.has("style") {
                    typed.push((r, col));
                }
                if let Some(v) = cf.get("text") {
                    let mut body = parse_text(v, &theme)?;
                    keep_text_look(&cell.text.body, &mut body);
                    cell.text.body = body;
                }
                if let Some(v) = cf.get("fill") {
                    cell.fill = parse_fill(v, &theme, self)?;
                }
                if let Some(v) = cf.get("style") {
                    apply_text_style(&mut cell.text, v, &theme, if cf.has("text") { OwnParagraphValues::Keep } else { OwnParagraphValues::Clear }).map_err(|e| e.context(format!("cells[{i}]")))?;
                }
                table::apply_cell_fields(cell, &cf, &theme).map_err(|e| e.context(format!("cells[{i}]")))?;
            }
        }
        // Как в Keynote: строки дорастают под текст ячеек, рамка — по таблице.
        if let (ObjectContent::Table(t), false) = (&mut o.content, typed.is_empty()) {
            // Формулы — по результату, который видят с таблицами слайда и котировками документа.
            let values = t.values_in(&o.id, self.p());
            if t.grow_rows_to_shown_text(&values, Some(&typed), |text, w| mk_render::measure_cell_text(&theme, text, w, self.fonts)) {
                o.frame.height = t.rows.iter().map(|r| r.height).sum();
            }
        }
        // Как в Keynote: блок «ширина по тексту» облегает строки, «растёт по тексту» берёт высоту
        // по новому тексту и стилю — если рамку не задали.
        if (f.has("text") || f.has("style")) && !f.has("frame") {
            let size = self.p().slide_size;
            if let ObjectContent::Text(t) = &o.content {
                o.frame = fit_text_frame(o.frame, &t.text, size.width, |text, w| mk_render::measure_text(&theme, text, w, self.fonts).height);
            }
        }
        let table = o.id.clone();
        let gallery_sync = match &o.content {
            ObjectContent::Gallery(g) if f.has("transition") || f.has("addImages") || f.has("removeImage") => {
                Some((o.id.clone(), g.clone()))
            }
            _ => None,
        };
        self.push(Command::UpdateObjects { slide: slide.clone(), objects: vec![o] })?;
        if let Some((oid, g)) = gallery_sync {
            self.sync_gallery_builds_op(&slide, &oid, &g)?;
        }
        if !shifts.is_empty() {
            self.push(Command::ShiftTableReferences { slide: slide.clone(), table, shifts })?;
        }
        Ok(())
    }

    /// Операция могла поменять результаты формул (правка, сортировка, вставка строк,
    /// новая таблица) — их строки на изменённых ею слайдах дорастают под показанное, как при вводе.
    /// Формулы, чьё показанное не изменилось, сохраняют высоту (и заданную вручную).
    fn grow_formula_rows_changed_since(&mut self, before: &[Arc<Slide>]) -> AResult<()> {
        let changed: Vec<Arc<Slide>> = self.p().slides.iter().filter(|s| !before.iter().any(|b| Arc::ptr_eq(b, s))).cloned().collect();
        for s in changed {
            let theme = self.p().theme.clone();
            let was = before.iter().find(|b| b.id == s.id).map(|b| &b.objects[..]).unwrap_or(&[]);
            let grown = self.p().in_document(|| mk_model::grow_formula_rows_since(Some(&mk_model::shown_formulas(was)), &s.objects, |text, w| mk_render::measure_cell_text(&theme, text, w, self.fonts)));
            if !grown.is_empty() {
                self.push(Command::UpdateObjects { slide: s.id.clone(), objects: grown })?;
            }
        }
        Ok(())
    }

    /// «Скопировать/Вставить стиль» и «…анимацию» меню «Формат»: с объекта `from` на `objects`.
    fn paste_from(&mut self, f: &Fields, animation: bool) -> AResult<()> {
        f.allow(&["op", "from", "objects", "object", "slide"])?;
        let (from_slide, from) = self.object(f.get("from").ok_or_else(|| AgentError::new("'from' is required: the object to copy from"))?, None)?;
        let builds: Vec<Build> = if animation {
            let b: Vec<Build> = self.surface(&from_slide).map(|s| s.builds.into_iter().filter(|b| b.object == from.id).collect()).unwrap_or_default();
            if b.is_empty() {
                return Err(AgentError::new(format!("object {} has no animation to copy", from.id)));
            }
            b
        } else {
            Vec::new()
        };
        let style = if animation { None } else { Some(from.style().ok_or_else(|| AgentError::new("pasteStyle copies the look of text boxes and shapes; 'from' is neither"))?) };
        for (slide, objects) in self.objects_by_slide(f)? {
            match &style {
                Some(style) => self.push(Command::PasteStyle { slide, objects, style: style.clone() })?,
                None => self.push(Command::PasteAnimation { slide, objects, builds: builds.clone() })?,
            };
        }
        Ok(())
    }

    /// `objects` (или `object`) по слайдам.
    fn objects_by_slide(&self, f: &Fields) -> AResult<Vec<(SlideId, Vec<ObjectId>)>> {
        let list: Vec<&Value> = match (f.get("objects"), f.get("object")) {
            (Some(Value::Array(a)), _) => a.iter().collect(),
            (Some(v), _) | (None, Some(v)) => vec![v],
            (None, None) => return Err(AgentError::new("'objects' is required")),
        };
        let mut by_slide: Vec<(SlideId, Vec<ObjectId>)> = Vec::new();
        for v in list {
            let (slide, o) = self.object(v, f.get("slide"))?;
            match by_slide.iter_mut().find(|(s, _)| *s == slide) {
                Some((_, ids)) => ids.push(o.id),
                None => by_slide.push((slide, vec![o.id])),
            }
        }
        Ok(by_slide)
    }

    /// Высота рамки — по тексту после раскладки плюс отступы сверху и снизу;
    /// верх рамки на месте. `padding` задаёт оба отступа. `mode: "max"` —
    /// рамки высотой с самую высокую по тексту на своём слайде (ряд плашек).
    fn fit_height(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "objects", "object", "slide", "padding", "mode"])?;
        let padding = f.num_in("padding", 0.0, 500.0)?;
        let same = match f.str("mode")? {
            None | Some("each") => false,
            Some("max") => true,
            Some(m) => return Err(AgentError::new(format!("mode \"{m}\": use \"each\" (default, every frame to its own text) or \"max\" (all as tall as the tallest text)"))),
        };
        let theme = self.theme();
        let mut fitted: Vec<(SlideId, Vec<SlideObject>)> = Vec::new();
        for (slide, ids) in self.objects_by_slide(f)? {
            let surface = self.surface(&slide).ok_or_else(|| AgentError::new(format!("no slide {slide}")))?;
            let mut changed = Vec::new();
            for id in ids {
                let mut o = find_deep(&surface.objects, &id).cloned().ok_or_else(|| AgentError::new(format!("no object '{id}'")))?;
                let width = o.frame.width;
                let t = o.text_content_mut().ok_or_else(|| AgentError::new(format!("'{id}' has no text: fitHeight works on text boxes and shapes")))?;
                if let Some(p) = padding {
                    t.insets.top = p;
                    t.insets.bottom = p;
                }
                let inner = (width - t.insets.left - t.insets.right).max(1.0);
                let h = mk_render::measure_text(&theme, t, inner, self.fonts).height + t.insets.top + t.insets.bottom;
                o.frame.height = h.max(1.0);
                changed.push(o);
            }
            fitted.push((slide, changed));
        }
        if same {
            // Ряд плашек — на одном слайде: самая высокая — своя на каждом слайде.
            for (_, os) in fitted.iter_mut() {
                let tallest = os.iter().map(|o| o.frame.height).fold(0.0, f64::max);
                os.iter_mut().for_each(|o| o.frame.height = tallest);
            }
        }
        for (slide, objects) in fitted {
            self.push(Command::UpdateObjects { slide, objects })?;
        }
        Ok(())
    }

    fn delete_objects(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "objects", "object", "slide"])?;
        for (slide, objects) in self.objects_by_slide(f)? {
            self.push(Command::DeleteObjects { slide, objects })?;
        }
        Ok(())
    }

    // ---------- Макеты

    /// Слайд или макет (`layout:ID`) как поверхность с объектами.
    fn surface(&self, id: &SlideId) -> Option<Slide> {
        match id.0.strip_prefix(LAYOUT_PREFIX) {
            Some(l) => self.p().theme.layout(&LayoutId::from(l)).map(|l| {
                let mut s = Slide::new(l.id.clone());
                s.id = id.clone();
                s.objects = l.objects.clone();
                s.background = l.background.clone();
                s.guides = l.guides.clone();
                s
            }),
            None => self.p().slide(id).cloned(),
        }
    }

    /// Макет: id, `layout:ID` или `$ref` из addLayout.
    fn layout_id(&self, v: &Value) -> AResult<LayoutId> {
        let s = v.as_str().ok_or_else(|| AgentError::new("layout must be a layout id string"))?;
        // `layout:$ref` — то же, что `$ref`.
        let s = s.strip_prefix(LAYOUT_PREFIX).filter(|r| r.starts_with('$')).unwrap_or(s);
        let raw = match s.strip_prefix('$') {
            Some(name) => match self.refs.get(name) {
                Some(Ref::Slide(id)) if id.0.starts_with(LAYOUT_PREFIX) => id.0.clone(),
                _ => return Err(AgentError::new(format!("{s} is not a layout ref from addLayout"))),
            },
            None => s.to_string(),
        };
        let id = LayoutId::from(raw.strip_prefix(LAYOUT_PREFIX).unwrap_or(&raw));
        let theme = self.theme();
        theme.layout(&id).map(|l| l.id.clone()).ok_or_else(|| AgentError::new(format!("unknown layout '{id}': {}", layout_ids(&theme))))
    }

    fn layout_field(&self, f: &Fields, key: &str) -> AResult<LayoutId> {
        self.layout_id(f.get(key).ok_or_else(|| AgentError::new(format!("'{key}' is required: a layout id ({})", layout_ids(&self.theme()))))?)
    }

    /// Новый макет: копия `from` (по умолчанию пустой) с именем `name`.
    fn add_layout(&mut self, f: &Fields) -> AResult<()> {
        f.allow(&["op", "name", "from", "at", "ref"])?;
        let name = f.req_str("name")?.to_string();
        let mut layout = match f.get("from") {
            Some(v) => {
                let from = self.layout_id(v)?;
                self.theme().layout(&from).expect("макет найден").clone()
            }
            None => Layout { id: LayoutId::random(), name: String::new(), background: None, objects: Vec::new(), hidden_placeholders: Vec::new(), guides: Vec::new() },
        };
        layout.id = LayoutId::random();
        layout.name = name;
        let index = match f.uint("at")? {
            None => None,
            Some(at) => {
                let max = self.p().theme.layouts.len() as u32 + 1;
                if at < 1 || at > max {
                    return Err(AgentError::new(format!("'at' must be 1..={max}")));
                }
                Some(at - 1)
            }
        };
        let id = layout.id.clone();
        self.push(Command::AddLayout { layout, index })?;
        self.remember(f, Ref::Slide(SlideId(format!("{LAYOUT_PREFIX}{id}"))))
    }

    fn arrange(&mut self, f: &Fields) -> AResult<()> {
        if let Some(i) = f.get("index") {
            return Err(AgentError::new(format!("arrange takes the layer number in 'to': {{\"to\": {i}}} (0 = bottom); no 'index' field")));
        }
        f.allow(&["op", "object", "slide", "to"])?;
        let (slide, o) = self.object_field(f)?;
        let s = self.surface(&slide).expect("слайд найден");
        let len = s.objects.len() as u32;
        let cur = s.object_index(&o.id).expect("объект найден") as u32;
        let to = match f.get("to") {
            Some(Value::String(s)) => match s.as_str() {
                "front" => len - 1,
                "back" => 0,
                "forward" => (cur + 1).min(len - 1),
                "backward" => cur.saturating_sub(1),
                o => return Err(AgentError::new(format!("bad to '{o}': front, back, forward, backward or a layer number like {{\"to\": 1}} (0 = bottom)"))),
            },
            Some(v) => v.as_u64().filter(|i| *i < len as u64).ok_or_else(|| AgentError::new(format!("layer index must be 0..{}", len - 1)))? as u32,
            None => return Err(AgentError::new("'to' is required")),
        };
        self.push(Command::MoveObjects { slide, objects: vec![o.id], to_index: to }).map(drop)
    }
}

fn cell_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// Текст внутри фигуры: по центру, как в Keynote.
/// Заметки: строка — простой текст; абзацы с кусками и стилями (как у `text`) — с оформлением.
fn notes_of(v: &Value, theme: &Theme) -> AResult<(String, Option<TextBody>)> {
    match v {
        Value::String(s) => Ok((s.clone(), None)),
        _ => {
            let body = parse_text(v, theme)?;
            Ok((body.text(), Some(body)))
        }
    }
}

fn shape_text(body: TextBody) -> TextContent {
    let mut t = TextContent { body, role: TextRole::Label, ..Default::default() };
    // Как у Keynote: текст фигуры — стиль абзаца «Надпись» темы (без него — стиль роли, как в старых документах).
    t.paragraph_style.style_name = Some(mk_model::paragraph_style_names::LABEL.to_string());
    t.paragraph_style.align = Some(TextAlign::Center);
    t.paragraph_style.bullet = Some(Bullet::None);
    t.vertical_align = VerticalAlign::Middle;
    t
}

/// Объекты слайда для подсказки в ошибке: «id (вид "имя")», не больше 20.
fn slide_object_list(objects: &[SlideObject]) -> String {
    if objects.is_empty() {
        return "none".into();
    }
    let mut list: Vec<String> = objects
        .iter()
        .take(20)
        .map(|o| match &o.name {
            Some(n) => format!("{} ({} \"{n}\")", o.id.0, kind_name(&o.content)),
            None => format!("{} ({})", o.id.0, kind_name(&o.content)),
        })
        .collect();
    if objects.len() > 20 {
        list.push(format!("… {} more, see read", objects.len() - 20));
    }
    list.join(", ")
}

pub(crate) fn kind_name(c: &ObjectContent) -> &'static str {
    match c {
        ObjectContent::Text(_) => "text",
        ObjectContent::Shape(_) => "shape",
        ObjectContent::Image(_) => "image",
        ObjectContent::Video(_) => "video",
        ObjectContent::WebVideo(_) => "webVideo",
        ObjectContent::LiveVideo(_) => "liveVideo",
        ObjectContent::Gallery(_) => "gallery",
        ObjectContent::Audio(_) => "audio",
        ObjectContent::Table(_) => "table",
        ObjectContent::Chart(_) => "chart",
        ObjectContent::Group(_) => "group",
    }
}

/// Встроенные темы и свои («user:Имя», из «Сохранить тему…»).
pub(crate) fn theme_ids_with(workspace: &Workspace) -> String {
    let mine = workspace.user_themes().into_iter().map(|t| t.id);
    mk_themes::builtin_themes().into_iter().map(|t| t.id.0).chain(mine).collect::<Vec<_>>().join(", ")
}

/// Высота рамки линии, заданной без высоты: место под наконечник стрелки.
const LINE_BOX: f64 = 40.0;

/// Рамка линии. Линия идёт по середине рамки, поэтому `[x, y, w]` или
/// высота 0 — линия ровно по `y`: рамка высотой [`LINE_BOX`] вокруг неё.
fn line_frame(v: &Value) -> AResult<(f64, f64, f64, Option<f64>)> {
    let flat = match v.as_array().map(|a| a.as_slice()) {
        Some([x, y, w, h]) if h.as_f64() == Some(0.0) => Value::Array(vec![x.clone(), y.clone(), w.clone()]),
        _ => v.clone(),
    };
    let (x, y, w, h) = parse_frame(&flat, true)?;
    Ok(match h {
        Some(h) => (x, y, w, Some(h)),
        None => (x, y - LINE_BOX / 2.0, w, Some(LINE_BOX)),
    })
}

/// Объекты с этим именем, включая членов групп.
fn find_named(objects: &[SlideObject], name: &str, out: &mut impl FnMut(&SlideObject)) {
    for o in objects {
        if o.name.as_deref() == Some(name) {
            out(o);
        }
        if let ObjectContent::Group(g) = &o.content {
            find_named(&g.objects, name, out);
        }
    }
}

/// Объект слайда или член группы на любой глубине.
fn find_deep<'a>(objects: &'a [SlideObject], id: &ObjectId) -> Option<&'a SlideObject> {
    objects.iter().find_map(|o| match &o.content {
        _ if &o.id == id => Some(o),
        ObjectContent::Group(g) => find_deep(&g.objects, id),
        _ => None,
    })
}

pub(crate) fn layout_ids(theme: &Theme) -> String {
    theme.layouts.iter().map(|l| l.id.0.clone()).collect::<Vec<_>>().join(", ")
}

/// Поля макета для агента: какие заполнители в нём есть и что в них писать,
/// как в «Оформлении» Keynote (заголовок, подзаголовок, основной текст, картинки).
pub(crate) fn layout_fields(layout: &Layout) -> String {
    let mut parts = Vec::new();
    for (key, kind) in [("title", PlaceholderKind::Title), ("subtitle", PlaceholderKind::Subtitle), ("body", PlaceholderKind::Body)] {
        if !layout.objects.iter().any(|o| o.placeholder == Some(kind)) {
            continue;
        }
        let meaning = match (layout.id.0.as_str(), kind) {
            ("title" | "title-photo", PlaceholderKind::Body) => Some("author-date"),
            ("statement", PlaceholderKind::Body) => Some("statement"),
            ("big-fact", PlaceholderKind::Body) => Some("fact"),
            ("big-fact", PlaceholderKind::Subtitle) => Some("fact-info"),
            ("quote", PlaceholderKind::Body) => Some("quote"),
            ("quote", PlaceholderKind::Subtitle) => Some("attribution"),
            _ => None,
        };
        parts.push(meaning.map_or_else(|| key.to_string(), |m| format!("{key}={m}")));
    }
    match layout.objects.iter().filter(|o| o.placeholder == Some(PlaceholderKind::Media)).count() {
        0 => {}
        1 => parts.push("image".to_string()),
        n => parts.push(format!("{n} images")),
    }
    parts.join(" ")
}

/// Слайд, на который направлена команда объектов или фона.
/// Команда объектов на «слайде» layout:ID — правка макета.
fn on_surface(cmd: Command) -> Command {
    match command_slide(&cmd).and_then(|s| s.0.strip_prefix(LAYOUT_PREFIX)) {
        Some(layout) => Command::EditLayout { layout: layout.into(), commands: vec![cmd] },
        None => cmd,
    }
}

fn command_slide(c: &Command) -> Option<&SlideId> {
    match c {
        Command::InsertObjects { slide, .. }
        | Command::UpdateObjects { slide, .. }
        | Command::ShiftTableReferences { slide, .. }
        | Command::SetObjectFrames { slide, .. }
        | Command::DeleteObjects { slide, .. }
        | Command::MoveObjects { slide, .. }
        | Command::AlignObjects { slide, .. }
        | Command::DistributeObjects { slide, .. }
        | Command::GroupObjects { slide, .. }
        | Command::UngroupObjects { slide, .. }
        | Command::SetSlideBackground { slide, .. }
        | Command::SetSlideLayout { slide, .. }
        | Command::ReapplySlideLayout { slide, .. }
        | Command::SetNotes { slide, .. }
        | Command::SetTransition { slide, .. }
        | Command::SetBuilds { slide, .. }
        | Command::SetSlideSkipped { slide, .. }
        | Command::SetSlideIndent { slide, .. }
        | Command::SetSlideCollapsed { slide, .. }
        | Command::DemoteItem { slide, .. }
        | Command::PromoteItem { slide, .. }
        | Command::SetComments { slide, .. }
        | Command::SetGuides { slide, .. }
        | Command::SetSlidePlaceholder { slide, .. }
        | Command::PasteStyle { slide, .. }
        | Command::PasteAnimation { slide, .. }
        | Command::ReplaceImage { slide, .. } => Some(slide),
        _ => None,
    }
}

/// Обрезка картинки: доли 0..1 от каждого края или "none".
fn parse_crop(v: Option<&Value>) -> AResult<Option<Crop>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s == "none" => Ok(None),
        Some(v) => {
            let f = Fields::of(v, "crop")?;
            f.allow(&["left", "top", "right", "bottom"])?;
            // Отрицательная доля — пустое поле: картинка по этой оси меньше маски (ползунок Keynote до «вписана»).
            let side = |k: &str| -> AResult<f64> { Ok(f.num_in(k, -0.99, 0.99)?.unwrap_or(0.0)) };
            let c = Crop { left: side("left")?, top: side("top")?, right: side("right")?, bottom: side("bottom")? };
            if c.left + c.right >= 1.0 || c.top + c.bottom >= 1.0 {
                return Err(AgentError::new("crop cuts the whole image: left+right and top+bottom must stay below 1 (fractions of the image)"));
            }
            if c.left + c.right <= -1.0 || c.top + c.bottom <= -1.0 {
                return Err(AgentError::new("crop margins too wide: left+right and top+bottom must stay above -1 (negative = empty margin)"));
            }
            Ok(Some(c))
        }
    }
}

/// Строки, столбцы, их размеры и шапка таблицы — как в окне.
fn edit_table_structure(t: &mut TableObject, f: &Fields, values: impl Fn(&TableObject) -> TableValues) -> AResult<Vec<RefShift>> {
    let mut shifts = Vec::new();
    if let Some(i) = f.uint("deleteRow")? {
        let i = i as usize;
        if i >= t.rows.len() || t.rows.len() == 1 {
            return Err(AgentError::new(format!("deleteRow: row is 0-based and a table keeps at least one row; it has {}", t.rows.len())));
        }
        t.delete_row(i);
        shifts.push(RefShift::DeleteRow { at: i });
    }
    if let Some(i) = f.uint("deleteColumn")? {
        let i = i as usize;
        if i >= t.columns.len() || t.columns.len() == 1 {
            return Err(AgentError::new(format!("deleteColumn: col is 0-based and a table keeps at least one column; it has {}", t.columns.len())));
        }
        t.delete_column(i);
        shifts.push(RefShift::DeleteColumn { at: i });
    }
    if let Some(i) = f.uint("insertRow")? {
        let i = i as usize;
        if i > t.rows.len() {
            return Err(AgentError::new(format!("insertRow: index 0..{} (the new row goes before it; {} appends)", t.rows.len(), t.rows.len())));
        }
        t.insert_row(i);
        shifts.push(RefShift::InsertRow { at: i });
    }
    if let Some(i) = f.uint("insertColumn")? {
        let i = i as usize;
        if i > t.columns.len() {
            return Err(AgentError::new(format!("insertColumn: index 0..{} (the new column goes before it; {} appends)", t.columns.len(), t.columns.len())));
        }
        t.insert_column(i);
        shifts.push(RefShift::InsertColumn { at: i });
    }
    if let Some(c) = f.array("columns")? {
        if c.len() != t.columns.len() {
            return Err(AgentError::new(format!("columns has {} widths, the table has {} columns", c.len(), t.columns.len())));
        }
        t.columns = c.iter().map(|v| v.as_f64().filter(|n| *n > 0.0)).collect::<Option<Vec<_>>>().ok_or_else(|| AgentError::new("columns must be positive widths"))?;
    }
    if let Some(h) = f.array("rowHeights")? {
        if h.len() != t.rows.len() {
            return Err(AgentError::new(format!("rowHeights has {} heights, the table has {} rows", h.len(), t.rows.len())));
        }
        for (row, v) in t.rows.iter_mut().zip(h) {
            row.height = v.as_f64().filter(|n| *n > 0.0).ok_or_else(|| AgentError::new("rowHeights must be positive heights"))?;
        }
    }
    // «Выровнять высоту строк / ширину столбцов»: true — все, [first, last] — эти (0-based, включительно).
    for key in ["distributeRows", "distributeColumns"] {
        let Some((first, last)) = table_range(t, f, key)? else { continue };
        let n = (last - first + 1) as f64;
        if key == "distributeRows" {
            let each = t.rows[first..=last].iter().map(|r| r.height).sum::<f64>() / n;
            t.rows[first..=last].iter_mut().for_each(|r| r.height = each);
        } else {
            let each = t.columns[first..=last].iter().sum::<f64>() / n;
            t.columns[first..=last].iter_mut().for_each(|c| *c = each);
        }
    }
    if let Some(v) = f.get("header") {
        // Как у Keynote (замер 02.12) и в окне: до 5 и хотя бы одна строка остаётся телом.
        // Итоги из той же правки ставятся позже — предел по ним.
        let footer = table::requested_rows(f, "footer").unwrap_or(t.footer_rows);
        let max = mk_model::max_edge_rows(t.rows.len(), footer) as usize;
        t.header_rows = match v {
            Value::Bool(b) => (*b as usize).min(max) as u32,
            v => v.as_u64().filter(|n| *n as usize <= max).ok_or_else(|| AgentError::new(format!("header must be true/false or a row count 0..{max}")))? as u32,
        };
    }
    // «Сортировать по возрастанию / убыванию»: строки тела по столбцу.
    if let Some(v) = f.get("sortRows") {
        if t.columns.is_empty() {
            return Err(AgentError::new("sortRows: the table has no columns"));
        }
        let usage = || AgentError::new(format!("sortRows must be {{column: 0..{}, descending?: bool}}", t.columns.len() - 1));
        let column = v.get("column").and_then(Value::as_u64).filter(|c| (*c as usize) < t.columns.len()).ok_or_else(usage)? as usize;
        let descending = match v.get("descending") {
            None => false,
            Some(d) => d.as_bool().ok_or_else(usage)?,
        };
        let v = values(t);
        let Some(moved) = t.sort_rows_moving(column, descending, &v) else {
            return Err(AgentError::new("sortRows: body rows contain cells merged vertically — unmerge them first (as Keynote does)"));
        };
        shifts.push(RefShift::Rows { moved });
    }
    // Перенос строк и столбцов (протяжка номера строки или буквы столбца в Keynote).
    for key in ["moveRows", "moveColumns"] {
        let Some(v) = f.get(key) else { continue };
        let usage = || AgentError::new(format!("{key} must be {{from, count?: 1, to}} (0-based; to = the row/column it goes before, numbered before the move; within header, body or footer; not cutting merged cells)"));
        let num = |name: &str| v.get(name).and_then(Value::as_u64).map(|n| n as usize);
        let (from, count, to) = (num("from").ok_or_else(usage)?, v.get("count").map_or(Some(1), |_| num("count")).ok_or_else(usage)?, num("to").ok_or_else(usage)?);
        let done = if key == "moveRows" { t.move_rows(from, count, to) } else { t.move_columns(from, count, to) };
        if done.is_none() {
            return Err(usage());
        }
        shifts.push(if key == "moveRows" { RefShift::MoveRows { from, count, to } } else { RefShift::MoveColumns { from, count, to } });
    }
    Ok(shifts)
}

/// Строки или столбцы из поля `key` (по слову в имени): true — все, [first, last] — эти
/// (0-based, включительно), false или нет поля — ничего.
fn table_range(t: &TableObject, f: &Fields, key: &str) -> AResult<Option<(usize, usize)>> {
    let Some(v) = f.get(key) else { return Ok(None) };
    let rows = key.ends_with("Rows");
    let count = if rows { t.rows.len() } else { t.columns.len() };
    if count == 0 {
        return Err(AgentError::new(format!("{key}: the table has no {}", if rows { "rows" } else { "columns" })));
    }
    let bad = || AgentError::new(format!("{key} must be true or [first, last] (0-based, 0..{})", count - 1));
    match v {
        Value::Bool(true) => Ok(Some((0, count - 1))),
        Value::Bool(false) => Ok(None),
        Value::Array(a) => match (a.first().and_then(Value::as_u64), a.get(1).and_then(Value::as_u64), a.len()) {
            (Some(x), Some(y), 2) if x <= y && (y as usize) < count => Ok(Some((x as usize, y as usize))),
            _ => Err(bad()),
        },
        _ => Err(bad()),
    }
}

/// `lightTableScale`: проценты 50..200, null — исходные 100.
fn light_table_scale(f: &Fields) -> AResult<Option<f64>> {
    match f.get("lightTableScale") {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(v) => match v.as_f64().map(|p| p / 100.0) {
            Some(s) if (LIGHT_TABLE_SCALE_MIN..=LIGHT_TABLE_SCALE_MAX).contains(&s) => Ok(Some(s)),
            _ => Err(AgentError::new("lightTableScale must be 50..200 (percent) or null")),
        },
    }
}

/// Масштаб холста от агента: проценты Keynote (100 — точка слайда на точку экрана) или "fit"/null — «По размеру окна».
fn canvas_zoom(f: &Fields) -> AResult<Option<f64>> {
    const BAD: &str = "zoom must be 25..400 (percent) or \"fit\"";
    match f.get("zoom") {
        None => Ok(None),
        Some(serde_json::Value::String(s)) if s == "fit" => Ok(None),
        Some(v) => match v.as_f64() {
            Some(p) if (25.0..=400.0).contains(&p) => Ok(Some(p / 100.0)),
            _ => Err(AgentError::new(BAD)),
        },
    }
}

/// `connectOffset: [начало, конец]` — «Сдвиг» Keynote: на сколько пунктов концы соединительной
/// линии отступают от объектов.
fn set_connect_offset(f: &Fields, shape: &mut ShapeObject) -> AResult<()> {
    let Some(v) = f.get("connectOffset") else { return Ok(()) };
    let bad = || AgentError::new("'connectOffset' is [start, end] in pt (0 or more), for a connection line");
    let [a, b] = v.as_array().map(|a| a.as_slice()).unwrap_or(&[]) else { return Err(bad()) };
    let (a, b) = (a.as_f64().ok_or_else(bad)?, b.as_f64().ok_or_else(bad)?);
    if a < 0.0 || b < 0.0 {
        return Err(bad());
    }
    match (&mut shape.connection, &mut shape.geometry) {
        (Some(c), _) => (c.start_offset, c.end_offset) = (a, b),
        // Свободная соединительная хранит сдвиг сама (Keynote, k25).
        (None, ShapeGeometry::Line { connector: true, offsets, .. }) => *offsets = [a, b],
        _ => return Err(bad()),
    }
    Ok(())
}

/// Самая узкая ширина области текста без переносов строк, но не шире `max` (дальше — перенос у края слайда).
fn text_natural_width(text: &TextContent, max: f64, measure: &impl Fn(&TextContent, f64) -> f64) -> f64 {
    let free = measure(text, 100000.0);
    if measure(text, max) > free + 0.5 {
        return max;
    }
    // Поиск по целым пунктам: шагов не больше, чем бит в ширине (у слайда 1920 — 11).
    let (mut lo, mut hi) = (0.0f64, max.floor().max(1.0));
    if measure(text, hi) > free + 0.5 {
        return max;
    }
    for _ in 0..TEXT_WIDTH_STEPS {
        if hi - lo <= 1.0 {
            break;
        }
        let mid = ((lo + hi) / 2.0).floor();
        if measure(text, mid) > free + 0.5 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hi
}

/// Предел шагов поиска ширины по тексту: хватает на ширину до 65 536 пт с точностью до пункта.
const TEXT_WIDTH_STEPS: usize = 16;

/// Рамка текстового блока по его тексту, как у Keynote (и как `fitTextToContent` редактора):
/// «ширина по тексту» — облегает строки, край по выключке на месте, не дальше края слайда;
/// «растёт по тексту» — высота по замеру, край по вертикальной выключке на месте.
pub(crate) fn fit_text_frame(mut frame: Frame, text: &TextContent, slide_width: f64, measure: impl Fn(&TextContent, f64) -> f64) -> Frame {
    // Пустой блок меряется по подсказке «Текст», как он виден на холсте.
    let shown = text.with_text_box_prompt();
    let text = shown.as_ref().unwrap_or(text);
    if text.auto_width == Some(true) {
        let pad_x = text.insets.left + text.insets.right;
        let align = text.body.paragraphs.first().and_then(|p| p.style.align).or(text.paragraph_style.align);
        let (anchor, room) = match align {
            Some(TextAlign::Center) => {
                let a = frame.x + frame.width / 2.0;
                (a, 2.0 * a.min(slide_width - a))
            }
            Some(TextAlign::Right) => (frame.x + frame.width, frame.x + frame.width),
            _ => (frame.x, slide_width - frame.x),
        };
        let width = (text_natural_width(text, (room - pad_x).max(1.0), &measure) + pad_x).min(room).max(1.0);
        frame.x = match align {
            Some(TextAlign::Center) => anchor - width / 2.0,
            Some(TextAlign::Right) => anchor - width,
            _ => anchor,
        };
        frame.width = width;
    }
    if text.autofit == AutoFit::GrowHeight {
        let inner = (frame.width - text.insets.left - text.insets.right).max(1.0);
        let height = (measure(text, inner) + text.insets.top + text.insets.bottom).max(20.0);
        // Блок «посередине» растёт от центра, «снизу» — вверх, как у Keynote.
        frame.y += match text.vertical_align {
            VerticalAlign::Middle => (frame.height - height) / 2.0,
            VerticalAlign::Bottom => frame.height - height,
            _ => 0.0,
        };
        frame.height = height;
    }
    frame
}

#[cfg(test)]
mod text_width_tests {
    use super::*;

    #[test]
    fn fractional_room_ends_in_few_measures() {
        let text = TextContent { auto_width: Some(true), ..TextContent::default() };
        let calls = std::cell::Cell::new(0);
        // Строка 99,5 пт, места 100,5 — у края слайда с дробным x.
        let measure = |_: &TextContent, w: f64| {
            calls.set(calls.get() + 1);
            assert!(calls.get() < 40, "поиск ширины не кончается");
            if w >= 99.5 { 50.0 } else { 100.0 }
        };
        let pad = text.insets.left + text.insets.right;
        let f = fit_text_frame(Frame::new(1819.5 - pad, 0.0, 300.0, 50.0), &text, 1920.0, measure);
        assert!(f.x + f.width <= 1920.0 + 1e-9, "{f:?}");
        assert!(calls.get() < 25, "замеров {}", calls.get());
    }
}
