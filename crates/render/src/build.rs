//! Сборка сцены слайда из модели.
use std::collections::HashSet;

use mk_model::*;

use crate::fonts::{FontLibrary, FontState};
use crate::geometry::{ellipse, line_head_parts, rounded_rect, shape_path};
use crate::image_edit::ImageEdit;
use crate::scene::*;
use crate::text::{fit_scale, layout_text, layout_text_in, FontCollector, TextArea};

pub(crate) mod brush;
mod chart;
mod gallery;
pub use gallery::{GALLERY_DOT_CURRENT, GALLERY_DOT_OTHER, GALLERY_EMPTY_FILL, GALLERY_PROMPT};
pub use chart::{chart_scales, ChartScales};

/// Что скрыть при сборке сцены.
#[derive(Clone, Debug, Default)]
pub struct SceneOptions {
    /// Объекты, которых не должно быть на картинке: например, ещё не
    /// появившиеся при показе или редактируемый сейчас текст.
    pub hidden_objects: HashSet<ObjectId>,
    /// Рисовать подсказки пустых заполнителей («Заголовок слайда»). Как в Keynote,
    /// они нужны только холсту редактора; миниатюры, показ, PDF и PPTX их не рисуют.
    pub prompts: bool,
    /// Строки или столбцы таблицы, которые сейчас тянут на новое место. Только для
    /// холста редактора на время протяжки: такую картинку не кладут в общий запас
    /// картинок слайдов, миниатюр и кадров показа, она живёт в состоянии холста.
    pub lifted_lines: Option<LiftedLines>,
    /// Экспорт с прозрачным фоном (ProRes 4444 / HEVC with Alpha): при `Fill::None`
    /// на слайде фон не заливается непрозрачным цветом темы.
    pub transparent_background: bool,
    /// Холст на время ввода текста: какой слой рисовать вокруг поля ввода.
    pub editing_text: Option<EditingText>,
}

/// Ввод текста в объект: холст рисуется двумя слоями, поле ввода встаёт между ними — как у Keynote,
/// объект остаётся на своём месте в порядке объектов, и объекты выше него не пропадают под полем.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct EditingText {
    pub object: ObjectId,
    pub layer: EditLayer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum EditLayer {
    /// Фон, макет и объекты до редактируемого включительно; сам он — без текста (текст — в поле).
    Below,
    /// Только объекты выше редактируемого, без фона.
    Above,
}

/// Строки или столбцы таблицы, поднятые протяжкой номера или буквы: пока их тянут,
/// таблица рисуется без них и сомкнутой, как в Keynote. Значения формул считаются по целой таблице.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub struct LiftedLines {
    pub object: ObjectId,
    pub axis: LineAxis,
    pub from: usize,
    pub count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, ts_rs::TS)]
#[serde(rename_all = "camelCase")]
pub enum LineAxis {
    Rows,
    Columns,
}

/// Сцена из одной заливки во весь кадр: образцы фонов в инспекторе
/// рисуются тем же кодом, что и фон слайда.
pub fn fill_scene(fill: &Fill, width: f64, height: f64) -> Scene {
    let (w, h) = (width as f32, height as f32);
    let nodes = fill_nodes(fill, &PathData::rect(0.0, 0.0, w, h), w, h);
    Scene { size: Size { width, height }, fonts: Vec::new(), nodes }
}

/// Сцена слайда: фон, украшения макета, объекты слайда снизу вверх.
/// Формулы таблиц считаются в миг открытия документа.
pub fn slide_scene(presentation: &Presentation, slide: &Slide, fonts: &FontLibrary, options: &SceneOptions) -> Scene {
    presentation.in_document(|| slide_scene_now(presentation, slide, fonts, options))
}

fn slide_scene_now(presentation: &Presentation, slide: &Slide, fonts: &FontLibrary, options: &SceneOptions) -> Scene {
    let mut st = fonts.state.lock();
    let mut collector = FontCollector::default();
    let theme = &*presentation.theme;
    let size = presentation.slide_size;
    let (w, h) = (size.width as f32, size.height as f32);
    let layout = presentation.layout_for(slide);

    let mut nodes = Vec::new();
    let background = slide.background.as_ref().or(layout.and_then(|l| l.background.as_ref())).unwrap_or(&theme.background);
    let full = PathData::rect(0.0, 0.0, w, h);
    let editing = options.editing_text.as_ref();
    // Место редактируемого объекта (или его группы) среди объектов слайда.
    let split = editing.and_then(|e| slide.objects.iter().position(|o| o.id == e.object || contains_member(o, &e.object)));
    let above = editing.is_some_and(|e| e.layer == EditLayer::Above);
    if above {
        // Верхний слой прозрачен: под ним — нижний слой и поле ввода.
    } else if options.transparent_background {
        // В режиме прозрачного фона «Нет заливки» (Fill::None) оставляет альфу = 0,
        // а сплошной или градиентный фон рисуется без непрозрачной подложки темы.
        match background {
            Fill::None => {}
            Fill::Solid { color } => {
                if color.a > 0 {
                    nodes.push(Node::Path(PathNode { path: full.clone(), fill: Some(Paint::Solid(*color)), stroke: None }));
                }
            }
            _ => {
                nodes.extend(fill_nodes(background, &full, w, h));
            }
        }
    } else {
        // Нижний слой — всегда сплошной цвет, чтобы у картинки не было прозрачных мест.
        let base = match background {
            Fill::Solid { color } => *color,
            _ => theme.palette.background,
        };
        nodes.push(Node::Path(PathNode { path: full.clone(), fill: Some(Paint::Solid(base)), stroke: None }));
        if !matches!(background, Fill::Solid { .. } | Fill::None) {
            nodes.extend(fill_nodes(background, &full, w, h));
        }
    }

    let mut ctx = Ctx { st: &mut st, fonts: &mut collector, theme, hidden: &options.hidden_objects, tables: slide_tables(&slide.objects), text_clipped: false, hide_overflow: false, lifted: options.lifted_lines.as_ref(), prompts: options.prompts, without_text: editing.map(|e| &e.object) };
    // Номер слайда считает и пропущенные слайды: как в Keynote, номер — место в ленте.
    let number = presentation.slide_index(&slide.id).map(|i| i + 1);
    let magic_text = magic_move_by_text(presentation, slide);
    let decorations = layout.into_iter().flat_map(|l| l.decorations()).filter(|_| !above);
    let own = slide.objects.iter().enumerate().filter(|(i, _)| match (split, above) {
        (Some(at), true) => *i > at,
        (Some(at), false) => *i <= at,
        (None, _) => !above,
    });
    for obj in decorations.chain(own.map(|(_, o)| o)) {
        if options.hidden_objects.contains(&obj.id) {
            continue;
        }
        // Значок аудио виден только на холсте редактора (как в Keynote); в показе, миниатюрах и PDF он скрыт.
        if matches!(obj.content, ObjectContent::Audio(_)) {
            if !options.prompts {
                continue;
            }
            let mut group = ctx.object(obj);
            group.prompt = true;
            nodes.push(Node::Group(group));
            continue;
        }
        if let Some(prompted) = options.prompts.then(|| with_prompt(obj, theme, layout)).flatten() {
            let mut group = ctx.object(&prompted);
            group.prompt = true;
            nodes.push(Node::Group(group));
            continue;
        }
        let mut group = match number.and_then(|n| with_slide_number(obj, n)) {
            Some(numbered) => ctx.object(&numbered),
            None => ctx.object(obj),
        };
        group.text_units = magic_text || slide.builds.iter().any(|b| b.object == obj.id && b.effective_text_animation().is_some());
        nodes.push(Node::Group(group));
    }
    Scene { size, fonts: collector.fonts, nodes }
}

/// Участвует ли слайд в «Волшебном сдвиге» по словам или символам: переход такой
/// у него самого (с него уходим, как у Keynote) или у предыдущего показываемого (в него входим).
fn magic_move_by_text(presentation: &Presentation, slide: &Slide) -> bool {
    let by_text = |s: &Slide| matches!(s.transition.as_ref().map(|t| &t.effect), Some(TransitionEffect::MagicMove { matching, .. }) if !matching.is_object());
    if by_text(slide) {
        return true;
    }
    let Some(i) = presentation.slide_index(&slide.id) else { return false };
    presentation.slides[..i].iter().rev().find(|s| !s.skipped).is_some_and(|s| by_text(s))
}

/// Пустой заполнитель слайда с текстом-подсказкой из того же заполнителя макета.
/// Для остальных объектов и заполнителей без подсказки — `None`.
fn with_prompt(obj: &SlideObject, theme: &Theme, layout: Option<&Layout>) -> Option<SlideObject> {
    if obj.is_empty_text_box() {
        let mut copy = obj.clone();
        let text = copy.text_content_mut()?;
        *text = text.with_text_box_prompt()?;
        return Some(copy);
    }
    if !obj.is_empty_placeholder() {
        return None;
    }
    let source = *theme.placeholder_templates(layout, obj.placeholder?).first()?;
    let prompt = source.text_content().filter(|t| !t.body.is_empty())?;
    let mut copy = obj.clone();
    copy.text_content_mut()?.body = prompt.body.clone();
    Some(copy)
}

