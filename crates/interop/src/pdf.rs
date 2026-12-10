//! Экспорт PDF из сцен слайдов (`mk_render::Scene`) — та же вёрстка, что в окне.
//!
//! * Текст — настоящий: глифы из сцены пишутся с встроенным шрифтом
//!   (`Scene::fonts`), поэтому его можно выделять и искать.
//! * Фигуры, градиенты, обрезки, прозрачность — векторами.
//! * Размытую тень PDF не умеет, поэтому тень рисуется картинкой: тот же SVG,
//!   что в окне, но только с тенью, растрированный resvg.
use std::collections::HashMap;
use std::sync::Arc;

use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Size as KSize, Transform as KTransform};
use krilla::image::Image;
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill as KFill, FillRule, LinearGradient, RadialGradient, SpreadMethod, Stop, Stroke as KStroke, StrokeDash};
use krilla::surface::Surface;
use krilla::text::{Font, GlyphId, KrillaGlyph};
use krilla::metadata::Metadata;
use krilla::tagging::{Artifact, ArtifactType, ContentTag, Identifier, Node as TagNode, SpanTag, Tag, TagGroup, TagTree};
use krilla::SerializeSettings;
use mk_model::*;
use mk_render::{scene_to_svg, ChartPart, StrokePaint, slide_scene, stage_scene, BuildStage, FontLibrary, GlyphRun, GroupNode, ImageNode, Node, Paint, PathData, PathEl, PathNode, Scene, SceneOptions, SvgColors, SvgOptions, Transform};
use resvg::{tiny_skia, usvg};

use crate::InteropError;

/// Больше плиток мозаики в PDF не рисуем: файл раздулся бы.
const MAX_PDF_TILES: usize = 4096;

#[derive(Clone, Debug, Default)]
pub struct PdfOptions {
    /// Под каждым слайдом — заметки докладчика (страница становится выше).
    pub with_notes: bool,
    /// Включать пропущенные слайды.
    pub include_skipped: bool,
    /// «Качество изображений» листа экспорта.
    pub quality: ImageQuality,
    /// «Включать каждую стадию анимаций»: у слайда из списка — страница на каждую
    /// стадию по порядку. Слайд без стадий — одна страница, все объекты на месте.
    pub build_stages: HashMap<SlideId, Vec<BuildStage>>,
    /// «Универсальный доступ»: разметка для читалок экрана — текст абзацами,
    /// картинки с их описанием, фон и фигуры как оформление.
    pub tagged: bool,
    /// Печать без «Напечатать фон слайда»: фон слайда белый, объекты на месте.
    pub without_background: bool,
    /// «Включить комментарии»: стикеры комментариев поверх слайда, как их печатает Keynote.
    pub comments: bool,
    /// Лист бумаги печати: страница размером с бумагу, слайд вписан в неё с полями,
    /// номером и подписью. Нет — страница размером со слайд.
    pub sheet: Option<PrintSheet>,
    /// «Выбранное в приложении»: только эти слайды, пропущенные среди них тоже. Номер на листе —
    /// место слайда в презентации, как у Keynote. Нет — все слайды.
    pub only_slides: Option<std::collections::HashSet<SlideId>>,
}

/// Лист печати Keynote (замер Keynote 14 на A4): что, кроме слайда, на бумаге.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintSheet {
    /// Бумага в пунктах, уже повёрнутая как лист.
    pub paper: Size,
    /// «Использовать поля страницы»: поля 0,6 дюйма и тонкая рамка вокруг слайда.
    pub margins: bool,
    /// «Включить номера слайдов»: номер посередине под слайдом.
    pub slide_numbers: bool,
    /// «Включить имя и дату»: подпись справа под слайдом — «Имя - 30 ноября 2026 г.».
    pub name_date: Option<String>,
}

impl PrintSheet {
    /// Нужна ли такая вёрстка: без полей, номеров и подписи Keynote просто вписывает слайд в лист.
    pub fn is_plain(&self) -> bool {
        !self.margins && !self.slide_numbers && self.name_date.is_none()
    }
}

/// «Качество изображений», как у Keynote: чем ниже, тем меньше файл.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImageQuality {
    /// «Хорошее»: пиксель картинки на точку слайда.
    #[default]
    Good,
    /// «Лучшее»: два пикселя на точку.
    Better,
    /// «Наилучшее»: картинки как есть.
    Best,
}

impl ImageQuality {
    /// Сколько пикселей картинки оставить на точку слайда; `None` — не уменьшать.
    fn pixels_per_point(self) -> Option<f32> {
        match self {
            Self::Good => Some(1.0),
            Self::Better => Some(2.0),
            Self::Best => None,
        }
    }
}

/// Кегль заметок под слайдом (в точках слайда).
const NOTES_FONT_SIZE: f64 = 32.0;
/// Поля области заметок.
const NOTES_MARGIN: f64 = 60.0;
/// Во сколько раз подробнее точек слайда растрируются тени.
const SHADOW_SCALE: f32 = 2.0;

pub fn export_pdf(doc: &Document, fonts: &FontLibrary, options: &PdfOptions) -> Result<Vec<u8>, InteropError> {
    let p = &doc.presentation;
    let mut pdf = krilla::Document::new_with(SerializeSettings { enable_tagging: options.tagged, ..Default::default() });
    let mut tree = options.tagged.then(TagTree::new);
    let mut title = p.title.clone();
    if title.trim().is_empty() {
        title = "Презентация".into();
    }
    pdf.set_metadata(Metadata::new().title(title).creator("MyKeynote".into()));
    let mut cache = Resources::default();
    let (w, h) = (p.slide_size.width, p.slide_size.height);

    let sheet = options.sheet.as_ref().filter(|s| !s.is_plain());
    // Выбранных слайдов в документе уже нет — печатаются все, а не пустой PDF.
    let only = options.only_slides.as_ref().filter(|ids| p.slides.iter().any(|s| ids.contains(&s.id)));
    for (index, slide) in p.slides.iter().enumerate().filter(|(_, s)| match only {
        Some(ids) => ids.contains(&s.id),
        None => options.include_skipped || !s.skipped,
    }) {
        let mut changed: Option<Slide> = None;
        if options.without_background {
            let mut plain = (**slide).clone();
            plain.background = Some(Fill::solid(Color::WHITE));
            plain.objects = plain.objects.iter().map(object_on_paper).collect();
            changed = Some(plain);
        }
        if options.comments && !slide.comments.is_empty() {
            let mut with = changed.take().unwrap_or_else(|| (**slide).clone());
            let stickies = comment_stickies(&with, p.slide_size, fonts);
            with.objects.extend(stickies);
            changed = Some(with);
        }
        let owned;
        let slide = match changed {
            Some(s) => {
                owned = Arc::new(s);
                &owned
            }
            None => slide,
        };
        let scene = slide_scene(p, slide, fonts, &SceneOptions::default());
        let notes = (options.with_notes && !slide.notes.trim().is_empty()).then(|| notes_scene(p, &slide.notes, slide.notes_body.as_ref(), fonts));
        let stages = options.build_stages.get(&slide.id).filter(|s| !s.is_empty());
        let staged: Vec<Scene> = match stages {
            Some(stages) => stages.iter().map(|stage| stage_scene(&scene, stage)).collect(),
            None => vec![scene],
        };
        let alts = image_descriptions(&slide.objects);
        for scene in &staged {
            let page_h = h + notes.as_ref().map(|n| n.size.height).unwrap_or(0.0);
            let layout = sheet.map(|sheet| (sheet, sheet_layout(sheet, Size::new(w, page_h))));
            let (paper_w, paper_h) = layout.map_or((w, page_h), |(sheet, _)| (sheet.paper.width, sheet.paper.height));
            let settings = PageSettings::from_wh(paper_w as f32, paper_h as f32).ok_or_else(|| InteropError::Write(format!("неверный размер страницы {paper_w}×{paper_h}")))?;
            let mut page = pdf.start_page_with(settings);
            let mut surface = page.surface();
            if let Some((_, l)) = layout {
                surface.push_transform(&KTransform::from_row(l.scale as f32, 0.0, 0.0, l.scale as f32, l.x as f32, l.y as f32));
            }
            // Слайд обрезается своей рамкой, как на экране.
            surface.push_clip_path(&rect_path(0.0, 0.0, w as f32, h as f32), &FillRule::NonZero);
            let mut painter = Painter::new(&mut surface, doc, fonts, scene, &mut cache, options.quality);
            painter.tags = tree.is_some().then(|| Tagger { alts: alts.clone(), ..Default::default() });
            painter.ink_on_paper = options.without_background;
            if options.without_background {
                collect_chart_bars(&slide.objects, &mut painter.chart_bars);
            }
            painter.nodes(&scene.nodes);
            let mut section = painter.tags.take().map(Tagger::finish);
            surface.pop();
            if let Some(notes) = &notes {
                surface.push_transform(&KTransform::from_translate(0.0, h as f32));
                let mut painter = Painter::new(&mut surface, doc, fonts, notes, &mut cache, options.quality);
                painter.tags = tree.is_some().then(Tagger::default);
                painter.nodes(&notes.nodes);
                if let (Some(section), Some(tags)) = (section.as_mut(), painter.tags.take()) {
                    section.children.extend(tags.finish().children);
                }
                surface.pop();
            }
            if let Some((sheet, l)) = layout {
                surface.pop();
                let marks = sheet_scene(sheet, &l, index + 1, fonts);
                Painter::new(&mut surface, doc, fonts, &marks, &mut cache, options.quality).nodes(&marks.nodes);
            }
            if let (Some(tree), Some(section)) = (tree.as_mut(), section) {
                tree.push(section);
            }
            surface.finish();
            page.finish();
        }
    }
    if let Some(tree) = tree {
        pdf.set_tag_tree(tree);
    }
    pdf.finish().map_err(|e| InteropError::Write(format!("{e:?}")))
}

