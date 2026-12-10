//! Набор тем окна «Выбрать тему»: по разделам Keynote 14.5. С плиток Keynote взяты
//! только числа: цвета фона и текста, насыщенность и начертание шрифта, прописные,
//! выравнивание и место текста на титульном слайде. Фото и фактуры — свои
//! (`textures/README.md`), шрифты — из тех, что есть на Mac и знают кириллицу.

use mk_model::*;

use super::{build_theme, layout_ids, Decorations, ThemeSpec};
use crate::decor::{alpha, ellipse, frame_outline, full_photo, outline, photo, rect, rotated, shape, Deco, H, W};
use crate::dynamic::{at, blur, even, flow, mountains, waves};
use crate::textures::ThemeTexture;

const fn c(hex: u32) -> Color {
    Color::rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn spec(id: &'static str, name: &'static str, background: u32, text: u32, accents: [u32; 6]) -> ThemeSpec {
    ThemeSpec::plain(id, name, c(background), c(text), accents.map(c))
}

fn linear(angle: f64, hex: &[u32]) -> Fill {
    Fill::LinearGradient { angle, stops: even(hex) }
}

fn fonts(title: &'static str, body: &'static str) -> (Option<&'static str>, Option<&'static str>) {
    (Some(title), Some(body))
}

/// Фото темы в рамке-паспарту: подложка цвета `mat` на `border` шире фото.
fn matted(x: f64, y: f64, w: f64, h: f64, border: f64, mat: Fill, photo_name: &str) -> Vec<SlideObject> {
    vec![
        shape("Паспарту", Frame::new(x - border, y - border, w + 2.0 * border, h + 2.0 * border), ShapeGeometry::Rectangle, mat),
        photo("Фото", Frame::new(x, y, w, h), photo_name),
    ]
}

/// Только украшения титульного слайда.
fn cover(title: Vec<SlideObject>) -> Deco {
    Deco { title, content: Vec::new() }
}

/// Новые темы (без шести прежних).
pub(crate) fn themes() -> Vec<Theme> {
    [
        // Обычные.
        classic_white(),
        plain_white(),
        plain_black(),
        // Динамические.
        dynamic_color(),
        waves_light(),
        waves_dark(),
        clouds_light(),
        clouds_dark(),
        dynamic_rainbow(),
        // Минимализм.
        minimal_light(),
        simple_color(),
        color_gradient_light(),
        color_gradient(),
        salon(),
        portfolio(),
        silence(),
        photo_review(),
        // Яркие.
        multicolor(),
        showcase(),
        academic(),
        designer(),
        exhibition(),
        // Редакционная статья.
        feature_story(),
        fashion_album(),
        classic(),
        editorial(),
        // Портфолио.
        technical(),
        project(),
        graph_paper(),
        chalkboard(),
        photo_portfolio(),
        leather(),
        // Ремесло.
        handmade(),
        improv(),
        sketch(),
        kyoto(),
        felt(),
        craft(),
        // Текстурные.
        parchment(),
        renaissance(),
        morocco(),
        book_cloth(),
        retro(),
        typography(),
        harmony(),
        marble(),
        concrete(),
    ]
    .into_iter()
    .map(build_theme)
    .map(dress_academic)
    .collect()
}

/// Титул «Академической» у Keynote 14.5 — ровный #000031 без фото (кадр 05.12);
/// у остальных макетов фон темы.
/// Тексты титула — по рамкам и кеглям Keynote: подзаголовок салатовый сверху, заголовок между
/// линиями, «АВТОР И ДАТА» салатовым жирным прописными под нижней линией.
fn dress_academic(mut theme: Theme) -> Theme {
    if theme.id.as_str() == "academic" {
        if let Some(title) = theme.layouts.iter_mut().find(|l| l.id.as_str() == layout_ids::TITLE) {
            title.background = Some(Fill::solid(c(0x000031)));
            for o in &mut title.objects {
                let Some(kind) = o.placeholder else { continue };
                let (y, h, size, color, bold, caps) = match kind {
                    PlaceholderKind::Subtitle => (64.0, 184.0, 81.0, ACADEMIC_LIME, false, false),
                    PlaceholderKind::Title => (745.0, 210.0, 154.0, c(0xffffff), true, false),
                    PlaceholderKind::Body => (962.0, 60.0, 28.0, ACADEMIC_LIME, true, true),
                    _ => continue,
                };
                o.frame = Frame { x: 46.0, y, width: 1828.0, height: h, ..o.frame };
                if let ObjectContent::Text(t) = &mut o.content {
                    t.text.vertical_align = VerticalAlign::Top;
                    let cs = &mut t.text.char_style;
                    cs.font_size = Some(size);
                    cs.color = Some(color);
                    cs.bold = Some(bold);
                    cs.font_weight = None;
                    if caps {
                        cs.capitalization = Some(Capitalization::AllCaps);
                    }
                    if kind == PlaceholderKind::Title {
                        // Founders Grotesk у Keynote уже Helvetica Neue: при той же высоте букв строка та же по ширине.
                        cs.letter_spacing = Some(-6.5);
                    }
                }
            }
        }
    }
    theme
}

/// Салатовый «Академической» Keynote (линии и подзаголовок титула, кадр 05.12).
const ACADEMIC_LIME: Color = Color::rgb(0xcb, 0xf6, 0x56);

// ───────────────────────────── Обычные ─────────────────────────────

/// Белая, тяжёлый контрастный антиквенный заголовок по центру.
fn classic_white() -> ThemeSpec {
    let (title_font, body_font) = fonts("Didot", "Helvetica Neue");
    ThemeSpec {
        title_font,
        body_font,
        // «Надпись» у Keynote — обычная, не «Средний» (кадр 05.12).
        label_weight: Some(400),
        ..spec("classic-white", "Классическая белая", 0xffffff, 0x000000, [0x23395b, 0x8c2f39, 0xb08d57, 0x4a6c6f, 0x6b5b95, 0x7d7d7d])
    }
}

/// Белая, средний гротеск по центру, светло-серый подзаголовок.
fn plain_white() -> ThemeSpec {
    let (title_font, body_font) = fonts("Helvetica Neue", "Helvetica Neue");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_weight: Some(500),
        subtitle_bold: false,
        subtitle_color: Some(c(0x9f9f9f)),
        caption_color: Some(c(0x7a7a7a)),
        ..spec("plain-white", "Белая", 0xffffff, 0x1d1d1d, [0x00a3a3, 0xff6b4a, 0x3d5afe, 0xffb300, 0x8e44ad, 0x9e9e9e])
    }
}

