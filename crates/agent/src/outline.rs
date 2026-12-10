//! Инструмент `read`: компактный текстовый обзор презентации.
use mk_core::{DocId, Workspace};
use mk_model::*;
use mk_render::FontLibrary;
use serde_json::Value;

use crate::edit::{kind_name, layout_fields, layout_ids, theme_ids_with};
use crate::output::{AResult, AgentError};
use crate::values::{build_summary, shape_name, transition_summary, Fields};

/// Длина текста объекта в обзоре; полный текст — detail:"text".
const OUTLINE_TEXT_LIMIT: usize = 160;

/// Что нужно строке объекта: предел длины текста, тема и шрифты для раскладки.
#[derive(Clone, Copy)]
struct Cx<'a> {
    limit: Option<usize>,
    /// detail:"style" — стиль основного текста у каждого объекта.
    style: bool,
    theme: &'a Theme,
    fonts: &'a FontLibrary,
    /// Формулы таблиц видят другие таблицы своего слайда.
    presentation: &'a Presentation,
    /// Слайд описываемых объектов: по его макету «*» у заполнителя считается от образца.
    slide: Option<&'a Slide>,
}

pub(crate) fn read(ws: &Workspace, fonts: &FontLibrary, doc: &DocId, f: &Fields) -> AResult<String> {
    let detail = f.str("detail")?.unwrap_or("outline");
    let limit = match detail {
        "outline" | "style" => Some(OUTLINE_TEXT_LIMIT),
        "text" | "full" => None,
        o => return Err(AgentError::new(format!("bad detail '{o}': outline, style, text or full"))),
    };
    let summary = ws.summary(doc)?;
    let p = ws.read(doc, |s| s.presentation().clone())?;
    let n = p.slides.len();
    // `layout:ID` в списке — макет вместо слайда.
    let (layouts, numbers): (Vec<&Layout>, Vec<usize>) = match f.array("slides")? {
        None => (Vec::new(), (1..=n).collect()),
        Some(list) => {
            let mut layouts = Vec::new();
            let mut numbers = Vec::new();
            for v in list {
                match v.as_str().and_then(|s| s.strip_prefix("layout:")) {
                    Some(id) => layouts.push(
                        p.theme.layout(&LayoutId::from(id)).ok_or_else(|| AgentError::new(format!("no layout '{id}': {}", layout_ids(&p.theme))))?,
                    ),
                    None => numbers.push(slide_number(&p, v)?),
                }
            }
            (layouts, numbers)
        }
    };

    if detail == "full" {
        let slides: Vec<Value> = numbers
            .iter()
            .map(|i| {
                let mut v = serde_json::to_value(&*p.slides[i - 1]).unwrap_or(Value::Null);
                v["number"] = Value::from(*i);
                v
            })
            .chain(layouts.iter().map(|l| serde_json::to_value(l).unwrap_or(Value::Null)))
            .collect();
        return Ok(serde_json::to_string(&slides).unwrap_or_default());
    }

    let mut out = format!(
        "{} \"{}\" theme {}{}, {}x{}, {} slides, rev {}{}{}{}\n",
        doc,
        p.title,
        p.theme.id,
        // Своё имя темы (у чужого PPTX — «Пользовательская тема», как у Keynote) — в кавычках после id.
        if mk_themes::theme_by_id(p.theme.id.as_str()).is_some_and(|t| t.name == p.theme.name) { String::new() } else { format!(" \"{}\"", header_theme_name(&p.theme.name)) },
        p.slide_size.width,
        p.slide_size.height,
        n,
        summary.revision,
        if summary.dirty { ", unsaved" } else { "" },
        if summary.protected { ", password-protected" } else { "" },
        summary.path.as_ref().map(|p| format!(", file {p}")).unwrap_or_else(|| ", no file".into()),
    );
    out.push_str(&format!("themes: {}; layouts: {}\n", theme_ids_with(ws), layouts_summary(&p)));
    out.push_str(&format!(
        "paragraph styles: {}; char styles: {}; list styles: {}; style presets: {} shape, {} text box, {} table, lines {}, images {}\n",
        if p.theme.paragraph_styles == mk_model::paragraph_styles_from_roles(&p.theme.text_styles) {
            format!("{} Keynote", p.theme.paragraph_styles.len())
        } else {
            p.theme.paragraph_styles.iter().map(|c| quote(&c.name, None)).collect::<Vec<_>>().join(", ")
        },
        if p.theme.char_styles.is_empty() { "none".to_string() } else { p.theme.char_styles.iter().map(|c| quote(&c.name, None)).collect::<Vec<_>>().join(", ") },
        if p.theme.list_styles == mk_model::builtin_list_styles() {
            format!("{} Keynote", p.theme.list_styles.len())
        } else {
            p.theme.list_styles.iter().map(|c| quote(&c.name, None)).collect::<Vec<_>>().join(", ")
        },
        with_own(p.theme.shape_styles.len(), p.theme.own_shape_styles.len()),
        with_own(p.theme.text_box_styles.len(), p.theme.own_text_box_styles.len()),
        p.theme.table_styles.len(),
        keynote_with_own(&p.theme, mk_model::ObjectStyleGrid::Line),
        keynote_with_own(&p.theme, mk_model::ObjectStyleGrid::Image),
    ));
    if let Some(keys) = shortcuts_line(&p.theme) {
        out.push_str(&format!("style shortcuts: {keys}\n"));
    }
    if !p.theme.palette.named.is_empty() {
        let colors: Vec<String> = p.theme.palette.named.iter().map(|c| format!("{} {}", c.name, c.color.to_hex())).collect();
        out.push_str(&format!("colors: {}\n", colors.join(", ")));
    }
    out.push_str(&format!("show: {}\n", show_summary(&p.show)));
    out.push_str(&format!("recording: {}\n", recording_summary(p.recording.as_ref())));
    if !p.locale.is_system() {
        out.push_str(&format!("locale: {} (setLocale)\n", p.locale.tag()));
    }
    out.push_str(&format!("view: {}\n", view_summary(&p.view)));
    if !p.comment_colors.is_empty() {
        let colors: Vec<String> = p.comment_colors.iter().map(|c| format!("{} {}", quote(&c.author, None), serde_json::to_value(c.color).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default())).collect();
        out.push_str(&format!("comment colors: {} (setAuthorColor)\n", colors.join(", ")));
    }
    let cx = Cx { limit, style: detail == "style", theme: &p.theme, fonts, presentation: &p, slide: None };
    for i in numbers {
        slide_outline(&mut out, i, &p.slides[i - 1], &cx);
    }
    for l in layouts {
        out.push_str(&format!("layout:{} {}", l.id, quote(&l.name, None)));
        if let Some(bg) = &l.background {
            out.push_str(&format!(" bg {}", fill_summary(bg)));
        }
        out.push('\n');
        for o in &l.objects {
            out.push_str(&format!("  {}\n", object_line(o, &cx)));
        }
        guides_line(&mut out, &l.guides);
    }
    Ok(out.trim_end().to_string())
}