/// Заметки как отдельная «страница» шириной слайда: белый фон, текст сверху.
/// Кегль заметок по умолчанию у Keynote (Helvetica Neue 22 пт): свой кегль куска
/// в PDF растёт в той же доле, что и весь текст заметок.
const NOTES_DEFAULT_SIZE: f64 = 22.0;

fn notes_scene(p: &Presentation, notes: &str, body: Option<&TextBody>, fonts: &FontLibrary) -> Scene {
    let theme = mk_themes::default_theme();
    let mut content = TextContent::new(TextRole::Body, notes);
    if let Some(body) = body {
        let mut body = body.clone();
        for r in body.paragraphs.iter_mut().flat_map(|p| p.runs.iter_mut()) {
            if let Some(size) = r.style.font_size.as_mut() {
                *size *= NOTES_FONT_SIZE / NOTES_DEFAULT_SIZE;
            }
        }
        content.body = body;
    }
    content.char_style = CharStyle { font_size: Some(NOTES_FONT_SIZE), color: Some(Color::BLACK), font_family: Some(FALLBACK_FONT_FAMILY.into()), ..Default::default() };
    content.paragraph_style = ParagraphStyle { bullet: Some(Bullet::None), align: Some(TextAlign::Left), ..Default::default() };
    content.insets = Insets::uniform(0.0);
    let width = p.slide_size.width - 2.0 * NOTES_MARGIN;
    let text_h = mk_render::measure_text(&theme, &content, width, fonts).height;
    let height = text_h + 2.0 * NOTES_MARGIN;
    let mut slide = Slide::new(LayoutId::from(mk_themes::layout_ids::BLANK));
    slide.objects.push(SlideObject::text(Frame::new(NOTES_MARGIN, NOTES_MARGIN, width, text_h + 1.0), content));
    slide.background = Some(Fill::solid(Color::WHITE));
    let mut page = mk_themes::new_presentation(theme);
    page.slide_size = Size::new(p.slide_size.width, height);
    page.slides = vec![Arc::new(slide)];
    let scene = slide_scene(&page, &page.slides[0], fonts, &SceneOptions::default());
    // Тонкая линия-разделитель сверху.
    let mut scene = scene;
    scene.nodes.push(Node::Path(PathNode {
        path: PathData::rect(NOTES_MARGIN as f32, 0.0, width as f32, 2.0),
        fill: Some(Paint::Solid(Color::rgb(0xc8, 0xc8, 0xc8))),
        stroke: None,
    }));
    scene
}

/// Поля листа «Использовать поля страницы»: 0,6 дюйма с каждой стороны.
const SHEET_MARGIN: f64 = 43.2;
/// Полоса под слайдом для номера и подписи.
const SHEET_FOOTER: f64 = 32.0;
/// Базовая линия номера и подписи — над нижним краем полосы.
const SHEET_BASELINE: f64 = 13.3;
/// Подпись «имя и дата» кончается чуть левее правого края.
const SHEET_NAME_DATE_INSET: f64 = 4.0;
/// Шрифт номера и подписи.
const SHEET_FONT: &str = "Helvetica";
const SHEET_FONT_SIZE: f64 = 10.0;
/// Рамка слайда при полях: волосяная линия вокруг слайда.
const SHEET_FRAME_WIDTH: f64 = 0.25;

/// Где на листе слайд и подписи (верх листа — 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SheetLayout {
    /// Левый верхний угол слайда на листе и масштаб.
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    /// Рамка вокруг слайда: x, y, ширина, высота.
    pub frame: Option<(f64, f64, f64, f64)>,
    /// Базовая линия номера и подписи.
    pub baseline: f64,
    /// Середина номера по горизонтали.
    pub number_x: f64,
    /// Правый край подписи.
    pub name_date_right: f64,
}

/// Вёрстка листа, как у Keynote: слайд (`content` — со всем, что под ним) вписан в лист
/// за вычетом полей и полосы подписей и стоит посередине оставшегося места.
pub(crate) fn sheet_layout(sheet: &PrintSheet, content: Size) -> SheetLayout {
    let m = if sheet.margins { SHEET_MARGIN } else { 0.0 };
    let (left, top) = (m, m);
    let (w, h) = ((sheet.paper.width - 2.0 * m).max(1.0), (sheet.paper.height - 2.0 * m).max(1.0));
    let footer = if sheet.slide_numbers || sheet.name_date.is_some() { SHEET_FOOTER.min(h / 2.0) } else { 0.0 };
    let room = h - footer;
    let scale = (w / content.width).min(room / content.height);
    let (sw, sh) = (content.width * scale, content.height * scale);
    let (x, y) = (left + (w - sw) / 2.0, top + (room - sh) / 2.0);
    let half = SHEET_FRAME_WIDTH / 2.0;
    SheetLayout {
        x,
        y,
        scale,
        frame: sheet.margins.then_some((x - half, y - half, sw + SHEET_FRAME_WIDTH, sh + SHEET_FRAME_WIDTH)),
        baseline: top + h - SHEET_BASELINE,
        number_x: left + w / 2.0,
        name_date_right: left + w - SHEET_NAME_DATE_INSET,
    }
}