/// Чёрная, белый средний гротеск по центру, серый подзаголовок.
fn plain_black() -> ThemeSpec {
    let (title_font, body_font) = fonts("Helvetica Neue", "Helvetica Neue");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_weight: Some(500),
        subtitle_bold: false,
        subtitle_color: Some(c(0x7a7a7a)),
        ..spec("plain-black", "Черная", 0x000000, 0xffffff, [0xffd60a, 0xff9f0a, 0x64d2ff, 0x30d158, 0xff375f, 0xbf5af2])
    }
}

// ─────────────────────────── Динамические ───────────────────────────

/// Лососевый фон с едва заметным движением, тёмный жирный текст слева.
fn dynamic_color() -> ThemeSpec {
    let (title_font, body_font) = fonts("Helvetica Neue", "Helvetica Neue");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        background_fill: Some(flow(at(&[(0.0, 0xe9776f), (0.5, 0xed827b), (1.0, 0xf1907f)]), 20.0, 3.0, 1.4)),
        subtitle_color: Some(c(0x6d2520)),
        ..spec("dynamic-color", "Динамическая цветная", 0xed827b, 0x1a0806, [0x6d2520, 0xffd166, 0x2b4c7e, 0xffffff, 0x5e3a87, 0x1a0806])
    }
}

/// Почти белый голубоватый фон с высокими пастельными волнами (персиково-розовая и серо-голубая),
/// тонкий тёмно-серый антиквенный текст. Цвета подобраны по кадру Keynote 14.5.
fn waves_light() -> ThemeSpec {
    let (title_font, body_font) = fonts("Superclarendon", "Superclarendon");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_bold: false,
        title_weight: Some(300),
        subtitle_bold: false,
        subtitle_color: Some(c(0x3d4049)),
        // Как у Keynote 14.5: розово-персиковые волны, сзади серо-голубая, внизу
        // сиреневая; фронт волн около середины слайда. Подобрано по кадру Keynote.
        background_fill: Some(waves(at(&[(0.0, 0xe6d8d6), (0.3333, 0xebc4b7), (0.6667, 0xc6d2da), (1.0, 0xbfb7c6)]), 0xf3fdfe, 100.0, 4.0, 6.5)),
        ..spec("waves-light", "Волны, динамическая светлая", 0xf3fdfe, 0x3d4049, [0x4a6cf7, 0xe76f8a, 0x2bb3a0, 0xf2a541, 0x8a5cf5, 0x6b7280])
    }
}

/// Чёрный фон с тёмно-синими волнами внизу, тонкий светло-серый антиквенный текст.
fn waves_dark() -> ThemeSpec {
    let (title_font, body_font) = fonts("Superclarendon", "Superclarendon");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_bold: false,
        title_weight: Some(300),
        subtitle_bold: false,
        subtitle_color: Some(c(0x7f7e81)),
        background_fill: Some(waves(at(&[(0.0, 0x0a1440), (0.3333, 0x101c50), (0.6667, 0x06102e), (1.0, 0x18244f)]), 0x010102, 45.0, 1.2, 4.5)),
        ..spec("waves-dark", "Волны, динамическая темная", 0x010102, 0xaaabae, [0x2cb6a8, 0x5ab0f0, 0xffc857, 0xff7a8a, 0xb49cff, 0xd6e4f0])
    }
}

/// Голубые облака, тающие в белое, чёрный жирный текст слева.
fn clouds_light() -> ThemeSpec {
    let (title_font, body_font) = fonts("Helvetica Neue", "Helvetica Neue");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        subtitle_color: Some(c(0x272f38)),
        background_fill: Some(blur(at(&[(0.0, 0xcfedfd), (0.45, 0xd8f1fc), (0.75, 0xf2fbff), (1.0, 0xffffff)]), 90.0, 2.0, 30.0)),
        ..spec("clouds-light", "Облака, динамическая светлая", 0xe7f6fd, 0x000000, [0x2f7fd6, 0xe58fb0, 0xe8b04b, 0x4fb39a, 0x9c7fe0, 0x7c8599])
    }
}

