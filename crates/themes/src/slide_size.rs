//! Тема под размер слайда. У Keynote у каждой темы свои макеты «Широкие (16:9)» и
//! «Стандартные (4:3)». Наши темы рисуются в 16:9; макеты 4:3 выводятся одним правилом
//! из образца — «Простой белой» Keynote в 4:3 (замер kl43 05.12): заполнитель встаёт
//! на место образца, а отличие темы от образца — в долях отрезков от образца до краёв слайда. Остальное
//! (украшения, номер слайда) растягивается по сторонам слайда; прочие размеры — ×k по центру.
use mk_model::*;

use crate::layout_ids as ids;

const WIDE: Size = crate::DEFAULT_SLIDE_SIZE;
const STANDARD: Size = Size::new(1024.0, 768.0);

/// Кегли стилей текста темы в 4:3: надпись пустой фигуры «Простой белой» 32 → 22 пт (замер kres 05.12).
const STANDARD_TEXT: f64 = 22.0 / 32.0;

/// Высота слайда 1080 → 768: шаг украшений по вертикали.
const STEP_Y: f64 = 768.0 / 1080.0;

/// Заполнители «Простой белой» Keynote в 4:3: (макет, объект, x, y, ширина, высота, кегль).
const SIMPLE_WHITE_4X3: &[(&str, &str, f64, f64, f64, f64, f64)] = &[
    (ids::TITLE, "ph-title", 55.0, 146.0, 914.0, 260.0, 82.0),
    (ids::TITLE, "ph-subtitle", 55.0, 402.0, 914.0, 115.0, 38.0),
    (ids::TITLE, "ph-body", 55.0, 682.0, 914.0, 36.0, 24.0),
    (ids::TITLE_PHOTO, "ph-media", 0.0, 0.0, 1024.0, 768.0, 0.0),
    (ids::TITLE_PHOTO, "ph-title", 55.0, 408.0, 914.0, 260.0, 82.0),
    (ids::TITLE_PHOTO, "ph-subtitle", 55.0, 664.0, 914.0, 54.0, 38.0),
    (ids::TITLE_PHOTO, "ph-body", 55.0, 45.0, 914.0, 36.0, 24.0),
    (ids::TITLE_PHOTO_ALT, "ph-media", 512.0, 54.5, 456.0, 658.0, 0.0),
    (ids::TITLE_PHOTO_ALT, "ph-title", 55.0, 55.0, 402.0, 345.0, 60.0),
    (ids::TITLE_PHOTO_ALT, "ph-subtitle", 55.0, 394.0, 402.0, 318.0, 38.0),
    (ids::TITLE_BODY, "ph-title", 55.0, 35.0, 914.0, 80.0, 60.0),
    (ids::TITLE_BODY, "ph-subtitle", 55.0, 111.0, 914.0, 53.0, 38.0),
    (ids::TITLE_BODY, "ph-body", 55.0, 233.0, 914.0, 480.0, 30.0),
    (ids::BULLETS, "ph-body", 55.0, 233.0, 914.0, 480.0, 30.0),
    (ids::TITLE_BULLETS_PHOTO, "ph-media", 512.0, 55.0, 456.0, 658.0, 0.0),
    (ids::TITLE_BULLETS_PHOTO, "ph-title", 55.0, 35.0, 402.0, 80.0, 60.0),
    (ids::TITLE_BULLETS_PHOTO, "ph-subtitle", 55.0, 111.0, 402.0, 53.0, 38.0),
    (ids::TITLE_BULLETS_PHOTO, "ph-body", 55.0, 274.0, 402.0, 440.0, 30.0),
    (ids::TITLE_BULLETS_VIDEO_SMALL, "ph-camera", 618.0, 364.0, 350.0, 350.0, 0.0),
    (ids::TITLE_BULLETS_VIDEO_SMALL, "ph-title", 55.0, 35.0, 402.0, 80.0, 60.0),
    (ids::TITLE_BULLETS_VIDEO_SMALL, "ph-subtitle", 55.0, 111.0, 402.0, 53.0, 38.0),
    (ids::TITLE_BULLETS_VIDEO_SMALL, "ph-body", 55.0, 274.0, 402.0, 440.0, 30.0),
    (ids::TITLE_BULLETS_VIDEO_LARGE, "ph-camera", 512.0, 55.0, 456.0, 658.0, 0.0),
    (ids::TITLE_BULLETS_VIDEO_LARGE, "ph-title", 55.0, 35.0, 402.0, 80.0, 60.0),
    (ids::TITLE_BULLETS_VIDEO_LARGE, "ph-subtitle", 55.0, 111.0, 402.0, 53.0, 38.0),
    (ids::TITLE_BULLETS_VIDEO_LARGE, "ph-body", 55.0, 274.0, 402.0, 440.0, 30.0),
    (ids::SECTION, "ph-title", 55.0, 254.0, 914.0, 260.0, 82.0),
    (ids::TITLE_ONLY, "ph-title", 55.0, 35.0, 914.0, 80.0, 60.0),
    (ids::TITLE_ONLY, "ph-subtitle", 55.0, 111.0, 914.0, 53.0, 38.0),
    (ids::AGENDA, "ph-title", 55.0, 35.0, 914.0, 80.0, 60.0),
    (ids::AGENDA, "ph-subtitle", 55.0, 111.0, 914.0, 53.0, 38.0),
    (ids::AGENDA, "ph-body", 55.0, 233.0, 914.0, 480.0, 38.0),
    (ids::STATEMENT, "ph-body", 55.0, 281.0, 914.0, 206.0, 82.0),
    (ids::BIG_FACT, "ph-body", 55.0, 79.0, 914.0, 410.0, 176.0),
    (ids::BIG_FACT, "ph-subtitle", 55.0, 489.0, 914.0, 53.0, 38.0),
    (ids::QUOTE, "ph-body", 58.0, 293.0, 908.0, 183.0, 60.0),
    (ids::QUOTE, "ph-subtitle", 96.0, 506.0, 870.0, 36.0, 24.0),
    (ids::PHOTO_3UP, "ph-media", 529.5, 55.0, 440.0, 312.0, 0.0),
    (ids::PHOTO_3UP, "ph-media-2", 529.5, 401.5, 440.0, 312.0, 0.0),
    (ids::PHOTO_3UP, "ph-media-3", 55.0, 55.0, 439.0, 658.0, 0.0),
    (ids::PHOTO, "ph-media", 0.0, 0.0, 1024.0, 768.0, 0.0),
];