/// Номер, подпись и рамка листа поверх страницы — в координатах листа.
fn sheet_scene(sheet: &PrintSheet, layout: &SheetLayout, number: usize, fonts: &FontLibrary) -> Scene {
    let theme = mk_themes::default_theme();
    let family = if fonts.has_family(SHEET_FONT) { SHEET_FONT } else { FALLBACK_FONT_FAMILY };
    let label = |text: &str, align: TextAlign, x: f64, width: f64| {
        let mut content = TextContent::new(TextRole::Body, text);
        content.char_style = CharStyle { font_size: Some(SHEET_FONT_SIZE), color: Some(Color::BLACK), font_family: Some(family.into()), ..Default::default() };
        content.paragraph_style = ParagraphStyle { bullet: Some(Bullet::None), align: Some(align), ..Default::default() };
        content.insets = Insets::uniform(0.0);
        let top = layout.baseline - text_ascent(&theme, &content, width, fonts);
        SlideObject::text(Frame::new(x, top, width, SHEET_FONT_SIZE * 2.0), content)
    };
    let paper = sheet.paper;
    let mut slide = Slide::new(LayoutId::from(mk_themes::layout_ids::BLANK));
    if sheet.slide_numbers {
        let width = 200.0;
        slide.objects.push(label(&number.to_string(), TextAlign::Center, layout.number_x - width / 2.0, width));
    }
    if let Some(text) = &sheet.name_date {
        let width = (layout.name_date_right).max(1.0);
        slide.objects.push(label(text, TextAlign::Right, layout.name_date_right - width, width));
    }
    let mut page = mk_themes::new_presentation(theme);
    page.slide_size = paper;
    page.slides = vec![Arc::new(slide)];
    let scene = slide_scene(&page, &page.slides[0], fonts, &SceneOptions::default());
    // Только подписи: фон листа — сама бумага.
    let mut nodes: Vec<Node> = scene.nodes.into_iter().filter(|n| matches!(n, Node::Group(g) if g.object.is_some())).collect();
    if let Some((x, y, w, h)) = layout.frame {
        nodes.push(Node::Path(PathNode {
            path: PathData::rect(x as f32, y as f32, w as f32, h as f32),
            fill: None,
            stroke: Some(StrokePaint { color: Color::BLACK, width: SHEET_FRAME_WIDTH as f32, dash: Vec::new(), round: false, round_join: false }),
        }));
    }
    Scene { nodes, ..scene }
}

/// Базовая линия первого глифа сцены (с учётом сдвигов групп).
fn first_baseline(nodes: &[Node], t: Transform) -> Option<f32> {
    nodes.iter().find_map(|n| match n {
        Node::Glyphs(run) => run.glyphs.first().map(|g| t.apply(g.x, g.y).1),
        Node::Group(g) => first_baseline(&g.children, g.transform.then(&t)),
        _ => None,
    })
}

/// Стикер комментария при печати (замер Keynote 14, в точках слайда): 240×140, желтый
/// градиент сверху вниз, тонкая обводка, мягкая тень; текст Helvetica Neue 12 с отступом 17.
const STICKY_WIDTH: f64 = 240.0;
const STICKY_HEIGHT: f64 = 140.0;
const STICKY_TEXT_LEFT: f64 = 17.0;
const STICKY_TEXT_BASELINE: f64 = 42.1;
const STICKY_TEXT_BOTTOM: f64 = 104.0;
const STICKY_FONT: &str = "Helvetica Neue";
const STICKY_FONT_SIZE: f64 = 12.0;

/// Стикеры комментариев слайда — объекты поверх слайда.
fn comment_stickies(slide: &Slide, slide_size: Size, fonts: &FontLibrary) -> Vec<SlideObject> {
    let theme = mk_themes::default_theme();
    let family = if fonts.has_family(STICKY_FONT) { STICKY_FONT } else { FALLBACK_FONT_FAMILY };
    let text_width = STICKY_WIDTH - 2.0 * STICKY_TEXT_LEFT;
    let mut out = Vec::new();
    for c in &slide.comments {
        let (x, y) = sticky_origin(c, &slide.objects);
        // Стикер не выходит за слайд.
        let x = x.clamp(0.0, (slide_size.width - STICKY_WIDTH).max(0.0));
        let y = y.clamp(0.0, (slide_size.height - STICKY_HEIGHT).max(0.0));
        let mut note = SlideObject::shape(
            Frame::new(x, y, STICKY_WIDTH, STICKY_HEIGHT),
            ShapeGeometry::Rectangle,
            Fill::LinearGradient {
                angle: 90.0,
                stops: vec![
                    GradientStop { offset: 0.0, color: Color::rgb(255, 252, 192), midpoint: None },
                    GradientStop { offset: 0.5, color: Color::rgb(255, 248, 173), midpoint: None },
                    GradientStop { offset: 1.0, color: Color::rgb(255, 244, 154), midpoint: None },
                ],
            },
        );
        if let ObjectContent::Shape(shape) = &mut note.content {
            shape.stroke = Some(Stroke { color: Color::rgba(0, 0, 0, 38), width: 1.0, dash: DashStyle::default() });
        }
        note.shadow = Some(Shadow::drop(Color::rgba(0, 0, 0, 64), 0.0, 2.0, 5.5));
        out.push(note);
        let mut content = TextContent::new(TextRole::Body, c.text.trim());
        content.char_style = CharStyle { font_size: Some(STICKY_FONT_SIZE), color: Some(Color::BLACK), font_family: Some(family.into()), ..Default::default() };
        content.paragraph_style = ParagraphStyle { bullet: Some(Bullet::None), align: Some(TextAlign::Left), ..Default::default() };
        content.insets = Insets::uniform(0.0);
        let ascent = text_ascent(&theme, &content, text_width, fonts);
        let top = STICKY_TEXT_BASELINE - ascent;
        let mut text = SlideObject::text(Frame::new(x + STICKY_TEXT_LEFT, y + top, text_width, STICKY_TEXT_BOTTOM - top), content);
        text.name = Some("comment".into());
        out.push(text);
    }
    out
}

/// Левый верхний угол стикера: у точки — стикер посередине точки, у объекта — у его угла.
fn sticky_origin(c: &SlideComment, objects: &[SlideObject]) -> (f64, f64) {
    match c.object.as_ref().and_then(|id| find_object(objects, id)) {
        Some(o) => (o.frame.x, o.frame.y),
        None => (c.x - STICKY_WIDTH / 2.0, c.y - STICKY_HEIGHT / 2.0),
    }
}

fn find_object<'a>(objects: &'a [SlideObject], id: &ObjectId) -> Option<&'a SlideObject> {
    objects.iter().find_map(|o| {
        if &o.id == id {
            return Some(o);
        }
        match &o.content {
            ObjectContent::Group(g) => find_object(&g.objects, id),
            _ => None,
        }
    })
}

/// Высота от верха текста до первой базовой линии.
fn text_ascent(theme: &Theme, content: &TextContent, width: f64, fonts: &FontLibrary) -> f64 {
    let mut slide = Slide::new(LayoutId::from(mk_themes::layout_ids::BLANK));
    slide.objects.push(SlideObject::text(Frame::new(0.0, 0.0, width, 100.0), content.clone()));
    let mut page = mk_themes::new_presentation(theme.clone());
    page.slides = vec![Arc::new(slide)];
    let scene = slide_scene(&page, &page.slides[0], fonts, &SceneOptions::default());
    first_baseline(&scene.nodes, Transform::IDENTITY).map_or(STICKY_FONT_SIZE * 0.95, f64::from)
}

/// Шрифты и картинки, общие для всех страниц: в PDF встраиваются один раз.
#[derive(Default)]
struct Resources {
    fonts: HashMap<(usize, u32, u16), Option<Font>>,
    /// Картинка по файлу, ключу обработки (регулировки, Мгновенная альфа) и
    /// уменьшенной ширине (`None` — как есть).
    images: HashMap<(MediaId, Option<String>, Option<u32>), Option<Image>>,
}

/// Описания картинок слайда («Описание» в инспекторе) — замещающий текст в PDF.
fn image_descriptions(objects: &[SlideObject]) -> HashMap<ObjectId, String> {
    let mut out = HashMap::new();
    for o in objects {
        match &o.content {
            ObjectContent::Image(i) if !i.description.trim().is_empty() => {
                out.insert(o.id.clone(), i.description.trim().to_string());
            }
            ObjectContent::Video(v) if !v.description.trim().is_empty() => {
                out.insert(o.id.clone(), v.description.trim().to_string());
            }
            ObjectContent::WebVideo(wv) if !wv.description.trim().is_empty() => {
                out.insert(o.id.clone(), wv.description.trim().to_string());
            }
            ObjectContent::LiveVideo(lv) if !lv.description.trim().is_empty() => {
                out.insert(o.id.clone(), lv.description.trim().to_string());
            }
            // Галерея в PDF начинается с первого кадра, как показ Keynote, — его описание.
            ObjectContent::Gallery(g) => {
                if let Some(d) = g.images.first().map(|i| i.description.trim()).filter(|d| !d.is_empty()) {
                    out.insert(o.id.clone(), d.to_string());
                }
            }
            ObjectContent::Group(g) => out.extend(image_descriptions(&g.objects)),
            _ => {}
        }
    }
    out
}