/// Чёрное небо и тёмно-синие горы облаков внизу, белый жирный текст слева.
fn clouds_dark() -> ThemeSpec {
    let (title_font, body_font) = fonts("Helvetica Neue", "Helvetica Neue");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        subtitle_color: Some(c(0xd7d8dd)),
        background_fill: Some(mountains(at(&[(0.0, 0x000002), (0.4, 0x000030), (0.7, 0x0a0a6a), (1.0, 0x000013)]), 20.0, 0.5, 3.0)),
        ..spec("clouds-dark", "Облака, динамическая темная", 0x000013, 0xffffff, [0x9db8ff, 0xff9ecf, 0xffd59e, 0x8ef0d2, 0xc7a6ff, 0xb8b6d9])
    }
}

/// Радуга по диагонали от салатового внизу слева к малиновому вверху справа, в середине оранжевый;
/// чёрный сверхжирный заголовок прописными ниже середины. Угол, растяжка и места цветов
/// подобраны по неподвижной плитке Keynote в окне «Выбрать тему».
fn dynamic_rainbow() -> ThemeSpec {
    let (title_font, body_font) = fonts("Avenir Next", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_weight: Some(800),
        title_caps: true,
        title_shift: 110.0,
        subtitle_caps: true,
        subtitle_color: Some(c(0x3e5a2a)),
        background_fill: Some(blur(at(&[(0.0, 0x72f674), (0.16, 0x72f674), (0.34, 0xd4c641), (0.49, 0xe9a83b), (0.64, 0xed6a8a), (0.76, 0xe833c1), (1.0, 0xe833c1)]), 50.0, 1.2, 41.0)),
        ..spec("dynamic-rainbow", "Динамическая радуга", 0xe9a83b, 0x000000, [0x3a0ca3, 0x06d6a0, 0xff3d7f, 0x1982c4, 0x000000, 0xffffff])
    }
}

// ──────────────────────────── Минимализм ────────────────────────────

/// Белая, тонкий серый антиквенный текст слева.
fn minimal_light() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_bold: false,
        subtitle_bold: false,
        subtitle_color: Some(c(0xafafb1)),
        ..spec("minimal-light", "Минималистичная светлая", 0xffffff, 0x989899, [0x2b2b2b, 0xe4572e, 0x4f6d7a, 0xc0d6df, 0xdbb68f, 0x9a9a9a])
    }
}

/// Тёмно-синяя, белый жирный заголовок слева и голубой подзаголовок.
fn simple_color() -> ThemeSpec {
    let (title_font, body_font) = fonts("Helvetica Neue", "Helvetica Neue");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        subtitle_color: Some(c(0x4b8ad1)),
        ..spec("simple-color", "Простая цветная", 0x12335f, 0xffffff, [0x4b8ad1, 0xffd23f, 0xff6f91, 0x3bceac, 0x9bb1ff, 0xffffff])
    }
}

/// Белая, сине-фиолетовый заголовок по центру (у Keynote — градиентом в буквах).
fn color_gradient_light() -> ThemeSpec {
    let (title_font, body_font) = fonts("Avenir Next", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        title_color: Some(c(0x875ad6)),
        subtitle_color: Some(c(0x2d2d2d)),
        ..spec("color-gradient-light", "Градиент цвета\u{a0}— светлая", 0xffffff, 0x2d2d2d, [0x6572d8, 0xaa42d3, 0x4a90c2, 0x5fb49c, 0xf0a35e, 0x8d8aa0])
    }
}

/// Чёрная, уходящая вниз в тёмно-серый; сине-фиолетовый заголовок по центру.
fn color_gradient() -> ThemeSpec {
    let (title_font, body_font) = fonts("Avenir Next", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        background_fill: Some(linear(90.0, &[0x060606, 0x1c1c1c, 0x353535])),
        title_color: Some(c(0x8f84df)),
        subtitle_color: Some(c(0xc0c0c0)),
        ..spec("color-gradient", "Градиент цвета", 0x1c1c1c, 0xffffff, [0x71bbe7, 0xac4cd7, 0x9bf6ff, 0xfdffb6, 0xcaffbf, 0xffc6ff])
    }
}

/// Светло-серое фото на титульном, тонкий серый заголовок прописными внизу по центру.
fn salon() -> ThemeSpec {
    let (title_font, body_font) = fonts("Helvetica Neue", "Helvetica Neue");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_weight: Some(300),
        title_caps: true,
        title_shift: 315.0,
        subtitle_bold: false,
        subtitle_color: Some(c(0xb8babd)),
        decorations: Decorations::Custom(|_| cover(vec![full_photo("salon")])),
        ..spec("salon", "Магазин-салон", 0xe1e4e7, 0x9e9ea0, [0xb4846c, 0x7d5a50, 0xe5b299, 0x6b705c, 0xa5a58d, 0xcb997e])
    }
}

/// Белая, фото в левом верхнем углу, небольшой текст внизу слева.
fn portfolio() -> ThemeSpec {
    let (title_font, body_font) = fonts("Helvetica Neue", "Helvetica Neue");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_bold: false,
        title_size: 72.0,
        title_shift: 340.0,
        subtitle_bold: false,
        subtitle_color: Some(c(0x8e8e93)),
        decorations: Decorations::Custom(|_| cover(vec![photo("Фото", Frame::new(0.0, 0.0, 900.0, 800.0), "portfolio")])),
        ..spec("portfolio", "Портфолио", 0xffffff, 0x3a3a3a, [0xff3b30, 0x111111, 0x8e8e93, 0x007aff, 0xffcc00, 0x34c759])
    }
}