/// Значок аудио-объекта на холсте редактора (рисуем сами, по образцу Keynote 14):
/// тёмно-серый круг с белым динамиком и тремя звуковыми дугами.
pub(crate) fn audio_badge_nodes(w: f32, h: f32) -> Vec<Node> {
    let s = w.min(h).max(1.0);
    let ox = (w - s) / 2.0;
    let oy = (h - s) / 2.0;
    let pt = |u: f32, v: f32| (ox + u * s, oy + v * s);
    let mut nodes = Vec::new();
    // Тёмно-серый круг
    let circle = ellipse(ox + s / 2.0, oy + s / 2.0, s / 2.0, s / 2.0);
    nodes.push(Node::Path(PathNode {
        path: circle,
        fill: Some(Paint::Solid(Color::rgb(0x3a, 0x3a, 0x3c))),
        stroke: Some(StrokePaint { color: Color::rgba(0, 0, 0, 0x30), width: (s * 0.015).max(0.75), dash: Vec::new(), round: false, round_join: false }),
    }));
    // Белый корпус динамика (трапеция + прямоугольник слева)
    let (x0, y0) = pt(0.24, 0.41);
    let (x1, y1) = pt(0.36, 0.41);
    let (x2, y2) = pt(0.50, 0.28);
    let (x3, y3) = pt(0.50, 0.72);
    let (x4, y4) = pt(0.36, 0.59);
    let (x5, y5) = pt(0.24, 0.59);
    let speaker = PathData(vec![
        PathEl::MoveTo(x0, y0),
        PathEl::LineTo(x1, y1),
        PathEl::LineTo(x2, y2),
        PathEl::LineTo(x3, y3),
        PathEl::LineTo(x4, y4),
        PathEl::LineTo(x5, y5),
        PathEl::Close,
    ]);
    nodes.push(Node::Path(PathNode { path: speaker, fill: Some(Paint::Solid(Color::WHITE)), stroke: None }));
    // Три звуковые дуги справа от динамика (кубические аппроксимации дуги ±42°)
    let (cx, cy) = pt(0.49, 0.50);
    let sw = (s * 0.042).max(1.2);
    for r_frac in [0.11_f32, 0.20, 0.29] {
        let r = r_frac * s;
        let a = 0.72_f32; // ~41°
        let (sa, ca) = (a.sin(), a.cos());
        let k = (4.0 / 3.0) * (a / 2.0).tan();
        let x_start = cx + r * ca;
        let y_start = cy - r * sa;
        let x_end = cx + r * ca;
        let y_end = cy + r * sa;
        let c1x = x_start + r * k * sa;
        let c1y = y_start + r * k * ca;
        let c2x = x_end + r * k * sa;
        let c2y = y_end - r * k * ca;
        let arc = PathData(vec![PathEl::MoveTo(x_start, y_start), PathEl::CubicTo(c1x, c1y, c2x, c2y, x_end, y_end)]);
        nodes.push(Node::Path(PathNode {
            path: arc,
            fill: None,
            stroke: Some(StrokePaint { color: Color::WHITE, width: sw, dash: Vec::new(), round: true, round_join: false }),
        }));
    }
    nodes
}

/// Заглушка фильма, когда постер-кадр ещё не извлечён.
pub(crate) fn video_placeholder_nodes(w: f32, h: f32) -> Vec<Node> {
    let mut nodes = vec![Node::Path(PathNode { path: PathData::rect(0.0, 0.0, w, h), fill: Some(Paint::Solid(Color::rgb(0x1c, 0x1c, 0x1e))), stroke: None })];
    let d = (w.min(h) * 0.22).clamp(36.0, 120.0);
    let (cx, cy) = (w / 2.0, h / 2.0);
    nodes.push(Node::Path(PathNode {
        path: ellipse(cx, cy, d / 2.0, d / 2.0),
        fill: Some(Paint::Solid(Color::rgba(0xff, 0xff, 0xff, 0x26))),
        stroke: None,
    }));
    let r = d * 0.28;
    let tri = PathData(vec![
        PathEl::MoveTo(cx - r * 0.55, cy - r),
        PathEl::LineTo(cx + r * 1.1, cy),
        PathEl::LineTo(cx - r * 0.55, cy + r),
        PathEl::Close,
    ]);
    nodes.push(Node::Path(PathNode { path: tri, fill: Some(Paint::Solid(Color::rgba(0xff, 0xff, 0xff, 0xd8))), stroke: None }));
    nodes
}

/// Заполнитель «Номер слайда»: знак `#` в тексте заменяется номером слайда.
/// Для остальных объектов — `None`.
fn with_slide_number(obj: &SlideObject, number: usize) -> Option<SlideObject> {
    if obj.placeholder != Some(PlaceholderKind::SlideNumber) {
        return None;
    }
    let mut copy = obj.clone();
    let text = copy.text_content_mut()?;
    let number = number.to_string();
    for run in text.body.paragraphs.iter_mut().flat_map(|p| p.runs.iter_mut()) {
        run.text = run.text.replace('#', &number);
    }
    Some(copy)
}

/// Зазор между объектом и его заголовком или подписью.
const LABEL_GAP: f32 = 6.0;

struct Ctx<'a> {
    st: &'a mut FontState,
    fonts: &'a mut FontCollector,
    theme: &'a Theme,
    /// Скрытые объекты: из группы тоже выпадают.
    hidden: &'a HashSet<ObjectId>,
    /// Таблицы слайда: формулы видят их ячейки по имени.
    tables: Vec<SlideTable<'a>>,
    /// Текст последнего разложенного объекта не поместился в последнюю колонку.
    text_clipped: bool,
    /// Текст фигуры: строки, что не влезли, скрыты.
    hide_overflow: bool,
    /// Поднятые протяжкой строки или столбцы таблицы — их не рисовать.
    lifted: Option<&'a LiftedLines>,
    /// Холст редактора: рисовать подсказки и точки кадров галереи.
    prompts: bool,
    /// Объект, чей текст сейчас набирают: его текст рисует поле ввода.
    without_text: Option<&'a ObjectId>,
}

/// Объект `id` — член группы `obj` (на любой глубине).
fn contains_member(obj: &SlideObject, id: &ObjectId) -> bool {
    match &obj.content {
        ObjectContent::Group(g) => g.objects.iter().any(|m| m.id == *id || contains_member(m, id)),
        _ => false,
    }
}