/// Что рисуется: от этого зависит разметка для читалок экрана.
#[derive(Clone, Copy)]
enum Leaf {
    Text,
    Figure,
    Decoration,
}

/// Разметка страницы для «Универсального доступа»: раздел слайда, в нём абзацы
/// с текстом и картинки с описанием; всё прочее — оформление вне разметки.
#[derive(Default)]
struct Tagger {
    alts: HashMap<ObjectId, String>,
    /// Описание картинки-объекта, внутри которого сейчас рисуем.
    alt: Option<String>,
    /// Открытые абзацы.
    open: Vec<TagGroup>,
    done: Vec<TagNode>,
}

impl Tagger {
    fn add(&mut self, node: TagNode) {
        match self.open.last_mut() {
            Some(p) => p.push(node),
            None => self.done.push(node),
        }
    }

    fn close_paragraph(&mut self) {
        if let Some(p) = self.open.pop() {
            if !p.children.is_empty() {
                self.add(p.into());
            }
        }
    }

    fn finish(mut self) -> TagGroup {
        while !self.open.is_empty() {
            self.close_paragraph();
        }
        TagGroup::with_children(Tag::Section, self.done)
    }
}

struct Painter<'a, 's> {
    surface: &'a mut Surface<'s>,
    doc: &'a Document,
    fonts: &'a FontLibrary,
    scene: &'a Scene,
    res: &'a mut Resources,
    quality: ImageQuality,
    /// Накопленное преобразование родительских групп: нужно, когда часть
    /// сцены (отражение) рисуется картинкой отдельно.
    ctm: Transform,
    /// «Универсальный доступ» включён.
    tags: Option<Tagger>,
    /// Печать без фона слайда: светлый текст — чёрным, как у Keynote.
    ink_on_paper: bool,
    /// Печать без фона: диаграммы слайда по id — у каждой серии, столбцы ли она.
    chart_bars: HashMap<ObjectId, Vec<bool>>,
    /// Внутри серии диаграммы при печати без фона: столбцы (`true`) или прочее.
    chart_ink: Option<bool>,
    chart_series: Option<Vec<bool>>,
}

impl<'a, 's> Painter<'a, 's> {
    fn new(surface: &'a mut Surface<'s>, doc: &'a Document, fonts: &'a FontLibrary, scene: &'a Scene, res: &'a mut Resources, quality: ImageQuality) -> Self {
        Self { surface, doc, fonts, scene, res, quality, ctm: Transform::IDENTITY, tags: None, ink_on_paper: false, chart_bars: HashMap::new(), chart_ink: None, chart_series: None }
    }

    fn nodes(&mut self, nodes: &[Node]) {
        // Цвет текста перед линией: подчёркивание и зачёркивание идут сразу за
        // своим текстом и того же цвета.
        let mut text_color: Option<Color> = None;
        for n in nodes {
            match n {
                Node::Group(g) => self.group(g),
                Node::Path(p) => {
                    let t = self.begin(Leaf::Decoration);
                    match (self.ink_on_paper, &p.fill, text_color) {
                        (true, _, _) if self.chart_ink.is_some() => {
                            text_color = None;
                            self.path(&chart_on_paper(p, self.chart_ink == Some(true)));
                        }
                        (true, _, _) if self.chart_series.is_some() => {
                            text_color = None;
                            self.path(&chart_frame_on_paper(p));
                        }
                        (true, Some(Paint::Solid(c)), Some(text)) if p.stroke.is_none() && *c == text => {
                            self.path(&PathNode { fill: Some(Paint::Solid(on_paper(*c))), ..p.clone() });
                        }
                        _ => {
                            text_color = None;
                            self.path(p);
                        }
                    }
                    self.end(t);
                    continue;
                }
                Node::Image(i) => {
                    let t = self.begin(Leaf::Figure);
                    self.image(i);
                    self.end(t);
                }
                Node::Glyphs(r) => {
                    let t = self.begin(Leaf::Text);
                    self.glyphs(r);
                    self.end(t);
                    text_color = Some(r.color);
                    continue;
                }
            }
            text_color = None;
        }
    }

    /// Начать размеченный кусок страницы (без «Универсального доступа» — ничего).
    fn begin(&mut self, leaf: Leaf) -> Option<(Leaf, Identifier)> {
        self.tags.as_ref()?;
        let tag = match leaf {
            Leaf::Text => ContentTag::Span(SpanTag::empty()),
            Leaf::Figure => ContentTag::Other,
            Leaf::Decoration => ContentTag::Artifact(Artifact::with_kind(ArtifactType::Other)),
        };
        Some((leaf, self.surface.start_tagged(tag)))
    }

    fn end(&mut self, started: Option<(Leaf, Identifier)>) {
        let Some((leaf, id)) = started else { return };
        self.surface.end_tagged();
        let Some(tags) = self.tags.as_mut() else { return };
        match leaf {
            Leaf::Decoration => {}
            // Текст вне абзаца (номер слайда) — свой абзац.
            Leaf::Text if tags.open.is_empty() => tags.add(TagGroup::with_children(Tag::P, vec![id.into()]).into()),
            Leaf::Text => tags.add(id.into()),
            Leaf::Figure => {
                let figure = TagGroup::with_children(Tag::Figure(tags.alt.clone()), vec![id.into()]);
                tags.add(figure.into());
            }
        }
    }

    fn group(&mut self, g: &GroupNode) {
        if g.fade.is_some() || g.blur > 0.0 {
            // Плавное затухание и размытие PDF векторами не умеет — группа рисуется картинкой.
            let t = self.begin(Leaf::Decoration);
            self.faded(g);
            self.end(t);
            return;
        }
        if g.shadow.is_some() {
            let t = self.begin(Leaf::Decoration);
            self.shadow(g);
            self.end(t);
        }
        let paragraph = g.paragraph.is_some() && self.tags.is_some();
        let outer_alt = match (&g.object, self.tags.as_mut()) {
            (Some(id), Some(tags)) => Some(std::mem::replace(&mut tags.alt, tags.alts.get(id).cloned())),
            _ => None,
        };
        if paragraph {
            if let Some(tags) = self.tags.as_mut() {
                tags.open.push(TagGroup::new(Tag::P));
            }
        }
        let outer_chart = (self.chart_series.clone(), self.chart_ink);
        if self.ink_on_paper {
            if let Some(bars) = g.object.as_ref().and_then(|id| self.chart_bars.get(id)) {
                self.chart_series = Some(bars.clone());
            }
            if let (Some(bars), Some(part)) = (&self.chart_series, g.chart_part) {
                self.chart_ink = match part {
                    ChartPart::Series(s) | ChartPart::Element(s, _) => Some(bars.get(s as usize).copied().unwrap_or(false)),
                    ChartPart::Background | ChartPart::GalleryImage(_) => None,
                };
            }
        }
        let outer_ctm = self.ctm;
        self.ctm = g.transform.then(&outer_ctm);
        let mut pushes = 0;
        if !g.transform.is_identity() {
            let t = g.transform;
            self.surface.push_transform(&KTransform::from_row(t.a, t.b, t.c, t.d, t.e, t.f));
            pushes += 1;
        }
        if g.opacity < 1.0 {
            self.surface.push_opacity(norm(g.opacity));
            pushes += 1;
        }
        if let Some(clip) = &g.clip {
            if let Some(path) = to_path(clip) {
                self.surface.push_clip_path(&path, &FillRule::NonZero);
                pushes += 1;
            }
        }
        self.nodes(&g.children);
        for _ in 0..pushes {
            self.surface.pop();
        }
        self.ctm = outer_ctm;
        (self.chart_series, self.chart_ink) = outer_chart;
        if let Some(tags) = self.tags.as_mut() {
            if paragraph {
                tags.close_paragraph();
            }
            if let Some(alt) = outer_alt {
                tags.alt = alt;
            }
        }
    }

