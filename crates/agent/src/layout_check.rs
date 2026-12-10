//! Проверка раскладки после правки агента: мелкий маркер, маркер вплотную к тексту,
//! неровные поля текста внутри плашки, текст за краем фигуры или слайда, текст на соседнем объекте.
//!
//! Только предупреждает: ничего не запрещает и не исправляет. Меряет нарисованный текст —
//! контуры букв той же сцены, что рисует слайд ([`mk_render::slide_text_ink`]).
//! Маркеры, отступы и размеры из темы или стиля списка не проверяются: их выбрала тема.
use std::collections::HashSet;

use mk_model::*;
use mk_render::{place_shape_text, slide_text_ink, FontLibrary, InkPiece, InkRect, ObjectTextInk, ParagraphInk};

/// Маркер не меньше этой доли высоты прописных букв текста (символ, номер или картинка).
pub(crate) const MIN_MARKER_TO_CAP: f64 = 0.25;
/// Просвет между маркером и текстом не меньше этой доли кегля.
pub(crate) const MIN_GAP_EM: f64 = 0.3;
/// Допуск выхода букв за край, пт.
const EDGE: f64 = 2.0;
/// Поля текста в плашке неровные, если их разница больше всех трёх: 4 пт, 0,15 кегля
/// и 20 % большего поля. Глазу видно уже 18/12 пт при кегле 24 и 30/17 при 44; шум замера
/// на темах и обычных слайдах — 1–4 пт.
const UNEVEN_PT: f64 = 4.0;
const UNEVEN_EM: f64 = 0.15;
const UNEVEN_SHARE: f64 = 0.2;
/// Текст прижат к верху высокой карточки нарочно, если поле сверху не меньше этой доли бокового.
const TOP_AS_SIDE: f64 = 0.75;
/// Фигура больше этой доли площади слайда — фон, а не плашка (карточка на полслайда — плашка).
const BACKGROUND_SHARE: f64 = 0.7;
/// Наезд на соседний объект глубже этого, пт.
const OVERLAP: f64 = 2.0;

/// Замеры одного объекта — из них складываются предупреждения (и печать для подбора порогов).
#[derive(Clone, Debug, Default)]
pub struct ObjectMeasures {
    pub slide: usize,
    pub object: String,
    /// (абзац, маркер / высота прописных, просвет / кегль); `None` — значения темы, не проверяются.
    pub markers: Vec<(u32, f64, f64, bool)>,
    /// Насколько буквы вышли за рамку по ширине и по высоте, пт (видимая рамка).
    pub beyond_box: (f64, f64),
    /// Скрытые строки текста фигуры.
    pub hidden_lines: bool,
    /// Насколько буквы вышли за слайд, пт.
    pub beyond_slide: f64,
    /// Наезды: (объект, глубина пт).
    pub overlaps: Vec<(String, f64)>,
    /// Поля текста внутри плашки (замер у самой плашки).
    pub plaque: Option<PlaqueMargins>,
}

/// Видимые поля текста внутри плашки, пт: от края плашки до букв всего текста на ней
/// (по высоте — от верха прописных первой строки до базовой линии последней, вместе с картинками
/// и фигурами на плашке; по ширине — только буквы, и только если весь текст по центру).
#[derive(Clone, Debug, Default)]
pub struct PlaqueMargins {
    pub top: f64,
    pub bottom: f64,
    /// `None` — текст не по центру, лево и право не сравниваются.
    pub left_right: Option<(f64, f64)>,
    /// Меньшее боковое поле всего содержимого плашки.
    pub side: f64,
    /// Наибольший кегль текста на плашке.
    pub size: f64,
    /// Выравнивание по высоте, если на плашке только её собственный текст.
    pub own_valign: Option<VerticalAlign>,
}

