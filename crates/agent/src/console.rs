//! Пульт: все инструменты над одним `Workspace`. Используется и внутри
//! приложения (через сокет), и без окна — в режиме файлов.
use std::sync::Arc;

use mk_core::{history_title, DocId, Origin, Workspace, REDO, UNDO};
use mk_render::FontLibrary;

use crate::backend::Backend;
use crate::edit::{run_edit, theme_ids_with};

/// Раздел окна «Фигура» с личной библиотекой, как у Keynote.
const MY_SHAPES: &str = "Мои фигуры";
use crate::output::{AResult, AgentError, ToolCall, ToolOutput};
use crate::values::Fields;
use crate::movie_frames::MovieFramesHost;
use crate::play::Player;
use crate::preferences::PreferencesHost;
use crate::recent::RecentHost;
use crate::toolbar::ToolbarHost;
use crate::{export, find, outline, play, preferences, recent, shape_library, snapshot, specs, toolbar};

pub struct Console {
    workspace: Arc<Workspace>,
    fonts: Arc<FontLibrary>,
    player: Option<Arc<dyn Player>>,
    toolbar: Option<Arc<dyn ToolbarHost>>,
    recent: Option<Arc<dyn RecentHost>>,
    preferences: Option<Arc<dyn PreferencesHost>>,
    movie_frames: Option<Arc<dyn MovieFramesHost>>,
}

impl Console {
    pub fn new(workspace: Arc<Workspace>, fonts: Arc<FontLibrary>) -> Self {
        Self { workspace, fonts, player: None, toolbar: None, recent: None, preferences: None, movie_frames: None }
    }

    /// Окна показа приложения: без них инструмент `play` недоступен (режим файлов).
    pub fn with_player(mut self, player: Arc<dyn Player>) -> Self {
        self.player = Some(player);
        self
    }

    /// Настройки панели инструментов приложения: без них инструмент `toolbar` недоступен.
    pub fn with_toolbar(mut self, toolbar: Arc<dyn ToolbarHost>) -> Self {
        self.toolbar = Some(toolbar);
        self
    }

    /// «Файл › Открыть недавние» приложения: без него инструмент `recent` недоступен.
    pub fn with_recent(mut self, recent: Arc<dyn RecentHost>) -> Self {
        self.recent = Some(recent);
        self
    }

    /// «Настройки › Слайд‑шоу» приложения: без них инструмент `preferences` недоступен.
    pub fn with_preferences(mut self, preferences: Arc<dyn PreferencesHost>) -> Self {
        self.preferences = Some(preferences);
        self
    }

    /// Съёмка показа программы: без неё фильм со сборками и действиями и картинки по стадиям не экспортируются.
    pub fn with_movie_frames(mut self, movie_frames: Arc<dyn MovieFramesHost>) -> Self {
        self.movie_frames = Some(movie_frames);
        self
    }

    pub fn workspace(&self) -> &Arc<Workspace> {
        &self.workspace
    }

    pub fn fonts(&self) -> &Arc<FontLibrary> {
        &self.fonts
    }

    pub fn call(&self, call: &ToolCall) -> ToolOutput {
        match self.dispatch(call) {
            Ok(out) => out,
            Err(e) => ToolOutput::error(e),
        }
    }