    /// Группа с затуханием (отражение) картинкой: SVG этой группы на месте,
    /// где она стоит среди родителей.
    fn faded(&mut self, g: &GroupNode) {
        let mut node = g.clone();
        node.transform = g.transform.then(&self.ctm);
        let mini = Scene { size: self.scene.size, fonts: self.scene.fonts.clone(), nodes: vec![Node::Group(node)] };
        let svg = scene_to_svg(&mini, &self.doc.media, self.fonts, &SvgOptions { id_prefix: "rf".into(), colors: SvgColors::Srgb, ..Default::default() });
        let Some((image, x, y, w, h)) = rasterize_cropped(&svg, mini.size, SHADOW_SCALE) else { return };
        let Some(size) = KSize::from_wh(w, h) else { return };
        // Родительские преобразования уже на странице; картинка — в координатах слайда.
        let inverse = invert(&self.ctm);
        self.surface.push_transform(&KTransform::from_row(inverse.a, inverse.b, inverse.c, inverse.d, inverse.e, inverse.f));
        self.surface.push_transform(&KTransform::from_translate(x, y));
        self.surface.draw_image(image, size);
        self.surface.pop();
        self.surface.pop();
    }

    fn path(&mut self, p: &PathNode) {
        let Some(path) = to_path(&p.path) else { return };
        self.surface.set_fill(p.fill.as_ref().map(fill_of));
        self.surface.set_stroke(p.stroke.as_ref().map(stroke_of));
        self.surface.draw_path(&path);
        self.surface.set_stroke(None);
    }

    fn image(&mut self, i: &ImageNode) {
        let doc = self.doc;
        let edit_key = i.edit.as_ref().map(|e| e.key());
        // Обработанная картинка — та же, что в окне и на снимке.
        let source = || -> Option<(String, Arc<[u8]>)> {
            let entry = doc.media.get(&i.media)?;
            Some(match i.edit.as_ref().and_then(|e| mk_render::processed_image(entry, e, None)) {
                Some(p) => ("image/png".into(), p.png),
                None => (entry.info.mime.clone(), entry.bytes.clone()),
            })
        };
        let image = self
            .res
            .images
            .entry((i.media.clone(), edit_key.clone(), None))
            .or_insert_with(|| source().and_then(|(mime, bytes)| decode_image(&mime, &bytes)))
            .clone();
        let Some(image) = image else {
            // Файла нет или он не читается — серый прямоугольник, как в окне.
            self.surface.set_fill(Some(KFill { paint: rgb::Color::new(0xc8, 0xc8, 0xc8).into(), ..Default::default() }));
            if let Some(r) = to_path(&PathData::rect(i.x, i.y, i.width, i.height)) {
                self.surface.draw_path(&r);
            }
            return;
        };
        let (pw, ph) = image.size();
        let (iw, ih) = (pw.max(1) as f32, ph.max(1) as f32);
        let frame_clip = || to_path(&PathData::rect(i.x, i.y, i.width, i.height));
        let rects: Vec<(f32, f32, f32, f32)> = match i.placement(Some((pw, ph))) {
            ImagePlacement::Frame => match i.fit {
                ImageFit::Cover | ImageFit::Contain => {
                    let sx = i.width / iw;
                    let sy = i.height / ih;
                    let s = if i.fit == ImageFit::Cover { sx.max(sy) } else { sx.min(sy) };
                    let (w, h) = (iw * s, ih * s);
                    vec![(i.x + (i.width - w) / 2.0, i.y + (i.height - h) / 2.0, w, h)]
                }
                _ => vec![(i.x, i.y, i.width, i.height)],
            },
            ImagePlacement::Single { x, y, width, height } => vec![(i.x + x as f32, i.y + y as f32, width as f32, height as f32)],
            ImagePlacement::Tile { width, height } => {
                let (tw, th) = (width as f32, height as f32);
                let (cols, rows) = ((i.width / tw).ceil().max(1.0) as usize, (i.height / th).ceil().max(1.0) as usize);
                // Плиток слишком много — PDF раздуется; тогда одна картинка во всю рамку.
                if cols.saturating_mul(rows) > MAX_PDF_TILES {
                    vec![(i.x, i.y, i.width, i.height)]
                } else {
                    (0..rows).flat_map(|r| (0..cols).map(move |c| (c as f32 * tw, r as f32 * th))).map(|(dx, dy)| (i.x + dx, i.y + dy, tw, th)).collect()
                }
            }
        };
        // «Качество изображений»: в рамке картинка не подробнее, чем нужно.
        let mut image = image;
        if let (Some(ppp), ImagePlacement::Frame) = (self.quality.pixels_per_point(), i.placement(Some((pw, ph)))) {
            let widest = rects.iter().map(|r| r.2).fold(0.0f32, f32::max);
            let target = (widest * ppp).ceil().max(1.0) as u32;
            if target < pw {
                let small = self
                    .res
                    .images
                    .entry((i.media.clone(), edit_key, Some(target)))
                    .or_insert_with(|| source().and_then(|(mime, bytes)| downscaled(&mime, &bytes, target)))
                    .clone();
                if let Some(small) = small {
                    image = small;
                }
            }
        }
        let clip = rects.iter().any(|&(x, y, w, h)| x < i.x - 0.01 || y < i.y - 0.01 || x + w > i.x + i.width + 0.01 || y + h > i.y + i.height + 0.01);
        if clip {
            if let Some(r) = frame_clip() {
                self.surface.push_clip_path(&r, &FillRule::NonZero);
            }
        }
        for (x, y, w, h) in rects {
            let Some(size) = KSize::from_wh(w.max(0.01), h.max(0.01)) else { continue };
            self.surface.push_transform(&KTransform::from_translate(x, y));
            self.surface.draw_image(image.clone(), size);
            self.surface.pop();
        }
        if clip {
            self.surface.pop();
        }
    }

    fn glyphs(&mut self, r: &GlyphRun) {
        let Some(font) = self.font(r.font) else { return };
        if r.glyphs.is_empty() || r.size <= 0.0 {
            return;
        }
        let size = r.size;
        let start = Point::from_xy(r.glyphs[0].x, r.glyphs[0].y);
        let glyphs: Vec<KrillaGlyph> = r
            .glyphs
            .iter()
            .enumerate()
            .map(|(i, g)| {
                // Положение следующего глифа задаёт продвижение: так буквы
                // стоят ровно там же, где в окне (с кернингом и разрядкой).
                let advance = r.glyphs.get(i + 1).map(|n| n.x - g.x).unwrap_or(g.advance);
                let dy = start.y - g.y;
                KrillaGlyph::new(GlyphId::new(g.id as u32), advance / size, 0.0, dy / size, 0.0, g.text_range.clone(), None)
            })
            .collect();
        let color = if self.ink_on_paper { on_paper(r.color) } else { r.color };
        self.surface.set_fill(Some(KFill { paint: rgb_of(color).into(), opacity: norm(color.alpha_f() as f32), rule: FillRule::NonZero }));
        // Контур букв при печати без фона — тем же правилом, что заливка: светлый становится чёрным.
        let outline = r.outline.as_ref().map(|o| {
            let mut o = o.clone();
            if self.ink_on_paper {
                o.color = on_paper(o.color);
            }
            stroke_of(&o)
        });
        self.surface.set_stroke(outline);
        let skew = r.synthetic_italic;
        if skew {
            // Наклон 14° вокруг базовой линии — как синтетический курсив в окне.
            let k = 14f32.to_radians().tan();
            self.surface.push_transform(&KTransform::from_row(1.0, 0.0, -k, 1.0, k * start.y, 0.0));
        }
        self.surface.draw_glyphs(start, &glyphs, font, &r.text, size, false);
        self.surface.set_stroke(None);
        if skew {
            self.surface.pop();
        }
    }