impl Ctx<'_> {
    fn object(&mut self, obj: &SlideObject) -> GroupNode {
        let f = &obj.frame;
        let (w, h) = (f.width as f32, f.height as f32);
        let transform = Transform::rotate_about(f.rotation as f32, w / 2.0, h / 2.0).then(&Transform::translate(f.x as f32, f.y as f32));
        // Зеркалятся только фигура и картинка; текст остаётся читаемым, как в Keynote.
        let mut visual = Vec::new();
        let mut texts = Vec::new();
        let mut mirror = obj.flip_horizontal || obj.flip_vertical;
        let rect = PathData::rect(0.0, 0.0, w, h);
        self.text_clipped = false;
        match &obj.content {
            ObjectContent::Text(t) => {
                visual.extend(fill_nodes(&t.fill, &rect, w, h));
                visual.extend(stroke_node(&rect, t.stroke.as_ref()));
                texts.extend(self.text(&t.text, 0.0, 0.0, w, h));
            }
            ObjectContent::Shape(s) => {
                let path = shape_path(&s.geometry, w, h);
                let is_line = matches!(s.geometry, ShapeGeometry::Line { .. });
                if !is_line {
                    let fill_v = fill_nodes(&s.fill, &path, w, h);
                    if !fill_v.is_empty() {
                        visual.push(Node::Group(GroupNode {
                            line_draw_part: Some(LineDrawPart::Fill),
                            children: fill_v,
                            ..GroupNode::default()
                        }));
                    }
                }
                let stroke = s.stroke.clone().or_else(|| {
                    // Линия без обводки была бы невидимой.
                    is_line.then(|| Stroke { color: self.theme.palette.text, width: 2.0, dash: DashStyle::Solid })
                });
                let ends = s.geometry.line_ends().map_or([false; 2], |(a, b)| [a != LineEnd::None, b != LineEnd::None]);
                let round_join = s.geometry.uses_round_stroke_join(stroke.as_ref());
                if let Some(st_node) = stroke_node_with_heads_and_join(&path, stroke.as_ref(), ends, round_join) {
                    visual.push(Node::Group(GroupNode {
                        line_draw_part: Some(LineDrawPart::Stroke),
                        children: vec![st_node],
                        ..GroupNode::default()
                    }));
                }
                if let Some(stroke) = &stroke {
                    let head_w = if stroke.dash.is_brush() { brush::head_width(stroke.dash, stroke.width as f32) } else { stroke.width as f32 };
                    if let Some((start_head, end_head)) = line_head_parts(&s.geometry, w, h, head_w) {
                        let push_head = |visual: &mut Vec<Node>, part: Option<crate::geometry::LineHeadPart>, is_start: bool| {
                            let Some(part) = part else { return };
                            let mut hc = Vec::new();
                            if !part.heads.filled.0.is_empty() {
                                let filled = if stroke.dash.is_brush() { brush::brush_head(&part.heads.filled, stroke.dash, stroke.width as f32) } else { part.heads.filled };
                                hc.push(Node::Path(PathNode { path: filled, fill: Some(Paint::Solid(stroke.color)), stroke: None }));
                            }
                            if !part.heads.outlined.0.is_empty() {
                                let solid = Stroke { dash: DashStyle::Solid, ..stroke.clone() };
                                hc.extend(stroke_node(&part.heads.outlined, Some(&solid)));
                            }
                            if !hc.is_empty() {
                                let tag = if is_start {
                                    LineDrawPart::HeadStart { tip_x: part.tip_x, tip_y: part.tip_y, angle_deg: part.angle_deg }
                                } else {
                                    LineDrawPart::HeadEnd { tip_x: part.tip_x, tip_y: part.tip_y, angle_deg: part.angle_deg }
                                };
                                visual.push(Node::Group(GroupNode {
                                    line_draw_part: Some(tag),
                                    children: hc,
                                    ..GroupNode::default()
                                }));
                            }
                        };
                        push_head(&mut visual, start_head, true);
                        push_head(&mut visual, end_head, false);
                    }
                }
                if let Some(text) = &s.text {
                    // Как у Keynote 14.5 (замер 05.12): строки, что не влезли в фигуру, скрыты.
                    self.hide_overflow = true;
                    let tv = self.text(text, 0.0, 0.0, w, h);
                    self.hide_overflow = false;
                    if !tv.is_empty() {
                        texts.push(Node::Group(GroupNode {
                            line_draw_part: Some(LineDrawPart::Text),
                            children: tv,
                            ..GroupNode::default()
                        }));
                    }
                }
            }
            ObjectContent::Image(i) => {
                let (x, y, iw, ih) = match i.crop {
                    Some(c) => {
                        let iw = w / (1.0 - (c.left + c.right) as f32).max(0.01);
                        let ih = h / (1.0 - (c.top + c.bottom) as f32).max(0.01);
                        (-(c.left as f32) * iw, -(c.top as f32) * ih, iw, ih)
                    }
                    None => (0.0, 0.0, w, h),
                };
                let outline = match &i.mask_shape {
                    Some(g) => shape_path(g, w, h),
                    None => rect.clone(),
                };
                visual.push(Node::Group(GroupNode {
                    clip: (i.crop.is_some() || i.mask_shape.is_some()).then(|| outline.clone()),
                    children: vec![Node::Image(ImageNode { media: i.media.clone(), x, y, width: iw, height: ih, fit: ImageFit::Stretch, scale: None, edit: ImageEdit::of(i) })],
                    ..Default::default()
                }));
                visual.extend(stroke_node(&outline, i.stroke.as_ref()));
            }
            ObjectContent::Video(v) => {
                if let Some(poster) = &v.poster {
                    visual.push(Node::Group(GroupNode {
                        clip: Some(rect.clone()),
                        children: vec![Node::Image(ImageNode { media: poster.clone(), x: 0.0, y: 0.0, width: w, height: h, fit: ImageFit::Stretch, scale: None, edit: None })],
                        ..Default::default()
                    }));
                } else {
                    visual.extend(video_placeholder_nodes(w, h));
                }
                visual.extend(stroke_node(&rect, v.stroke.as_ref()));
            }
            ObjectContent::WebVideo(wv) => {
                if let Some(poster) = &wv.poster {
                    visual.push(Node::Group(GroupNode {
                        clip: Some(rect.clone()),
                        children: vec![Node::Image(ImageNode { media: poster.clone(), x: 0.0, y: 0.0, width: w, height: h, fit: ImageFit::Stretch, scale: None, edit: None })],
                        ..Default::default()
                    }));
                } else {
                    visual.extend(video_placeholder_nodes(w, h));
                    let subtitle = wv.title.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or(wv.provider.display_name());
                    texts.extend(self.web_video_placeholder_texts(w, h, wv.provider.display_name(), subtitle));
                }
                visual.extend(stroke_node(&rect, wv.stroke.as_ref()));
            }
            ObjectContent::LiveVideo(lv) => {
                let is_circle = lv.mask == LiveVideoMask::Circle;
                let outline = match lv.mask {
                    LiveVideoMask::Circle => shape_path(&ShapeGeometry::Ellipse, w, h),
                    _ if lv.corner_radius > 0.0 => {
                        shape_path(&ShapeGeometry::RoundedRectangle { corner_radius: lv.corner_radius }, w, h)
                    }
                    _ => rect.clone(),
                };
                // При выключенной камере Keynote 14.5 рисует тёмную карточку с лёгким вертикальным
                // градиентом `#232323 → #181818` (замер кадра Keynote 14.5: верх RGB 34..35, низ 24..25)
                // даже при включённом флажке «Фон» (`lv.background` действует только при живой трансляции).
                let card_bg = Paint::LinearGradient {
                    x1: 0.0,
                    y1: 0.0,
                    x2: 0.0,
                    y2: h,
                    stops: vec![(0.0, Color::rgb(35, 35, 35)), (1.0, Color::rgb(24, 24, 24))],
                };
                let mut inner = vec![Node::Path(PathNode {
                    path: outline.clone(),
                    fill: Some(card_bg),
                    stroke: None,
                })];
                let title = lv.source_name.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or("Камера по умолчанию");
                let (icons, card_texts) = self.live_video_card_parts(w, h, title, is_circle);
                inner.extend(icons);
                inner.extend(card_texts);
                visual.push(Node::Group(GroupNode {
                    clip: Some(outline.clone()),
                    children: inner,
                    ..Default::default()
                }));
                visual.extend(stroke_node(&outline, lv.stroke.as_ref()));
            }
            ObjectContent::Gallery(g) => {
                mirror = false;
                visual.extend(self.gallery_frame(g, w, h));
            }
            ObjectContent::Audio(_) => {
                mirror = false;
                visual.extend(audio_badge_nodes(w, h));
            }
            ObjectContent::Table(t) => {
                mirror = false;
                let outline_top = match &obj.title {
                    Some(title) if t.title_in_outline && title.position == TitlePosition::Top => -(LABEL_GAP + self.text_height(&title.text, w)),
                    _ => 0.0,
                };
                visual.extend(self.table(&obj.id, t, outline_top));
            }
            ObjectContent::Chart(c) => {
                mirror = false;
                visual.extend(self.chart(c, w, h));
            }
            ObjectContent::Group(g) => {
                // Члены группы — в координатах слайда; отражение группы
                // переставляет их, поворот делает общее преобразование.
                mirror = false;
                for member in g.objects.iter().filter(|m| !self.hidden.contains(&m.id)) {
                    let member = mirrored_member(member, obj);
                    let mut node = self.object(&member);
                    node.transform = node.transform.then(&Transform::translate(-f.x as f32, -f.y as f32));
                    visual.push(Node::Group(node));
                }
                // Значок «текст не влез» несут члены, сама группа — нет.
                self.text_clipped = false;
            }
        }
        if obj.placeholder == Some(PlaceholderKind::LiveVideo) && !matches!(obj.content, ObjectContent::LiveVideo(_)) {
            let (icons, card_texts) = self.live_video_card_parts(w, h, "Камера по умолчанию", false);
            visual.extend(icons);
            texts.extend(card_texts);
        }
        if self.without_text == Some(&obj.id) {
            texts.clear();
        }
        let mut children = Vec::new();
        if mirror {
            let flip = Transform::flip(obj.flip_horizontal, obj.flip_vertical, w, h);
            children.push(Node::Group(GroupNode { transform: flip, children: visual, ..Default::default() }));
        } else {
            children.extend(visual);
        }
        children.extend(texts);
        let stroke_pad = match &obj.content {
            ObjectContent::Image(i) => i.stroke.as_ref(),
            ObjectContent::Video(v) => v.stroke.as_ref(),
            ObjectContent::WebVideo(wv) => wv.stroke.as_ref(),
            ObjectContent::LiveVideo(lv) => lv.stroke.as_ref(),
            ObjectContent::Shape(s) if !matches!(s.geometry, ShapeGeometry::Line { .. }) => s.stroke.as_ref(),
            ObjectContent::Text(t) => t.stroke.as_ref(),
            _ => None,
        }
        .map_or(0.0, |s| (s.width as f32 / 2.0).max(0.0));
        if let Some(r) = &obj.reflection {
            // Отражение как в Keynote 14.5: всегда лежит горизонтально («полом») под реальной
            // нижней точкой объекта с зазором 1 pt; высота затухания — 38,5 % видимой высоты, но
            // не больше 118 pt (замерено на 12 фигурах, овалах, картинках и текстах Keynote 14.5).
            const REFLECTION_GAP: f32 = 1.0;
            const REFLECTION_RATIO: f32 = 0.385;
            const REFLECTION_MAX_HEIGHT: f32 = 118.0;

            let opacity = r.opacity.clamp(0.0, 1.0) as f32;
            let rotated = obj.frame.rotation.rem_euclid(360.0).abs() > 1e-4
                && (obj.frame.rotation.rem_euclid(360.0) - 360.0).abs() > 1e-4;
            let fallback_box = |tf: &Transform| -> (f32, f32, f32, f32) {
                let corners = [
                    tf.apply(-stroke_pad, -stroke_pad),
                    tf.apply(w + stroke_pad, -stroke_pad),
                    tf.apply(-stroke_pad, h + stroke_pad),
                    tf.apply(w + stroke_pad, h + stroke_pad),
                ];
                let min_x = corners.iter().map(|c| c.0).fold(f32::INFINITY, f32::min);
                let min_y = corners.iter().map(|c| c.1).fold(f32::INFINITY, f32::min);
                let max_x = corners.iter().map(|c| c.0).fold(f32::NEG_INFINITY, f32::max);
                let max_y = corners.iter().map(|c| c.1).fold(f32::NEG_INFINITY, f32::max);
                (min_x, min_y, max_x, max_y)
            };

            // Для чистого текстового блока без заливки и обводки Keynote строит пол и высоту
            // отражения по полной ширине текстовой рамки `0..w` и реальным метрикам строк текста
            // (при повороте пустой край рамки участвует в нижней и верхней точках).
            let plain_text = matches!(
                &obj.content,
                ObjectContent::Text(t) if matches!(t.fill, Fill::None) && t.stroke.is_none()
            );
            let bounds_for = |tf: &Transform, st: &mut FontState, fonts: &[SceneFont]| -> (f32, f32, f32, f32) {
                if plain_text {
                    if let Some((lx0, ly0, lx1, ly1)) =
                        nodes_transformed_bounds(&children, &Transform::IDENTITY, st, fonts)
                    {
                        let bx0 = lx0.min(0.0);
                        let bx1 = lx1.max(w);
                        let corners = [
                            tf.apply(bx0, ly0),
                            tf.apply(bx1, ly0),
                            tf.apply(bx0, ly1),
                            tf.apply(bx1, ly1),
                        ];
                        let min_x = corners.iter().map(|c| c.0).fold(f32::INFINITY, f32::min);
                        let min_y = corners.iter().map(|c| c.1).fold(f32::INFINITY, f32::min);
                        let max_x = corners.iter().map(|c| c.0).fold(f32::NEG_INFINITY, f32::max);
                        let max_y = corners.iter().map(|c| c.1).fold(f32::NEG_INFINITY, f32::max);
                        return (min_x, min_y, max_x, max_y);
                    }
                }
                nodes_transformed_bounds(&children, tf, st, fonts).unwrap_or_else(|| fallback_box(tf))
            };

            let reflected = if rotated {
                if let Some(inv_tf) = invert_transform(&transform) {
                    let (w_min_x, w_min_y, w_max_x, w_max_y) =
                        bounds_for(&transform, self.st, &self.fonts.fonts);
                    let vis_h = (w_max_y - w_min_y).max(1.0);
                    let fade_h = (vis_h * REFLECTION_RATIO).min(REFLECTION_MAX_HEIGHT);
                    let floor_y = w_max_y + REFLECTION_GAP;
                    let flip_world = Transform { d: -1.0, f: 2.0 * w_max_y + REFLECTION_GAP, ..Transform::IDENTITY };
                    let inner = GroupNode {
                        transform: transform.then(&flip_world),
                        children: children.clone(),
                        ..Default::default()
                    };
                    GroupNode {
                        transform: inv_tf,
                        fade: Some(Fade {
                            x: w_min_x - 1.0,
                            width: (w_max_x - w_min_x + 2.0).max(1.0),
                            y_from: floor_y,
                            y_to: floor_y + fade_h,
                            opacity,
                        }),
                        children: vec![Node::Group(inner)],
                        ..Default::default()
                    }
                } else {
                    let bottom = h + stroke_pad;
                    let fade_h = ((h + 2.0 * stroke_pad) * REFLECTION_RATIO).min(REFLECTION_MAX_HEIGHT);
                    let flip = Transform { d: -1.0, f: 2.0 * bottom + REFLECTION_GAP, ..Transform::IDENTITY };
                    GroupNode {
                        transform: flip,
                        fade: Some(Fade {
                            x: -w - stroke_pad,
                            width: 3.0 * w + 2.0 * stroke_pad,
                            y_from: bottom,
                            y_to: bottom - fade_h,
                            opacity,
                        }),
                        children: children.clone(),
                        ..Default::default()
                    }
                }
            } else {
                let (l_min_x, l_min_y, l_max_x, l_max_y) =
                    bounds_for(&Transform::IDENTITY, self.st, &self.fonts.fonts);
                let vis_h = (l_max_y - l_min_y).max(1.0);
                let fade_h = (vis_h * REFLECTION_RATIO).min(REFLECTION_MAX_HEIGHT);
                let flip = Transform { d: -1.0, f: 2.0 * l_max_y + REFLECTION_GAP, ..Transform::IDENTITY };
                GroupNode {
                    transform: flip,
                    fade: Some(Fade {
                        x: l_min_x - 1.0,
                        width: (l_max_x - l_min_x + 2.0).max(1.0),
                        y_from: l_max_y,
                        y_to: l_max_y - fade_h,
                        opacity,
                    }),
                    children: children.clone(),
                    ..Default::default()
                }
            };
            children.insert(0, Node::Group(reflected));
        }
        children.extend(self.labels(obj, w, h));
        // Контактная и искривлённая тень — своя размытая фигура под объектом; обычная — фильтром группы.
        let mut shadow = obj.shadow.clone();
        if let Some(node) = shadow.as_ref().and_then(|s| keynote_shadow_node(s, w, h, stroke_pad)) {
            children.insert(0, node);
            shadow = None;
        }
        GroupNode { object: Some(obj.id.clone()), transform, opacity: obj.opacity as f32, shadow, text_clipped: self.text_clipped, children, ..Default::default() }
    }

    /// Раскладка карточки выключенной камеры, как в Keynote 14.5:
    /// внизу кружок с перечёркнутой камерой (`h - 70`), строго над ним с зазором 18 пт —
    /// многострочные «Камера по умолчанию» и «Видео выключено» (без наезда в узких 4:3/2:3);
    /// белый силуэт человека показывается только на крупных карточках (`min(w,h) >= 420`).
    fn live_video_card_parts(&mut self, w: f32, h: f32, title: &str, is_circle: bool) -> (Vec<Node>, Vec<Node>) {
        let badge_scale = (w.min(h) / 180.0).clamp(0.45, 1.0);
        let cr = 32.0 * badge_scale;
        let cy = h - 70.0 * badge_scale;
        let circle_top = cy - cr;

        let font_scale = (w.min(h) / 240.0).clamp(0.5, 1.0) as f64;
        let title_sz = (26.0 * font_scale).clamp(13.0, 26.0);
        let sub_sz = (22.5 * font_scale).clamp(11.0, 22.5);
        let line = |text: &str, size: f64, weight: u16, color: Color, leading: f64| {
            let mut t = TextContent::new(TextRole::Label, text);
            t.char_style.font_size = Some(size);
            t.char_style.font_weight = Some(weight);
            t.char_style.color = Some(color);
            t.paragraph_style.align = Some(TextAlign::Center);
            t.paragraph_style.bullet = None;
            t.paragraph_style.space_before = Some(0.0);
            t.paragraph_style.space_after = Some(0.0);
            t.paragraph_style.line_spacing_rule = Some(LineSpacingRule::Exactly);
            t.paragraph_style.line_spacing = Some(size * leading);
            t.insets = Insets::uniform(0.0);
            t.vertical_align = VerticalAlign::Top;
            t
        };

        let pad_x = if is_circle {
            (w * 0.16).max(20.0)
        } else {
            (w * 0.12).clamp(16.0, 44.0)
        };
        let text_w = (w - 2.0 * pad_x).max(40.0);

        // В Keynote 14.5 «Камера по умолчанию» не отрывает предлог «по» от «умолчанию» (NBSP):
        // на широких карточках 1 строка, на квадрате/круге — «Камера / по умолчанию»,
        // на узкой 2:3 — «Камера / по / умолчанию».
        let title_leading = 1.42;
        let sub_leading = 1.18;
        let single_line_h = self.text_height(&line("Камера", title_sz, 700, Color::rgb(242, 242, 242), title_leading), 1000.0);
        let title_str = if title == "Камера по умолчанию"
            && self.text_height(&line(title, title_sz, 700, Color::rgb(242, 242, 242), title_leading), text_w) > single_line_h * 1.4
        {
            if self.text_height(&line("по умолчанию", title_sz, 700, Color::rgb(242, 242, 242), title_leading), text_w) <= single_line_h * 1.4 {
                "Камера\nпо умолчанию"
            } else {
                "Камера\nпо\nумолчанию"
            }
        } else {
            title
        };
        let title_tc = line(title_str, title_sz, 700, Color::rgb(242, 242, 242), title_leading);
        let sub_tc = line("Видео выключено", sub_sz, 500, Color::rgb(172, 172, 172), sub_leading);
        let title_h = self.text_height(&title_tc, text_w);
        let sub_h = self.text_height(&sub_tc, text_w);

        let gap_badge = 18.0 * badge_scale;
        let gap_lines = 5.0 * badge_scale;
        let sub_y = (circle_top - gap_badge - sub_h).max(4.0);
        let title_y = (sub_y - gap_lines - title_h).max(4.0);

        let show_silhouette = w.min(h) >= 420.0 && title_y >= 150.0;
        let icons = camera_card_icons(w, h, cy, badge_scale, show_silhouette.then_some(title_y));
        let mut texts = self.text(&title_tc, pad_x, title_y, text_w, title_h + 4.0);
        texts.extend(self.text(&sub_tc, pad_x, sub_y, text_w, sub_h + 4.0));
        (icons, texts)
    }

    /// Подписи карточки «Видео из интернета», когда постер не загружен (например, в офлайне).
    fn web_video_placeholder_texts(&mut self, w: f32, h: f32, provider: &str, subtitle: &str) -> Vec<Node> {
        let sz = (w.min(h) * 0.045).clamp(13.0, 22.0) as f64;
        let line = |text: &str, size: f64, weight: u16, color: Color| {
            let mut t = TextContent::new(TextRole::Label, text);
            t.char_style.font_size = Some(size);
            t.char_style.font_weight = Some(weight);
            t.char_style.color = Some(color);
            t.paragraph_style.align = Some(TextAlign::Center);
            t.paragraph_style.bullet = None;
            t.insets = Insets::uniform(0.0);
            t.vertical_align = VerticalAlign::Middle;
            t
        };
        let d = (w.min(h) * 0.22).clamp(36.0, 120.0);
        let y0 = (h / 2.0 + d / 2.0 + 12.0).min(h - (sz as f32) * 3.0).max(8.0);
        let pad = (w * 0.06).max(12.0);
        let tw = (w - 2.0 * pad).max(40.0);
        let mut out = self.text(&line(provider, sz, 600, Color::rgb(235, 235, 235)), pad, y0, tw, (sz as f32) * 1.6);
        if subtitle != provider {
            out.extend(self.text(&line(subtitle, (sz * 0.82).max(11.0), 400, Color::rgb(168, 168, 174)), pad, y0 + (sz as f32) * 1.5, tw, (sz as f32) * 1.5));
        }
        out
    }

    /// «Заголовок» и «Подпись» объекта — строки по его ширине: заголовок над объектом
    /// (или под ним), подпись под объектом и под нижним заголовком.
    fn labels(&mut self, obj: &SlideObject, w: f32, h: f32) -> Vec<Node> {
        const GAP: f32 = LABEL_GAP;
        let mut nodes = Vec::new();
        let mut below = h + GAP;
        if let Some(t) = &obj.title {
            let th = self.text_height(&t.text, w);
            let y = match t.position {
                TitlePosition::Top => -GAP - th,
                TitlePosition::Bottom => {
                    let y = below;
                    below += th + GAP;
                    y
                }
            };
            nodes.extend(self.text(&t.text, 0.0, y, w, th));
        }
        // У галереи под подписью — точки кадров (в редакторе). На показе у каждого кадра своя подпись,
        // в его части `iK`, а нетронутой заготовки «Подпись» нет (Keynote 14.5, k61, k62).
        match &obj.content {
            ObjectContent::Gallery(g) if !self.prompts && g.caption_per_image && !g.images.is_empty() && !g.transition.is_none() => {
                for k in (0..g.images.len()).rev() {
                    if let Some(c) = mk_model::gallery_show_caption(obj, g, k) {
                        let ch = self.text_height(&c, w);
                        let children = self.text(&c, 0.0, below, w, ch);
                        nodes.push(Node::Group(GroupNode { chart_part: Some(ChartPart::GalleryImage(k as u32)), children, ..Default::default() }));
                    }
                }
            }
            _ => {
                let shown = match &obj.content {
                    ObjectContent::Gallery(g) if !self.prompts => mk_model::gallery_show_caption(obj, g, g.current_index()),
                    _ => obj.caption.clone(),
                };
                if let Some(c) = &shown {
                    // Нетронутая заготовка галереи в редакторе — подсказка «Подпись», на показе её нет.
                    if matches!(obj.content, ObjectContent::Gallery(_)) && c.body.is_empty() {
                        let hint = TextContent { body: mk_model::gallery_caption_text("Подпись").body, ..c.clone() };
                        let ch = self.text_height(&hint, w);
                        let children = self.text(&hint, 0.0, below, w, ch);
                        nodes.push(Node::Group(GroupNode { prompt: true, children, ..Default::default() }));
                        below += ch;
                    } else {
                        let ch = self.text_height(c, w);
                        nodes.extend(self.text(c, 0.0, below, w, ch));
                        below += ch;
                    }
                }
            }
        }
        if let ObjectContent::Gallery(g) = &obj.content {
            nodes.extend(self.gallery_dots(g, w, below));
        }
        nodes
    }

    /// Высота текста шириной `w` вместе с отступами — без ограничения по высоте.
    fn text_height(&mut self, content: &TextContent, w: f32) -> f32 {
        let ins = &content.insets;
        let area_w = (w - (ins.left + ins.right) as f32).max(1.0);
        let mut probe = FontCollector::default();
        layout_text(self.st, self.theme, content, area_w, 1.0e6, 1.0, &mut probe).height + (ins.top + ins.bottom) as f32
    }

    /// Текст в прямоугольнике (x, y, w, h) с учётом отступов, выравнивания и автоподбора.
    fn text(&mut self, content: &TextContent, x: f32, y: f32, w: f32, h: f32) -> Vec<Node> {
        self.text_wrapping(content, x, y, w, h, true)
    }

    /// Текст в прямоугольнике; `wrap = false` — без переноса строк (ячейка таблицы).
    fn text_wrapping(&mut self, content: &TextContent, x: f32, y: f32, w: f32, h: f32, wrap: bool) -> Vec<Node> {
        if content.body.is_empty() {
            return Vec::new();
        }
        let ins = &content.insets;
        let area_w = (w - (ins.left + ins.right) as f32).max(1.0);
        let area_h = (h - (ins.top + ins.bottom) as f32).max(0.0);
        let fit = fit_scale(self.st, self.theme, content, area_w, area_h);
        let area = TextArea { width: area_w, height: area_h, scale: fit, wrap, hide_overflow: self.hide_overflow };
        let laid = layout_text_in(self.st, self.theme, content, area, self.fonts);
        self.text_clipped |= laid.clipped;
        let free = area_h - laid.height;
        let dy = match content.vertical_align {
            VerticalAlign::Top => 0.0,
            VerticalAlign::Middle => free / 2.0,
            VerticalAlign::Bottom => free,
        };
        let (ox, oy) = (x + ins.left as f32, y + ins.top as f32 + dy);
        laid.paragraphs
            .into_iter()
            .enumerate()
            .map(|(i, mut nodes)| {
                shift(&mut nodes, ox, oy);
                Node::Group(GroupNode { paragraph: Some(i as u32), children: nodes, ..Default::default() })
            })
            .collect()
    }

    /// Таблица: заливки ячеек, линии сетки по частям, рамки ячеек, текст по
    /// формату данных (флажок и звёзды — рисунком), контур. `outline_top` —
    /// верх контура (выше нуля, если контур охватывает заголовок).
    fn table(&mut self, id: &ObjectId, t: &TableObject, outline_top: f32) -> Vec<Node> {
        let lifted = self.lifted.filter(|l| &l.object == id);
        let lifted_on = |axis: LineAxis, i: usize| lifted.is_some_and(|l| l.axis == axis && (l.from..l.from + l.count).contains(&i));
        // Поднятые строки и столбцы — нулевой ширины: таблица смыкается.
        let edges = |sizes: Vec<f32>, axis: LineAxis| -> Vec<f32> {
            std::iter::once(0.0).chain(sizes.into_iter().enumerate().scan(0.0, |acc, (i, size)| {
                if !lifted_on(axis, i) {
                    *acc += size;
                }
                Some(*acc)
            })).collect()
        };
        let col_x = edges(t.columns.iter().map(|w| *w as f32).collect(), LineAxis::Columns);
        let row_y = edges(t.rows.iter().map(|r| r.height as f32).collect(), LineAxis::Rows);
        let (rows, cols) = (t.rows.len(), t.columns.len());
        let layout = t.layout();
        let values = t.values_on_slide(id, &self.tables);
        let mut fills = Vec::new();
        let mut marks = Vec::new();
        let mut texts = Vec::new();
        for p in &layout.places {
            if lifted_on(LineAxis::Rows, p.r) && lifted_on(LineAxis::Rows, p.r_end - 1) || lifted_on(LineAxis::Columns, p.c) && lifted_on(LineAxis::Columns, p.c_end - 1) {
                continue;
            }
            let cell = &t.rows[p.r].cells[p.index];
            let (x, y) = (col_x[p.c], row_y[p.r]);
            let (w, h) = (col_x[p.c_end] - x, row_y[p.r_end] - y);
            let rect = PathData::rect(0.0, 0.0, w, h);
            // Заливка, текст и значок ячейки — в группах с её местом: показ таблицы по строкам,
            // столбцам и ячейкам проявляет их; линии видны все сразу.
            let place = [p.r as u32, p.c as u32];
            let in_cell = |children: Vec<Node>| (!children.is_empty()).then(|| Node::Group(GroupNode { cell: Some(place), children, ..Default::default() }));
            let cell_fill: Vec<Node> = fill_nodes(&t.effective_fill(&values, p.r, p.c, cell), &rect, w, h)
                .into_iter()
                .map(|mut n| {
                    shift_node(&mut n, x, y);
                    n
                })
                .collect();
            fills.extend(in_cell(cell_fill));
            let content = t.effective_text(&values, p.r, p.c, cell);
            match t.cell_display(&values, p.r, p.c, cell) {
                // Как в Keynote, текст не вылезает за край ячейки: что не влезло — обрезано.
                CellValue::Text(_) => texts.extend(in_cell(self.text_wrapping(&content, x, y, w, h, !cell.no_wrap)).map(|mut g| {
                    if let Node::Group(g) = &mut g {
                        g.clip = Some(PathData::rect(x, y, w, h));
                    }
                    g
                })),
                value => marks.extend(in_cell(self.cell_mark(&content, &value, x, y, w, h))),
            }
        }
        let lines = table_lines(t, &layout, &col_x, &row_y);
        let mut out: Vec<Node> = fills.into_iter().chain(lines).chain(marks).chain(texts).collect();
        let (w, h) = (col_x[cols], row_y[rows]);
        out.extend(stroke_node(&PathData::rect(0.0, outline_top, w, h - outline_top), t.outline.as_ref()));
        out
    }

    /// Флажок или звёзды в ячейке — по выравниванию первого абзаца, по высоте — по середине.
    fn cell_mark(&mut self, content: &TextContent, value: &CellValue, x: f32, y: f32, w: f32, h: f32) -> Vec<Node> {
        let cascade = TextStyleCascade::new(self.theme, content);
        let style = cascade.run(&content.char_style);
        let para = content.body.paragraphs.first().map(|p| cascade.paragraph_of(p)).unwrap_or_else(|| cascade.paragraph(&content.paragraph_style));
        let size = (style.font_size as f32 * 0.8).max(4.0);
        let color = style.color;
        let ins = &content.insets;
        let (left, right) = (x + ins.left as f32, x + w - ins.right as f32);
        let cy = y + h / 2.0;
        let place = |width: f32| match para.align {
            TextAlign::Center => (left + right - width) / 2.0,
            TextAlign::Right => right - width,
            _ => left,
        };
        match value {
            CellValue::Checkbox(on) => {
                let x0 = place(size);
                let bx = PathData::rect(x0, cy - size / 2.0, size, size);
                let accent = self.theme.palette.accents.first().copied().unwrap_or(color);
                let mut nodes = Vec::new();
                if *on {
                    nodes.push(Node::Path(PathNode { path: bx, fill: Some(Paint::Solid(accent)), stroke: None }));
                    let mut tick = PathData::default();
                    tick.0.push(PathEl::MoveTo(x0 + size * 0.2, cy));
                    tick.0.push(PathEl::LineTo(x0 + size * 0.42, cy + size * 0.22));
                    tick.0.push(PathEl::LineTo(x0 + size * 0.8, cy - size * 0.25));
                    nodes.push(Node::Path(PathNode { path: tick, fill: None, stroke: Some(StrokePaint { color: Color::WHITE, width: size * 0.12, dash: Vec::new(), round: false, round_join: false }) }));
                } else {
                    nodes.push(Node::Path(PathNode { path: bx, fill: None, stroke: Some(StrokePaint { color, width: (size * 0.08).max(1.0), dash: Vec::new(), round: false, round_join: false }) }));
                }
                nodes
            }
            CellValue::Stars(n) => {
                let gap = size * 0.2;
                let x0 = place(size * 5.0 + gap * 4.0);
                let star = shape_path(&ShapeGeometry::Star { points: 5, inner_ratio: 0.45 }, size, size);
                (0..5u8).map(|i| {
                    let sx = x0 + i as f32 * (size + gap);
                    if i < *n {
                        let mut path = star.clone();
                        shift_path(&mut path, sx, cy - size / 2.0);
                        Node::Path(PathNode { path, fill: Some(Paint::Solid(color)), stroke: None })
                    } else {
                        // Пустая звезда в Keynote — точка.
                        let d = size * 0.18;
                        let mut path = shape_path(&ShapeGeometry::Ellipse, d, d);
                        shift_path(&mut path, sx + size / 2.0 - d / 2.0, cy - d / 2.0);
                        Node::Path(PathNode { path, fill: Some(Paint::Solid(color)), stroke: None })
                    }
                }).collect()
            }
            CellValue::Error(_) => error_sign(size * 0.92, (x + x + w) / 2.0, cy),
            CellValue::Text(_) => Vec::new(),
        }
    }
}