/// Макеты: id, имя и число слайдов на нём.
fn layouts_summary(p: &Presentation) -> String {
    p.theme
        .layouts
        .iter()
        .map(|l| format!("{} {} ({}) [{}]", l.id, quote(&l.name, None), p.slides.iter().filter(|s| s.layout == l.id).count(), layout_fields(l)))
        .collect::<Vec<_>>()
        .join(", ")
}

fn view_summary(view: &ViewSettings) -> String {
    let width = view.navigator_width.unwrap_or(NAVIGATOR_WIDTH_MIN);
    let navigator = if view.navigator_hidden { format!("navigator {width} hidden") } else { format!("navigator {width}") };
    let zoom = view.zoom.map_or("fit".to_string(), |z| format!("{}%", (z * 100.0).round()));
    let notes = if view.notes_shown { format!(", notes {}", view.notes_height.map_or("default".to_string(), |h| h.to_string())) } else { String::new() };
    let objects = if view.object_list_shown { ", object list" } else { "" };
    let light_table = if view.light_table {
        let scale = (view.light_table_scale.unwrap_or(1.0) * 100.0).round();
        format!(", light table {scale}%{}", if view.skipped_hidden { ", skipped hidden" } else { "" })
    } else {
        String::new()
    };
    let outline = if view.outline { format!(", outline {}", view.outline_width.map_or("default".to_string(), |w| w.to_string())) } else { String::new() };
    let guides = match (view.guides_hidden, view.layout_guides_shown) {
        (false, false) => "",
        (true, false) => ", guides hidden",
        (false, true) => ", layout guides shown",
        (true, true) => ", guides hidden, layout guides shown",
    };
    format!("{navigator}, zoom {zoom}{notes}{objects}{light_table}{outline}{guides}")
}

/// Запись показа: длина, есть ли голос, сколько смен на экране.
fn recording_summary(rec: Option<&ShowRecording>) -> String {
    let Some(rec) = rec else { return "none".into() };
    let s = rec.duration_ms / 1000;
    let voice = if rec.audio.is_some() { "with voice" } else { "no voice" };
    format!("{}:{:02} {voice}, {} slide changes (record and play it in the app; clearRecording removes it)", s / 60, s % 60, rec.events.len())
}

fn show_summary(show: &ShowSettings) -> String {
    let mut parts = vec![match show.kind {
        PresentationKind::Normal => "normal".to_string(),
        PresentationKind::LinksOnly => "linksOnly".to_string(),
        PresentationKind::SelfPlaying { transition_delay_ms, build_delay_ms } => format!("selfPlaying transition {transition_delay_ms}ms build {build_delay_ms}ms"),
    }];
    if show.autoplay_on_open {
        parts.push("autoplay on open".into());
    }
    if show.loop_show {
        parts.push("loop".into());
    }
    if let Some(s) = show.restart_after_idle_s {
        parts.push(format!("restart after {s}s idle"));
    }
    let st = &show.soundtrack;
    if st.mode != SoundtrackMode::Off || !st.tracks.is_empty() {
        let mode = match st.mode {
            SoundtrackMode::Off => "off",
            SoundtrackMode::PlayOnce => "once",
            SoundtrackMode::Loop => "loop",
        };
        let names: Vec<&str> = st.tracks.iter().map(|t| t.name.as_str()).collect();
        parts.push(format!("soundtrack {mode} volume {} [{}]", st.volume, names.join(", ")));
    }
    parts.join(", ")
}

