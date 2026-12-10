//! «Брифинг» как у Keynote 14.5 (замер кадров 05.12, слайд 1920×1080; цвета в P3 —
//! в sRGB они дают числа Keynote, например фон титула #54818f): у каждого вида макета
//! свой фон, цвет линий сверху и снизу и цвет текста; на титуле подвал из трёх ячеек;
//! пункты — серый шеврон и полужирный тёмно-бирюзовый текст. Общие макеты строит
//! `layouts::keynote_layouts`, здесь они переодеваются по виду.

use mk_model::*;

use crate::{decor, layout_ids as ids};

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::rgb(r, g, b)
}

/// Фон титула и раздела (он же фон темы).
pub(crate) const TEAL: Color = rgb(0x5e, 0x80, 0x8d);
const BLUSH: Color = rgb(0xfd, 0xf5, 0xf2);
const LEMON: Color = rgb(0xf3, 0xf5, 0xb8);
const PINK: Color = rgb(0xf7, 0xcd, 0xc7);
pub(crate) const LIME: Color = rgb(0xed, 0xef, 0x61);
/// Текст «Информационного сообщения», «Важного факта» и цитаты; цвет текста темы.
pub(crate) const INK: Color = rgb(0x27, 0x55, 0x6c);
const PLUM_TEXT: Color = rgb(0x53, 0x4b, 0x62);
const PLUM_LINE: Color = rgb(0x38, 0x2d, 0x4e);
const BULLET_TEXT: Color = rgb(0x24, 0x50, 0x66);
const CHEVRON: Color = rgb(0x5e, 0x5e, 0x5e);
/// Шеврон у Keynote крупный (45 px высотой при тексте 25 px), текст в 50 px от левого края шеврона.
const CHEVRON_SIZE: f64 = 1.8;
/// Титул: заголовок выше общей рамки и его интервал (кадр Keynote 06.12).
const COVER_TITLE_UP: f64 = 19.0;
const COVER_TITLE_LINE: f64 = 0.85;
/// Титул: подзаголовок ниже общей рамки.
const COVER_SUBTITLE_DOWN: f64 = 9.0;
const CHEVRON_TEXT_INDENT: f64 = 54.0;
/// Белая рамка фото на «Заголовке, пунктах и фото» (замер кадра Keynote 05.12).
const PHOTO_BORDER: f64 = 8.0;
/// Межстрочный заголовка в левой колонке: у Keynote 97 пт между строками при 94 пт.
const HALF_TITLE_LINE: f64 = 0.84;

/// Линии от 58 до 1864 пт толщиной 6 пт: сверху на 70, снизу на 990 (у титула на 948).
const LINE_X: f64 = 58.0;
const LINE_W: f64 = 1806.0;
const LINE_H: f64 = 6.0;
const LEFT: f64 = 161.0;
const WIDTH: f64 = 1598.0;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Cover { photo: bool },
    Section,
    Content,
    Statement,
    Quote,
    Photo,
}

fn page(id: &str) -> Page {
    match id {
        ids::TITLE => Page::Cover { photo: false },
        ids::TITLE_PHOTO => Page::Cover { photo: true },
        ids::SECTION => Page::Section,
        ids::STATEMENT | ids::BIG_FACT => Page::Statement,
        ids::QUOTE => Page::Quote,
        ids::PHOTO | ids::PHOTO_3UP => Page::Photo,
        _ => Page::Content,
    }
}

/// Переодеть макеты темы, собранные общим построителем.
pub(crate) fn dress(layouts: &mut [Layout]) {
    for layout in layouts {
        dress_layout(layout);
    }
}