/// Значок ошибки формулы, как в Keynote: красный треугольник с белым «!» по центру ячейки.
/// Тень Keynote особого вида — размытая фигура в координатах объекта (w × h).
/// Контактная: пятно-эллипс на «полу» у нижнего края, сжатое «Перспективой».
/// Искривлённая: полоса под нижним краем, край выгнут «Кривизной», размытие небольшое.
fn keynote_shadow_node(s: &Shadow, w: f32, h: f32, pad_stroke: f32) -> Option<Node> {
    let (dx, dy) = (s.offset_x as f32, s.offset_y as f32);
    let left = -pad_stroke;
    let right = w + pad_stroke;
    let eff_w = right - left;
    let bottom = h + pad_stroke;
    let (path, blur, color) = match s.kind? {
        ShadowKind::Contact { perspective } => {
            // Замер Keynote (s53, перспектива 10°, размывание 28): у края почти треть черноты, гаснет за ~10 пт,
            // по бокам выходит за фигуру на ~10 % ширины. «Размывание» Keynote в 3,5 раза мягче нашего.
            // Пара с Keynote (замечание R): по бокам тень длиннее, в центре на ~12 % светлее.
            let ry = ((h + 2.0 * pad_stroke) * (perspective.clamp(0.0, 89.0) as f32).to_radians().tan() / 16.0).max(0.5);
            let mut color = s.color;
            color.a = (color.a as f32 * 0.88).round() as u8;
            (ellipse(w / 2.0, bottom + dy, eff_w * 0.66, ry), s.blur as f32 / 3.5, color)
        }
        ShadowKind::Curved { curve } => {
            // Замер Keynote 14 (01.12, 0/6/12/24 пт рамка `g1-s6-kn-curved-0-6-12pt.png` и стиль № 6 `kn-small-6.png`):
            // «Искривленная тень» провисает у углов (~5,5 пт, мягкое затухание до dy ≈ 12 пт, stdDeviation ≈ 3,4 → blur = 6,8)
            // и заметно выгибается вверх к центру (при −0,12 середина уходит выше нижнего края на ~3,6 пт → чистая белая дуга
            // уже к dy = 3; при −0,50 углы всё ещё дают тень благодаря плавному насыщению формулы).
            let depth: f32 = 5.5;
            let c = curve.clamp(-1.0, 1.0) as f32;
            let lift = if c < 0.0 { 22.0 * c / (1.0 - 5.0 * c) } else { 6.0 * c };
            let mid = (bottom + depth * (1.0 + lift)).max(-pad_stroke + 6.0);
            let top_y = (bottom - 2.0 * depth).min(mid - 4.0).max(-pad_stroke + 2.0);
            let mut p = PathData(vec![
                // Верх и бока прячутся под фигурой с отступом в 1 точку: размытый край не выглядывает сбоку.
                PathEl::MoveTo(left + 1.0, top_y),
                PathEl::LineTo(right - 1.0, top_y),
                PathEl::LineTo(right - 1.0, bottom + depth),
                PathEl::QuadTo(w / 2.0, 2.0 * mid - (bottom + depth), left + 1.0, bottom + depth),
                PathEl::Close,
            ]);
            shift_path(&mut p, dx, dy);
            let mut color = s.color;
            color.a = (color.a as f32 * 0.62).round() as u8;
            (p, 6.8, color)
        }
    };
    // Рамка фильтра — доля размеров содержимого: у тонкой полосы размытие обрезалось бы.
    // Прозрачный прямоугольник с запасом в три размытия раздвигает её.
    let (x0, y0, x1, y1) = path_bounds(&path);
    let pad = 3.0 * blur;
    let room = PathData::rect(x0 - pad, y0 - pad, x1 - x0 + 2.0 * pad, y1 - y0 + 2.0 * pad);
    let curved_group = Node::Group(GroupNode {
        blur,
        children: vec![
            Node::Path(PathNode { path: room, fill: Some(Paint::Solid(Color::TRANSPARENT)), stroke: None }),
            Node::Path(PathNode { path, fill: Some(Paint::Solid(color)), stroke: None }),
        ],
        ..Default::default()
    });
    // Замер Keynote 14 (01.12, 0/6/12/24 пт): ореол по периметру у «Искривленной тени» есть всегда,
    // независимо от наличия и толщины рамки. Нижний край ореола убран на 6 пт вверх под объект,
    // чтобы не заливать прямую полосу под вогнутой дугой в середине нижнего края.
    if matches!(s.kind, Some(ShadowKind::Curved { .. })) {
        let rim_blur = 6.0;
        let rim_pad = 3.0 * rim_blur;
        let top = -pad_stroke;
        let eff_h = (h + 2.0 * pad_stroke - 6.0).max(1.0);
        let rim_room = PathData::rect(left - rim_pad, top - rim_pad, eff_w + 2.0 * rim_pad, eff_h + 2.0 * rim_pad);
        let rim_rect = PathData::rect(left, top, eff_w, eff_h);
        let rim_alpha = (s.color.a as f32 * 0.24).round() as u8;
        let rim_color = Color::rgba(s.color.r, s.color.g, s.color.b, rim_alpha);
        let rim_group = Node::Group(GroupNode {
            blur: rim_blur,
            children: vec![
                Node::Path(PathNode { path: rim_room, fill: Some(Paint::Solid(Color::TRANSPARENT)), stroke: None }),
                Node::Path(PathNode { path: rim_rect, fill: Some(Paint::Solid(rim_color)), stroke: None }),
            ],
            ..Default::default()
        });
        return Some(Node::Group(GroupNode { children: vec![rim_group, curved_group], ..Default::default() }));
    }
    Some(curved_group)
}