pub(crate) fn slide_number(p: &Presentation, v: &Value) -> AResult<usize> {
    let n = p.slides.len();
    let found = match v {
        Value::Number(num) => num.as_u64().map(|i| i as usize).filter(|i| (1..=n).contains(i)),
        Value::String(s) => s.parse::<usize>().ok().filter(|i| (1..=n).contains(i)).or_else(|| p.slide_index(&SlideId::from(s.as_str())).map(|i| i + 1)),
        _ => None,
    };
    found.ok_or_else(|| AgentError::new(format!("slide {v} not found: the presentation has {n} slides (1..{n})")))
}

fn slide_outline(out: &mut String, number: usize, s: &Slide, cx: &Cx) {
    let limit = cx.limit;
    out.push_str(&format!("#{number} {} {}", s.id, s.layout));
    if s.skipped {
        out.push_str(" skipped");
    }
    if s.indent > 0 {
        out.push_str(&format!(" indent:{}", s.indent));
    }
    if s.collapsed {
        out.push_str(" collapsed");
    }
    if let Some(bg) = &s.background {
        out.push_str(&format!(" bg {}", fill_summary(bg)));
    }
    out.push('\n');
    let cx = &Cx { slide: Some(s), ..*cx };
    for o in &s.objects {
        out.push_str(&format!("  {}\n", object_line(o, cx)));
    }
    if !s.notes.is_empty() {
        let formatted = if s.notes_body.is_some() { " (formatted)" } else { "" };
        out.push_str(&format!("  notes{formatted}: {}\n", quote(&s.notes, limit)));
    }
    if let Some(t) = &s.transition {
        out.push_str(&format!("  transition: {}\n", transition_summary(t)));
    }
    for c in &s.comments {
        let at = c.object.as_ref().map_or_else(|| format!("[{},{}]", r(c.x), r(c.y)), |o| o.to_string());
        out.push_str(&format!("  comment {} {} {} {}\n", c.id, at, quote(&c.author, None), quote(&c.text, limit)));
    }
    if !s.builds.is_empty() {
        out.push_str(&format!("  builds: {}\n", s.builds.iter().map(build_summary).collect::<Vec<_>>().join("; ")));
    }
    guides_line(out, &s.guides);
}

/// Свои направляющие по порядку (номер для moveGuide и removeGuide — с 1): h — горизонтальная на высоте, v — вертикальная.
fn guides_line(out: &mut String, guides: &[SlideGuide]) {
    if guides.is_empty() {
        return;
    }
    let list: Vec<String> = guides.iter().map(|g| format!("{}{}", if g.axis == GuideAxis::Horizontal { "h" } else { "v" }, r(g.position))).collect();
    out.push_str(&format!("  guides: {}\n", list.join(" ")));
}