/// «Тишина»: песочный фон, мягкий гротеск по центру и большой бледный круг.
fn silence() -> ThemeSpec {
    let (title_font, body_font) = fonts("Gill Sans", "Gill Sans");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        decorations: Decorations::Custom(|_| Deco {
            title: vec![ellipse("Круг", 1250.0, 180.0, 720.0, 720.0, c(0xe5e0d6))],
            content: vec![ellipse("Круг", 1640.0, -180.0, 460.0, 460.0, c(0xe7e2d9))],
        }),
        ..spec("silence", "Тишина", 0xefece6, 0x3a3a38, [0x8a7f72, 0xb5a999, 0x5f6f65, 0xc9b79c, 0x7a8b99, 0x3a3a38])
    }
}

/// Тёмное фото сцены на весь титульный, светлый средний гротеск прописными наверху слева.
fn photo_review() -> ThemeSpec {
    let (title_font, body_font) = fonts("Avenir Next", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_bold: false,
        title_weight: Some(500),
        title_caps: true,
        title_size: 84.0,
        title_shift: -350.0,
        subtitle_caps: true,
        subtitle_color: Some(c(0xc5c4ee)),
        decorations: Decorations::Custom(|_| cover(vec![full_photo("photo-review")])),
        ..spec("photo-review", "Фотообзор", 0x150c18, 0xe6e6f5, [0xff453a, 0xf2f2f2, 0x8e8e93, 0xffd60a, 0x0a84ff, 0x30d158])
    }
}

// ───────────────────────────── Яркие ─────────────────────────────

/// Яркое фото на весь титульный, белый узкий жирный заголовок прописными слева.
fn multicolor() -> ThemeSpec {
    let (title_font, body_font) = fonts("DIN Condensed", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_caps: true,
        title_size: 170.0,
        title_shift: -160.0,
        title_color: Some(c(0xffffff)),
        subtitle_caps: true,
        subtitle_color: Some(c(0xffffff)),
        decorations: Decorations::Custom(|_| cover(vec![full_photo("multicolor")])),
        ..spec("multicolor", "Разноцветная", 0x7fd3f9, 0x0f2a3a, [0xff595e, 0xffca3a, 0x8ac926, 0x1982c4, 0x6a4c93, 0xff924c])
    }
}

/// Бирюзовое фото на весь титульный, чёрный геометрический гротеск прописными слева.
fn showcase() -> ThemeSpec {
    let (title_font, body_font) = fonts("Futura", "Futura");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_caps: true,
        title_shift: 40.0,
        subtitle_caps: true,
        // «Надпись» у Keynote — полужирная 22 пт (кадр 05.12).
        label_weight: Some(600),
        label_bold: true,
        label_size: Some(22.0),
        decorations: Decorations::Custom(|_| cover(vec![full_photo("showcase")])),
        ..spec("showcase", "Витрина", 0x72d3d4, 0x141414, [0x111111, 0xff3d00, 0x2962ff, 0xffffff, 0x00c853, 0xaa00ff])
    }
}

/// Тёмно-синее фото на весь титульный, белый жирный заголовок внизу слева над салатовой линией.
fn academic() -> ThemeSpec {
    // У Keynote — гротеск Founders Grotesk (шрифт Apple); ближе всего с кириллицей Helvetica Neue.
    let (title_font, body_font) = fonts("Helvetica Neue", "Helvetica Neue");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_shift: 345.0,
        // Как у Keynote 14.5: титул без фото, только линия; фон титула ставит `dress_academic`.
        decorations: Decorations::Custom(|_| cover(vec![rect("Линия", 50.0, 741.0, 1821.0, 9.0, ACADEMIC_LIME), rect("Линия", 50.0, 958.0, 1821.0, 3.0, ACADEMIC_LIME)])),
        ..spec("academic", "Академическая", 0x14206a, 0xffffff, [0xd0dc8c, 0xc9a227, 0x8ab4f8, 0x3f6e5a, 0x5b6c8f, 0xffffff])
    }
}

/// Тёмно-серая, крупный голубой узкий заголовок прописными внизу, серый подзаголовок над линией.
fn designer() -> ThemeSpec {
    let (title_font, body_font) = fonts("DIN Condensed", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_caps: true,
        title_size: 230.0,
        title_shift: 290.0,
        subtitle_above: true,
        subtitle_font: Some("DIN Condensed"),
        subtitle_bold: false,
        subtitle_caps: true,
        subtitle_color: Some(c(0xa1a0a0)),
        decorations: Decorations::Custom(|_| cover(vec![rect("Линия", 95.0, 738.0, 1730.0, 3.0, c(0x6a6a6a))])),
        ..spec("designer", "Дизайнерская", 0x222222, 0x58a3d7, [0x58a3d7, 0xffb000, 0xff2e88, 0x7cff6b, 0xa66cff, 0xf5f5f5])
    }
}

