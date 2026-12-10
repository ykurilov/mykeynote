//! Замена одного цвета другим во всём документе: куски текста (по итоговому
//! цвету после каскада стилей), заливки, точки градиентов, оттенки картинок,
//! цвет маркеров списка, границы и фон абзацев, обводки, тени, линии и чередующиеся строки таблиц, фоны слайдов, макетов
//! и темы.
//!
//! Цвет сравнивается без прозрачности, если в `from` она не задана; каждое
//! место сохраняет свою прозрачность, если её не задали в `to`.
use std::sync::Arc;

use mk_model::*;

#[derive(Clone, Copy)]
struct Swap {
    from: Color,
    to: Color,
}

impl Swap {
    fn new(from: Color, to: Color) -> Self {
        Self { from, to }
    }

    fn matches(&self, c: &Color) -> bool {
        let rgb = c.r == self.from.r && c.g == self.from.g && c.b == self.from.b;
        rgb && (self.from.a == 255 || c.a == self.from.a)
    }

    fn apply(&self, c: &Color) -> Option<Color> {
        self.matches(c).then(|| Color { a: if self.to.a == 255 { c.a } else { self.to.a }, ..self.to })
    }

    /// Меняет цвет на месте; `true`, если поменял.
    fn swap(&self, c: &mut Color) -> bool {
        match self.apply(c) {
            Some(n) => {
                *c = n;
                true
            }
            None => false,
        }
    }
}

/// Возвращает, сколько мест изменилось.
pub(crate) fn replace_color(p: &mut Presentation, from: Color, to: Color) -> usize {
    let sw = Swap::new(from, to);
    let theme = p.theme.clone();
    let mut changed = 0;
    for s in p.slides.iter_mut() {
        let mut new = (**s).clone();
        let n = new.background.as_mut().map_or(0, |f| fill(&sw, f)) + new.objects.iter_mut().map(|o| object(&theme, &sw, o)).sum::<usize>();
        if n > 0 {
            *s = Arc::new(new);
            changed += n;
        }
    }
    let mut t = (*theme).clone();
    let mut in_theme = fill(&sw, &mut t.background);
    for l in t.layouts.iter_mut() {
        in_theme += l.background.as_mut().map_or(0, |f| fill(&sw, f));
        in_theme += l.objects.iter_mut().map(|o| object(&theme, &sw, o)).sum::<usize>();
    }
    if in_theme > 0 {
        p.theme = Arc::new(t);
        changed += in_theme;
    }
    changed
}

fn fill(sw: &Swap, f: &mut Fill) -> usize {
    match f {
        Fill::None => 0,
        Fill::Solid { color } => sw.swap(color) as usize,
        Fill::LinearGradient { stops, .. } | Fill::RadialGradient { stops } | Fill::Dynamic { stops, .. } => {
            stops.iter_mut().map(|s| sw.swap(&mut s.color) as usize).sum()
        }
        Fill::Image { tint, .. } => tint.as_mut().map_or(0, |c| sw.swap(c) as usize),
    }
}

fn stroke(sw: &Swap, s: &mut Option<Stroke>) -> usize {
    s.as_mut().map_or(0, |s| sw.swap(&mut s.color) as usize)
}

fn object(theme: &Theme, sw: &Swap, o: &mut SlideObject) -> usize {
    let mut n = o.shadow.as_mut().map_or(0, |s| sw.swap(&mut s.color) as usize);
    match &mut o.content {
        ObjectContent::Text(t) => n += fill(sw, &mut t.fill) + stroke(sw, &mut t.stroke) + text(theme, sw, &mut t.text),
        ObjectContent::Shape(s) => {
            n += fill(sw, &mut s.fill) + stroke(sw, &mut s.stroke);
            n += s.text.as_mut().map_or(0, |t| text(theme, sw, t));
        }
        ObjectContent::Image(i) => n += stroke(sw, &mut i.stroke),
        ObjectContent::Video(v) => n += stroke(sw, &mut v.stroke),
        ObjectContent::WebVideo(wv) => n += stroke(sw, &mut wv.stroke),
        ObjectContent::LiveVideo(lv) => {
            n += stroke(sw, &mut lv.stroke);
            if let Some(bg) = &mut lv.background {
                n += fill(sw, bg);
            }
        }
        ObjectContent::Audio(_) | ObjectContent::Gallery(_) => {}
        ObjectContent::Table(t) => {
            n += stroke(sw, &mut t.border) + stroke(sw, &mut t.outline);
            n += t.alternating_rows.as_mut().map_or(0, |c| sw.swap(c) as usize);
            for c in t.rows.iter_mut().flat_map(|r| r.cells.iter_mut()) {
                n += fill(sw, &mut c.fill) + text(theme, sw, &mut c.text);
            }
        }
        ObjectContent::Group(g) => n += g.objects.iter_mut().map(|o| object(theme, sw, o)).sum::<usize>(),
        ObjectContent::Chart(c) => n += chart(theme, sw, c),
    }
    n
}

/// Диаграмма: цвета серий (и долей), фон, обводка, линии сетки осей. Серии без своего
/// цвета берут цвет темы — если он совпал, цвета всех серий ставятся диаграмме явно.
/// Подписи и линии осей своего цвета не имеют: они следуют цвету текста темы.
fn chart(theme: &Theme, sw: &Swap, c: &mut ChartObject) -> usize {
    let palette = theme.palette.chart_colors();
    let count = c.series.len().max(c.categories.len()).max(c.colors.len());
    let effective = |i: usize| {
        c.colors.get(i).copied().unwrap_or_else(|| if palette.is_empty() { theme.palette.text } else { palette[i % palette.len()] })
    };
    let mut colors: Vec<Color> = (0..count).map(effective).collect();
    let swapped = colors.iter_mut().map(|x| sw.swap(x) as usize).sum::<usize>();
    if swapped > 0 {
        c.colors = colors;
    }
    let mut n = swapped + c.look.background.as_mut().map_or(0, |x| sw.swap(x) as usize) + stroke(sw, &mut c.look.stroke);
    for g in [&mut c.axes.value.grid, &mut c.axes.value.minor_grid, &mut c.axes.category.grid] {
        n += g.color.as_mut().map_or(0, |x| sw.swap(x) as usize);
    }
    n
}

/// Итоговый цвет куска после каскада: совпал — новый цвет ставится прямо куску.
fn text(theme: &Theme, sw: &Swap, c: &mut TextContent) -> usize {
    let cascade = TextStyleCascade::new(theme, c);
    let mut n = 0;
    for p in c.body.paragraphs.iter_mut() {
        let para = p.style.clone();
        for r in p.runs.iter_mut() {
            if let Some(to) = sw.apply(&cascade.text_run_in(&para, r).color) {
                r.style.color = Some(to);
                n += 1;
            }
        }
    }
    // Цвет маркеров, «Границы и фон абзаца».
    let styles = c.body.paragraphs.iter_mut().map(|p| &mut p.style).chain(std::iter::once(&mut c.paragraph_style));
    n + styles
        .map(|s| {
            let border = s.border.as_mut().map(|b| &mut b.stroke.color);
            [s.bullet_color.as_mut(), border, s.background.as_mut()].into_iter().flatten().map(|c| sw.swap(c) as usize).sum::<usize>()
        })
        .sum::<usize>()
}