fn object_line(o: &SlideObject, cx: &Cx) -> String {
    let limit = cx.limit;
    let fr = &o.frame;
    // Пустой заполнитель (как на новом слайде Keynote) — одна короткая строка: в показе его не видно.
    if let Some(kind) = o.placeholder.filter(|_| o.is_empty_placeholder()) {
        return format!("{} {} empty", o.id, format!("{kind:?}").to_lowercase());
    }
    // Пустое фото показывает образец темы и в показе: агенту надо знать, что это не его картинка.
    if o.is_empty_media_placeholder() {
        return format!(
            "{} media [{},{},{},{}] empty: shows the theme's sample photo until replaced (images in addSlide/setSlide, or replaceImage)",
            o.id,
            r(fr.x),
            r(fr.y),
            r(fr.width),
            r(fr.height)
        );
    }
    let mut line = format!("{} {}", o.id, kind_name(&o.content));
    // Имя таблицы — им другие таблицы слайда ссылаются на её ячейки: «Таблица 1::B2».
    if matches!(o.content, ObjectContent::Table(_)) {
        let name = cx.presentation.slides.iter().find_map(|s| slide_tables(&s.objects).into_iter().find(|t| t.id == o.id).map(|t| t.name));
        if let Some(name) = name {
            line.push_str(&format!(" {}", quote(&name, None)));
        }
    }
    if let Some(kind) = o.placeholder {
        line.push_str(&format!(" {}", format!("{kind:?}").to_lowercase()));
    }
    line.push_str(&format!(" [{},{},{},{}]", r(fr.x), r(fr.y), r(fr.width), r(fr.height)));
    if fr.rotation != 0.0 {
        line.push_str(&format!(" rot {}", r(fr.rotation)));
    }
    if o.opacity < 1.0 {
        line.push_str(&format!(" opacity {:.2}", o.opacity));
    }
    if let Some(n) = &o.name {
        line.push_str(&format!(" name {}", quote(n, None)));
    }
    for (on, flag) in [(o.flip_horizontal, "flipH"), (o.flip_vertical, "flipV"), (o.lock_aspect, "lockAspect")] {
        if on {
            line.push_str(&format!(" {flag}"));
        }
    }
    if let Some(r) = &o.reflection {
        line.push_str(&format!(" reflection {:.2}", r.opacity));
    }
    if let Some(t) = &o.title {
        let bottom = if t.position == TitlePosition::Bottom { " (bottom)" } else { "" };
        line.push_str(&format!(" title {:?}{bottom}", t.text.body.text()));
    }
    if let Some(c) = &o.caption {
        line.push_str(&format!(" caption {:?}", c.body.text()));
    }
    if let Some(l) = &o.link {
        line.push_str(&format!(" link {}", link_summary(l, cx.presentation)));
    }
    match &o.content {
        ObjectContent::Chart(c) => line.push_str(&crate::edit::chart_summary(c)),
        ObjectContent::Text(t) => {
            if t.fill != Fill::None {
                line.push_str(&format!(" fill {}", fill_summary(&t.fill)));
            }
        }
        ObjectContent::Shape(sh) => {
            line.push_str(&format!(" {} fill {}", shape_name(&sh.geometry), fill_summary(&sh.fill)));
            if let Some(c) = &sh.connection {
                line.push_str(&format!(" connects {} → {}", c.start, c.end));
            } else if matches!(sh.geometry, ShapeGeometry::Line { connector: true, .. }) {
                line.push_str(" connector");
            }
            let [a, b] = sh.line_offsets();
            if a != 0.0 || b != 0.0 {
                line.push_str(&format!(" offset {} {}", (a * 10.0).round() / 10.0, (b * 10.0).round() / 10.0));
            }
        }
        ObjectContent::Image(img) => {
            // Начало хеша: различает картинки, а полный хеш только шумит.
            line.push_str(&format!(" media {}", img.media.0.get(..12).unwrap_or(&img.media.0)));
            if let Some(name) = &img.file_name {
                line.push_str(&format!(" file {}", quote(name, limit)));
            }
            if !img.description.is_empty() {
                line.push_str(&format!(" alt {}", quote(&img.description, limit)));
            }
            if let Some(a) = img.adjustments.as_ref().filter(|a| !a.is_neutral()) {
                line.push_str(&format!(" adjusted {}", adjustments_summary(a)));
            }
            if !img.alpha_cuts.is_empty() {
                line.push_str(&format!(" instantAlpha {}", img.alpha_cuts.len()));
            }
            if img.original_media.is_some() {
                line.push_str(" backgroundRemoved");
            }
        }
        ObjectContent::Video(v) => {
            line.push_str(&format!(" media {}", v.media.0.get(..12).unwrap_or(&v.media.0)));
            if let Some(name) = &v.file_name {
                line.push_str(&format!(" file {}", quote(name, limit)));
            }
            if let Some(d) = v.duration_ms {
                line.push_str(&format!(" dur {}ms", d));
            }
            if (v.volume - 1.0).abs() > 1e-3 {
                line.push_str(&format!(" vol {:.0}%", v.volume * 100.0));
            }
            if cx.presentation.slides.iter().any(|s| s.find_object(&o.id).is_some() && !s.media_starts_on_click(&o.id)) {
                line.push_str(" autoplay");
            }
            if v.play_across_slides {
                line.push_str(" acrossSlides");
            }
            match v.repeat {
                MediaRepeat::None => {}
                MediaRepeat::Loop => line.push_str(" loop"),
                MediaRepeat::LoopBackAndForth => line.push_str(" loopBackAndForth"),
            }
            if v.trim_start_ms > 0 || v.trim_end_ms.is_some() {
                line.push_str(&format!(" trim {}..{}", v.trim_start_ms, v.trim_end_ms.map_or("end".into(), |e| e.to_string())));
            }
            if !v.description.is_empty() {
                line.push_str(&format!(" alt {}", quote(&v.description, limit)));
            }
        }
        ObjectContent::WebVideo(wv) => {
            line.push_str(&format!(" {} {}", wv.provider.display_name(), quote(&wv.url, limit)));
            if let Some(t) = &wv.title {
                line.push_str(&format!(" title {}", quote(t, limit)));
            }
            if let Some(a) = &wv.author {
                line.push_str(&format!(" author {}", quote(a, limit)));
            }
            if !wv.description.is_empty() {
                line.push_str(&format!(" alt {}", quote(&wv.description, limit)));
            }
        }
        ObjectContent::LiveVideo(lv) => {
            line.push_str(&format!(" source {}", quote(lv.source_name.as_deref().unwrap_or("Камера по умолчанию"), limit)));
            if lv.mask != LiveVideoMask::Ratio16x9 {
                line.push_str(&format!(" mask {}", lv.mask.as_str()));
            }
            if (lv.scale - 1.0).abs() > 1e-3 {
                line.push_str(&format!(" scale {:.0}%", lv.scale * 100.0));
            }
            if lv.corner_radius > 0.0 && lv.mask != LiveVideoMask::Circle {
                line.push_str(&format!(" radius {:.0}pt", lv.corner_radius));
            }
            if !lv.description.is_empty() {
                line.push_str(&format!(" alt {}", quote(&lv.description, limit)));
            }
        }
        ObjectContent::Gallery(g) => {
            line.push_str(&format!(" {} images", g.images.len()));
            if !g.images.is_empty() {
                line.push_str(&format!(" current {}", g.current_index() + 1));
            }
            if !g.caption_per_image {
                line.push_str(" caption shared");
            }
            let dir_str = |d: GalleryDirection| match d {
                GalleryDirection::Left => "left",
                GalleryDirection::Right => "right",
            };
            match g.transition {
                GalleryTransition::Appear => {}
                GalleryTransition::None => line.push_str(" transition none"),
                GalleryTransition::Dissolve { duration_ms } => line.push_str(&format!(" transition dissolve {duration_ms}ms")),
                GalleryTransition::FadeAndMove { duration_ms, direction, travel_distance } => {
                    line.push_str(&format!(" transition fadeAndMove {duration_ms}ms {} {}%", dir_str(direction), r(travel_distance)));
                }
                GalleryTransition::MoveIn { duration_ms, direction } => {
                    line.push_str(&format!(" transition moveIn {duration_ms}ms {}", dir_str(direction)));
                }
            }
            for (n, img) in g.images.iter().enumerate() {
                line.push_str(&format!(" [{}", n + 1));
                if let Some(name) = &img.file_name {
                    line.push_str(&format!(" {}", quote(name, limit)));
                }
                if let Some(c) = &img.caption {
                    line.push_str(&format!(" caption {}", quote(&c.body.text(), limit)));
                }
                if !img.description.is_empty() {
                    line.push_str(&format!(" alt {}", quote(&img.description, limit)));
                }
                line.push(']');
            }
        }
        ObjectContent::Audio(a) => {
            line.push_str(&format!(" media {}", a.media.0.get(..12).unwrap_or(&a.media.0)));
            if let Some(name) = &a.file_name {
                line.push_str(&format!(" file {}", quote(name, limit)));
            }
            if let Some(d) = a.duration_ms {
                line.push_str(&format!(" dur {}ms", d));
            }
            if (a.volume - 1.0).abs() > 1e-3 {
                line.push_str(&format!(" vol {:.0}%", a.volume * 100.0));
            }
            if cx.presentation.slides.iter().any(|s| s.find_object(&o.id).is_some() && !s.media_starts_on_click(&o.id)) {
                line.push_str(" autoplay");
            }
            if a.play_across_slides {
                line.push_str(" acrossSlides");
            }
            match a.repeat {
                MediaRepeat::None => {}
                MediaRepeat::Loop => line.push_str(" loop"),
                MediaRepeat::LoopBackAndForth => line.push_str(" loopBackAndForth"),
            }
            if a.trim_start_ms > 0 || a.trim_end_ms.is_some() {
                line.push_str(&format!(" trim {}..{}", a.trim_start_ms, a.trim_end_ms.map_or("end".into(), |e| e.to_string())));
            }
            if !a.description.is_empty() {
                line.push_str(&format!(" alt {}", quote(&a.description, limit)));
            }
        }
        ObjectContent::Table(t) => {
            line.push_str(&format!(" {}x{}", t.rows.len(), t.columns.len()));
            line.push_str(&table_parts(t));
            // Формула — вместе с результатом: «=A2*B2 → 30».
            let places = t.layout().places;
            let values = t.values_in(&o.id, cx.presentation);
            let col_of = |r: usize, index: usize| places.iter().find(|p| (p.r, p.index) == (r, index)).map(|p| p.c);
            let shown = |r: usize, index: usize, c: &mk_model::TableCell| match (c.is_formula(), col_of(r, index)) {
                (true, Some(col)) => match values.error(r, col) {
                    Some(why) => format!("{} → {} ({why})", c.raw_text(), values.text(t, r, col)),
                    None => format!("{} → {}", c.raw_text(), values.text(t, r, col)),
                },
                // Введённые деньги — и как ввели, и как видны: «$5 → 5 $» (в русском знак после числа).
                (false, Some(col)) if c.format.is_none() => match t.cell_display(&values, r, col, c) {
                    mk_model::CellValue::Text(v) if v != c.raw_text() => format!("{} → {v}", c.raw_text()),
                    _ => c.text.body.text(),
                },
                _ => c.text.body.text(),
            };
            let cells: Vec<String> = cx.presentation.in_document(|| t.rows.iter().enumerate().map(|(r, row)| row.cells.iter().enumerate().map(|(i, c)| shown(r, i, c)).collect::<Vec<_>>().join(" | ")).collect());
            line.push_str(&format!(" {}", quote(&cells.join(" / "), limit)));
            return line;
        }
        ObjectContent::Group(g) => {
            line.push_str(&format!(" group of {}:", g.objects.len()));
            for member in &g.objects {
                line.push_str(&format!("\n    {}", object_line(member, cx)));
            }
            return line;
        }
    }
    if let Some(t) = o.text_content() {
        let text = leveled_text(&t.body);
        if !text.is_empty() {
            line.push_str(&format!(" {}", quote(&text, limit)));
            line.push_str(&text_placement(o, t, cx));
            if cx.style {
                let base = cx.slide.and_then(|s| cx.theme.placeholder_text_base(s, &o.id));
                line.push_str(&main_text_style(t, cx.theme, base));
            }
        }
    }
    line
}