/// Красная афиша с косыми полупрозрачными плашками и белой полосой; серый узкий заголовок справа.
fn exhibition() -> ThemeSpec {
    let (title_font, body_font) = fonts("DIN Condensed", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Right,
        title_caps: true,
        title_size: 150.0,
        title_shift: 225.0,
        title_color: Some(c(0x5f5f5f)),
        subtitle_font: Some("Baskerville"),
        subtitle_bold: false,
        subtitle_italic: true,
        subtitle_color: Some(c(0xb0b0b0)),
        decorations: Decorations::Custom(|_| {
            cover(vec![
                rotated(rect("Плашка 1", -200.0, 40.0, 1300.0, 360.0, alpha(c(0xea9eb8), 150)), -18.0),
                rotated(rect("Плашка 2", 900.0, -120.0, 1300.0, 420.0, alpha(c(0x591311), 140)), 14.0),
                rotated(rect("Плашка 3", 300.0, 260.0, 1500.0, 300.0, alpha(c(0xbc352e), 170)), -8.0),
                rotated(rect("Плашка 4", 1200.0, 300.0, 900.0, 260.0, alpha(c(0xf0a090), 120)), 22.0),
                rect("Полоса", 0.0, 560.0, W, 430.0, c(0xffffff)),
            ])
        }),
        ..spec("exhibition", "Выставка", 0xc64634, 0xffffff, [0xea9eb8, 0x591311, 0xf0a090, 0xffffff, 0xffd166, 0x5f5f5f])
    }
}

// ──────────────────────── Редакционная статья ────────────────────────

/// Тёмно-синее фото на весь титульный, белые жирные засечки внизу по центру.
fn feature_story() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_shift: 265.0,
        subtitle_bold: false,
        subtitle_color: Some(c(0xd8d8e8)),
        decorations: Decorations::Custom(|_| cover(vec![full_photo("feature-story")])),
        ..spec("feature-story", "Тематический рассказ", 0x152559, 0xffffff, [0xb23a48, 0xffffff, 0x8ab4f8, 0x2f5d62, 0xd4a373, 0x5e548e])
    }
}

/// Светлая страница, большое фото в белом поле, белые контрастные засечки поверх фото.
fn fashion_album() -> ThemeSpec {
    let (title_font, body_font) = fonts("Didot", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        title_shift: 40.0,
        cover_text: Some(c(0xffffff)),
        decorations: Decorations::Custom(|_| cover(vec![photo("Фото", Frame::new(80.0, 80.0, 1760.0, 920.0), "fashion-album")])),
        ..spec("fashion-album", "Модный альбом", 0xf7f6f2, 0x0a0a0a, [0x0a0a0a, 0xc8102e, 0x9e9e9e, 0xd4af37, 0x5c5c5c, 0xe8e8e8])
    }
}

/// Тёплая страница, фото сверху, терракотовые засечки внизу слева.
fn classic() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_bold: false,
        title_size: 96.0,
        title_shift: 365.0,
        subtitle_bold: false,
        subtitle_color: Some(c(0x8a7f72)),
        decorations: Decorations::Custom(|_| cover(vec![photo("Фото", Frame::new(100.0, 70.0, 1750.0, 590.0), "classic")])),
        ..spec("classic", "Классическая", 0xf6f5ef, 0xb5685a, [0xb5685a, 0x2b2622, 0x936639, 0x4a5759, 0xa68a64, 0x582f0e])
    }
}

/// Светлая страница, чёрно-белое фото сверху, серые засечки внизу слева.
fn editorial() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_bold: false,
        title_shift: 310.0,
        subtitle_bold: false,
        subtitle_color: Some(c(0x8a9ab0)),
        decorations: Decorations::Custom(|_| cover(vec![photo("Фото", Frame::new(60.0, 50.0, 1800.0, 700.0), "editorial")])),
        ..spec("editorial", "Редакционная статья", 0xf0eee5, 0x5b5f6b, [0xd0021b, 0x5b5f6b, 0x8a9ab0, 0x0b5394, 0xf1c232, 0x38761d])
    }
}

// ──────────────────────────── Портфолио ────────────────────────────

/// Почти чёрная, фото сверху, тонкий белый гротеск внизу слева.
fn technical() -> ThemeSpec {
    let (title_font, body_font) = fonts("Helvetica Neue", "Helvetica Neue");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_bold: false,
        title_weight: Some(300),
        title_size: 100.0,
        title_shift: 315.0,
        subtitle_bold: false,
        subtitle_color: Some(c(0x61758f)),
        decorations: Decorations::Custom(|_| cover(vec![photo("Фото", Frame::new(110.0, 110.0, 1700.0, 640.0), "technical")])),
        ..spec("technical", "Техническая", 0x0e0b10, 0xffffff, [0x7fdbff, 0xffdc00, 0x61758f, 0x2ecc40, 0xff851b, 0xb10dc9])
    }
}

/// Графитовая, большое фото сверху, белый узкий жирный заголовок прописными внизу слева.
fn project() -> ThemeSpec {
    let (title_font, body_font) = fonts("Avenir Next Condensed", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_caps: true,
        title_size: 100.0,
        title_shift: 345.0,
        subtitle_caps: true,
        decorations: Decorations::Custom(|_| cover(vec![photo("Фото", Frame::new(50.0, 40.0, 1820.0, 760.0), "project")])),
        ..spec("project", "Проект", 0x383844, 0xffffff, [0xf26419, 0x86bbd8, 0x33658a, 0xf6ae2d, 0x758e4f, 0xffffff])
    }
}

