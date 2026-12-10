//! Импорт фона слайда (`KN.SlideStyleArchive`), темы (`KN.ThemeArchive`)
//! и мастер-макетов (`templates`) Keynote (.key).

use std::collections::{HashMap, HashSet};

use mk_model::{
    Color, Fill, Layout, LayoutId, ObjectContent, ObjectId, PlaceholderKind, ShapeGeometry, Size,
    SlideObject, TextBody, TextContent, Theme,
};

use super::import::Importer;
use super::shapes::import_drawable;
use super::style::{parse_color, parse_fill, style_chain};
use super::types::*;
use super::wire::ProtoMsg;

/// Максимум мастер-макетов из одной темы Keynote.
const MAX_TEMPLATE_SLIDES: usize = 64;
/// Максимум объектов в одном мастер-макете.
const MAX_TEMPLATE_OBJECTS: usize = 200;

/// Извлечь фон слайда или шаблона из `KN.SlideArchive.style` (поле 1) → `KN.SlideStyleArchive`.
pub(crate) fn parse_slide_background(imp: &mut Importer<'_>, slide_msg: &ProtoMsg) -> Option<Fill> {
    let style_id = slide_msg.ref_id(1)?;
    let mut fill = Fill::None;
    let chain = style_chain(imp.archive, style_id);
    for obj in chain {
        let Some(props) = obj.msg.msg(11) else { continue };
        if props.has(1) {
            fill = props
                .msg(1)
                .map(|f| parse_fill(&f, |did| imp.media_from_data_id(did)))
                .unwrap_or(Fill::None);
        }
    }
    (!matches!(fill, Fill::None)).then_some(fill)
}

/// Импортировать тему (`KN.ThemeArchive`) и мастер-макеты (`templates`) в `Theme`,
/// вернув соответствие `id шаблона Keynote → LayoutId`.
///
/// При разборе темы и шаблонов не копируются никакие картинки (правило «ресурсы Apple
/// не копировать, из темы только числа»). Если в теме встретились картинки или фон-картинка,
/// в отчёт добавляется одна строка «картинки темы не перенесены».
///
/// Если в файле нет `templates`, масштабирует макеты встроенной темы с 1920×1080
/// к `slide_size`, чтобы миниатюры макетов в инспекторе никогда не обрезались.
pub(crate) fn import_theme_and_layouts(
    imp: &mut Importer<'_>,
    show_msg: &ProtoMsg,
    slide_size: Size,
) -> (Theme, HashMap<u64, LayoutId>) {
    let prev_forbid = imp.forbid_media_import;
    imp.forbid_media_import = true;
    imp.theme_media_skipped = false;
    imp.theme_comments_skipped = false;

    let res = import_theme_and_layouts_inner(imp, show_msg, slide_size);

    imp.forbid_media_import = prev_forbid;
    if imp.theme_media_skipped {
        imp.skip("картинки темы не перенесены");
    }
    if imp.theme_comments_skipped {
        imp.skip("комментарии в макетах не поддерживаются и не перенесены");
    }
    res
}