/// Предупреждения о раскладке объектов, которые правка добавила или изменила.
pub(crate) fn check_edit(before: &Presentation, after: &Presentation, fonts: &FontLibrary) -> Vec<String> {
    let mut out = Vec::new();
    for (i, slide) in after.slides.iter().enumerate() {
        let was = before.slides.iter().find(|s| s.id == slide.id);
        let touched: HashSet<ObjectId> = slide
            .objects
            .iter()
            .filter(|o| was.is_none_or(|w| !w.objects.iter().any(|b| b == *o)))
            .flat_map(|o| ids_in(o))
            .collect();
        if touched.is_empty() {
            continue;
        }
        let mut seen = HashSet::new();
        for m in measure_slide(after, slide, i + 1, fonts, Some(&touched)) {
            warnings(&m, slide, &mut seen, &mut out);
        }
    }
    out
}

/// Замеры всех объектов слайда с текстом (для подбора порогов по темам и макетам).
#[doc(hidden)]
pub fn measure_all(presentation: &Presentation, fonts: &FontLibrary) -> Vec<ObjectMeasures> {
    let mut all = Vec::new();
    for (i, slide) in presentation.slides.iter().enumerate() {
        all.extend(measure_slide(presentation, slide, i + 1, fonts, None));
    }
    all
}

/// Предупреждения по всем объектам презентации (как после правки, где тронуто всё).
#[doc(hidden)]
pub fn check_all(presentation: &Presentation, fonts: &FontLibrary) -> Vec<String> {
    let mut out = Vec::new();
    for (i, slide) in presentation.slides.iter().enumerate() {
        let mut seen = HashSet::new();
        for m in measure_slide(presentation, slide, i + 1, fonts, None) {
            warnings(&m, slide, &mut seen, &mut out);
        }
    }
    out
}

fn ids_in(o: &SlideObject) -> Vec<ObjectId> {
    let mut ids = vec![o.id.clone()];
    if let ObjectContent::Group(g) = &o.content {
        ids.extend(g.objects.iter().flat_map(ids_in));
    }
    ids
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

fn measure_slide(p: &Presentation, slide: &Slide, number: usize, fonts: &FontLibrary, touched: Option<&HashSet<ObjectId>>) -> Vec<ObjectMeasures> {
    let inks = slide_text_ink(p, slide, fonts);
    let is_touched = |id: &ObjectId| touched.is_none_or(|t| t.contains(id));
    let mut all = Vec::new();
    for ink in &inks {
        let Some(obj) = find_object(&slide.objects, &ink.object) else { continue };
        let Some(content) = obj.text_content() else { continue };
        let top_level = slide.objects.iter().any(|o| o.id == obj.id);
        let mut m = ObjectMeasures { slide: number, object: obj.id.to_string(), ..Default::default() };
        let mut any = false;
        if is_touched(&obj.id) {
            any = true;
            m.markers = marker_measures(p, slide, obj, content, ink);
            m.beyond_slide = beyond_slide(ink, p.slide_size);
            if top_level {
                m.beyond_box = beyond_box(obj, ink);
                if let ObjectContent::Shape(s) = &obj.content {
                    if !matches!(s.geometry, ShapeGeometry::Line { .. }) {
                        let placed = place_shape_text(&p.theme, content, obj.frame.width, obj.frame.height, fonts);
                        m.hidden_lines = placed.clipped || placed.overflow > EDGE;
                    }
                }
            }
        }
        if top_level {
            let overlaps = overlaps(slide, obj, ink, &inks, &is_touched);
            any |= !overlaps.is_empty();
            m.overlaps = overlaps;
        }
        if any {
            all.push(m);
        }
    }
    let mut flat = Vec::new();
    flatten(&slide.objects, &mut flat);
    let background = BACKGROUND_SHARE * p.slide_size.width * p.slide_size.height;
    for (i, plaque) in flat.iter().enumerate() {
        if !is_plaque(plaque) || plaque.frame.width * plaque.frame.height > background {
            continue;
        }
        let Some((margins, touched)) = plaque_margins(p, plaque, &flat[i + 1..], &inks, &is_touched) else { continue };
        if !touched {
            continue;
        }
        let id = plaque.id.to_string();
        match all.iter_mut().find(|m| m.object == id) {
            Some(m) => m.plaque = Some(margins),
            None => all.push(ObjectMeasures { slide: number, object: id, plaque: Some(margins), ..Default::default() }),
        }
    }
    all
}

/// Объекты слайда по порядку наложения, члены групп — вместо групп (они в координатах слайда).
/// Повёрнутая или отражённая группа остаётся целой.
fn flatten<'a>(objects: &'a [SlideObject], out: &mut Vec<&'a SlideObject>) {
    for o in objects {
        match &o.content {
            ObjectContent::Group(g) if o.frame.rotation.abs() < 0.01 && !o.flip_horizontal && !o.flip_vertical => flatten(&g.objects, out),
            _ => out.push(o),
        }
    }
}