/// Клетчатая бумага, фото справа, голубой рукописный заголовок слева.
fn graph_paper() -> ThemeSpec {
    let (title_font, body_font) = fonts("Chalkboard SE", "Chalkboard SE");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        margin: 270.0,
        title_size: 90.0,
        title_shift: -60.0,
        subtitle_bold: false,
        subtitle_color: Some(c(0x8e8f90)),
        background_fill: Some(ThemeTexture::GraphPaper.fill()),
        decorations: Decorations::Custom(|_| cover(vec![photo("Фото", Frame::new(1270.0, 95.0, 600.0, 850.0), "graph-paper")])),
        ..spec("graph-paper", "Клетчатая бумага", 0xf7f8f5, 0x66a2cf, [0xe63946, 0x1d3557, 0x66a2cf, 0x2a9d8f, 0xf4a261, 0x6d597a])
    }
}

/// Классная доска, фото в светлой рамке, белый рукописный текст внизу по центру.
fn chalkboard() -> ThemeSpec {
    let (title_font, body_font) = fonts("Chalkboard SE", "Chalkboard SE");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_size: 110.0,
        title_shift: 325.0,
        subtitle_bold: false,
        background_fill: Some(ThemeTexture::Chalkboard.fill()),
        decorations: Decorations::Custom(|_| cover(matted(375.0, 60.0, 1165.0, 680.0, 15.0, Fill::solid(c(0xe8ece9)), "chalkboard"))),
        ..spec("chalkboard", "Классная доска", 0x2e3335, 0xffffff, [0xfff3a3, 0xa8e6cf, 0xffb3c1, 0x9ad0f5, 0xffd3a5, 0xf4f1e8])
    }
}

/// Тёмная, чёрно-белое фото в тонкой светлой рамке, засечки прописными внизу по центру.
fn photo_portfolio() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_caps: true,
        title_size: 80.0,
        title_shift: 335.0,
        subtitle_color: Some(c(0xb6b4b3)),
        decorations: Decorations::Custom(|_| cover(matted(260.0, 160.0, 1430.0, 540.0, 6.0, Fill::solid(c(0xd4d7d4)), "photo-portfolio"))),
        ..spec("photo-portfolio", "Фотопортфолио", 0x302f2b, 0xd3d1cf, [0xd4af37, 0xd3d1cf, 0x8e8e93, 0x5ac8fa, 0xff9f0a, 0x30d158])
    }
}

/// Тёмная кожа с золотой строчкой по краю, засечки цвета старого золота по центру.
fn leather() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_shift: -75.0,
        subtitle_bold: false,
        subtitle_italic: true,
        subtitle_color: Some(c(0xa48f68)),
        background_fill: Some(ThemeTexture::Leather.fill()),
        decorations: Decorations::Custom(|d| {
            let stitch = vec![frame_outline("Строчка", 36.0, alpha(d.accents[0], 220), 3.0, DashStyle::Dash)];
            Deco { title: stitch.clone(), content: stitch }
        }),
        ..spec("leather", "Кожаный переплет", 0x412d2a, 0xb8a47c, [0xd4a85a, 0xf3e3c3, 0x9c6644, 0x7f9172, 0xc97c5d, 0xb8a07e])
    }
}

// ───────────────────────────── Ремесло ─────────────────────────────

/// Серо-бежевая, фото сверху, тёмный полужирный гротеск прописными внизу слева.
fn handmade() -> ThemeSpec {
    let (title_font, body_font) = fonts("Avenir Next", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_weight: Some(600),
        title_caps: true,
        title_size: 64.0,
        margin: 170.0,
        title_shift: 305.0,
        subtitle_bold: false,
        subtitle_caps: true,
        subtitle_color: Some(c(0x8a8177)),
        decorations: Decorations::Custom(|_| cover(vec![photo("Фото", Frame::new(90.0, 40.0, 1740.0, 640.0), "handmade")])),
        ..spec("handmade", "Ручная работа", 0xaca295, 0x454038, [0xf4ead5, 0x8c2f39, 0x454038, 0x4a6741, 0xd9a441, 0x5c3d2e])
    }
}

/// Кирпично-оранжевая, чёрно-белое фото сверху, белые брусковые засечки по центру.
fn improv() -> ThemeSpec {
    let (title_font, body_font) = fonts("Rockwell", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        title_size: 100.0,
        title_shift: 320.0,
        decorations: Decorations::Custom(|_| {
            cover(vec![photo("Фото", Frame::new(40.0, 40.0, 1840.0, 690.0), "improv"), rect("Линия", 760.0, 905.0, 400.0, 2.0, alpha(c(0xffffff), 160))])
        }),
        ..spec("improv", "Импровизация", 0xb44622, 0xffffff, [0xe9c46a, 0xffffff, 0x2a9d8f, 0x264653, 0xf4a261, 0x8ab17d])
    }
}