fn import_theme_and_layouts_inner(
    imp: &mut Importer<'_>,
    show_msg: &ProtoMsg,
    slide_size: Size,
) -> (Theme, HashMap<u64, LayoutId>) {
    let mut theme = mk_themes::default_theme();
    let mut tmpl_map: HashMap<u64, LayoutId> = HashMap::new();

    let Some(theme_id) = show_msg.ref_id(2) else {
        scale_theme_layouts(&mut theme, slide_size);
        return (theme, tmpl_map);
    };
    let Some(theme_obj) = imp.archive.get(theme_id) else {
        scale_theme_layouts(&mut theme, slide_size);
        return (theme, tmpl_map);
    };
    let theme_msg = &theme_obj.msg;

    // 1) Имя темы и палитра (`TSS.ThemeArchive` в поле 1).
    if let Some(tss) = theme_msg.msg(1) {
        if let Some(name) = tss.str(3).map(str::trim).filter(|s| !s.is_empty()) {
            theme.name = name.to_string();
        }
        let presets: Vec<Color> = tss
            .repeated_msg(10)
            .into_iter()
            .take(64)
            .filter_map(|c| parse_color(&c))
            .collect();
        if !presets.is_empty() {
            let accents = pick_accent_colors(&presets);
            if !accents.is_empty() {
                theme.palette.accents = accents.clone();
                theme.palette.chart_colors = accents;
            }
        }
    }

    // 2) Мастер-макеты (`KN.ThemeArchive.templates`, поле 2).
    let raw_templates = theme_msg.repeated_ref_ids(2);
    if raw_templates.is_empty() {
        scale_theme_layouts(&mut theme, slide_size);
        return (theme, tmpl_map);
    }

    let mut imported_layouts: Vec<Layout> = Vec::new();
    let mut used_ids: HashSet<String> = HashSet::new();

    for (idx, raw_id) in raw_templates.into_iter().take(MAX_TEMPLATE_SLIDES).enumerate() {
        let Some(raw_obj) = imp.archive.get(raw_id) else { continue };
        let (slide_id, slide_msg) = if raw_obj.msg_type == KN_SLIDE_NODE {
            let Some(sid) = raw_obj.msg.ref_id(2) else { continue };
            let Some(sobj) = imp.archive.get(sid) else { continue };
            (sid, &sobj.msg)
        } else {
            (raw_id, &raw_obj.msg)
        };

        let name = slide_msg
            .str(10)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Макет {}", idx + 1));

        let base_id = canonical_layout_id(&name).unwrap_or_else(|| format!("kn-layout-{}", idx + 1));
        let unique_id = if used_ids.insert(base_id.clone()) {
            base_id
        } else {
            let mut n = 2usize;
            loop {
                let cand = format!("{base_id}-{n}");
                if used_ids.insert(cand.clone()) {
                    break cand;
                }
                n += 1;
            }
        };
        let layout_id = LayoutId(unique_id);
        tmpl_map.insert(slide_id, layout_id.clone());
        tmpl_map.insert(raw_id, layout_id.clone());

        let layout = import_template_slide(imp, slide_msg, layout_id, name);
        imported_layouts.push(layout);
    }

    if imported_layouts.is_empty() {
        scale_theme_layouts(&mut theme, slide_size);
        return (theme, tmpl_map);
    }

    // Обновляем фон темы, палитру и базовые стили текста из импортированных макетов.
    if let Some(bg) = imported_layouts
        .iter()
        .find(|l| l.id.0 == "blank")
        .and_then(|l| l.background.clone())
        .or_else(|| imported_layouts.iter().find_map(|l| l.background.clone()))
    {
        if let Fill::Solid { color } = bg {
            theme.palette.background = color;
        }
        theme.background = bg;
    }

    extract_theme_text_styles(&imported_layouts, &mut theme);

    // Гарантируем наличие макета `blank` (на него ссылаются запасные пути).
    if !imported_layouts.iter().any(|l| l.id.0 == "blank") {
        imported_layouts.push(Layout {
            id: LayoutId::from("blank"),
            name: "Пустой".into(),
            background: None,
            objects: Vec::new(),
            hidden_placeholders: Vec::new(),
            guides: Vec::new(),
        });
    }

    theme.layouts = imported_layouts;
    (theme, tmpl_map)
}