/// Плашка — фигура агента с заливкой или обводкой; фото (заполнитель, заливка картинкой) и линия — не плашка.
fn is_plaque(o: &SlideObject) -> bool {
    o.placeholder.is_none()
        && o.frame.rotation.abs() < 0.01
        && has_box(o)
        && matches!(&o.content, ObjectContent::Shape(s) if !matches!(s.geometry, ShapeGeometry::Line { .. }) && !matches!(s.fill, Fill::Image { .. }))
}

fn frame_rect(f: &Frame) -> InkRect {
    InkRect { x0: f.x, y0: f.y, x1: f.x + f.width, y1: f.y + f.height }
}

/// Весь текст абзацев по центру и без маркеров.
fn all_centred(theme: &Theme, content: &TextContent) -> bool {
    let cascade = TextStyleCascade::new(theme, content);
    !content.body.paragraphs.is_empty()
        && content.body.paragraphs.iter().map(|q| cascade.paragraph_of(q)).all(|r| r.align == TextAlign::Center && matches!(r.bullet, Bullet::None))
}

/// Оптическая рамка текста объекта в точках слайда и наибольший кегль.
fn optical_on_slide<'a>(p: &Presentation, o: &'a SlideObject, inks: &[ObjectTextInk]) -> Option<(InkRect, f64, &'a TextContent)> {
    let ink = inks.iter().find(|i| i.object == o.id)?;
    let content = o.text_content()?;
    let (r, s) = optical(ink, content, &p.theme)?;
    Some((to_slide(ink, r), s, content))
}

/// Поля текста на плашке: её собственный текст, надписи над ней (середина букв на плашке)
/// и другие объекты над ней, целиком лежащие на плашке. `true` — что-то из этого тронуто.
fn plaque_margins(p: &Presentation, plaque: &SlideObject, above: &[&SlideObject], inks: &[ObjectTextInk], is_touched: &dyn Fn(&ObjectId) -> bool) -> Option<(PlaqueMargins, bool)> {
    let pf = frame_rect(&plaque.frame);
    let mut touched = is_touched(&plaque.id);
    let (mut text, mut all, mut size, mut centred) = (None::<InkRect>, None::<InkRect>, 0.0f64, true);
    let mut add_text = |r: InkRect, s: f64, content: &TextContent| {
        text = Some(text.map_or(r, |t| t.union(r)));
        size = size.max(s);
        centred &= all_centred(&p.theme, content);
    };
    let own = optical_on_slide(p, plaque, inks);
    if let Some((r, s, content)) = own {
        add_text(r, s, content);
    }
    let mut others = false;
    for o in above {
        if o.frame.rotation.abs() > 0.01 {
            continue;
        }
        let item = if has_box(o) { None } else { optical_on_slide(p, o, inks) };
        let rect = match item {
            Some((r, s, content)) => {
                let (cx, cy) = ((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0);
                let f = frame_rect(&o.frame);
                let on = cx > pf.x0 && cx < pf.x1 && cy > pf.y0 && cy < pf.y1 && depth(&f, &pf) > 0.0;
                if !on {
                    continue;
                }
                add_text(r, s, content);
                r
            }
            None if inside(&o.frame, &plaque.frame) && !matches!(o.content, ObjectContent::Audio(_)) => frame_rect(&o.frame),
            None => continue,
        };
        others = true;
        all = Some(all.map_or(rect, |a| a.union(rect)));
        touched |= is_touched(&o.id);
    }
    let text = text?;
    let all = all.map_or(text, |a| a.union(text));
    let margins = PlaqueMargins {
        top: all.y0 - pf.y0,
        bottom: pf.y1 - all.y1,
        left_right: centred.then(|| (text.x0 - pf.x0, pf.x1 - text.x1)),
        side: (all.x0 - pf.x0).min(pf.x1 - all.x1),
        size,
        own_valign: (own.is_some() && !others).then(|| plaque.text_content().map(|t| t.vertical_align)).flatten(),
    };
    Some((margins, touched))
}

/// Куски абзаца: маркер (если есть) и строки текста.
struct Split<'a> {
    marker: Option<InkRect>,
    /// Прогоны текста первой строки: рамка букв, кегль, высота прописных.
    first_line: Option<(InkRect, f64, f64)>,
    text: Vec<&'a InkPiece>,
}