/// Бумага для эскизов в коричневой скруглённой рамке, гротеск прописными по центру.
fn sketch() -> ThemeSpec {
    let (title_font, body_font) = fonts("Gill Sans", "Gill Sans");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_caps: true,
        title_shift: 35.0,
        subtitle_above: true,
        subtitle_bold: false,
        subtitle_caps: true,
        subtitle_color: Some(c(0x6f6d6a)),
        background_fill: Some(ThemeTexture::SketchPaper.fill()),
        decorations: Decorations::Custom(|_| {
            let border = |inset: f64| outline("Рамка", Frame::new(inset, inset, W - 2.0 * inset, H - 2.0 * inset), ShapeGeometry::RoundedRectangle { corner_radius: 40.0 }, c(0x6b3f22), 12.0, DashStyle::Solid);
            Deco { title: vec![border(30.0)], content: vec![border(22.0)] }
        }),
        ..spec("sketch", "Эскиз", 0xf2efea, 0x595854, [0x6b3f22, 0xd1495b, 0x00798c, 0xedae49, 0x30638e, 0x8d8d8d])
    }
}

/// Оливковая, фото в кайме из бумаги васи, светлые засечки прописными по центру.
fn kyoto() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_caps: true,
        title_size: 96.0,
        title_shift: 345.0,
        subtitle_bold: false,
        subtitle_italic: true,
        subtitle_color: Some(c(0xd3caa4)),
        decorations: Decorations::Custom(|_| {
            cover(vec![
                shape("Кайма", Frame::new(50.0, 25.0, 1820.0, 755.0), ShapeGeometry::Rectangle, ThemeTexture::Washi.fill()),
                photo("Фото", Frame::new(75.0, 50.0, 1770.0, 705.0), "kyoto"),
            ])
        }),
        ..spec("kyoto", "Киото", 0x848464, 0xfbf8e3, [0xc0392b, 0xfbf8e3, 0xd3caa4, 0xb08d57, 0x4a5d73, 0xd98880])
    }
}

/// Войлок, светлая панель с фото сверху, серые засечки по центру.
fn felt() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_size: 100.0,
        title_shift: 330.0,
        title_color: Some(c(0x6a6d63)),
        subtitle_bold: false,
        subtitle_italic: true,
        subtitle_color: Some(c(0x87969a)),
        background_fill: Some(ThemeTexture::Felt.fill()),
        decorations: Decorations::Custom(|_| {
            cover(vec![rect("Панель", 40.0, 40.0, 1840.0, 1000.0, c(0xe2e4d8)), photo("Фото", Frame::new(40.0, 40.0, 1840.0, 700.0), "felt")])
        }),
        ..spec("felt", "Ворсистое полотно", 0x587d85, 0xfbfbf7, [0xffd166, 0xfbfbf7, 0xef476f, 0x06d6a0, 0xf78c6b, 0x118ab2])
    }
}

/// Бирюзовая, фото сверху, курсивные засечки по центру.
fn craft() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_italic: true,
        title_shift: 280.0,
        subtitle_bold: false,
        subtitle_italic: true,
        subtitle_color: Some(c(0xc07a90)),
        decorations: Decorations::Custom(|_| cover(vec![photo("Фото", Frame::new(190.0, 165.0, 1545.0, 515.0), "craft")])),
        ..spec("craft", "Ремесло", 0x9dd5db, 0x4a4458, [0xc07a90, 0x4a4458, 0x6b8f71, 0xc44536, 0xd9a441, 0x5f6b7a])
    }
}

// ──────────────────────────── Текстурные ────────────────────────────

/// Пергамент, коричневые засечки по центру.
fn parchment() -> ThemeSpec {
    let (title_font, body_font) = fonts("Palatino", "Palatino");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_size: 96.0,
        title_shift: -35.0,
        subtitle_color: Some(c(0x7a6f5a)),
        background_fill: Some(ThemeTexture::Parchment.fill()),
        ..spec("parchment", "Пергамент", 0xeddbbd, 0x6b6150, [0x8b4513, 0x3e2a14, 0x6b8e23, 0xb8860b, 0x7b3f61, 0x556b2f])
    }
}

/// Оливковая, фото над полосой фрески, засечки по центру.
fn renaissance() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_shift: 255.0,
        subtitle_bold: false,
        subtitle_italic: true,
        decorations: Decorations::Custom(|_| {
            cover(vec![
                shape("Фреска", Frame::new(50.0, 620.0, 1820.0, 420.0), ShapeGeometry::Rectangle, ThemeTexture::Fresco.fill()),
                rect("Высветление", 50.0, 620.0, 1820.0, 420.0, alpha(c(0xf3ead2), 170)),
                photo("Фото", Frame::new(250.0, 60.0, 1420.0, 610.0), "renaissance"),
            ])
        }),
        ..spec("renaissance", "Ренессанс", 0xbfc596, 0x6e5f48, [0x7a2e1f, 0x3b1f14, 0x2f4f4f, 0xc9a227, 0x5d3a6e, 0x8b6b3d])
    }
}

/// Тёмно-синий лён, фото сверху, светлые засечки внизу по центру.
fn morocco() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_size: 100.0,
        title_shift: 365.0,
        subtitle_bold: false,
        subtitle_italic: true,
        subtitle_color: Some(c(0xc8bca4)),
        background_fill: Some(ThemeTexture::BookCloth.fill()),
        decorations: Decorations::Custom(|_| cover(vec![photo("Фото", Frame::new(220.0, 100.0, 1480.0, 540.0), "morocco")])),
        ..spec("morocco", "Марокко", 0x232a39, 0xe8dcc4, [0xf2c14e, 0x1b998b, 0xe8dcc4, 0x2d5d7b, 0xe7a977, 0x6a994e])
    }
}