/// Где текст лёг после раскладки: строки, низ последней строки на слайде
/// (без поворота), сколько не влезло и насколько уменьшен кегль.
fn text_placement(o: &SlideObject, t: &TextContent, cx: &Cx) -> String {
    let fr = &o.frame;
    let shape = matches!(o.content, ObjectContent::Shape(_));
    let at = if shape { mk_render::place_shape_text(cx.theme, t, fr.width, fr.height, cx.fonts) } else { mk_render::place_text(cx.theme, t, fr.width, fr.height, cx.fonts) };
    let mut s = format!(" text {} lines, bottom {}", at.line_count, r(fr.y + at.bottom));
    if at.overflow > 0.5 {
        s.push_str(&format!(", overflows {}", r(at.overflow)));
    }
    if at.clipped {
        s.push_str(if shape && t.columns <= 1 { ", lines that do not fit are hidden" } else { ", text past the last column is hidden" });
    }
    if at.scale < 0.999 {
        s.push_str(&format!(", shrunk to {}%", (at.scale * 100.0).round()));
    }
    s
}

/// Стиль большей части текста (по числу знаков) после каскада темы:
/// « style font "Inter" weight 700 italic size 40 color #c0392b align center»,
/// и сколько ещё других стилей в тексте.
fn main_text_style(t: &TextContent, theme: &Theme, base: Option<&TextContent>) -> String {
    let cascade = TextStyleCascade::new(theme, t);
    // Знаков у каждого стиля символов и у каждого выравнивания, в порядке появления.
    let mut styles: Vec<(String, usize)> = Vec::new();
    let mut aligns: Vec<(&str, usize)> = Vec::new();
    // Вид маркеров, если он отличается от текста: цвет, размер, смещение.
    let mut bullets: Vec<(String, usize)> = Vec::new();
    // «Стиль списка» абзацев: имя и «*», если свои поля списка расходятся со стилем.
    let mut lists: Vec<(String, usize)> = Vec::new();
    // «Стиль абзаца»: имя и «*», если вид абзаца расходится со стилем.
    let mut paragraph_styles: Vec<(String, usize)> = Vec::new();
    for p in &t.body.paragraphs {
        let ps = cascade.paragraph_of(p);
        let name = cascade.style_name(&p.style);
        add_count(&mut paragraph_styles, format!("{}{}", quote(&name, None), if cascade.paragraph_style_modified_over(p, base) { "*" } else { "" }), 1);
        let named = cascade.paragraph_partial(&p.style).list_style;
        if named.is_some() || !matches!(ps.bullet, Bullet::None) {
            if let Some(shown) = theme.list_style_shown(named.as_deref(), &ps) {
                add_count(&mut lists, format!("{}{}", quote(&shown.name, None), if shown.modified { "*" } else { "" }), 1);
            }
        }
        if !matches!(ps.bullet, Bullet::None) {
            // Только то, что отличается от маркера по умолчанию: свой цвет, размер, смещение.
            let mut look = Vec::new();
            if let Some(c) = ps.bullet_color {
                look.push(format!("color {}", c.to_hex()));
            }
            if (ps.bullet_size - 1.0).abs() > 1e-9 {
                look.push(format!("size {}%", r(ps.bullet_size * 100.0)));
            }
            if ps.bullet_shift != 0.0 {
                look.push(format!("shift {}", r(ps.bullet_shift)));
            }
            if let Bullet::Image { picture } = &ps.bullet {
                look.push(match picture {
                    BulletPicture::Custom { media } => format!("image media:{}", media.0),
                    p => format!("image:{}", p.name()),
                });
            }
            if let Bullet::Numbered { start, format, tiered, restart } = &ps.bullet {
                look.push(format!("numbers {}", format.label(1)));
                if *start != 1 {
                    look.push(format!("startAt {start}"));
                }
                if *tiered {
                    look.push("tiered".into());
                }
                if *restart {
                    look.push("restart".into());
                }
            }
            if !look.is_empty() {
                add_count(&mut bullets, look.join(" "), 1);
            }
        }
        let align = match ps.align {
            TextAlign::Left | TextAlign::Auto => "left",
            TextAlign::Center => "center",
            TextAlign::Right => "right",
            TextAlign::Justify => "justify",
        };
        for run in &p.runs {
            let chars = run.text.chars().filter(|c| !c.is_whitespace()).count();
            if chars == 0 {
                continue;
            }
            let s = cascade.text_run_in(&p.style, run);
            let mut char_style = format!("font {} weight {}", quote(&s.font_family, None), s.font_weight);
            if s.italic {
                char_style.push_str(" italic");
            }
            char_style.push_str(&format!(" size {} color {}", r(s.font_size), s.color.to_hex()));
            add_count(&mut styles, char_style, chars);
            add_count(&mut aligns, align, chars);
        }
    }
    let (Some(main), Some(align)) = (most(&styles), most(&aligns)) else { return String::new() };
    let others = if styles.len() > 1 { format!(" (+{} other)", styles.len() - 1) } else { String::new() };
    let bullet = most(&bullets).map(|c| format!(" bullet {c}")).unwrap_or_default();
    let list = most(&lists).map(|c| format!(" list {c}")).unwrap_or_default();
    let paragraph_style = most(&paragraph_styles).map(|c| format!(" paragraphStyle {c}")).unwrap_or_default();
    format!(", style {main} align {align}{paragraph_style}{list}{bullet}{others}")
}