    fn font(&mut self, index: usize) -> Option<Font> {
        let f = self.scene.fonts.get(index)?;
        let key = (Arc::as_ptr(&f.data) as *const u8 as usize, f.index, f.weight);
        self.res
            .fonts
            .entry(key)
            .or_insert_with(|| {
                let data: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(f.data.clone());
                let wght = krilla::text::Tag::new(b"wght");
                Font::new_variable(data.into(), f.index, &[(wght, f.weight as f32)])
            })
            .clone()
    }

    /// Тень группы картинкой: SVG той же группы, где фильтр оставляет только тень.
    fn shadow(&mut self, g: &GroupNode) {
        if g.shadow.is_none() {
            return;
        }
        let mini = Scene { size: self.scene.size, fonts: self.scene.fonts.clone(), nodes: vec![Node::Group(g.clone())] };
        let svg = scene_to_svg(&mini, &self.doc.media, self.fonts, &SvgOptions { id_prefix: "sh".into(), colors: SvgColors::Srgb, ..Default::default() });
        let svg = shadow_only(&svg);
        let Some((image, x, y, w, h)) = rasterize_cropped(&svg, mini.size, SHADOW_SCALE) else { return };
        let Some(size) = KSize::from_wh(w, h) else { return };
        self.surface.push_transform(&KTransform::from_translate(x, y));
        self.surface.draw_image(image, size);
        self.surface.pop();
    }
}

/// Заменить в SVG фильтр «тень + объект» на «только тень»: размытие
/// прозрачности, сдвиг и цвет, без самого объекта.
pub(crate) fn shadow_only(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    // Для чужого SVG (с <feDropShadow>).
    while let Some(start) = rest.find("<feDropShadow ") {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let end = tail.find("/>").map(|e| e + 2).unwrap_or(tail.len());
        let el = &tail[..end];
        let attr = |name: &str| -> String {
            let key = format!(" {name}=\"");
            el.find(&key).and_then(|i| el[i + key.len()..].split('"').next()).unwrap_or("0").to_string()
        };
        out.push_str(&format!(
            r#"<feGaussianBlur in="SourceAlpha" stdDeviation="{}"/><feOffset dx="{}" dy="{}" result="b"/><feFlood flood-color="{}" flood-opacity="{}"/><feComposite in2="b" operator="in"/>"#,
            attr("stdDeviation"),
            attr("dx"),
            attr("dy"),
            attr("flood-color"),
            attr("flood-opacity")
        ));
        rest = &tail[end..];
    }
    out.push_str(rest);
    out.replace(mk_render::SHADOW_FILTER_MERGE, "")
}

/// Растрировать SVG и обрезать прозрачные края. Возвращает картинку и её
/// место в точках слайда.
fn rasterize_cropped(svg: &str, size: Size, scale: f32) -> Option<(Image, f32, f32, f32, f32)> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).ok()?;
    let (pw, ph) = ((size.width as f32 * scale).ceil() as u32, (size.height as f32 * scale).ceil() as u32);
    let mut pixmap = tiny_skia::Pixmap::new(pw, ph)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let (mut x0, mut y0, mut x1, mut y1) = (pw, ph, 0u32, 0u32);
    let data = pixmap.data();
    for y in 0..ph {
        for x in 0..pw {
            if data[((y * pw + x) * 4 + 3) as usize] != 0 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (cw, ch) = (x1 - x0, y1 - y0);
    let mut rgba = Vec::with_capacity((cw * ch * 4) as usize);
    for y in y0..y1 {
        for x in x0..x1 {
            // tiny-skia хранит цвета, умноженные на прозрачность.
            let c = pixmap.pixel(x, y)?.demultiply();
            rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
        }
    }
    let image = Image::from_rgba8(rgba, cw, ch);
    Some((image, x0 as f32 / scale, y0 as f32 / scale, cw as f32 / scale, ch as f32 / scale))
}

fn decode_image(mime: &str, bytes: &Arc<[u8]>) -> Option<Image> {
    let data = || -> krilla::Data { (Arc::new(bytes.clone()) as Arc<dyn AsRef<[u8]> + Send + Sync>).into() };
    match mime {
        "image/png" => Image::from_png(data(), true).ok(),
        // Повёрнутый по EXIF JPEG вшиваем прямым: PDF не знает EXIF, рамка уже прямая.
        "image/jpeg" if mk_model::jpeg_needs_turning(bytes) => Image::from_jpeg(mk_model::encode_upright_jpeg(bytes, 92)?.into(), true).ok(),
        "image/jpeg" => Image::from_jpeg(data(), true).ok(),
        "image/gif" => Image::from_gif(data(), true).ok(),
        "image/webp" => Image::from_webp(data(), true).ok(),
        "image/svg+xml" => svg_image(bytes),
        _ => None,
    }
}

/// Картинка, уменьшенная до ширины `width` (пропорции те же). JPEG остаётся
/// JPEG, остальное — PNG (прозрачность сохраняется). SVG не уменьшаем.
fn downscaled(mime: &str, bytes: &[u8], width: u32) -> Option<Image> {
    if mime == "image/svg+xml" {
        return None;
    }
    let mk_model::UprightPicture { image: img, icc_profile } = mk_model::decode_upright_with_profile(bytes)?;
    let height = ((img.height() as f64 * width as f64 / img.width().max(1) as f64).round() as u32).max(1);
    let small = img.resize_exact(width, height, image::imageops::FilterType::Lanczos3);
    if mime == "image/jpeg" {
        Image::from_jpeg(mk_model::encode_jpeg(&small, 85, icc_profile)?.into(), true).ok()
    } else {
        Image::from_png(mk_model::encode_png(&small, icc_profile)?.into(), true).ok()
    }
}

/// SVG-картинку krilla не встраивает — растрируем с запасом по качеству.
fn svg_image(bytes: &[u8]) -> Option<Image> {
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).ok()?;
    let s = tree.size();
    let scale = (2048.0 / s.width().max(s.height())).clamp(0.1, 8.0);
    let (w, h) = ((s.width() * scale).ceil() as u32, (s.height() * scale).ceil() as u32);
    let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1))?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    let png = pixmap.encode_png().ok()?;
    Image::from_png(png.into(), true).ok()
}

fn fill_of(p: &Paint) -> KFill {
    match p {
        Paint::Solid(c) => KFill { paint: rgb_of(*c).into(), opacity: norm(c.alpha_f() as f32), rule: FillRule::NonZero },
        Paint::LinearGradient { x1, y1, x2, y2, stops } => KFill {
            paint: LinearGradient {
                x1: *x1,
                y1: *y1,
                x2: *x2,
                y2: *y2,
                transform: KTransform::identity(),
                spread_method: SpreadMethod::Pad,
                stops: stops.iter().map(|(o, c)| Stop { offset: norm(*o), color: rgb_of(*c).into(), opacity: norm(c.alpha_f() as f32) }).collect(),
                anti_alias: false,
            }
            .into(),
            opacity: NormalizedF32::ONE,
            rule: FillRule::NonZero,
        },
        Paint::RadialGradient { cx, cy, r, stops } => KFill {
            paint: RadialGradient {
                fx: *cx,
                fy: *cy,
                fr: 0.0,
                cx: *cx,
                cy: *cy,
                cr: *r,
                transform: KTransform::identity(),
                spread_method: SpreadMethod::Pad,
                stops: stops.iter().map(|(o, c)| Stop { offset: norm(*o), color: rgb_of(*c).into(), opacity: norm(c.alpha_f() as f32) }).collect(),
                anti_alias: false,
            }
            .into(),
            opacity: NormalizedF32::ONE,
            rule: FillRule::NonZero,
        },
    }
}