fn split<'a>(p: &'a ParagraphInk, bullet: &Bullet, has_border: bool) -> Split<'a> {
    let first_glyphs = p.pieces.iter().position(|x| matches!(x, InkPiece::Glyphs { .. }));
    let (marker, text_from) = match bullet {
        Bullet::None => (None, 0),
        Bullet::Image { .. } => {
            let end = first_glyphs.unwrap_or(p.pieces.len());
            let pics = p.pieces[..end].iter().filter_map(|x| match x {
                InkPiece::Graphic { bounds } => Some(*bounds),
                _ => None,
            });
            // Границы абзаца тоже фигуры — картинку маркера от них не отличить.
            if has_border { (None, end) } else { (pics.reduce(InkRect::union), end) }
        }
        _ => match first_glyphs {
            Some(i) => match &p.pieces[i] {
                InkPiece::Glyphs { ink, .. } => (*ink, i + 1),
                _ => (None, i + 1),
            },
            None => (None, p.pieces.len()),
        },
    };
    let text: Vec<&InkPiece> = p.pieces[text_from.min(p.pieces.len())..].iter().filter(|x| matches!(x, InkPiece::Glyphs { .. })).collect();
    let mut first_line: Option<(InkRect, f64, f64)> = None;
    let first_base = text.iter().find_map(|x| match x {
        InkPiece::Glyphs { baseline, ink: Some(_), .. } => Some(*baseline),
        _ => None,
    });
    for x in &text {
        if let InkPiece::Glyphs { baseline, ink: Some(r), size, cap_height, .. } = x {
            if first_base.is_some_and(|b| (b - baseline).abs() < 0.5) {
                first_line = Some(match first_line {
                    Some((u, s, c)) => (u.union(*r), s.max(*size), c.max(*cap_height)),
                    None => (*r, *size, *cap_height),
                });
            }
        }
    }
    Split { marker, first_line, text }
}

/// Отступы и размер маркера заполнителя — как у его макета на том же уровне. Пустой отступ текста
/// рисуется как 1,1 кегля. Другой вид маркера (картинка вместо символа) берёт свой размер по умолчанию.
fn list_geometry_from_layout(theme: &Theme, a: &ResolvedParagraphStyle, a_size: f64, b: &ResolvedParagraphStyle, b_size: f64) -> bool {
    let eq = |x: f64, y: f64| (x - y).abs() < 1e-6;
    let text_indent = |r: &ResolvedParagraphStyle, size: f64| r.text_indent.unwrap_or(default_text_indent(size));
    let indents = eq(a.indent_per_level, b.indent_per_level)
        && eq(a.bullet_indent.unwrap_or(0.0), b.bullet_indent.unwrap_or(0.0))
        && eq(text_indent(a, a_size), text_indent(b, b_size));
    // Вид маркера (символ) — не раскладка: смена «•» на «–» оставляет отступы темы.
    let same_kind = std::mem::discriminant(&a.bullet) == std::mem::discriminant(&b.bullet);
    let look = crate::values::theme_list_look(theme, &a.bullet);
    let size = if same_kind {
        eq(a.bullet_size, b.bullet_size)
    } else {
        look.is_some_and(|l| eq(a.bullet_size, l.bullet_size.unwrap_or(1.0))) || (matches!(a.bullet, Bullet::Image { .. }) && eq(a.bullet_size, BULLET_PICTURE_DEFAULT_SIZE))
    };
    let shift = eq(a.bullet_shift, b.bullet_shift) || (!same_kind && look.is_some_and(|l| eq(a.bullet_shift, l.bullet_shift.unwrap_or(0.0))));
    indents && size && shift
}

