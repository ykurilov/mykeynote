//! «Формат → Шрифт → Заменить шрифты…»: какие начертания есть в документе
//! и замена одного начертания другим во всех текстах — слайдах и макетах.
//!
//! Начертание берётся окончательное, после каскада стилей. Замена ставит новое
//! начертание прямо куску текста: стили темы не трогаются, поэтому другие
//! начертания того же семейства (например, жирное при замене обычного) остаются.
use std::collections::BTreeSet;
use std::sync::Arc;

use mk_model::*;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Начертание шрифта в документе.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct UsedFont {
    pub family: String,
    /// 100..900 (400 — обычный, 700 — жирный).
    pub weight: u16,
    pub italic: bool,
}

impl UsedFont {
    fn of(s: &ResolvedCharStyle) -> Self {
        Self { family: s.font_family.clone(), weight: s.font_weight, italic: s.italic }
    }
}

/// Все начертания текстов документа, по алфавиту.
pub fn used_fonts(p: &Presentation) -> Vec<UsedFont> {
    let mut out = BTreeSet::new();
    let mut visit = |c: &TextContent| {
        let cascade = TextStyleCascade::new(&p.theme, c);
        for para in &c.body.paragraphs {
            for r in &para.runs {
                out.insert(UsedFont::of(&cascade.text_run_in(&para.style, r)));
            }
        }
    };
    for s in &p.slides {
        s.objects.iter().for_each(|o| texts(o, &mut visit));
    }
    for l in &p.theme.layouts {
        l.objects.iter().for_each(|o| texts(o, &mut visit));
    }
    let objects = p.slides.iter().flat_map(|s| s.objects.iter()).chain(p.theme.layouts.iter().flat_map(|l| l.objects.iter()));
    objects.for_each(|o| charts(o, &mut |c| {
        out.insert(chart_face(&p.theme, &c.look));
    }));
    out.into_iter().collect()
}

/// Замена одного начертания другим.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FontReplacement {
    pub from: UsedFont,
    pub to: UsedFont,
}

/// Все замены разом: «A→B» и «B→C» не сливаются в «A→C». Возвращает, сколько кусков текста изменилось.
pub(crate) fn replace_fonts(p: &mut Presentation, swaps: &[FontReplacement]) -> usize {
    let theme = p.theme.clone();
    let mut changed = 0;
    for s in p.slides.iter_mut() {
        if count(&theme, &s.objects, swaps) > 0 {
            changed += Arc::make_mut(s).objects.iter_mut().map(|o| replace_in(&theme, o, swaps)).sum::<usize>();
        }
    }
    let in_layouts: usize = theme.layouts.iter().map(|l| count(&theme, &l.objects, swaps)).sum();
    if in_layouts > 0 {
        let t = Arc::make_mut(&mut p.theme);
        for l in t.layouts.iter_mut() {
            changed += l.objects.iter_mut().map(|o| replace_in(&theme, o, swaps)).sum::<usize>();
        }
    }
    changed
}

fn target<'a>(swaps: &'a [FontReplacement], face: &UsedFont) -> Option<&'a UsedFont> {
    swaps.iter().find(|s| &s.from == face).map(|s| &s.to)
}

fn count(theme: &Theme, objects: &[SlideObject], swaps: &[FontReplacement]) -> usize {
    let mut n = 0;
    let mut visit = |c: &TextContent| {
        let cascade = TextStyleCascade::new(theme, c);
        n += c.body.paragraphs.iter().flat_map(|p| p.runs.iter().map(move |r| (p, r))).filter(|(p, r)| target(swaps, &UsedFont::of(&cascade.text_run_in(&p.style, r))).is_some()).count();
    };
    objects.iter().for_each(|o| texts(o, &mut visit));
    objects.iter().for_each(|o| charts(o, &mut |c| n += usize::from(target(swaps, &chart_face(theme, &c.look)).is_some())));
    n
}