    fn dispatch(&self, call: &ToolCall) -> AResult<ToolOutput> {
        let ws = &*self.workspace;
        let args = &call.args;
        match call.tool.as_str() {
            "list_documents" => Ok(ToolOutput::text_only(self.list_documents())),
            "open_document" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["path", "password"])?;
                let path = call.resolve(f.req_str("path")?);
                let key = mk_core::path_key(&path);
                if let Some(d) = ws.documents().into_iter().find(|d| same_file(d.path.as_deref(), &key)) {
                    return Ok(ToolOutput::text_only(format!("already open: {}", doc_line(&d))));
                }
                // Имя на диске может быть в другой форме букв (ext4, флешка) — ищем его.
                let path = mk_core::canonical_path(&path);
                if !path.exists() {
                    return Err(AgentError::new(format!("no file {}", path.display())));
                }
                // .pptx и .key — как «Файл › Открыть…»: импорт новой презентацией с отчётом потерь.
                if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pptx") || e.eq_ignore_ascii_case("key")) {
                    let is_key = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("key"));
                    let password = if is_key {
                        f.str("password")?
                    } else {
                        f.allow(&["path"])?;
                        None
                    };
                    let (doc, report) = export::import(ws, &path, password)?;
                    let mut text = format!("imported {}", doc_line(&ws.summary(&doc)?));
                    if !report.is_empty() {
                        text.push_str(&format!("\nnot carried over:\n{}", report.join("\n")));
                    }
                    return Ok(ToolOutput::text_only(text));
                }
                let doc = ws.open_file_with_password(&path, f.str("password")?, Origin::Agent).map_err(password_error)?;
                Ok(ToolOutput::text_only(format!("opened {}", doc_line(&ws.summary(&doc)?))))
            }
            "set_password" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "password", "oldPassword", "hint"])?;
                let doc = self.doc(&f, call)?;
                let new = f.str("password")?.filter(|p| !p.is_empty());
                let hint = f.str("hint")?.map(str::to_string);
                ws.set_password(&doc, f.str("oldPassword")?, new.map(|p| (p, hint)), Origin::Agent).map_err(|e| match e.code() {
                    "wrongPassword" => AgentError::new("the presentation already has a password: pass the current one as oldPassword"),
                    _ => e.into(),
                })?;
                let what = if new.is_some() { "password set" } else { "password removed" };
                Ok(ToolOutput::text_only(format!("{what}; takes effect on save_document")))
            }
            "set_file_type" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "type"])?;
                let doc = self.doc(&f, call)?;
                let kind = match f.str("type")? {
                    Some("package") => mk_core::FileKind::Package,
                    Some("singleFile") => mk_core::FileKind::SingleFile,
                    _ => return Err(AgentError::new("type must be \"singleFile\" or \"package\"")),
                };
                ws.set_file_kind(&doc, kind, Origin::Agent)?;
                let what = if kind == mk_core::FileKind::Package { "package (a folder Finder shows as one file)" } else { "single file" };
                Ok(ToolOutput::text_only(format!("file type: {what}; takes effect on save_document")))
            }
            "optimize_movies" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "objects"])?;
                let doc = self.doc(&f, call)?;
                let mut ids = Vec::new();
                if let Some(arr) = f.array("objects")? {
                    for v in arr {
                        let s = v.as_str().ok_or_else(|| AgentError::new("objects must be an array of object IDs"))?;
                        ids.push(mk_model::ObjectId(s.to_string()));
                    }
                }
                let res = ws.optimize_movies(&doc, &ids, Origin::Agent)?;
                if res.optimized == 0 && res.already_optimal == 0 && res.failed == 0 {
                    return Ok(ToolOutput::text_only("no movies found to optimize"));
                }
                if res.optimized == 0 && res.failed == 0 {
                    return Ok(ToolOutput::text_only(format!(
                        "already optimized for iPhone and iPad ({} movie{})",
                        res.already_optimal,
                        if res.already_optimal == 1 { "" } else { "s" }
                    )));
                }
                let mut msg = format!("optimized {} movie{}", res.optimized, if res.optimized == 1 { "" } else { "s" });
                if res.already_optimal > 0 {
                    msg.push_str(&format!(", {} already optimal", res.already_optimal));
                }
                if res.failed > 0 {
                    msg.push_str(&format!(", {} failed", res.failed));
                }
                Ok(ToolOutput::text_only(msg))
            }
            "reduce_file_size" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "copyPath", "estimateOnly", "shrinkImages", "trimMedia", "movieFormat", "movieQuality"])?;
                let doc = self.doc(&f, call)?;
                let movie_format = match f.str("movieFormat")?.unwrap_or("h264") {
                    "h264" => mk_core::MovieReduceFormat::H264,
                    "hevc" => mk_core::MovieReduceFormat::Hevc,
                    "original" => mk_core::MovieReduceFormat::Original,
                    other => return Err(AgentError::new(format!("movieFormat must be h264, hevc or original, got '{other}'"))),
                };
                let movie_quality = match f.str("movieQuality")?.unwrap_or("1080p") {
                    "720p" => mk_core::MovieReduceQuality::P720,
                    "1080p" => mk_core::MovieReduceQuality::P1080,
                    "2160p" | "4k" | "4K" => mk_core::MovieReduceQuality::P2160,
                    other => return Err(AgentError::new(format!("movieQuality must be 720p, 1080p or 2160p, got '{other}'"))),
                };
                let options = mk_core::ReduceFileSizeOptions {
                    shrink_images: f.bool("shrinkImages")?.unwrap_or(true),
                    trim_media: f.bool("trimMedia")?.unwrap_or(true),
                    movie_format,
                    movie_quality,
                };
                let estimate = ws.file_size_estimate_with(&doc, options)?;
                let sizes = format!("file {} → {}", file_size(estimate.current), file_size(estimate.reduced));
                let describe_counts = |images: u32, movies: u32, audio: u32, estimate: bool| -> String {
                    let mut parts = Vec::new();
                    if images > 0 {
                        parts.push(if estimate { format!("{images} large images") } else { format!("{images} images") });
                    }
                    if movies > 0 {
                        parts.push(format!("{movies} movies"));
                    }
                    if audio > 0 {
                        parts.push(format!("{audio} audio"));
                    }
                    if parts.is_empty() { "0 items".to_string() } else { parts.join(", ") }
                };
                let describe_failures = |failed_movies: u32, failed_audio: u32| -> Option<String> {
                    let mut parts = Vec::new();
                    if failed_movies > 0 {
                        parts.push(if failed_movies == 1 {
                            "1 movie failed to reduce".to_string()
                        } else {
                            format!("{failed_movies} movies failed to reduce")
                        });
                    }
                    if failed_audio > 0 {
                        parts.push(format!("{failed_audio} audio failed to reduce"));
                    }
                    if parts.is_empty() { None } else { Some(parts.join(", ")) }
                };
                if estimate.images == 0 && estimate.movies == 0 && estimate.audio == 0 {
                    return Ok(ToolOutput::text_only(format!(
                        "nothing to reduce: no image, movie or audio can shrink with these options ({})",
                        file_size(estimate.current)
                    )));
                }
                if f.bool("estimateOnly")?.unwrap_or(false) {
                    let what = describe_counts(estimate.images, estimate.movies, estimate.audio, true);
                    return Ok(ToolOutput::text_only(format!("{what} can shrink; {sizes}")));
                }
                if let Some(copy) = f.str("copyPath")? {
                    let path = call.resolve(copy);
                    let counts = ws.write_reduced_copy_with(&doc, &path, options)?;
                    let what = describe_counts(counts.images, counts.movies, counts.audio, false);
                    let warn = describe_failures(counts.failed_movies, counts.failed_audio)
                        .map(|w| format!("; warning: {w}"))
                        .unwrap_or_default();
                    return Ok(ToolOutput::text_only(format!(
                        "wrote reduced copy {} ({what} smaller); {sizes}; this presentation is unchanged{warn}",
                        path.display()
                    )));
                }
                let counts = ws.reduce_file_size_with(&doc, options, Origin::Agent)?;
                let warn = describe_failures(counts.failed_movies, counts.failed_audio)
                    .map(|w| format!("; warning: {w}"))
                    .unwrap_or_default();
                if counts.total() == 0 && counts.has_failures() {
                    let failure = describe_failures(counts.failed_movies, counts.failed_audio).unwrap_or_default();
                    return Ok(ToolOutput::text_only(format!(
                        "{failure}; presentation is unchanged ({})",
                        file_size(estimate.current)
                    )));
                }
                let what = describe_counts(counts.images, counts.movies, counts.audio, false);
                Ok(ToolOutput::text_only(format!("{what} reduced (one undo step); {sizes} after save_document{warn}")))
            }
            "save_theme" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "name", "path"])?;
                let doc = self.doc(&f, call)?;
                if let Some(path) = f.str("path")? {
                    let written = ws.write_theme_file(&doc, &call.resolve(path))?;
                    return Ok(ToolOutput::text_only(format!("wrote theme file {}", written.display())));
                }
                let theme = ws.add_user_theme(&doc, f.str("name")?)?;
                Ok(ToolOutput::text_only(format!("added theme '{}' to the theme chooser: use theme \"{}\" in new_document or edit setTheme", theme.name, theme.id)))
            }
            "new_document" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["title", "theme", "path", "overwrite", "size", "language", "region"])?;
                let path = f.str("path")?.map(|p| call.resolve(p));
                if let Some(p) = &path {
                    refuse_overwrite(p, None, f.bool("overwrite")?)?;
                }
                // Как «Выбрать тему» › «Создать»: тема, размер и язык — части нового документа.
                let size = match f.str("size")? {
                    None | Some("wide") => mk_model::Size::new(1920.0, 1080.0),
                    Some("standard") => mk_model::Size::new(1024.0, 768.0),
                    Some(other) => return Err(AgentError::new(format!("size '{other}': use wide or standard"))),
                };
                let language = f.str("language")?.map(str::trim).map(str::to_string);
                let region = f.str("region")?.map(str::trim).map(str::to_uppercase);
                if language.as_deref() == Some("") || region.as_deref() == Some("") {
                    return Err(AgentError::new("language and region can't be empty: leave them out for the computer's language and region"));
                }
                if region.is_some() && language.is_none() {
                    return Err(AgentError::new("region needs language: the computer's language uses the computer's region"));
                }
                let theme = f.str("theme")?.map_or_else(|| mk_themes::default_theme().id.0, str::to_string);
                let locale = mk_model::DocumentLocale { language, region };
                let doc = ws
                    .create_chosen_document(&theme, Some(size), locale, Origin::Agent)
                    .map_err(|_| AgentError::new(format!("unknown theme '{theme}': {}", theme_ids_with(&ws))))?;
                if let Some(title) = f.str("title")? {
                    // Название документа и заголовок титульного слайда — одним шагом отмены.
                    let has_title = ws.read(&doc, |s| s.presentation().slides.first().is_some_and(|sl| sl.objects.iter().any(|o| o.placeholder == Some(mk_model::PlaceholderKind::Title))))?;
                    let mut ops = vec![serde_json::json!({ "op": "setTitle", "title": title })];
                    if has_title {
                        ops.push(serde_json::json!({ "op": "setSlide", "slide": 1, "title": title }));
                    }
                    run_edit(ws, &self.fonts, &doc, &ToolCall::new("edit", serde_json::json!({ "ops": ops })))?;
                }
                if let Some(p) = path {
                    if let Err(e) = ws.save(&doc, Some(p), Origin::Agent) {
                        let _ = ws.close(&doc);
                        return Err(e.into());
                    }
                }
                Ok(ToolOutput::text_only(format!("created {}", doc_line(&ws.summary(&doc)?))))
            }
            "save_document" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "path", "overwrite"])?;
                let doc = self.doc(&f, call)?;
                let path = f.str("path")?.map(|p| call.resolve(p));
                if let Some(p) = &path {
                    refuse_overwrite(p, ws.summary(&doc)?.path.as_deref(), f.bool("overwrite")?)?;
                }
                let saved = ws.save(&doc, path, Origin::Agent)?;
                if ws.summary(&doc)?.draft {
                    return Ok(ToolOutput::text_only(format!("saved {} — still an unnamed draft: closing it will ask the user to keep or delete it; pass path to give it a name and a place", saved.display())));
                }
                Ok(ToolOutput::text_only(format!("saved {}", saved.display())))
            }
            "duplicate_document" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc"])?;
                let doc = self.doc(&f, call)?;
                let copy = ws.duplicate(&doc, Origin::Agent)?;
                Ok(ToolOutput::text_only(format!("duplicated {}", doc_line(&ws.summary(&copy)?))))
            }
            "list_versions" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc"])?;
                let doc = self.doc(&f, call)?;
                let versions = ws.versions(&doc)?;
                if versions.is_empty() {
                    let hint = if ws.summary(&doc)?.draft || ws.summary(&doc)?.path.is_none() { "it has no file yet: save it with save_document path first" } else { "versions appear after saving changes" };
                    return Err(AgentError::new(format!("{doc} has no versions: {hint}")));
                }
                let lines: Vec<String> = versions.iter().map(|v| format!("{} {}", v.id, local_time(v.saved_at))).collect();
                Ok(ToolOutput::text_only(lines.join("\n")))
            }
            "restore_version" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "version"])?;
                let doc = self.doc(&f, call)?;
                let version = f.req_str("version")?;
                ws.restore_version(&doc, version, Origin::Agent).map_err(|e| match e.code() {
                    "invalid" => AgentError::new(format!("no version '{version}': call list_versions for the ids")),
                    _ => e.into(),
                })?;
                Ok(ToolOutput::text_only(format!("restored version {version} into {}", doc_line(&ws.summary(&doc)?))))
            }
            "move_document" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "name", "folder"])?;
                let doc = self.doc(&f, call)?;
                let moved = match (f.str("name")?, f.str("folder")?) {
                    (None, None) => return Err(AgentError::new("pass name (new file name) and/or folder (where to move the file)")),
                    (Some(name), None) => ws.rename_file(&doc, name, Origin::Agent),
                    (name, Some(folder)) => {
                        let current = ws.summary(&doc)?.path.ok_or(mk_core::CoreError::NoPath)?;
                        let name = name.map(str::to_string).unwrap_or_else(|| std::path::Path::new(&current).file_name().unwrap_or_default().to_string_lossy().into_owned());
                        ws.move_file(&doc, &call.resolve(folder).join(name), Origin::Agent)
                    }
                }
                .map_err(|e| match e.code() {
                    "noPath" => AgentError::new(format!("{doc} has no file yet: call save_document with path instead")),
                    _ => e.into(),
                })?;
                Ok(ToolOutput::text_only(format!("moved to {}", moved.display())))
            }
            "close_document" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "discard"])?;
                let doc = self.doc(&f, call)?;
                let summary = ws.summary(&doc)?;
                if summary.asks_on_close() && f.bool("discard")? != Some(true) {
                    if summary.draft {
                        return Err(AgentError::new(format!("{doc} is a new unnamed presentation: closing deletes it with all its slides. Call save_document with path to keep it, or pass discard:true to delete it")));
                    }
                    return Err(AgentError::new(format!("{doc} has unsaved changes: call save_document first, or pass discard:true to drop them")));
                }
                ws.close(&doc)?;
                Ok(ToolOutput::text_only(format!("closed {doc}")))
            }
            "read" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "slides", "detail"])?;
                let doc = self.doc(&f, call)?;
                outline::read(ws, &self.fonts, &doc, &f).map(ToolOutput::text_only)
            }
            "find" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "query", "regex", "flags", "slides", "where", "limit"])?;
                let doc = self.doc(&f, call)?;
                find::find(ws, &doc, &f).map(ToolOutput::text_only)
            }
            "edit" => {
                let f = Fields::of(args, "arguments")?;
                let doc = self.doc(&f, call)?;
                let out = run_edit(ws, &self.fonts, &doc, call)?;
                let mut text = format!("ok rev {}, {} slides", out.revision, out.slide_count);
                if !out.created.is_empty() {
                    text.push_str(&format!("; created {}", out.created.join(" ")));
                }
                for note in &out.notes {
                    text.push_str(&format!("; note: {note}"));
                }
                for w in &out.warnings {
                    text.push_str(&format!("\ncheck: {w}"));
                }
                if !out.warnings.is_empty() {
                    text.push_str("\n(checks only warn, nothing was changed: fix it, or keep it if intended)");
                }
                Ok(ToolOutput::text_only(text))
            }
            "undo" | "redo" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "steps"])?;
                let doc = self.doc(&f, call)?;
                let steps = f.uint("steps")?.unwrap_or(1).max(1);
                let mut done = 0;
                for _ in 0..steps {
                    let r = if call.tool == "undo" { ws.undo(&doc, Origin::Agent)? } else { ws.redo(&doc, Origin::Agent)? };
                    if r.is_none() {
                        break;
                    }
                    done += 1;
                }
                let s = ws.summary(&doc)?;
                if done == 0 {
                    return Err(AgentError::new(format!("nothing to {}", call.tool)));
                }
                let next = if s.history.can_undo { format!("; next: {}", s.history.undo_title) } else { String::new() };
                Ok(ToolOutput::text_only(format!("{} {done} step(s); rev {}, {} slides{next}", call.tool, s.revision, s.slide_count)))
            }
            "history" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "limit"])?;
                let doc = self.doc(&f, call)?;
                let limit = f.uint("limit")?.unwrap_or(20).max(1) as usize;
                let steps = ws.read(&doc, |s| s.history_steps())?;
                Ok(ToolOutput::text_only(format!("{}\n{}", history_list("undo", UNDO, &steps.undo, limit), history_list("redo", REDO, &steps.redo, limit))))
            }
            "snapshot" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["doc", "slide", "slides", "from", "to", "width", "path", "prompts", "contactSheet", "columns"])?;
                let doc = self.doc(&f, call)?;
                snapshot::snapshot(ws, &self.fonts, &doc, &f, call)
            }
            "import" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["path", "password", "saveAs", "overwrite"])?;
                let save_as = f.str("saveAs")?.map(|p| call.resolve(p));
                if let Some(p) = &save_as {
                    refuse_overwrite(p, None, f.bool("overwrite")?)?;
                }
                let (doc, report) = export::import(ws, &call.resolve(f.req_str("path")?), f.str("password")?)?;
                if let Some(p) = save_as {
                    if let Err(e) = ws.save(&doc, Some(p), Origin::Agent) {
                        let _ = ws.close(&doc);
                        return Err(e.into());
                    }
                }
                let mut text = format!("imported {}", doc_line(&ws.summary(&doc)?));
                if !report.is_empty() {
                    text.push_str(&format!("\nnot carried over:\n{}", report.join("\n")));
                }
                Ok(ToolOutput::text_only(text))
            }
            "fonts" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["family", "doc"])?;
                if f.has("doc") {
                    let doc = self.doc(&f, call)?;
                    let used = ws.read(&doc, |s| mk_core::used_fonts(s.presentation()))?;
                    return Ok(ToolOutput::text_only(used.iter().map(|u| format!("{} weight {}{}", u.family, u.weight, if u.italic { " italic" } else { "" })).collect::<Vec<_>>().join("\n")));
                }
                Ok(ToolOutput::text_only(match f.str("family")? {
                    None => self.fonts.families().join(", "),
                    Some(family) => {
                        let faces = self.fonts.faces(family);
                        if faces.is_empty() {
                            return Err(AgentError::new(format!("no font family '{family}'; call fonts without family for the list")));
                        }
                        faces.iter().map(|f| format!("{} weight {}{}", f.name, f.weight, if f.italic { " italic" } else { "" })).collect::<Vec<_>>().join("\n")
                    }
                }))
            }
            "shapes" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["category", "query"])?;
                let line = |s: &shape_library::LibraryShape| {
                    let aspect = s.aspect.map(|[w, h]| format!(" aspect {}:{}", (w * 100.0).round() / 100.0, (h * 100.0).round() / 100.0)).unwrap_or_default();
                    format!("{}{aspect}", s.name)
                };
                let category_name = |id: &str| shape_library::categories().iter().find(|c| c.id == id).map_or_else(|| id.to_string(), |c| c.name.clone());
                // «Мои фигуры» — личная библиотека программы, последний раздел окна, пока в нём что-то есть.
                let mine = self.workspace.user_shapes();
                let my_line = |s: &mk_core::UserShape| format!("{} {}x{}", s.name, s.object.frame.width.round(), s.object.frame.height.round());
                Ok(ToolOutput::text_only(match (f.str("category")?, f.str("query")?) {
                    (Some(_), Some(_)) => return Err(AgentError::new("shapes takes category or query, not both")),
                    (Some(c), None) if c == MY_SHAPES => {
                        if mine.is_empty() {
                            "My Shapes is empty: edit saveMyShape adds a shape".into()
                        } else {
                            mine.iter().map(my_line).collect::<Vec<_>>().join("\n")
                        }
                    }
                    (Some(c), None) => {
                        let c = shape_library::category(c).ok_or_else(|| AgentError::new(format!("no shape category '{c}'; call shapes for the list")))?;
                        shape_library::shapes().iter().filter(|s| s.category == c.id).map(line).collect::<Vec<_>>().join("\n")
                    }
                    (None, Some(q)) => {
                        let needle = shape_library::normalize(q);
                        let found: Vec<String> = shape_library::search(q)
                            .iter()
                            .map(|f| format!("{}: {}", category_name(&f.shape.category), line(f.shape)))
                            .chain(mine.iter().filter(|s| shape_library::normalize(&s.name).contains(&needle)).map(|s| format!("{MY_SHAPES}: {}", my_line(s))))
                            .collect();
                        if found.is_empty() {
                            "no shapes found".into()
                        } else {
                            found.join("\n")
                        }
                    }
                    (None, None) => shape_library::categories()
                        .iter()
                        .map(|c| format!("{} ({})", c.name, shape_library::shapes().iter().filter(|s| s.category == c.id).count()))
                        .chain((!mine.is_empty()).then(|| format!("{MY_SHAPES} ({})", mine.len())))
                        .collect::<Vec<_>>()
                        .join("\n"),
                }))
            }
            "help" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&["topic"])?;
                specs::help(f.str("topic")?).map(ToolOutput::text_only)
            }
            "play" => {
                let f = Fields::of(args, "arguments")?;
                play::play(ws, self.player.as_deref(), &f, || self.doc(&f, call))
            }
            "toolbar" => {
                let f = Fields::of(args, "arguments")?;
                toolbar::toolbar(self.toolbar.as_deref(), &f)
            }
            "recent" => {
                let f = Fields::of(args, "arguments")?;
                recent::recent(self.recent.as_deref(), &f)
            }
            "preferences" => {
                let f = Fields::of(args, "arguments")?;
                preferences::preferences(self.preferences.as_deref(), &f)
            }
            "export" => {
                let f = Fields::of(args, "arguments")?;
                f.allow(&[
                    "doc", "path", "format",
                    "withNotes", "withoutBackground", "withComments", "pageMargins", "slideNumbers", "nameAndDate", "paper", "slides",
                    "playback", "fromSlide", "toSlide", "slideDelay", "buildDelay", "resolution", "width", "height", "fps", "codec", "colorSpace", "transparentBackground", "imageFormat", "eachBuildStage",
                ])?;
                let doc = self.doc(&f, call)?;
                // Фильм размыт по «Настройкам › Слайд‑шоу» программы, как у Keynote; без программы — нет.
                let motion_blur = self.preferences.as_ref().is_some_and(|p| p.slideshow().motion_blur);
                export::export(ws, &self.fonts, &doc, &f, call, motion_blur, self.movie_frames.as_deref())
            }
            other => Err(AgentError::new(format!(
                "unknown tool '{other}'; tools: {}",
                specs::tool_specs().iter().map(|s| s.name).collect::<Vec<_>>().join(", ")
            ))),
        }
    }

    /// Команды ядра, в которые превратится вызов `edit`, без применения.
    /// Для проверки паритета пульта с окном (tests/parity.rs).
    #[doc(hidden)]
    pub fn plan_edit(&self, call: &ToolCall) -> Result<Vec<mk_core::Command>, AgentError> {
        let f = Fields::of(&call.args, "arguments")?;
        let doc = self.doc(&f, call)?;
        Ok(crate::edit::plan_edit(&self.workspace, &self.fonts, &doc, call)?.commands)
    }

    fn list_documents(&self) -> String {
        let docs = self.workspace.documents();
        if docs.is_empty() {
            return "no presentations open; use open_document or new_document".into();
        }
        docs.iter().map(doc_line).collect::<Vec<_>>().join("\n")
    }

    /// Документ из `doc` или единственный открытый.
    /// `doc` — id или путь к файлу открытого документа.
    fn doc(&self, f: &Fields, call: &ToolCall) -> AResult<DocId> {
        let docs = self.workspace.documents();
        if let Some(id) = f.str("doc")? {
            let as_path = mk_core::path_key(&call.resolve(id));
            return docs
                .iter()
                .find(|d| d.id.0 == id || same_file(d.path.as_deref(), &as_path))
                .map(|d| d.id.clone())
                .ok_or_else(|| AgentError::new(format!("presentation '{id}' is not open; open: {}", ids(&docs))));
        }
        match docs.len() {
            1 => Ok(docs[0].id.clone()),
            0 => Err(AgentError::new("no presentation is open: call open_document {path} or new_document")),
            _ => Err(AgentError::new(format!("several presentations are open, pass doc: {}", ids(&docs)))),
        }
    }
}