/// Образец заполнителя в обоих размерах: рамка и кегль в 16:9 и в 4:3.
struct Sample {
    wide: Frame,
    wide_size: Option<f64>,
    standard: Frame,
    standard_size: f64,
}

fn text_size(o: &SlideObject) -> Option<f64> {
    match &o.content {
        ObjectContent::Text(t) => t.text.char_style.font_size,
        _ => None,
    }
}

/// Образец для объекта макета: тот же объект того же макета «Простой белой»; если такого
/// макета у неё нет (свои макеты темы, «Пустой») — тот же объект «Заголовка, пунктов и фото»
/// для картинок и «Заголовка и пунктов» для текста.
fn sample(layout: &str, id: &str) -> Option<Sample> {
    let white = crate::cached_themes().iter().find(|t| t.id.0 == "white")?;
    let find = |layout: &str| {
        let &(_, _, x, y, w, h, s) = SIMPLE_WHITE_4X3.iter().find(|(l, o, ..)| *l == layout && *o == id)?;
        let o = white.layouts.iter().find(|l| l.id.as_str() == layout)?.objects.iter().find(|o| o.id.0 == id)?;
        Some(Sample { wide: o.frame, wide_size: text_size(o), standard: Frame::new(x, y, w, h), standard_size: s })
    };
    find(layout).or_else(|| find(if id.starts_with("ph-media") || id == "ph-camera" { ids::TITLE_BULLETS_PHOTO } else { ids::TITLE_BODY }))
}

/// Как размер слайда переводит объекты макета.
enum Mapping {
    /// 16:9 → 4:3 (`true`) или обратно.
    Standard(bool),
    /// Прочие размеры: ×k по центру.
    Uniform { k: f64, dx: f64, dy: f64 },
}

fn same(a: Size, b: Size) -> bool {
    (a.width - b.width).abs() < 1e-9 && (a.height - b.height).abs() < 1e-9
}

impl Mapping {
    fn new(from: Size, to: Size) -> Self {
        if same(from, WIDE) && same(to, STANDARD) {
            Mapping::Standard(true)
        } else if same(from, STANDARD) && same(to, WIDE) {
            Mapping::Standard(false)
        } else {
            let (k, dx, dy) = fit(from, to);
            Mapping::Uniform { k, dx, dy }
        }
    }

    /// Кегли стилей текста темы.
    fn text(&self) -> f64 {
        match self {
            Mapping::Standard(true) => STANDARD_TEXT,
            Mapping::Standard(false) => 1.0 / STANDARD_TEXT,
            Mapping::Uniform { k, .. } => *k,
        }
    }