fn dress_layout(l: &mut Layout) {
    let id = l.id.as_str().to_string();
    let page = page(&id);
    l.background = match page {
        Page::Cover { .. } | Page::Section => None,
        Page::Content | Page::Photo => Some(Fill::solid(BLUSH)),
        Page::Statement => Some(Fill::solid(LEMON)),
        Page::Quote => Some(Fill::solid(PINK)),
    };
    let mut decorations = lines(page);
    if id == ids::PHOTO {
        // Фото на белом паспарту по рамке линий.
        decorations.push(decor::rect("Паспарту", LINE_X, 70.0, LINE_W, 918.0, Color::WHITE));
    }
    // Украшения под заполнителями; фото на весь слайд «Заголовка и фото» — под украшениями.
    let at = if id == ids::TITLE_PHOTO { l.objects.iter().take_while(|o| o.placeholder == Some(PlaceholderKind::Media)).count() } else { 0 };
    l.objects.splice(at..at, decorations);
    for o in l.objects.iter_mut().chain(l.hidden_placeholders.iter_mut()) {
        if let Some(kind) = o.placeholder {
            dress_placeholder(&id, page, kind, o);
        }
    }
    // Как у Keynote: у слайдов с пунктами подзаголовок скрыт и появляется галочкой «Подзаголовок».
    let with_bullets = [ids::TITLE_BODY, ids::TITLE_BULLETS_PHOTO, ids::TITLE_BULLETS_VIDEO_SMALL, ids::TITLE_BULLETS_VIDEO_LARGE];
    if with_bullets.contains(&id.as_str()) {
        if let Some(i) = l.objects.iter().position(|o| o.placeholder == Some(PlaceholderKind::Subtitle)) {
            let o = l.objects.remove(i);
            l.hidden_placeholders.push(o);
        }
    }
}

fn lines(page: Page) -> Vec<SlideObject> {
    let line = |name: &str, y: f64, color: Color| decor::rect(name, LINE_X, y, LINE_W, LINE_H, color);
    match page {
        Page::Photo => Vec::new(),
        Page::Cover { photo } => {
            let color = if photo { rgb(0x57, 0x7c, 0x93) } else { rgb(0x2c, 0x59, 0x6e) };
            // Подвал: «Тема» | «Автор и дата» | «Место», черты между ячейками.
            let divider = |name: &str, x: f64| decor::rect(name, x, 948.0, 5.0, 88.0, color);
            vec![line("Линия сверху", 70.0, color), line("Линия подвала", 948.0, color), divider("Черта подвала 1", 512.0), divider("Черта подвала 2", 1406.0)]
        }
        _ => {
            let color = match page {
                Page::Section => LIME,
                Page::Statement => rgb(0x56, 0x79, 0x8c),
                Page::Quote => rgb(0x24, 0x58, 0x6d),
                _ => PLUM_LINE,
            };
            vec![line("Линия сверху", 70.0, color), line("Линия снизу", 990.0, color)]
        }
    }
}