/// Маркер абзаца взят из темы: как у стиля списка темы без «*» или как у заполнителя макета.
fn marker_from_theme(p: &Presentation, slide: &Slide, obj: &SlideObject, content: &TextContent, para: &Paragraph) -> bool {
    let cascade = TextStyleCascade::new(&p.theme, content);
    let resolved = cascade.paragraph_of(para);
    let named = cascade.paragraph_partial(&para.style).list_style;
    if p.theme.list_style_shown(named.as_deref(), &resolved).is_some_and(|s| !s.modified && !matches!(resolved.bullet, Bullet::None)) {
        return true;
    }
    if has_default_list_look(&p.theme, &resolved) {
        return true;
    }
    let Some(kind) = obj.placeholder else { return false };
    let Some(layout) = p.layout_for(slide) else { return false };
    let Some(base) = layout.objects.iter().chain(layout.hidden_placeholders.iter()).find(|o| o.placeholder == Some(kind)).and_then(|o| o.text_content()) else {
        return false;
    };
    let same_level = base.body.paragraphs.iter().find(|q| q.level == para.level).cloned().unwrap_or_else(|| Paragraph { level: para.level, ..Default::default() });
    let base_cascade = TextStyleCascade::new(&p.theme, base);
    let theirs = base_cascade.paragraph_of(&same_level);
    let run_size = |c: &TextStyleCascade, q: &Paragraph| q.runs.first().map_or_else(|| c.run(&CharStyle::default()).font_size, |r| c.text_run_in(&q.style, r).font_size);
    list_geometry_from_layout(&p.theme, &resolved, run_size(&cascade, para), &theirs, run_size(&base_cascade, &same_level))
}

/// Отступы и размер маркера — те, что ставятся без чисел агента: стиля списка темы того же вида
/// и правил Keynote (картинка — 80 %, римские номера — «Число» 36 пт).
fn has_default_list_look(theme: &Theme, r: &ResolvedParagraphStyle) -> bool {
    let Some(look) = crate::values::theme_list_look(theme, &r.bullet) else { return false };
    let eq = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let size_ok = eq(r.bullet_size, look.bullet_size.unwrap_or(1.0)) || (matches!(r.bullet, Bullet::Image { .. }) && eq(r.bullet_size, BULLET_PICTURE_DEFAULT_SIZE));
    let number_indent = match &r.bullet {
        Bullet::Numbered { format, .. } => Some(format.default_bullet_indent()),
        _ => None,
    };
    let bullet_indent = r.bullet_indent.unwrap_or(0.0);
    let indent_ok = eq(bullet_indent, look.bullet_indent.unwrap_or(0.0)) || number_indent.is_some_and(|n| eq(bullet_indent, n));
    size_ok
        && indent_ok
        && r.text_indent.zip(look.text_indent).is_some_and(|(a, b)| eq(a, b))
        && look.indent_per_level.is_none_or(|i| eq(r.indent_per_level, i))
        && eq(r.bullet_shift, look.bullet_shift.unwrap_or(0.0))
}