fn add_count<K: PartialEq>(counts: &mut Vec<(K, usize)>, key: K, n: usize) {
    match counts.iter_mut().find(|(k, _)| *k == key) {
        Some((_, c)) => *c += n,
        None => counts.push((key, n)),
    }
}

/// Ключ с наибольшим счётом; при ничьей — первый по порядку.
fn most<K: Clone>(counts: &[(K, usize)]) -> Option<K> {
    counts.iter().fold(None::<&(K, usize)>, |best, kc| match best {
        Some(b) if b.1 >= kc.1 => Some(b),
        _ => Some(kc),
    }).map(|(k, _)| k.clone())
}

/// Текст абзацев, уровень списка — табуляциями в начале, как при вводе.
fn leveled_text(body: &mk_model::TextBody) -> String {
    body.paragraphs.iter().map(|p| format!("{}{}", "\t".repeat(p.level as usize), p.text())).collect::<Vec<_>>().join("\n")
}

fn fill_summary(f: &Fill) -> String {
    match f {
        Fill::None => "none".into(),
        Fill::Solid { color } => color.to_hex(),
        Fill::LinearGradient { stops, .. } => format!("gradient({})", stops.len()),
        Fill::RadialGradient { stops } => format!("radial({})", stops.len()),
        Fill::Dynamic { style, stops, .. } => {
            // Образец Keynote узнаётся по рисунку и цветам; свои цвета — просто рисунок.
            let preset = mk_themes::dynamic_backgrounds().into_iter().find(|p| matches!(&p.fill, Fill::Dynamic { style: s, stops: c, .. } if s == style && c == stops));
            format!("dynamic({})", preset.map_or(crate::values::dynamic_kind_name(*style), |p| p.id))
        }
        Fill::Image { media, fit, scale, tint } => {
            let fit = match fit {
                ImageFit::Cover => "cover",
                ImageFit::Contain => "contain",
                ImageFit::Stretch => "stretch",
                ImageFit::Original => "original",
                ImageFit::Tile => "tile",
            };
            let scale = scale.map(|k| format!(" {}%", r(k * 100.0))).unwrap_or_default();
            let tint = tint.map(|c| format!(" tint {}", c.to_hex())).unwrap_or_default();
            format!("image {media} {fit}{scale}{tint}")
        }
    }
}