/// Шалфейная ткань со строчкой у корешка, фото справа, гротеск слева.
fn book_cloth() -> ThemeSpec {
    let (title_font, body_font) = fonts("Gill Sans", "Gill Sans");
    ThemeSpec {
        title_font,
        body_font,
        title_align: TextAlign::Left,
        title_bold: false,
        title_size: 80.0,
        margin: 300.0,
        subtitle_bold: false,
        decorations: Decorations::Custom(|_| {
            let stitch = || outline("Строчка", Frame::new(60.0, -10.0, 0.0, H + 20.0), ShapeGeometry::Rectangle, c(0x8a9070), 3.0, DashStyle::Dash);
            Deco { title: vec![stitch(), photo("Фото", Frame::new(1100.0, 110.0, 675.0, 860.0), "book-cloth")], content: vec![stitch()] }
        }),
        ..spec("book-cloth", "Тканый переплет", 0xa4aa87, 0x64684e, [0xd4af37, 0x64684e, 0x8fb8de, 0xc97b84, 0x9cba8f, 0xe0c097])
    }
}

/// Оливково-серая, фото в светлом паспарту, гравюрные прописные по центру.
fn retro() -> ThemeSpec {
    let (title_font, body_font) = fonts("Copperplate", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        title_caps: true,
        title_size: 84.0,
        title_shift: 300.0,
        subtitle_caps: true,
        decorations: Decorations::Custom(|_| cover(matted(560.0, 115.0, 860.0, 590.0, 10.0, Fill::solid(c(0xece6d6)), "retro"))),
        ..spec("retro", "Ретро", 0x858a6e, 0xeeeddf, [0xd9531e, 0xe8a33d, 0x7a4419, 0x2e7d6b, 0xb5442c, 0xeeeddf])
    }
}

/// Мешковина в тёмной рамке, засечки прописными наверху, фото внизу.
fn typography() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_caps: true,
        title_size: 96.0,
        title_shift: -370.0,
        subtitle_bold: false,
        background_fill: Some(ThemeTexture::Burlap.fill()),
        decorations: Decorations::Custom(|_| {
            let border = frame_outline("Рамка", 8.0, c(0x6e5a48), 16.0, DashStyle::Solid);
            Deco { title: vec![rect("Лист", 40.0, 40.0, W - 80.0, H - 80.0, c(0xf4eedb)), border.clone(), photo("Фото", Frame::new(235.0, 365.0, 1450.0, 600.0), "typography")], content: vec![border] }
        }),
        ..spec("typography", "Типография", 0xd6c7ad, 0x6c665f, [0xe63322, 0x1b1b1b, 0x2b59c3, 0xf2b134, 0x6b6b6b, 0x2e8b57])
    }
}

/// Серо-бирюзовая, фото сверху, белые засечки внизу по центру.
fn harmony() -> ThemeSpec {
    let (title_font, body_font) = fonts("Baskerville", "Baskerville");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_shift: 355.0,
        subtitle_bold: false,
        decorations: Decorations::Custom(|_| cover(vec![photo("Фото", Frame::new(265.0, 80.0, 1390.0, 690.0), "harmony")])),
        ..spec("harmony", "Гармония", 0x8eb2b4, 0xf4f6f2, [0x6b8f71, 0xd4a373, 0x2f3e36, 0xcb997e, 0x5e6472, 0xa3b18a])
    }
}

/// Охристая, фото на мраморном паспарту, светлые контрастные засечки внизу по центру.
fn marble() -> ThemeSpec {
    let (title_font, body_font) = fonts("Didot", "Didot");
    ThemeSpec {
        title_font,
        body_font,
        title_bold: false,
        title_shift: 295.0,
        subtitle_bold: false,
        decorations: Decorations::Custom(|_| cover(matted(400.0, 120.0, 1120.0, 560.0, 30.0, ThemeTexture::Marble.fill(), "marble"))),
        ..spec("marble", "Мрамор", 0x968153, 0xf5eddb, [0xb08d57, 0x2a2a2a, 0x8a9a9b, 0x6d4c41, 0x9e7e9e, 0x5b7065])
    }
}

/// «Бетон»: бетонная плита, узкий жирный заголовок прописными слева и жёлтая метка.
fn concrete() -> ThemeSpec {
    let (title_font, body_font) = fonts("DIN Condensed", "Avenir Next");
    ThemeSpec {
        title_font,
        body_font,
        title_caps: true,
        title_align: TextAlign::Left,
        background_fill: Some(ThemeTexture::Concrete.fill()),
        decorations: Decorations::Custom(|d| Deco {
            title: vec![rect("Метка", d.left + 4.0, 140.0, 200.0, 18.0, d.accents[0])],
            content: vec![rect("Метка", d.left + 4.0, 50.0, 120.0, 10.0, d.accents[0])],
        }),
        ..spec("concrete", "Бетон", 0xa9a8a9, 0x161616, [0xffd200, 0x161616, 0xff5a1f, 0x3a6ea5, 0xf2f2f2, 0x4d4d4d])
    }
}