/// Габариты контура по его точкам (у кривых — с опорными точками, с запасом).
fn path_bounds(p: &PathData) -> (f32, f32, f32, f32) {
    let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let mut add = |x: f32, y: f32| b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
    for el in &p.0 {
        match *el {
            PathEl::MoveTo(x, y) | PathEl::LineTo(x, y) => add(x, y),
            PathEl::QuadTo(a, b2, x, y) => {
                add(a, b2);
                add(x, y)
            }
            PathEl::CubicTo(a, b2, c, d, x, y) => {
                add(a, b2);
                add(c, d);
                add(x, y)
            }
            _ => {}
        }
    }
    b
}

fn error_sign(size: f32, cx: f32, cy: f32) -> Vec<Node> {
    let h = size * 0.87;
    let (top, bottom) = (cy - h / 2.0, cy + h / 2.0);
    let mut tri = PathData::default();
    tri.0.push(PathEl::MoveTo(cx, top));
    tri.0.push(PathEl::LineTo(cx + size / 2.0, bottom));
    tri.0.push(PathEl::LineTo(cx - size / 2.0, bottom));
    tri.0.push(PathEl::Close);
    // Замер Keynote: ширина значка с обводкой — около кегля, цвет — #EB4F3E.
    let red = Color::rgb(0xEB, 0x4F, 0x3E);
    let stroke = |w: f32| Some(StrokePaint { color: Color::WHITE, width: w, dash: Vec::new(), round: true, round_join: false });
    let mut bar = PathData::default();
    bar.0.push(PathEl::MoveTo(cx, top + h * 0.36));
    bar.0.push(PathEl::LineTo(cx, top + h * 0.66));
    let mut dot = PathData::default();
    dot.0.push(PathEl::MoveTo(cx, top + h * 0.82));
    dot.0.push(PathEl::LineTo(cx, top + h * 0.83));
    vec![
        Node::Path(PathNode { path: tri, fill: Some(Paint::Solid(red)), stroke: Some(StrokePaint { color: red, width: size * 0.08, dash: Vec::new(), round: true, round_join: false }) }),
        Node::Path(PathNode { path: bar, fill: None, stroke: stroke(size * 0.11) }),
        Node::Path(PathNode { path: dot, fill: None, stroke: stroke(size * 0.12) }),
    ]
}