impl Backend for Console {
    fn call(&mut self, call: ToolCall) -> ToolOutput {
        Console::call(self, &call)
    }
}

impl Backend for Arc<Console> {
    fn call(&mut self, call: ToolCall) -> ToolOutput {
        Console::call(self, &call)
    }
}

fn ids(docs: &[mk_core::DocumentSummary]) -> String {
    docs.iter().map(|d| format!("{} \"{}\"", d.id, d.title)).collect::<Vec<_>>().join(", ")
}

pub(crate) fn doc_line(d: &mk_core::DocumentSummary) -> String {
    let mut s = format!("{} \"{}\" {} slides", d.id, d.title, d.slide_count);
    if d.dirty {
        s.push_str(", unsaved");
    }
    if d.protected {
        s.push_str(", password-protected");
    }
    if d.package {
        s.push_str(", package");
    }
    match &d.path {
        Some(p) => s.push_str(&format!(", file {p}")),
        None => s.push_str(", no file"),
    }
    s
}

/// Понятные агенту ошибки пароля при открытии.
fn password_error(e: mk_core::CoreError) -> AgentError {
    use mk_format::FormatError as F;
    let hint = |h: &Option<String>| h.as_ref().map(|h| format!(" (hint: {h})")).unwrap_or_default();
    match &e {
        mk_core::CoreError::Format(F::PasswordRequired { hint: h }) => AgentError::new(format!("the file is password-protected{}: pass password", hint(h))),
        mk_core::CoreError::Format(F::WrongPassword { hint: h }) => AgentError::new(format!("wrong password{}", hint(h))),
        _ => e.into(),
    }
}