fn replace_in(theme: &Theme, o: &mut SlideObject, swaps: &[FontReplacement]) -> usize {
    let mut n = 0;
    texts_mut(o, &mut |c| {
        let cascade = TextStyleCascade::new(theme, c);
        for p in c.body.paragraphs.iter_mut() {
            let para = p.style.clone();
            for r in p.runs.iter_mut() {
                if let Some(to) = target(swaps, &UsedFont::of(&cascade.text_run_in(&para, r))) {
                    r.style.font_family = Some(to.family.clone());
                    r.style.font_weight = Some(to.weight);
                    r.style.bold = Some(to.weight >= 600);
                    r.style.italic = Some(to.italic);
                    n += 1;
                }
            }
        }
    });
    charts_mut(o, &mut |c| {
        if let Some(to) = target(swaps, &chart_face(theme, &c.look)) {
            // У диаграммы, как у Keynote, только «жирный» и «курсив»: насыщенность — до жирного.
            c.look.font_family = Some(to.family.clone());
            c.look.bold = to.weight >= 600;
            c.look.italic = to.italic;
            n += 1;
        }
    });
    n
}

/// Каждый текст объекта: свой, в ячейках таблицы, в объектах группы.
fn texts(o: &SlideObject, f: &mut impl FnMut(&TextContent)) {
    match &o.content {
        ObjectContent::Text(t) => f(&t.text),
        ObjectContent::Shape(s) => s.text.iter().for_each(|t| f(t)),
        ObjectContent::Table(t) => t.rows.iter().flat_map(|r| &r.cells).for_each(|c| f(&c.text)),
        ObjectContent::Group(g) => g.objects.iter().for_each(|o| texts(o, f)),
        // Свои подписи кадров галереи тоже рисуются своим шрифтом.
        ObjectContent::Gallery(g) => g.images.iter().filter_map(|i| i.caption.as_ref()).for_each(|t| f(t)),
        ObjectContent::Image(_) | ObjectContent::Video(_) | ObjectContent::WebVideo(_) | ObjectContent::LiveVideo(_) | ObjectContent::Audio(_) | ObjectContent::Chart(_) => {}
    }
}

pub(crate) fn texts_mut(o: &mut SlideObject, f: &mut impl FnMut(&mut TextContent)) {
    match &mut o.content {
        ObjectContent::Text(t) => f(&mut t.text),
        ObjectContent::Shape(s) => s.text.iter_mut().for_each(|t| f(t)),
        ObjectContent::Table(t) => t.rows.iter_mut().flat_map(|r| r.cells.iter_mut()).for_each(|c| f(&mut c.text)),
        ObjectContent::Group(g) => g.objects.iter_mut().for_each(|o| texts_mut(o, f)),
        ObjectContent::Gallery(g) => g.images.iter_mut().filter_map(|i| i.caption.as_mut()).for_each(|t| f(t)),
        ObjectContent::Image(_) | ObjectContent::Video(_) | ObjectContent::WebVideo(_) | ObjectContent::LiveVideo(_) | ObjectContent::Audio(_) | ObjectContent::Chart(_) => {}
    }
}

/// Начертание подписей диаграммы: как их рисует диаграмма — основной текст темы
/// со шрифтом, жирным и курсивом из вкладки «Диаграмма».
fn chart_face(theme: &Theme, look: &ChartLook) -> UsedFont {
    let mut c = TextContent::new(TextRole::Body, "");
    c.char_style = CharStyle { font_family: look.font_family.clone(), bold: look.bold.then_some(true), italic: look.italic.then_some(true), ..Default::default() };
    UsedFont::of(&TextStyleCascade::new(theme, &c).text_run(&TextRun::default()))
}

/// Диаграммы объекта: сам объект или объекты группы.
fn charts(o: &SlideObject, f: &mut impl FnMut(&ChartObject)) {
    match &o.content {
        ObjectContent::Chart(c) => f(c),
        ObjectContent::Group(g) => g.objects.iter().for_each(|o| charts(o, f)),
        _ => {}
    }
}

fn charts_mut(o: &mut SlideObject, f: &mut impl FnMut(&mut ChartObject)) {
    match &mut o.content {
        ObjectContent::Chart(c) => f(c),
        ObjectContent::Group(g) => g.objects.iter_mut().for_each(|o| charts_mut(o, f)),
        _ => {}
    }
}