fn marker_measures(p: &Presentation, slide: &Slide, obj: &SlideObject, content: &TextContent, ink: &ObjectTextInk) -> Vec<(u32, f64, f64, bool)> {
    let cascade = TextStyleCascade::new(&p.theme, content);
    let mut out = Vec::new();
    for pi in &ink.paragraphs {
        let Some(para) = content.body.paragraphs.get(pi.index as usize) else { continue };
        let resolved = cascade.paragraph_of(para);
        if matches!(resolved.bullet, Bullet::None) {
            continue;
        }
        let s = split(pi, &resolved.bullet, resolved.border.is_some());
        let (Some(marker), Some((line, size, cap))) = (s.marker, s.first_line) else { continue };
        let rtl = marker.x0 > line.x0 + line.width() * 0.5;
        let gap = if rtl { marker.x0 - line.x1 } else { line.x0 - marker.x1 };
        let ratio = marker.width().max(marker.height()) / cap.max(0.1);
        out.push((pi.index, ratio, gap / size.max(0.1), marker_from_theme(p, slide, obj, content, para)));
    }
    out
}

/// Рамка всех букв объекта (без маркеров не обойтись — они тоже видны).
fn all_ink(ink: &ObjectTextInk) -> Option<InkRect> {
    ink.paragraphs
        .iter()
        .flat_map(|p| p.pieces.iter())
        .filter_map(|x| match x {
            InkPiece::Glyphs { ink, .. } => *ink,
            InkPiece::Graphic { bounds } | InkPiece::Background { bounds } => Some(*bounds),
        })
        .reduce(InkRect::union)
}

fn to_slide(ink: &ObjectTextInk, r: InkRect) -> InkRect {
    let pts = [(r.x0, r.y0), (r.x1, r.y0), (r.x0, r.y1), (r.x1, r.y1)].map(|(x, y)| ink.to_slide.apply(x as f32, y as f32));
    let xs = pts.map(|p| p.0 as f64);
    let ys = pts.map(|p| p.1 as f64);
    InkRect {
        x0: xs.iter().copied().fold(f64::MAX, f64::min),
        y0: ys.iter().copied().fold(f64::MAX, f64::min),
        x1: xs.iter().copied().fold(f64::MIN, f64::max),
        y1: ys.iter().copied().fold(f64::MIN, f64::max),
    }
}

fn beyond_slide(ink: &ObjectTextInk, size: Size) -> f64 {
    let Some(r) = all_ink(ink).map(|r| to_slide(ink, r)) else { return 0.0 };
    [-r.x0, -r.y0, r.x1 - size.width, r.y1 - size.height].into_iter().fold(0.0, f64::max)
}

fn has_box(obj: &SlideObject) -> bool {
    match &obj.content {
        ObjectContent::Text(t) => !matches!(t.fill, Fill::None) || t.stroke.is_some(),
        ObjectContent::Shape(s) => !matches!(s.fill, Fill::None) || s.stroke.is_some(),
        _ => false,
    }
}

/// Насколько буквы вышли за рамку: по ширине — всегда, по высоте — у видимой рамки (фигура, блок с заливкой).
fn beyond_box(obj: &SlideObject, ink: &ObjectTextInk) -> (f64, f64) {
    let Some(r) = all_ink(ink) else { return (0.0, 0.0) };
    let (w, h) = (obj.frame.width, obj.frame.height);
    let across = (-r.x0).max(r.x1 - w).max(0.0);
    let down = if has_box(obj) { (-r.y0).max(r.y1 - h).max(0.0) } else { 0.0 };
    (across, down)
}

/// Оптическая высота текста: от верха прописных первой строки до базовой линии последней.
fn optical(ink: &ObjectTextInk, content: &TextContent, theme: &Theme) -> Option<(InkRect, f64)> {
    let cascade = TextStyleCascade::new(theme, content);
    let mut x: Option<(f64, f64)> = None;
    let (mut top, mut bottom, mut size) = (None::<f64>, None::<f64>, 0.0f64);
    for pi in &ink.paragraphs {
        let bullet = content.body.paragraphs.get(pi.index as usize).map(|q| cascade.paragraph_of(q).bullet).unwrap_or(Bullet::None);
        for piece in split(pi, &bullet, false).text {
            if let InkPiece::Glyphs { ink: Some(r), baseline, cap_height, size: s, .. } = piece {
                x = Some(x.map_or((r.x0, r.x1), |(a, b)| (a.min(r.x0), b.max(r.x1))));
                top.get_or_insert(baseline - cap_height);
                bottom = Some(*baseline);
                size = size.max(*s);
            }
        }
    }
    let ((x0, x1), y0, y1) = (x?, top?, bottom?);
    Some((InkRect { x0, y0, x1, y1 }, size))
}