/// Рамка, кегль, цвет и выравнивание заполнителя по виду макета.
fn dress_placeholder(id: &str, page: Page, kind: PlaceholderKind, o: &mut SlideObject) {
    use PlaceholderKind::*;
    use TextAlign::Center;
    use VerticalAlign::{Bottom, Middle, Top};
    let half = matches!(id, ids::TITLE_BULLETS_PHOTO | ids::TITLE_BULLETS_VIDEO_SMALL | ids::TITLE_BULLETS_VIDEO_LARGE);
    if kind == Media || kind == LiveVideo {
        if id == ids::PHOTO {
            o.frame = Frame::new(64.0, 76.0, 1794.0, 906.0);
        } else if half && kind == Media {
            // Фото в белой рамке 8 пт (обводка по краю рамки): снаружи 1073–1865 × 143–937.
            o.frame = Frame::new(1077.0, 147.5, 784.0, 785.0);
            if let ObjectContent::Shape(s) = &mut o.content {
                s.stroke = Some(Stroke { color: Color::WHITE, width: PHOTO_BORDER, dash: DashStyle::Solid });
            }
        } else if id == ids::TITLE_BULLETS_VIDEO_LARGE {
            o.frame = Frame::new(1079.0, 150.0, 780.0, 775.0);
        }
        return;
    }
    if kind == SlideNumber {
        return;
    }
    let frame = |x, y, w, h| Some(Frame::new(x, y, w, h));
    let wide = |y, h| frame(LEFT, y, WIDTH, h);
    // (рамка, кегль, цвет, по центру, по вертикали, полужирный, прописные)
    let (new_frame, size, color, center, valign, bold, caps): (Option<Frame>, Option<f64>, Color, bool, Option<VerticalAlign>, bool, bool) = match (page, kind) {
        (Page::Cover { .. }, Title) => (None, None, Color::WHITE, true, None, true, false),
        (Page::Cover { photo }, Subtitle) => (None, Some(37.0), if photo { Color::WHITE } else { LIME }, true, None, true, false),
        (Page::Cover { photo }, Body) => (frame(546.0, 962.0, 830.0, 60.0), Some(36.0), if photo { Color::WHITE } else { LIME }, true, Some(Middle), true, false),
        (Page::Section, _) => (wide(337.0, 447.0), Some(114.0), LIME, true, Some(Middle), true, false),
        (Page::Statement, Body) if id == ids::BIG_FACT => (wide(117.0, 547.0), Some(256.0), INK, true, Some(Bottom), true, false),
        (Page::Statement, Subtitle) => (wide(666.0, 53.0), Some(36.0), INK, true, Some(Top), true, false),
        (Page::Statement, _) => (wide(340.0, 371.0), Some(91.0), INK, true, Some(Middle), true, true),
        (Page::Quote, Body) => (wide(336.0, 372.0), Some(98.0), INK, true, Some(Middle), true, true),
        (Page::Quote, _) => (wide(896.0, 59.0), Some(36.0), TEAL, true, Some(Top), true, false),
        (_, Title) if half => (frame(100.0, 145.0, 929.0, 321.0), None, PLUM_TEXT, true, Some(Bottom), true, false),
        (_, Subtitle) if half => (frame(100.0, 466.0, 929.0, 50.0), None, PLUM_TEXT, true, Some(Top), true, false),
        (_, Body) if half => (frame(157.0, 522.0, 872.0, 438.0), None, BULLET_TEXT, false, None, true, false),
        (_, Title) => (None, None, PLUM_TEXT, true, Some(Middle), true, false),
        (_, Subtitle) => (None, None, PLUM_TEXT, true, None, true, false),
        _ => (None, None, BULLET_TEXT, false, None, true, false),
    };
    if let Some(f) = new_frame {
        o.frame = f;
    }
    match (page, kind) {
        (Page::Cover { .. }, Title) => o.frame.y -= COVER_TITLE_UP,
        (Page::Cover { .. }, Subtitle) => o.frame.y += COVER_SUBTITLE_DOWN,
        _ => {}
    }
    // Шеврон «Заголовка и пунктов» у Keynote на 6 пт левее поля темы (замер кадров 05.12).
    if id == ids::TITLE_BODY && kind == Body {
        o.frame.x -= 6.0;
        o.frame.width += 6.0;
    }
    let Some(c) = o.text_content_mut() else { return };
    if let Some(size) = size {
        c.char_style.font_size = Some(size);
    }
    c.char_style.color = Some(color);
    c.char_style.bold = Some(bold);
    c.char_style.font_weight = None;
    if caps {
        c.char_style.capitalization = Some(Capitalization::AllCaps);
    }
    if center {
        c.paragraph_style.align = Some(Center);
    }
    if let Some(v) = valign {
        c.vertical_align = v;
    }
    // Титул: по кадру Keynote 14.5 (06.12) строки заголовка через 119 пт, первая на 19 пт выше
    // общей рамки, подзаголовок на 9 пт ниже.
    if matches!(page, Page::Cover { .. }) && kind == Title {
        c.paragraph_style.line_spacing = Some(COVER_TITLE_LINE);
    }
    // Заголовок в левой колонке у Keynote прижат к низу рамки, строки реже (97 пт между строками).
    if half && kind == Title {
        c.paragraph_style.line_spacing = Some(HALF_TITLE_LINE);
    }
    if c.paragraph_style.bullet != Some(Bullet::None) && kind == Body && matches!(page, Page::Content) {
        c.paragraph_style.bullet = Some(Bullet::Char { char: "❯".into() });
        c.paragraph_style.bullet_color = Some(CHEVRON);
        c.paragraph_style.bullet_size = Some(CHEVRON_SIZE);
        c.paragraph_style.text_indent = Some(CHEVRON_TEXT_INDENT);
    }
}