    /// Рамка объекта макета и множитель его текста.
    fn object(&self, layout: &str, o: &SlideObject) -> (Frame, f64) {
        let f = o.frame;
        match *self {
            Mapping::Uniform { k, dx, dy } => (scale_frame(f, k, dx, dy), k),
            Mapping::Standard(to_standard) => {
                let Some(s) = o.placeholder.and_then(|_| sample(layout, &o.id.0)) else {
                    // Украшения и номер слайда — по сторонам слайда.
                    let (sx, sy) = if to_standard { (STANDARD.width / WIDE.width, STEP_Y) } else { (WIDE.width / STANDARD.width, 1.0 / STEP_Y) };
                    let frame = Frame { x: f.x * sx, y: f.y * sy, width: f.width * sx, height: f.height * sy, ..f };
                    return (frame, self.text());
                };
                let (from, to, fs, ts, (fw, fh), (tw, th)) = if to_standard {
                    (s.wide, s.standard, s.wide_size, s.standard_size, (WIDE.width, WIDE.height), (STANDARD.width, STANDARD.height))
                } else {
                    (s.standard, s.wide, Some(s.standard_size), s.wide_size.unwrap_or(0.0), (STANDARD.width, STANDARD.height), (WIDE.width, WIDE.height))
                };
                // Края рамки — по отрезкам «край слайда — образец — край слайда»: рамка образца
                // встаёт на место образца, отличие — в долях своего отрезка, рамка не выходит за слайд.
                let x = |v: f64| piecewise(v, [from.x, from.x + from.width, fw], [to.x, to.x + to.width, tw]);
                let y = |v: f64| piecewise(v, [from.y, from.y + from.height, fh], [to.y, to.y + to.height, th]);
                let (x0, x1, y0, y1) = (x(f.x), x(f.x + f.width), y(f.y), y(f.y + f.height));
                let frame = Frame { x: x0, y: y0, width: x1 - x0, height: y1 - y0, ..f };
                let text = match fs {
                    Some(fs) if fs > 0.0 && ts > 0.0 => ts / fs,
                    _ => self.text(),
                };
                (frame, text)
            }
        }
    }
}

/// Точка `v` отрезков 0 — a — b — end в те же отрезки 0 — a' — b' — end'.
fn piecewise(v: f64, from: [f64; 3], to: [f64; 3]) -> f64 {
    let lerp = |v: f64, a0: f64, a1: f64, b0: f64, b1: f64| if (a1 - a0).abs() < 1e-9 { b0 + (v - a0) } else { b0 + (v - a0) * (b1 - b0) / (a1 - a0) };
    if v <= from[0] {
        lerp(v, 0.0, from[0], 0.0, to[0])
    } else if v <= from[1] {
        lerp(v, from[0], from[1], to[0], to[1])
    } else {
        lerp(v, from[1], from[2], to[1], to[2])
    }
}

/// Множитель и сдвиг «×k по центру»: слайд `from` целиком входит в `to`, как у Keynote.
pub fn fit(from: Size, to: Size) -> (f64, f64, f64) {
    let k = (to.width / from.width).min(to.height / from.height);
    (k, (to.width - from.width * k) / 2.0, (to.height - from.height * k) / 2.0)
}

/// Рамка ×k со сдвигом.
pub fn scale_frame(f: Frame, k: f64, dx: f64, dy: f64) -> Frame {
    Frame { x: f.x * k + dx, y: f.y * k + dy, width: f.width * k, height: f.height * k, ..f }
}

/// Текст объекта (и вложенных в группу) ×`r`.
fn scale_object_text(o: &mut SlideObject, r: f64, round: bool) {
    match &mut o.content {
        ObjectContent::Text(t) => t.text.scale_sizes(r, round),
        ObjectContent::Shape(s) => {
            if let Some(t) = &mut s.text {
                t.scale_sizes(r, round);
            }
        }
        ObjectContent::Group(g) => g.objects.iter_mut().for_each(|c| scale_object_text(c, r, round)),
        _ => {}
    }
}

fn layout_object(map: &Mapping, layout: &str, o: &SlideObject) -> SlideObject {
    let (frame, r) = map.object(layout, o);
    let mut next = o.clone();
    if let ObjectContent::Group(g) = &mut next.content {
        // Вложенные объекты — тем же переводом, что и группа.
        let kx = frame.width / o.frame.width.max(1e-9);
        let ky = frame.height / o.frame.height.max(1e-9);
        let (ox, oy) = (frame.x - o.frame.x * kx, frame.y - o.frame.y * ky);
        for c in &mut g.objects {
            c.frame = Frame { x: c.frame.x * kx + ox, y: c.frame.y * ky + oy, width: c.frame.width * kx, height: c.frame.height * ky, ..c.frame };
        }
    }
    next.frame = frame;
    scale_object_text(&mut next, r, true);
    next
}

/// Тема `theme`, сделанная для слайда `from`, под слайд `to`: макеты, стили текста и абзацев.
pub fn theme_for_size(theme: &Theme, from: Size, to: Size) -> Theme {
    let mut t = theme.clone();
    if same(from, to) || from.width <= 0.0 || from.height <= 0.0 {
        return t;
    }
    let map = Mapping::new(from, to);
    for l in &mut t.layouts {
        let id = l.id.as_str().to_string();
        l.objects = l.objects.iter().map(|o| layout_object(&map, &id, o)).collect();
        l.hidden_placeholders = l.hidden_placeholders.iter().map(|o| layout_object(&map, &id, o)).collect();
    }
    let r = map.text();
    let s = &mut t.text_styles;
    for style in [&mut s.default, &mut s.title, &mut s.subtitle, &mut s.body, &mut s.caption, &mut s.label, &mut s.text_box] {
        style.scale(r, true);
    }
    if let Some(shape) = &mut s.shape {
        shape.scale(r, true);
    }
    for p in &mut t.paragraph_styles {
        p.style.scale(r, true);
    }
    t
}