fn import_template_slide(
    imp: &mut Importer<'_>,
    slide_msg: &ProtoMsg,
    id: LayoutId,
    name: String,
) -> Layout {
    let background = parse_slide_background(imp, slide_msg);

    // Инструктивный текст заполнителей (`instructional_text_map`, поле 45).
    let mut prompts: HashMap<u64, String> = HashMap::new();
    if let Some(imap) = slide_msg.msg(45) {
        for entry in imap.repeated_msg(1).into_iter().take(64) {
            if let (Some(info_id), Some(txt)) = (entry.ref_id(1), entry.str(2)) {
                if !txt.trim().is_empty() {
                    prompts.insert(info_id, txt.to_string());
                }
            }
        }
    }

    // Видимые объекты шаблона: z_order (42) / owned_drawables (7).
    let mut visible_ids = Vec::new();
    let mut visible_set = HashSet::new();
    for oid in slide_msg.repeated_ref_ids(42).into_iter().chain(slide_msg.repeated_ref_ids(7)) {
        if visible_set.insert(oid) {
            visible_ids.push(oid);
        }
    }

    // Скрытые заполнители (есть в полях 5/6/20/30, но не в visible_set).
    let mut hidden_ids = Vec::new();
    for field in [5, 6, 30] {
        if let Some(oid) = slide_msg.ref_id(field) {
            if !visible_set.contains(&oid) {
                hidden_ids.push(oid);
            }
        }
    }
    if let Some(num_id) = slide_msg.ref_id(20) {
        if visible_set.insert(num_id) {
            visible_ids.push(num_id);
        }
    }

    // Разбираем объекты шаблона без засорения пользовательского отчёта предупреждениями
    // неиспользуемых макетов (`imp.forbid_media_import` уже включён на весь разбор темы).
    let prev_suppress = imp.suppress_report;
    imp.suppress_report = true;

    let mut objects = Vec::new();
    let mut id_map = HashMap::new();
    let mut conns = Vec::new();
    for oid in visible_ids.into_iter().take(MAX_TEMPLATE_OBJECTS) {
        if let Some(mut so) = import_template_drawable(imp, oid, &mut id_map, &mut conns) {
            fill_template_placeholder_prompt(&mut so, oid, &prompts);
            objects.push(so);
        }
    }

    let mut hidden_placeholders = Vec::new();
    for oid in hidden_ids {
        if let Some(mut so) = import_template_drawable(imp, oid, &mut id_map, &mut conns) {
            fill_template_placeholder_prompt(&mut so, oid, &prompts);
            hidden_placeholders.push(so);
        }
    }

    imp.suppress_report = prev_suppress;

    let guides = super::guides::read_slide_guides(imp.archive, slide_msg);
    Layout { id, name, background, objects, hidden_placeholders, guides }
}

/// Импортировать один объект мастер-макета.
/// Любые картинки темы (независимо от имени файла) не копируются в `MediaLibrary`:
/// вместо них ставится пустой заполнитель `PlaceholderKind::Media`.
fn import_template_drawable(
    imp: &mut Importer<'_>,
    oid: u64,
    id_map: &mut HashMap<u64, ObjectId>,
    conns: &mut Vec<(ObjectId, u64, u64)>,
) -> Option<SlideObject> {
    let obj = imp.archive.get(oid)?;
    // Карточка видео/живого видео в видео-макетах Keynote → заполнитель LiveVideo
    // (PlaceholderMovie и его постеры отмечаем как медиа темы, чтобы не просочились на слайды).
    if obj.msg_type == TSD_MOVIE {
        for field in [14, 22, 15, 16] {
            if let Some(did) = obj.msg.data_ref_id(field) {
                imp.mark_theme_media(Some(did));
            }
        }
        let base = obj.msg.msg(1).map(|d| super::shapes::parse_drawable_base(&d, (0.0, 0.0)))?;
        let mut ph = SlideObject::shape(
            base.geom.frame,
            ShapeGeometry::RoundedRectangle { corner_radius: 12.0 },
            Fill::solid(Color::rgb(32, 33, 32)),
        );
        ph.placeholder = Some(PlaceholderKind::LiveVideo);
        return Some(ph);
    }
    // Любая картинка в мастер-макете (фото-заполнитель, логотип, текстура) → пустой заполнитель Media.
    if obj.msg_type == TSD_IMAGE {
        let data_id = obj
            .msg
            .data_ref_id(23)
            .or_else(|| obj.msg.data_ref_id(15))
            .or_else(|| obj.msg.data_ref_id(11))
            .or_else(|| obj.msg.data_ref_id(13));
        imp.mark_theme_media(data_id);
        let base = obj.msg.msg(1).map(|d| super::shapes::parse_drawable_base(&d, (0.0, 0.0)))?;
        let mut ph = SlideObject::shape(
            base.geom.frame,
            ShapeGeometry::Rectangle,
            Fill::solid(Color::rgb(232, 232, 236)),
        );
        ph.placeholder = Some(PlaceholderKind::Media);
        return Some(ph);
    }
    import_drawable(imp, oid, (0.0, 0.0), true, 0, id_map, conns, None)
}