/// Линии таблицы по отрезкам между клетками (какая линия — решает модель);
/// отрезки с одинаковой линией собраны в один путь.
fn table_lines(t: &TableObject, layout: &TableLayout, col_x: &[f32], row_y: &[f32]) -> Vec<Node> {
    let (rows, cols) = (t.rows.len(), t.columns.len());
    let mut groups: Vec<(Stroke, PathData)> = Vec::new();
    let mut put = |s: Option<Stroke>, x0: f32, y0: f32, x1: f32, y1: f32| {
        let Some(s) = s.filter(|s| s.width > 0.0) else { return };
        let i = match groups.iter().position(|(k, _)| *k == s) {
            Some(i) => i,
            None => {
                groups.push((s, PathData::default()));
                groups.len() - 1
            }
        };
        groups[i].1 .0.push(PathEl::MoveTo(x0, y0));
        groups[i].1 .0.push(PathEl::LineTo(x1, y1));
    };
    for row in 0..=rows {
        for col in 0..cols {
            put(t.edge_stroke(layout, TableEdge::Horizontal { row, col }), col_x[col], row_y[row], col_x[col + 1], row_y[row]);
        }
    }
    for col in 0..=cols {
        for row in 0..rows {
            put(t.edge_stroke(layout, TableEdge::Vertical { col, row }), col_x[col], row_y[row], col_x[col], row_y[row + 1]);
        }
    }
    groups.into_iter().filter_map(|(s, path)| stroke_node(&path, Some(&s))).collect()
}