fn r(v: f64) -> String {
    let v = (v * 10.0).round() / 10.0;
    if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v}") }
}

/// Текст в кавычках, переводы строк — `\n`, при лимите обрезан с `…`.
fn quote(s: &str, limit: Option<usize>) -> String {
    let flat = s.replace('\n', "\\n").replace('\t', "\\t");
    let cut = match limit {
        Some(n) if flat.chars().count() > n => format!("{}…", flat.chars().take(n).collect::<String>()),
        _ => flat,
    };
    format!("\"{cut}\"")
}

/// Ненулевые регулировки картинки: «exposure 0.2, saturation -1».
fn adjustments_summary(a: &ImageAdjustments) -> String {
    let d = ImageAdjustments::default();
    [
        ("exposure", a.exposure, d.exposure),
        ("contrast", a.contrast, d.contrast),
        ("saturation", a.saturation, d.saturation),
        ("highlights", a.highlights, d.highlights),
        ("shadows", a.shadows, d.shadows),
        ("sharpness", a.sharpness, d.sharpness),
        ("denoise", a.denoise, d.denoise),
        ("temperature", a.temperature, d.temperature),
        ("tint", a.tint, d.tint),
        ("blackLevel", a.black_level, d.black_level),
        ("whiteLevel", a.white_level, d.white_level),
    ]
    .iter()
    .filter(|(_, v, base)| v != base)
    .map(|(k, v, _)| format!("{k} {}", (v * 100.0).round() / 100.0))
    .collect::<Vec<_>>()
    .join(", ")
}