/// Подставить инструктивный текст в пустой текстовый заполнитель макета,
/// чтобы миниатюра макета в инспекторе была аккуратной, как в Keynote.
fn fill_template_placeholder_prompt(
    so: &mut SlideObject,
    oid: u64,
    prompts: &HashMap<u64, String>,
) {
    let Some(ph) = so.placeholder else { return };
    if ph == PlaceholderKind::SlideNumber || ph == PlaceholderKind::Media {
        return;
    }
    let Some(tc) = so.text_content_mut() else { return };
    if !tc.body.text().trim().is_empty() {
        return;
    }
    let prompt = prompts
        .get(&oid)
        .map(String::as_str)
        .unwrap_or(match ph {
            PlaceholderKind::Title => "Заголовок",
            PlaceholderKind::Body => "Основной текст",
            _ => "",
        });
    if !prompt.is_empty() {
        replace_text_keeping_style(tc, prompt);
    }
}

fn replace_text_keeping_style(tc: &mut TextContent, text: &str) {
    let run_style = tc
        .body
        .paragraphs
        .first()
        .and_then(|p| p.runs.first())
        .map(|r| r.style.clone())
        .unwrap_or_default();
    let para_style = tc
        .body
        .paragraphs
        .first()
        .map(|p| p.style.clone())
        .unwrap_or_default();
    tc.body = TextBody {
        paragraphs: vec![mk_model::Paragraph {
            runs: vec![mk_model::TextRun { text: text.to_string(), style: run_style, char_style_name: None }],
            style: para_style,
            level: 0,
        }],
    };
}

/// Подобрать 6 выразительных акцентных цветов из пресетов темы (пропуская чисто белый и чёрный).
fn pick_accent_colors(presets: &[Color]) -> Vec<Color> {
    let mut out = Vec::new();
    for &c in presets {
        let max_c = c.r.max(c.g).max(c.b);
        let min_c = c.r.min(c.g).min(c.b);
        let chroma = max_c - min_c;
        if chroma >= 25 && !out.contains(&c) {
            out.push(c);
            if out.len() >= 6 {
                break;
            }
        }
    }
    if out.is_empty() {
        for &c in presets {
            if !out.contains(&c) {
                out.push(c);
                if out.len() >= 6 {
                    break;
                }
            }
        }
    }
    out
}

fn extract_theme_text_styles(layouts: &[Layout], theme: &mut Theme) {
    let mut got_title = false;
    let mut got_body = false;
    // Для основного текста темы предпочитаем макеты с пунктами («Заголовок и пункты» / «Пункты»),
    // а не титульный слайд (где второй заполнитель — крупный жирный подзаголовок).
    let preferred_body = layouts.iter().filter(|l| matches!(l.id.0.as_str(), "title-body" | "bullets"));
    for l in preferred_body.chain(layouts.iter()) {
        for o in l.objects.iter().chain(l.hidden_placeholders.iter()) {
            let ObjectContent::Text(t) = &o.content else { continue };
            let sample_run = t.text.body.paragraphs.first().and_then(|p| p.runs.first());
            let cs = match sample_run {
                Some(r) => t.text.char_style.merged(&r.style),
                None => t.text.char_style.clone(),
            };
            let ps = t
                .text
                .body
                .paragraphs
                .first()
                .map(|p| t.text.paragraph_style.merged(&p.style))
                .unwrap_or_else(|| t.text.paragraph_style.clone());
            match o.placeholder {
                Some(PlaceholderKind::Title) if !got_title => {
                    theme.text_styles.title.char_style = cs.clone();
                    theme.text_styles.title.paragraph_style = ps;
                    if let Some(c) = cs.color {
                        theme.palette.text = c;
                    }
                    got_title = true;
                }
                Some(PlaceholderKind::Body) if !got_body => {
                    let mut body_cs = cs.clone();
                    // В шаблонах Keynote «Заголовок» и «Заголовок и пункты» первый Body — жирный подзаголовок;
                    // сам стиль основного текста темы у Keynote не жирный.
                    body_cs.bold = Some(false);
                    theme.text_styles.body.char_style = body_cs;
                    theme.text_styles.body.paragraph_style = ps;
                    if let Some(f) = cs.font_family {
                        theme.text_styles.default.char_style.font_family = Some(f);
                    }
                    got_body = true;
                }
                _ => {}
            }
        }
    }
}