/// Узлы заливки контура `path` в рамке w×h.
fn fill_nodes(fill: &Fill, path: &PathData, w: f32, h: f32) -> Vec<Node> {
    match fill {
        Fill::None => Vec::new(),
        Fill::Solid { color } => vec![Node::Path(PathNode { path: path.clone(), fill: Some(Paint::Solid(*color)), stroke: None })],
        Fill::LinearGradient { angle, stops } => {
            let (s, c) = (*angle as f32).to_radians().sin_cos();
            let half = (c.abs() * w + s.abs() * h) / 2.0;
            let (cx, cy) = (w / 2.0, h / 2.0);
            let paint = Paint::LinearGradient {
                x1: cx - c * half,
                y1: cy - s * half,
                x2: cx + c * half,
                y2: cy + s * half,
                stops: paint_stops(stops),
            };
            vec![Node::Path(PathNode { path: path.clone(), fill: Some(paint), stroke: None })]
        }
        Fill::RadialGradient { stops } => {
            // Последняя точка — в углах рамки, как у Keynote по умолчанию.
            let paint = Paint::RadialGradient { cx: w / 2.0, cy: h / 2.0, r: (w * w + h * h).sqrt() / 2.0, stops: paint_stops(stops) };
            vec![Node::Path(PathNode { path: path.clone(), fill: Some(paint), stroke: None })]
        }
        f @ Fill::Dynamic { .. } => crate::dynamic::dynamic_nodes(f, path, w, h),
        Fill::Image { media, fit, scale, tint } => vec![Node::Group(GroupNode {
            clip: Some(path.clone()),
            children: std::iter::once(Node::Image(ImageNode { media: media.clone(), x: 0.0, y: 0.0, width: w, height: h, fit: *fit, scale: *scale, edit: None }))
                .chain(tint.map(|c| Node::Path(PathNode { path: path.clone(), fill: Some(Paint::Solid(c)), stroke: None })))
                .collect(),
            ..Default::default()
        })],
    }
}

/// Значки карточки камеры: белый силуэт человека (только на крупных карточках,
/// чтобы не теснить подпись) и внизу тёмный кружок с перечёркнутой камерой.
fn camera_card_icons(w: f32, h: f32, cy: f32, badge_scale: f32, silhouette_space_h: Option<f32>) -> Vec<Node> {
    const K: f32 = 0.552_284_8;
    let white = Color::rgb(255, 255, 255);
    let solid = |path: PathData, color: Color| Node::Path(PathNode { path, fill: Some(Paint::Solid(color)), stroke: None });
    let line = |path: PathData| Node::Path(PathNode { path, fill: None, stroke: Some(StrokePaint { color: white, width: 2.5 * badge_scale, dash: Vec::new(), round: false, round_join: false }) });
    let cx = w / 2.0;
    let mut out = Vec::new();
    if let Some(space_h) = silhouette_space_h {
        let s = (0.25 * w.min(h)).min(space_h * 0.65);
        let top = (space_h - s) * 0.52;
        let r = 0.234 * s;
        let (bottom, half, dome) = (top + s, 0.48 * s, 0.43 * s);
        let shoulders = PathData(vec![
            PathEl::MoveTo(cx - half, bottom),
            PathEl::CubicTo(cx - half, bottom - K * dome, cx - K * half, bottom - dome, cx, bottom - dome),
            PathEl::CubicTo(cx + K * half, bottom - dome, cx + half, bottom - K * dome, cx + half, bottom),
            PathEl::Close,
        ]);
        out.push(solid(ellipse(cx, top + r, r, r), white));
        out.push(solid(shoulders, white));
    }
    // Кружок с камерой: корпус, объектив-треугольник и косая черта.
    let k = badge_scale;
    let mut body = rounded_rect(22.0 * k, 16.0 * k, 3.0 * k);
    shift_path(&mut body, cx - 16.0 * k, cy - 8.0 * k);
    let lens = PathData(vec![
        PathEl::MoveTo(cx + 8.0 * k, cy - 3.0 * k),
        PathEl::LineTo(cx + 15.0 * k, cy - 7.0 * k),
        PathEl::LineTo(cx + 15.0 * k, cy + 7.0 * k),
        PathEl::LineTo(cx + 8.0 * k, cy + 3.0 * k),
        PathEl::Close,
    ]);
    let slash = PathData(vec![
        PathEl::MoveTo(cx - 14.0 * k, cy - 14.0 * k),
        PathEl::LineTo(cx + 14.0 * k, cy + 14.0 * k),
    ]);
    out.push(solid(ellipse(cx, cy, 32.0 * k, 32.0 * k), Color::rgb(17, 17, 17)));
    out.push(line(body));
    out.push(line(lens));
    out.push(line(slash));
    out
}

pub(crate) fn stroke_node(path: &PathData, stroke: Option<&Stroke>) -> Option<Node> {
    stroke_node_with_heads_and_join(path, stroke, [false; 2], false)
}

/// Обводка линии или фигуры; `heads` — у какого конца (начало, конец) стоит наконечник.
fn stroke_node_with_heads_and_join(path: &PathData, stroke: Option<&Stroke>, heads: [bool; 2], round_join: bool) -> Option<Node> {
    let s = stroke?;
    if s.width <= 0.0 {
        return None;
    }
    let w = s.width as f32;
    if s.dash.is_brush() {
        return brush::brush_node(path, s.dash, s.color, w, heads);
    }
    let dash = match s.dash {
        DashStyle::Solid => Vec::new(),
        DashStyle::Dash => vec![w * 3.0, w * 2.0],
        DashStyle::Dot => vec![w, w],
        DashStyle::LongDash => vec![w * 8.0, w * 3.0],
        DashStyle::RoundDot => vec![0.0, w * 2.0],
        _ => Vec::new(),
    };
    let round = s.dash == DashStyle::RoundDot;
    Some(Node::Path(PathNode { path: path.clone(), fill: None, stroke: Some(StrokePaint { color: s.color, width: w, dash, round, round_join }) }))
}

fn shift(nodes: &mut [Node], dx: f32, dy: f32) {
    for n in nodes {
        shift_node(n, dx, dy);
    }
}

/// Сдвинуть узел, не добавляя преобразований: координаты глифов остаются
/// в системе объекта (так проще экспорту и агенту).
pub(crate) fn shift_node(node: &mut Node, dx: f32, dy: f32) {
    match node {
        Node::Glyphs(r) => {
            for g in &mut r.glyphs {
                g.x += dx;
                g.y += dy;
            }
        }
        Node::Path(p) => shift_path(&mut p.path, dx, dy),
        Node::Image(i) => {
            i.x += dx;
            i.y += dy;
        }
        Node::Group(g) => {
            if let Some(c) = &mut g.clip {
                shift_path(c, dx, dy);
            }
            shift(&mut g.children, dx, dy);
        }
    }
}

pub(crate) fn shift_path(p: &mut PathData, dx: f32, dy: f32) {
    for el in &mut p.0 {
        *el = match *el {
            PathEl::MoveTo(x, y) => PathEl::MoveTo(x + dx, y + dy),
            PathEl::LineTo(x, y) => PathEl::LineTo(x + dx, y + dy),
            PathEl::QuadTo(a, b, x, y) => PathEl::QuadTo(a + dx, b + dy, x + dx, y + dy),
            PathEl::CubicTo(a, b, c, d, x, y) => PathEl::CubicTo(a + dx, b + dy, c + dx, d + dy, x + dx, y + dy),
            PathEl::Close => PathEl::Close,
        };
    }
}