fn inside(a: &Frame, b: &Frame) -> bool {
    a.x >= b.x - 0.5 && a.y >= b.y - 0.5 && a.x + a.width <= b.x + b.width + 0.5 && a.y + a.height <= b.y + b.height + 0.5
}

fn depth(a: &InkRect, b: &InkRect) -> f64 {
    let w = a.x1.min(b.x1) - a.x0.max(b.x0);
    let h = a.y1.min(b.y1) - a.y0.max(b.y0);
    w.min(h)
}

fn contains(outer: &InkRect, inner: &InkRect) -> bool {
    inner.x0 >= outer.x0 - 0.5 && inner.y0 >= outer.y0 - 0.5 && inner.x1 <= outer.x1 + 0.5 && inner.y1 <= outer.y1 + 0.5
}

/// Строки текста объекта в точках слайда.
fn line_rects(ink: &ObjectTextInk) -> Vec<InkRect> {
    ink.paragraphs
        .iter()
        .flat_map(|p| p.pieces.iter())
        .filter_map(|x| match x {
            InkPiece::Glyphs { ink: Some(r), .. } => Some(to_slide(ink, *r)),
            _ => None,
        })
        .collect()
}

/// Наезды текста объекта на другие объекты слайда: на чужой текст — любой глубже 2 пт;
/// на картинку, фигуру, таблицу — когда строка лежит на них не целиком (целиком — это плашка или подпись на фото).
fn overlaps(slide: &Slide, obj: &SlideObject, ink: &ObjectTextInk, inks: &[ObjectTextInk], is_touched: &dyn Fn(&ObjectId) -> bool) -> Vec<(String, f64)> {
    let mine = line_rects(ink);
    let mut out = Vec::new();
    for other in &slide.objects {
        if other.id == obj.id || !(is_touched(&obj.id) || is_touched(&other.id)) {
            continue;
        }
        let mut worst: f64 = 0.0;
        if let Some(theirs) = inks.iter().find(|i| i.object == other.id) {
            for a in &mine {
                for b in line_rects(theirs) {
                    worst = worst.max(depth(a, &b));
                }
            }
        }
        let graphic = match &other.content {
            ObjectContent::Shape(s) => !matches!(s.geometry, ShapeGeometry::Line { .. }) && (has_box(other) || s.text.is_none()),
            ObjectContent::Text(_) => has_box(other),
            ObjectContent::Group(_) | ObjectContent::Audio(_) => false,
            _ => true,
        };
        if graphic && other.frame.rotation.abs() < 0.01 {
            let f = &other.frame;
            let b = InkRect { x0: f.x, y0: f.y, x1: f.x + f.width, y1: f.y + f.height };
            for a in &mine {
                if !contains(&b, a) {
                    worst = worst.max(depth(a, &b));
                }
            }
        }
        if worst > OVERLAP {
            out.push((other.id.to_string(), worst));
        }
    }
    out
}

fn label(slide: &Slide, number: usize, id: &str) -> String {
    let name = find_object(&slide.objects, &ObjectId(id.to_string())).and_then(|o| o.name.clone());
    match name {
        Some(n) => format!("slide {number} {id} \"{n}\""),
        None => format!("slide {number} {id}"),
    }
}