/// Сопоставить русское или английское имя шаблона Keynote со стандартным `LayoutId` MyKeynote.
pub(crate) fn canonical_layout_id(name: &str) -> Option<String> {
    let key = name
        .replace('\u{00a0}', " ")
        .replace(['–', '—'], "-")
        .trim()
        .to_lowercase();
    let id = match key.as_str() {
        "заголовок" | "title" | "title & subtitle" | "title - center" | "title - top" => "title",
        "заголовок и фото" | "title & photo" => "title-photo",
        "заголовок и фото (вариант)" | "title & photo alt" => "title-photo-alt",
        "заголовок и пункты" | "title & bullets" | "title & body" => "title-body",
        "пункты" | "bullets" => "bullets",
        "заголовок, пункты и фото" | "title, bullets & photo" => "title-bullets-photo",
        "раздел" | "section" => "section",
        "только заголовок" | "title only" => "title-only",
        "повестка дня" | "agenda" => "agenda",
        "информационное сообщение" | "statement" => "statement",
        "большой факт" | "big fact" => "big-fact",
        "цитата" | "quote" => "quote",
        "фото - 3 шт." | "photo - 3 up" | "3 photos" => "photo-3up",
        "фото" | "photo" => "photo",
        "пустой" | "blank" => "blank",
        _ => return None,
    };
    Some(id.to_string())
}

/// Пропорционально масштабировать запасные макеты `default_theme()` (1920×1080) под `slide_size`.
pub(crate) fn scale_theme_layouts(theme: &mut Theme, slide_size: Size) {
    let sx = slide_size.width / 1920.0;
    let sy = slide_size.height / 1080.0;
    if (sx - 1.0).abs() < 1e-3 && (sy - 1.0).abs() < 1e-3 {
        return;
    }
    let sf = sx.min(sy);
    for layout in &mut theme.layouts {
        for o in layout.objects.iter_mut().chain(layout.hidden_placeholders.iter_mut()) {
            scale_object(o, sx, sy, sf);
        }
    }
    for ts in theme.text_styles.all_mut() {
        if let Some(sz) = ts.char_style.font_size.as_mut() {
            *sz *= sf;
        }
    }
}

fn scale_object(o: &mut SlideObject, sx: f64, sy: f64, sf: f64) {
    o.frame.x *= sx;
    o.frame.y *= sy;
    o.frame.width *= sx;
    o.frame.height *= sy;
    match &mut o.content {
        ObjectContent::Text(t) => scale_text_content(&mut t.text, sf),
        ObjectContent::Shape(s) => {
            if let Some(t) = &mut s.text {
                scale_text_content(t, sf);
            }
            if let ShapeGeometry::RoundedRectangle { corner_radius } = &mut s.geometry {
                *corner_radius *= sf;
            }
        }
        ObjectContent::Group(g) => {
            for child in &mut g.objects {
                scale_object(child, sx, sy, sf);
            }
        }
        _ => {}
    }
}

fn scale_text_content(tc: &mut TextContent, sf: f64) {
    if let Some(sz) = tc.char_style.font_size.as_mut() {
        *sz *= sf;
    }
    if let Some(ls) = tc.char_style.letter_spacing.as_mut() {
        *ls *= sf;
    }
    if let Some(sb) = tc.paragraph_style.space_before.as_mut() {
        *sb *= sf;
    }
    if let Some(sa) = tc.paragraph_style.space_after.as_mut() {
        *sa *= sf;
    }
    tc.insets.left *= sf;
    tc.insets.right *= sf;
    tc.insets.top *= sf;
    tc.insets.bottom *= sf;
    for p in &mut tc.body.paragraphs {
        for r in &mut p.runs {
            if let Some(sz) = r.style.font_size.as_mut() {
                *sz *= sf;
            }
        }
    }
}