/// Объект на листе без фона, как печатает Keynote 14 (замеры kf2, kh2 30.11): у фигур,
/// текстовых блоков и ячеек таблиц пропадает любая заливка, обводка и линии таблиц —
/// чёрные. У диаграмм серии меняет `chart_on_paper` при рисовании; фон и рамка диаграммы —
/// как у фигуры (не замерены: в PPTX они до Keynote не доходят).
fn object_on_paper(object: &SlideObject) -> SlideObject {
    let ink = |stroke: &mut Option<Stroke>| {
        if let Some(stroke) = stroke {
            stroke.color = Color::rgba(0, 0, 0, stroke.color.a);
        }
    };
    let mut object = object.clone();
    match &mut object.content {
        ObjectContent::Shape(shape) => {
            shape.fill = Fill::None;
            ink(&mut shape.stroke);
        }
        ObjectContent::Text(text) => {
            text.fill = Fill::None;
            ink(&mut text.stroke);
        }
        ObjectContent::Group(group) => group.objects = group.objects.iter().map(object_on_paper).collect(),
        ObjectContent::Table(table) => {
            for cell in table.rows.iter_mut().flat_map(|row| row.cells.iter_mut()) {
                cell.fill = Fill::None;
                // Заливка «Выделения по условию» — тоже заливка ячейки: без фона её нет.
                for rule in &mut cell.highlights {
                    rule.fill = None;
                }
                if let Some(borders) = &mut cell.borders {
                    for side in [&mut borders.top, &mut borders.right, &mut borders.bottom, &mut borders.left] {
                        ink(side);
                    }
                }
            }
            ink(&mut table.border);
            ink(&mut table.outline);
            table.alternating_rows = None;
            if let Some(look) = &mut table.look {
                look.body_fill = Fill::None;
                look.header_row_fill = Fill::None;
                look.header_column_fill = Fill::None;
                look.footer_fill = Fill::None;
                ink(&mut look.separator);
            }
        }
        ObjectContent::Chart(chart) => {
            chart.look.background = None;
            ink(&mut chart.look.stroke);
        }
        ObjectContent::Video(video) => ink(&mut video.stroke),
        ObjectContent::WebVideo(wv) => ink(&mut wv.stroke),
        ObjectContent::LiveVideo(lv) => {
            lv.background = None;
            ink(&mut lv.stroke);
        }
        ObjectContent::Image(_) | ObjectContent::Gallery(_) | ObjectContent::Audio(_) => {}
    }
    object
}

/// Серии диаграмм слайда (и в группах): столбцы ли каждая — для печати без фона.
fn collect_chart_bars(objects: &[SlideObject], out: &mut HashMap<ObjectId, Vec<bool>>) {
    for o in objects {
        match &o.content {
            ObjectContent::Chart(c) => {
                let bars = (0..c.series.len()).map(|s| matches!(c.series_kind(s), ChartKind::Column | ChartKind::Bar | ChartKind::StackedColumn | ChartKind::StackedBar)).collect();
                out.insert(o.id.clone(), bars);
            }
            ObjectContent::Group(g) => collect_chart_bars(&g.objects, out),
            _ => {}
        }
    }
}

/// Часть серии диаграммы при печати без фона, как у Keynote (замер kc3/kc4, 30.11):
/// столбцы и полосы остаются своим цветом с тонкой чёрной обводкой; у линий, областей,
/// долей, точек и пузырей заливки нет — только тонкий чёрный контур.
fn chart_on_paper(p: &PathNode, bar: bool) -> PathNode {
    let hairline = (p.fill.is_some() || p.stroke.is_some()).then(|| StrokePaint {
        color: Color::BLACK,
        width: 1.0,
        dash: p.stroke.as_ref().map(|s| s.dash.clone()).unwrap_or_default(),
        round: p.stroke.as_ref().is_some_and(|s| s.round),
        round_join: p.stroke.as_ref().is_some_and(|s| s.round_join),
    });
    PathNode { path: p.path.clone(), fill: if bar { p.fill.clone() } else { None }, stroke: hairline }
}

/// Сетка, оси и деления диаграммы без фона: светлые (цвет текста тёмной темы) на листе — чёрные
/// с той же прозрачностью, поэтому сетка остаётся серой, как у Keynote (замер kc3/kc4, 30.11).
fn chart_frame_on_paper(p: &PathNode) -> PathNode {
    PathNode {
        path: p.path.clone(),
        fill: match &p.fill {
            Some(Paint::Solid(c)) => Some(Paint::Solid(on_paper(*c))),
            other => other.clone(),
        },
        stroke: p.stroke.as_ref().map(|s| StrokePaint { color: on_paper(s.color), ..s.clone() }),
    }
}

/// Цвет текста на белом листе: светлый, который на бумаге не виден, — чёрный.
fn on_paper(c: Color) -> Color {
    let light = (0.2126 * c.r as f64 + 0.7152 * c.g as f64 + 0.0722 * c.b as f64) / 255.0 > 0.6;
    if light { Color::rgba(0, 0, 0, c.a) } else { c }
}

/// Цвета документа — числа Display P3; в PDF, как у Keynote, — пересчёт в sRGB.
fn rgb_of(c: Color) -> rgb::Color {
    let c = mk_render::p3_to_srgb(c);
    rgb::Color::new(c.r, c.g, c.b)
}

fn norm(v: f32) -> NormalizedF32 {
    NormalizedF32::new(v.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE)
}

fn rect_path(x: f32, y: f32, w: f32, h: f32) -> krilla::geom::Path {
    to_path(&PathData::rect(x, y, w, h)).expect("прямоугольник")
}