/// `seen` — пары объектов, о наезде которых уже сказано (A на B и B на A — один наезд).
fn warnings(m: &ObjectMeasures, slide: &Slide, seen: &mut HashSet<(String, String)>, out: &mut Vec<String>) {
    let at = label(slide, m.slide, &m.object);
    for &(para, ratio, gap, from_theme) in &m.markers {
        if from_theme {
            continue;
        }
        if ratio < MIN_MARKER_TO_CAP {
            out.push(format!(
                "{at} paragraph {}: bullet is {:.0}% of the capital letter height (min {:.0}%) — raise bulletSize, or keep it if intended",
                para + 1,
                ratio * 100.0,
                MIN_MARKER_TO_CAP * 100.0
            ));
        }
        if gap < MIN_GAP_EM {
            out.push(format!(
                "{at} paragraph {}: bullet-to-text gap is {:.2} em (min {:.2}) — raise textIndent, or drop your own indents to get the theme list style",
                para + 1,
                gap,
                MIN_GAP_EM
            ));
        }
    }
    if let Some(pm) = &m.plaque {
        plaque_warnings(&at, pm, out);
    }
    if m.hidden_lines {
        out.push(format!("{at}: text does not fit the shape, the last lines are hidden — enlarge the shape, shorten the text or set autofit"));
    }
    let (across, down) = m.beyond_box;
    if across > EDGE {
        out.push(format!("{at}: text sticks out of its box sideways by {across:.0} pt — widen the frame or break the long word"));
    }
    if down > EDGE {
        out.push(format!("{at}: text runs {down:.0} pt past the bottom of its box — enlarge the box or shorten the text"));
    }
    if m.beyond_slide > EDGE {
        out.push(format!("{at}: text goes {:.0} pt past the slide edge — move or shrink it, or keep it if the bleed is intended", m.beyond_slide));
    }
    for (other, d) in &m.overlaps {
        let pair = if m.object < *other { (m.object.clone(), other.clone()) } else { (other.clone(), m.object.clone()) };
        if !seen.insert(pair) {
            continue;
        }
        out.push(format!("{at}: text runs into {} by {d:.0} pt — move one of them, or keep it if the overlap is intended", label(slide, m.slide, other)));
    }
}

fn uneven(a: f64, b: f64, size: f64) -> bool {
    (a - b).abs() > UNEVEN_PT.max(UNEVEN_EM * size).max(UNEVEN_SHARE * a.max(b))
}

/// Неровные поля текста в плашке. Сверху меньше, чем снизу, — нарочно, если текст свой с «сверху»
/// или поле сверху как боковое (высокая карточка, текст у верха). Снизу меньше — всегда замечание,
/// кроме своего текста с «снизу».
#[doc(hidden)]
pub fn plaque_warnings(at: &str, pm: &PlaqueMargins, out: &mut Vec<String>) {
    let (top, bottom) = (pm.top, pm.bottom);
    let pinned = match pm.own_valign {
        Some(VerticalAlign::Top) | Some(VerticalAlign::Bottom) => true,
        Some(VerticalAlign::Middle) => false,
        None => top < bottom && top >= TOP_AS_SIDE * pm.side,
    };
    if !pinned && uneven(top, bottom, pm.size) {
        let shift = (top - bottom).abs() / 2.0;
        if top > bottom {
            out.push(format!(
                "{at}: text inside the plaque sits low — top {top:.0} pt, bottom {bottom:.0} pt; move the text {shift:.0} pt up or fix the plaque height, valign and insets, or keep it if intended"
            ));
        } else {
            out.push(format!(
                "{at}: text inside the plaque sits high — top {top:.0} pt, bottom {bottom:.0} pt, sides {:.0} pt; move the text {shift:.0} pt down, or for a top-aligned card make the top margin like the sides, or keep it if intended",
                pm.side
            ));
        }
    }
    if let Some((left, right)) = pm.left_right {
        if uneven(left, right, pm.size) {
            let shift = (left - right).abs() / 2.0;
            let way = if left > right { "left" } else { "right" };
            out.push(format!(
                "{at}: centred text inside the plaque is off centre — left {left:.0} pt, right {right:.0} pt; move it {shift:.0} pt {way} or fix insets and frame, or keep it if intended"
            ));
        }
    }
}