/// Заголовки, итоги и особые ячейки таблицы — коротко, только непустое.
fn table_parts(t: &TableObject) -> String {
    let mut parts = Vec::new();
    if t.header_rows > 0 {
        parts.push(format!("header {}", t.header_rows));
    }
    if t.header_columns > 0 {
        parts.push(format!("headerColumns {}", t.header_columns));
    }
    if t.footer_rows > 0 {
        parts.push(format!("footer {}", t.footer_rows));
    }
    let cells = t.rows.iter().flat_map(|r| r.cells.iter());
    let formatted = cells.clone().filter(|c| c.format.is_some()).count();
    let highlighted = cells.clone().filter(|c| !c.highlights.is_empty()).count();
    let unwrapped = cells.filter(|c| c.no_wrap).count();
    if formatted > 0 {
        parts.push(format!("{formatted} formatted cells"));
    }
    if highlighted > 0 {
        parts.push(format!("{highlighted} cells with highlights"));
    }
    if unwrapped > 0 {
        parts.push(format!("{unwrapped} cells without wrap"));
    }
    if parts.is_empty() { String::new() } else { format!(" ({})", parts.join(", ")) }
}

/// Строка для `read`: «F1 абзац «title», F3 список «Пункт»».
fn shortcuts_line(theme: &mk_model::Theme) -> Option<String> {
    if theme.style_shortcuts.is_empty() {
        return None;
    }
    let kind = |k: mk_model::StyleKind| match k {
        mk_model::StyleKind::Paragraph => "paragraph",
        mk_model::StyleKind::Character => "char",
        mk_model::StyleKind::List => "list",
    };
    Some(theme.style_shortcuts.iter().map(|s| format!("F{} {} \"{}\"", s.key, kind(s.kind), s.style)).collect::<Vec<_>>().join(", "))
}

/// Сколько стилей в сетке фигур или текстовых блоков: темы и, если есть, свои.
fn with_own(theme: usize, own: usize) -> String {
    if own == 0 { theme.to_string() } else { format!("{theme} + {own} own") }
}

/// Сетка линий или изображений: «6 Keynote» и свои; стили темы, вновь определённые
/// или удалённые в документе, — «N theme».
fn keynote_with_own(theme: &mk_model::Theme, grid: mk_model::ObjectStyleGrid) -> String {
    let changed = match grid {
        mk_model::ObjectStyleGrid::Line => theme.keynote_line_styles.is_some(),
        _ => theme.keynote_image_styles.is_some(),
    };
    let ours = format!("{} {}", theme.theme_styles(grid).len(), if changed { "theme" } else { "Keynote" });
    match theme.own_styles(grid).len() {
        0 => ours,
        n => format!("{ours} + {n} own"),
    }
}

/// Имя темы для шапки read: оно приходит из файла, поэтому без управляющих знаков и кавычек, в одну строку, не длиннее 80 знаков.
fn header_theme_name(name: &str) -> String {
    const MAX: usize = 80;
    let clean: String = name.chars().map(|c| if c.is_control() || c == '"' { ' ' } else { c }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= MAX { clean } else { format!("{}…", clean.chars().take(MAX - 1).collect::<String>()) }
}

#[cfg(test)]
mod header_theme_name_tests {
    use super::header_theme_name;

    #[test]
    fn strips_control_chars_quotes_and_long_tails() {
        assert_eq!(header_theme_name("Моя\n\"тема\"\u{1b}[31m"), "Моя тема [31m");
        let long = "ж".repeat(200);
        let cut = header_theme_name(&long);
        assert_eq!(cut.chars().count(), 80);
        assert!(cut.ends_with('…'));
        assert_eq!(header_theme_name("Пользовательская тема"), "Пользовательская тема");
    }
}

/// Ссылка объекта для `read`: как её задаёт `setLink`.
fn link_summary(l: &ObjectLink, p: &Presentation) -> String {
    match l {
        ObjectLink::NextSlide => "next".into(),
        ObjectLink::PreviousSlide => "previous".into(),
        ObjectLink::FirstSlide => "first".into(),
        ObjectLink::LastSlide => "last".into(),
        ObjectLink::LastViewedSlide => "lastViewed".into(),
        ObjectLink::EndShow => "endShow".into(),
        ObjectLink::WebPage { url } => format!("url {}", quote(url, None)),
        ObjectLink::Email { to, subject } if subject.is_empty() => format!("email {}", quote(to, None)),
        ObjectLink::Email { to, subject } => format!("email {} subject {}", quote(to, None), quote(subject, None)),
        ObjectLink::Phone { number } => format!("phone {}", quote(number, None)),
        ObjectLink::Slide { slide } => match p.slide_index(slide) {
            Some(i) => format!("slide {}", i + 1),
            None => "slide (deleted)".into(),
        },
    }
}