fn to_path(p: &PathData) -> Option<krilla::geom::Path> {
    let mut b = PathBuilder::new();
    for el in &p.0 {
        match *el {
            PathEl::MoveTo(x, y) => b.move_to(x, y),
            PathEl::LineTo(x, y) => b.line_to(x, y),
            PathEl::QuadTo(a, c, x, y) => b.quad_to(a, c, x, y),
            PathEl::CubicTo(a, c, d, e, x, y) => b.cubic_to(a, c, d, e, x, y),
            PathEl::Close => b.close(),
        }
    }
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exif_rotated_jpeg_goes_into_pdf_upright() {
        // Пиксели лежат боком (30×50), EXIF 6 ставит снимок прямо: PDF EXIF не читает, вшиваем прямые 50×30.
        let stored = image::RgbImage::from_fn(30, 50, |x, y| image::Rgb([(x * 8) as u8, (y * 5) as u8, 90]));
        let mut jpeg = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 95);
        image::ImageEncoder::set_icc_profile(&mut encoder, b"fake display p3 profile".to_vec()).unwrap();
        encoder.encode_image(&stored).unwrap();
        let mut app1 = vec![0xFF, 0xE1, 0x00, 34];
        app1.extend(b"Exif\0\0MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0");
        jpeg.splice(2..2, app1);
        let bytes: Arc<[u8]> = jpeg.clone().into();
        assert_eq!(decode_image("image/jpeg", &bytes).unwrap().size(), (50, 30));
        assert_eq!(downscaled("image/jpeg", &jpeg, 25).unwrap().size(), (25, 15));
        // То, что уходит в PDF, несёт прежний цветовой профиль (APP2 «ICC_PROFILE»).
        let upright = mk_model::encode_upright_jpeg(&jpeg, 92).unwrap();
        assert!(upright.windows(12).any(|w| w == b"ICC_PROFILE\0"));
    }

    #[test]
    fn shadow_filter_keeps_only_blurred_offset_alpha() {
        let svg = r##"<filter id="a"><feDropShadow dx="3" dy="4" stdDeviation="5" flood-color="#102030" flood-opacity="0.5"/></filter>"##;
        let out = shadow_only(svg);
        assert!(!out.contains("feDropShadow"));
        assert!(out.contains(r#"<feGaussianBlur in="SourceAlpha" stdDeviation="5"/>"#));
        assert!(out.contains(r#"<feOffset dx="3" dy="4""#));
        assert!(out.contains(r##"flood-color="#102030" flood-opacity="0.5""##));
        assert!(out.starts_with(r#"<filter id="a">"#) && out.ends_with("</filter>"));
    }

    #[test]
    fn shadow_only_strips_source_graphic_from_mk_render_filter_and_keeps_shadow_in_pdf() {
        let mut p = mk_themes::new_presentation(mk_themes::default_theme());
        let mut sl = mk_model::Slide::new(mk_themes::layout_ids::BLANK.into());
        let mut rect = mk_model::SlideObject::shape(
            mk_model::Frame::new(200.0, 200.0, 400.0, 240.0),
            mk_model::ShapeGeometry::Rectangle,
            mk_model::Fill::solid(mk_model::Color::WHITE),
        );
        rect.shadow = Some(mk_model::Shadow {
            color: mk_model::Color::rgba(0, 102, 255, 128),
            offset_x: 0.0,
            offset_y: 16.0,
            blur: 20.0,
            kind: None,
        });
        sl.objects.push(rect);
        p.slides = vec![std::sync::Arc::new(sl)];

        let fonts = mk_render::FontLibrary::bundled_only();
        let doc = mk_model::Document { presentation: p, media: mk_model::MediaLibrary::default() };
        let scene = mk_render::slide_scene(&doc.presentation, &doc.presentation.slides[0], &fonts, &mk_render::SceneOptions::default());
        let svg = scene_to_svg(&scene, &doc.media, &fonts, &SvgOptions { id_prefix: "sh".into(), colors: SvgColors::Srgb, ..Default::default() });
        let only = shadow_only(&svg);
        assert!(!only.contains("feMerge") && !only.contains("SourceGraphic"), "объект должен быть убран из фильтра тени: {only}");
        assert!(only.contains("feFlood") && only.contains(r#"operator="in""#), "цепочка тени должна сохраниться: {only}");

        let cropped = rasterize_cropped(&only, scene.size, SHADOW_SCALE);
        assert!(cropped.is_some(), "тень должна растрироваться в непустую картинку для PDF");

        let pdf = export_pdf(&doc, &fonts, &PdfOptions::default()).expect("экспорт PDF с тенью");
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(pdf.windows(b"/Image".len()).any(|w| w == b"/Image"), "в PDF должна попасть растровая картинка тени");

        // Жёсткая тень с blur = 0, offset = 4 должна также растрироваться и попадать в PDF.
        let mut p_hard = mk_themes::new_presentation(mk_themes::default_theme());
        let mut sl_hard = mk_model::Slide::new(mk_themes::layout_ids::BLANK.into());
        let mut rect_hard = mk_model::SlideObject::shape(
            mk_model::Frame::new(200.0, 200.0, 400.0, 240.0),
            mk_model::ShapeGeometry::Rectangle,
            mk_model::Fill::solid(mk_model::Color::rgb(60, 136, 230)),
        );
        rect_hard.shadow = Some(mk_model::Shadow {
            color: mk_model::Color::rgba(0, 0, 0, 128),
            offset_x: 4.0,
            offset_y: 4.0,
            blur: 0.0,
            kind: None,
        });
        sl_hard.objects.push(rect_hard);
        p_hard.slides = vec![std::sync::Arc::new(sl_hard)];
        let doc_hard = mk_model::Document { presentation: p_hard, media: mk_model::MediaLibrary::default() };
        let scene_hard = mk_render::slide_scene(&doc_hard.presentation, &doc_hard.presentation.slides[0], &fonts, &mk_render::SceneOptions::default());
        let svg_hard = scene_to_svg(&scene_hard, &doc_hard.media, &fonts, &SvgOptions { id_prefix: "sh".into(), colors: SvgColors::Srgb, ..Default::default() });
        let only_hard = shadow_only(&svg_hard);
        assert!(only_hard.contains(r#"stdDeviation="0""#), "blur=0 должен сохраняться: {only_hard}");
        assert!(rasterize_cropped(&only_hard, scene_hard.size, SHADOW_SCALE).is_some(), "жёсткая тень blur=0 должна растрироваться для PDF");
        let pdf_hard = export_pdf(&doc_hard, &fonts, &PdfOptions::default()).expect("экспорт PDF с жёсткой тенью");
        assert!(pdf_hard.windows(b"/Image".len()).any(|w| w == b"/Image"), "жёсткая тень blur=0 должна попасть в PDF");
    }

    fn a4(margins: bool, numbers: bool, name_date: bool) -> PrintSheet {
        PrintSheet { paper: Size::new(842.0, 595.0), margins, slide_numbers: numbers, name_date: name_date.then(|| "Имя - 30 ноября 2026 г.".into()) }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn sheet_with_margins_fits_slide_inside_0_6_inch_and_frames_it_like_keynote() {
        // Замер Keynote 14, A4 альбомом, слайд 960×540: слайд 43.2 84.9875 755.6×425.025, рамка на 0.125 шире.
        let l = sheet_layout(&a4(true, false, false), Size::new(960.0, 540.0));
        assert!(close(l.x, 43.2) && close(l.y, 595.0 - 84.9875 - 425.025) && close(960.0 * l.scale, 755.6), "{l:?}");
        let (fx, fy, fw, fh) = l.frame.expect("рамка при полях");
        assert!(close(fx, 43.075) && close(fw, 755.85) && close(fh, 425.275) && close(fy, l.y - 0.125), "{l:?}");
    }

    #[test]
    fn sheet_footer_reserves_32_points_and_places_labels_like_keynote() {
        // Без полей: низ слайда на 76.69 от низа листа, базовая линия на 13.3, номер посередине.
        let l = sheet_layout(&a4(false, true, false), Size::new(960.0, 540.0));
        assert!(close(595.0 - (l.y + 540.0 * l.scale), 76.69), "{l:?}");
        assert!(close(595.0 - l.baseline, 13.3) && close(l.number_x, 421.0) && l.frame.is_none(), "{l:?}");
        assert!(close(l.name_date_right, 838.0), "{l:?}");
        // С полями всё поднимается на поле.
        let l = sheet_layout(&a4(true, true, true), Size::new(960.0, 540.0));
        assert!(close(595.0 - l.baseline, 56.5) && close(l.name_date_right, 842.0 - 43.2 - 4.0), "{l:?}");
    }

    #[test]
    fn plain_sheet_needs_no_layout() {
        assert!(a4(false, false, false).is_plain());
        assert!(!a4(false, false, true).is_plain());
    }

    #[test]
    fn point_comment_sticky_is_centred_on_its_point_like_keynote() {
        let c = SlideComment { id: CommentId::random(), author: String::new(), created: String::new(), text: "Привет".into(), object: None, x: 480.0, y: 270.0 };
        assert_eq!(sticky_origin(&c, &[]), (360.0, 200.0));
    }
}

/// Обратное аффинное преобразование (определитель не нулевой у любой группы объекта).
fn invert(t: &Transform) -> Transform {
    let det = t.a * t.d - t.b * t.c;
    if det.abs() < 1e-9 {
        return Transform::IDENTITY;
    }
    let (a, b, c, d) = (t.d / det, -t.b / det, -t.c / det, t.a / det);
    Transform { a, b, c, d, e: -(a * t.e + c * t.f), f: -(b * t.e + d * t.f) }
}

/// Обводка сцены → обводка PDF.
fn stroke_of(s: &mk_render::StrokePaint) -> KStroke {
    KStroke {
        paint: rgb_of(s.color).into(),
        width: s.width,
        opacity: norm(s.color.alpha_f() as f32),
        dash: (!s.dash.is_empty()).then(|| StrokeDash { array: s.dash.clone(), offset: 0.0 }),
        line_cap: if s.round { krilla::paint::LineCap::Round } else { Default::default() },
        line_join: if s.round_join { krilla::paint::LineJoin::Round } else { Default::default() },
        ..Default::default()
    }
}