/// Агент не затирает чужой файл молча: только свой путь документа или `overwrite: true`.
fn refuse_overwrite(path: &std::path::Path, own: Option<&str>, overwrite: Option<bool>) -> AResult<()> {
    if overwrite == Some(true) || !path.exists() || same_file(own, &mk_core::path_key(path)) {
        return Ok(());
    }
    Err(AgentError::new(format!("{} already exists; pick another path or pass overwrite:true to replace it", path.display())))
}

/// Путь документа из ядра указывает на файл с ключом `key` (см. [`mk_core::path_key`]).
fn same_file(stored: Option<&str>, key: &std::path::Path) -> bool {
    stored.is_some_and(|p| mk_core::nfc(std::path::Path::new(p)) == key)
}

/// Местное время версии: «2026-11-29 18:07:05».
fn local_time(ms: u64) -> String {
    let secs = (ms / 1000) as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: localtime_r пишет только в переданную структуру.
    if unsafe { libc::localtime_r(&secs, &mut tm) }.is_null() {
        return ms.to_string();
    }
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", tm.tm_year + 1900, tm.tm_mon + 1, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec)
}

/// Размер файла для отчёта агенту: KB до мегабайта, дальше MB с десятыми.
fn file_size(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        format!("{} KB", bytes.div_ceil(1024))
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// Шаги истории как пункты меню «Правка»: «Отменить вставку», сначала самые свежие.
fn history_list(kind: &str, verb: &str, labels: &[String], limit: usize) -> String {
    if labels.is_empty() {
        return format!("{kind}: none");
    }
    let mut out = format!("{kind} {} step(s), newest first:", labels.len());
    for label in labels.iter().take(limit) {
        out.push_str(&format!("\n  {}", history_title(verb, Some(label))));
    }
    if labels.len() > limit {
        out.push_str(&format!("\n  … {} more", labels.len() - limit));
    }
    out
}