/// Член группы с учётом отражения самой группы: положение зеркалится
/// относительно центра группы, поворот меняет знак, отражение члена
/// переключается (так же считает разгруппировка в ядре).
fn mirrored_member(member: &SlideObject, group: &SlideObject) -> SlideObject {
    if !group.flip_horizontal && !group.flip_vertical {
        return member.clone();
    }
    let (gx, gy) = group.frame.center();
    let mut m = member.clone();
    let (cx, cy) = m.frame.center();
    let (mut nx, mut ny) = (cx, cy);
    let mut rotation = m.frame.rotation;
    if group.flip_horizontal {
        nx = 2.0 * gx - cx;
        rotation = -rotation;
        m.flip_horizontal = !m.flip_horizontal;
    }
    if group.flip_vertical {
        ny = 2.0 * gy - cy;
        rotation = -rotation;
        m.flip_vertical = !m.flip_vertical;
    }
    shift_object(&mut m, nx - cx, ny - cy);
    m.frame.rotation = rotation.rem_euclid(360.0);
    m
}

/// Сдвинуть объект; у вложенной группы — вместе с её членами.
fn shift_object(o: &mut SlideObject, dx: f64, dy: f64) {
    o.frame.x += dx;
    o.frame.y += dy;
    if let ObjectContent::Group(g) = &mut o.content {
        for m in &mut g.objects {
            shift_object(m, dx, dy);
        }
    }
}

/// Сцена макета для режима «Редактировать макеты»: фон макета и все его
/// объекты (декор и заполнители) как объекты слайда. `None` — нет макета.
pub fn layout_scene(presentation: &Presentation, layout: &LayoutId, fonts: &FontLibrary, options: &SceneOptions) -> Option<Scene> {
    let l = presentation.theme.layout(layout)?;
    let mut surface = Slide::new(l.id.clone());
    surface.id = SlideId(format!("layout:{}", l.id));
    surface.objects = l.objects.clone();
    surface.background = l.background.clone();
    // Декор макета рисуется объектами поверхности, а не второй раз под ней.
    let mut p = presentation.clone();
    let theme = std::sync::Arc::make_mut(&mut p.theme);
    for other in theme.layouts.iter_mut().filter(|x| x.id == l.id) {
        other.objects.clear();
    }
    p.slides.clear();
    Some(slide_scene(&p, &surface, fonts, options))
}

/// Точки краски градиента с учётом маркеров середины.
fn paint_stops(stops: &[GradientStop]) -> Vec<(f32, Color)> {
    mk_model::resolved_gradient_stops(stops).iter().map(|g| (g.offset as f32, g.color)).collect()
}

fn invert_transform(t: &Transform) -> Option<Transform> {
    let det = t.a * t.d - t.b * t.c;
    if !det.is_finite() || det.abs() < 1e-8 {
        return None;
    }
    let inv = 1.0 / det;
    Some(Transform {
        a: t.d * inv,
        b: -t.b * inv,
        c: -t.c * inv,
        d: t.a * inv,
        e: (t.c * t.f - t.d * t.e) * inv,
        f: (t.b * t.e - t.a * t.f) * inv,
    })
}

/// Ограничивающий прямоугольник пути `PathData` в координатах после преобразования `tf`
/// с учётом расширения на половину толщины обводки `pad`.
pub(crate) fn path_transformed_bounds(path: &PathData, tf: &Transform, pad: f32) -> Option<(f32, f32, f32, f32)> {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut touch = |lx: f32, ly: f32| {
        let (x, y) = tf.apply(lx, ly);
        if x < min_x { min_x = x; }
        if x > max_x { max_x = x; }
        if y < min_y { min_y = y; }
        if y > max_y { max_y = y; }
    };
    let mut cur = (0.0f32, 0.0f32);
    let mut start = (0.0f32, 0.0f32);
    for el in &path.0 {
        match *el {
            PathEl::MoveTo(x, y) => {
                touch(x, y);
                cur = (x, y);
                start = (x, y);
            }
            PathEl::LineTo(x, y) => {
                touch(x, y);
                cur = (x, y);
            }
            PathEl::QuadTo(cx, cy, x, y) => {
                let (x0, y0) = cur;
                for i in 1..=16 {
                    let t = i as f32 / 16.0;
                    let u = 1.0 - t;
                    touch(u * u * x0 + 2.0 * u * t * cx + t * t * x, u * u * y0 + 2.0 * u * t * cy + t * t * y);
                }
                cur = (x, y);
            }
            PathEl::CubicTo(c1x, c1y, c2x, c2y, x, y) => {
                let (x0, y0) = cur;
                for i in 1..=16 {
                    let t = i as f32 / 16.0;
                    let u = 1.0 - t;
                    let uu = u * u;
                    let tt = t * t;
                    let px = uu * u * x0 + 3.0 * uu * t * c1x + 3.0 * u * tt * c2x + tt * t * x;
                    let py = uu * u * y0 + 3.0 * uu * t * c1y + 3.0 * u * tt * c2y + tt * t * y;
                    touch(px, py);
                }
                cur = (x, y);
            }
            PathEl::Close => {
                cur = start;
            }
        }
    }
    if min_x.is_finite() {
        Some((min_x - pad, min_y - pad, max_x + pad, max_y + pad))
    } else {
        None
    }
}

/// Ограничивающий прямоугольник списка узлов в мировых координатах после преобразования `tf`.
/// Для текста (`Node::Glyphs`) использует реальные метрики шрифта (`ascent`, `descent`, `gap`).
fn nodes_transformed_bounds(
    nodes: &[Node],
    tf: &Transform,
    st: &mut FontState,
    fonts: &[SceneFont],
) -> Option<(f32, f32, f32, f32)> {
    let mut acc: Option<(f32, f32, f32, f32)> = None;
    let mut merge = |b: (f32, f32, f32, f32)| {
        acc = Some(match acc {
            None => b,
            Some((ax0, ay0, ax1, ay1)) => (ax0.min(b.0), ay0.min(b.1), ax1.max(b.2), ay1.max(b.3)),
        });
    };

    for node in nodes {
        match node {
            Node::Path(p) => {
                if p.fill.is_none() && p.stroke.is_none() {
                    continue;
                }
                let pad = p.stroke.as_ref().map_or(0.0, |s| (s.width * 0.5).max(0.0));
                if let Some(b) = path_transformed_bounds(&p.path, tf, pad) {
                    merge(b);
                }
            }
            Node::Image(img) => {
                let corners = [
                    tf.apply(img.x, img.y),
                    tf.apply(img.x + img.width, img.y),
                    tf.apply(img.x, img.y + img.height),
                    tf.apply(img.x + img.width, img.y + img.height),
                ];
                let x0 = corners.iter().map(|c| c.0).fold(f32::INFINITY, f32::min);
                let y0 = corners.iter().map(|c| c.1).fold(f32::INFINITY, f32::min);
                let x1 = corners.iter().map(|c| c.0).fold(f32::NEG_INFINITY, f32::max);
                let y1 = corners.iter().map(|c| c.1).fold(f32::NEG_INFINITY, f32::max);
                merge((x0, y0, x1, y1));
            }
            Node::Glyphs(run) => {
                let metrics = fonts
                    .get(run.font)
                    .map(|sf| st.line_metrics(sf.id, cosmic_text::Weight(sf.weight)))
                    .unwrap_or(crate::FontLineMetrics::FALLBACK);
                for g in &run.glyphs {
                    let y_top = g.y - run.size * metrics.ascent;
                    let y_bot = g.y + run.size * (metrics.descent + metrics.gap);
                    let corners = [
                        tf.apply(g.x, y_top),
                        tf.apply(g.x + g.advance, y_top),
                        tf.apply(g.x, y_bot),
                        tf.apply(g.x + g.advance, y_bot),
                    ];
                    let x0 = corners.iter().map(|c| c.0).fold(f32::INFINITY, f32::min);
                    let y0 = corners.iter().map(|c| c.1).fold(f32::INFINITY, f32::min);
                    let x1 = corners.iter().map(|c| c.0).fold(f32::NEG_INFINITY, f32::max);
                    let y1 = corners.iter().map(|c| c.1).fold(f32::NEG_INFINITY, f32::max);
                    merge((x0, y0, x1, y1));
                }
            }
            Node::Group(g) => {
                if g.fade.is_some() || g.blur > 0.0 || g.prompt {
                    continue;
                }
                let child_tf = g.transform.then(tf);
                let inner_b = nodes_transformed_bounds(&g.children, &child_tf, st, fonts);
                let bounded = match (&g.clip, inner_b) {
                    (Some(clip), Some(ib)) => {
                        if let Some(cb) = path_transformed_bounds(clip, &child_tf, 0.0) {
                            let ix0 = ib.0.max(cb.0);
                            let iy0 = ib.1.max(cb.1);
                            let ix1 = ib.2.min(cb.2);
                            let iy1 = ib.3.min(cb.3);
                            if ix1 > ix0 && iy1 > iy0 { Some((ix0, iy0, ix1, iy1)) } else { Some(cb) }
                        } else {
                            Some(ib)
                        }
                    }
                    (_, b) => b,
                };
                if let Some(b) = bounded {
                    merge(b);
                }
            }
        }
    }
    acc
}
