//! Сетки готовых стилей темы («Стиль» → верхняя сетка из шести образцов):
//! отдельно для фигур и для текстовых блоков. Цвета берутся из палитры темы.
use mk_model::*;

/// Цвета, из которых строятся стили.
pub(crate) struct Swatches {
    pub background: Color,
    pub text: Color,
    pub accents: Vec<Color>,
}

fn mix(a: Color, b: Color, t: f64) -> Color {
    let m = |x: u8, y: u8| (x as f64 + (y as f64 - x as f64) * t).round() as u8;
    Color::rgb(m(a.r, b.r), m(a.g, b.g), m(a.b, b.b))
}

fn luminance(c: Color) -> f64 {
    let ch = |v: u8| {
        let s = v as f64 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r) + 0.7152 * ch(c.g) + 0.0722 * ch(c.b)
}

/// Цвет акцента для заливки таблицы: у Keynote он мягче — насыщенность ×0,88,
/// светлота на 22 % ближе к белому (сверено со снимком «Стили таблицы» темы «Белая»).
fn table_tone(c: Color) -> Color {
    let (r, g, b) = (c.r as f64 / 255.0, c.g as f64 / 255.0, c.b as f64 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d == 0.0 {
        return c;
    }
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    let (s, l) = (s * 0.88, l + (1.0 - l) * 0.22);
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let ch = |t: f64| {
        let t = t.rem_euclid(1.0);
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round() as u8
    };
    Color::rgb(ch(h + 1.0 / 3.0), ch(h), ch(h - 1.0 / 3.0))
}

/// Чёрный или белый — что читается на этом фоне.
pub(crate) fn readable_on(background: Color) -> Color {
    if luminance(background) > 0.4 {
        Color::rgb(0x1d, 0x1d, 0x1f)
    } else {
        Color::WHITE
    }
}

fn stroke(color: Color, width: f64) -> Option<Stroke> {
    Some(Stroke { color, width, dash: DashStyle::Solid })
}

fn soft_shadow() -> Option<Shadow> {
    Some(Shadow::drop(Color::rgba(0, 0, 0, 0x66), 0.0, 6.0, 12.0))
}

/// Заливки первой страницы «Стилей фигуры» Keynote после цвета текста темы:
/// голубой, зелёный, красный, оранжевый, розовый (сняты со снимка темы «Белая»).
const KEYNOTE_SHAPE_FILLS: [Color; 5] = [
    Color::rgb(0x47, 0x9f, 0xf8),
    Color::rgb(0x81, 0xd6, 0x53),
    Color::rgb(0xda, 0x3b, 0x26),
    Color::rgb(0xf2, 0xb1, 0x3d),
    Color::rgb(0xeb, 0x53, 0x9f),
];

pub(crate) fn shape_styles(s: &Swatches) -> Vec<ObjectStyle> {
    // Первая страница, как у Keynote: шесть плоских заливок без обводки и тени.
    let flat = |c: Color| ObjectStyle { fill: Fill::solid(c), text_color: Some(readable_on(c)), ..Default::default() };
    let mut page: Vec<ObjectStyle> = std::iter::once(s.text).chain(KEYNOTE_SHAPE_FILLS).map(flat).collect();
    // Вторая страница, как у Keynote (у фигур две страницы по шесть): контуры цветами темы.
    let outlines = std::iter::once(s.text).chain(s.accents.iter().copied()).cycle().take(6);
    page.extend(outlines.map(|c| ObjectStyle { fill: Fill::None, stroke: stroke(c, 2.0), text_color: Some(s.text), ..Default::default() }));
    page
}

/// Стили текстового блока, как у Keynote: те же «Стили фигуры», что и у фигур.
/// «Стили линии» темы Keynote «Основной белый» (замер Keynote 14, k28 и k34: цвета — середина линии на снимке).
pub(crate) fn keynote_white_line_styles() -> Vec<ObjectStyle> {
    let line = |dash, width, color| ObjectStyle { fill: Fill::None, stroke: Some(Stroke { color, width, dash }), ..Default::default() };
    vec![
        line(DashStyle::Solid, 2.0, Color::BLACK),
        // «бирюзовый 55»
        line(DashStyle::Solid, 2.0, Color::rgb(0x00, 0xa5, 0xd1)),
        // мел «темный красный 30»
        line(DashStyle::Chalk, 6.0, Color::rgb(0xec, 0x15, 0x00)),
        line(DashStyle::Chalk, 6.0, Color::BLACK),
        // «серый бирюзовый 55»
        line(DashStyle::Solid, 2.0, Color::rgb(0x72, 0x86, 0x85)),
        // «Обводка из закругленных тире»
        line(DashStyle::RoundDot, 3.0, Color::BLACK),
    ]
}

pub(crate) fn text_box_styles(s: &Swatches) -> Vec<ObjectStyle> {
    shape_styles(s)
}

fn line(color: Color, width: f64) -> Option<Stroke> {
    stroke(color, width)
}

fn gridlines(body_horizontal: bool, body_vertical: bool, headers: bool, footer: bool) -> TableGridlines {
    TableGridlines { body_horizontal, body_vertical, header_rows: headers, header_columns: headers, footer_rows: footer }
}

/// Цвета первой страницы «Стилей таблицы» Keynote (сняты со снимка темы «Белая»).
pub(crate) mod keynote_table {
    use mk_model::Color;
    pub const BLUE_HEADER: Color = Color::rgb(0x81, 0xc5, 0xfa);
    pub const GREEN_HEADER: Color = Color::rgb(0x8d, 0xda, 0x64);
    pub const GREEN_COLUMN: Color = Color::rgb(0xaa, 0xf8, 0x73);
    pub const GREEN_LINE: Color = Color::rgb(0x81, 0xd4, 0x54);
    pub const ORANGE_HEADER: Color = Color::rgb(0xf1, 0xa3, 0x4b);
    pub const YELLOW_COLUMN: Color = Color::rgb(0xf1, 0xc1, 0x4b);
    pub const YELLOW_LINE: Color = Color::rgb(0xea, 0xbb, 0x42);
    pub const PLUM_HEADER: Color = Color::rgb(0x97, 0x3c, 0x6d);
    pub const PINK_COLUMN: Color = Color::rgb(0xc0, 0x45, 0x81);
    pub const PINK_LINE: Color = Color::rgb(0xba, 0x3b, 0x7a);
    pub const GRAY_HEADER: Color = Color::rgb(0xdb, 0xdf, 0xe3);
}

/// Стиль первой страницы Keynote: заголовок строки и столбца своими заливками,
/// тело без заливки (`body`), разделители заголовков и итогов — `separator`.
fn keynote_table(s: &Swatches, header_row: Fill, header_column: Fill, body: Fill, separator: Option<Stroke>, grid: Option<Stroke>, outline: Option<Stroke>) -> TableStyle {
    let header_text = match &header_row {
        Fill::Solid { color } => readable_on(*color),
        _ => s.text,
    };
    TableStyle {
        look: TableLook {
            header_row_fill: header_row,
            header_column_fill: header_column,
            footer_fill: body.clone(),
            body_fill: body,
            header_text_color: Some(header_text),
            body_text_color: Some(s.text),
            separator,
        },
        grid,
        gridlines: TableGridlines::default(),
        outline,
        alternating_rows: None,
    }
}

/// Двенадцать стилей таблицы, как сетка «Стили таблицы» Keynote (две страницы по шесть).
/// Первая страница — как у Keynote в теме «Белая»: линии цветом текста темы
/// (1 пт, разделители заголовков 3 пт), затем голубой, зелёный, оранжевый,
/// сливовый и серый заголовки. Первый стиль получает новая таблица.
pub(crate) fn table_styles(s: &Swatches) -> Vec<TableStyle> {
    use keynote_table::*;
    let accent = |i: usize| s.accents.get(i).copied().unwrap_or(s.accents[0]);
    let ink = s.text;
    let paper = s.background;
    let gray = |t: f64| mix(paper, ink, t);
    let thin = |c: Color| line(c, 1.0);
    let thick = |c: Color| line(c, 3.0);
    let solid = Fill::solid;
    vec![
        keynote_table(s, Fill::None, Fill::None, Fill::None, thick(ink), thin(ink), thin(ink)),
        keynote_table(s, solid(BLUE_HEADER), Fill::None, Fill::None, thick(ink), thin(gray(0.4)), thin(ink)),
        keynote_table(s, solid(GREEN_HEADER), solid(GREEN_COLUMN), Fill::None, thick(GREEN_LINE), thin(gray(0.36)), thin(gray(0.36))),
        keynote_table(s, solid(ORANGE_HEADER), solid(YELLOW_COLUMN), solid(mix(paper, YELLOW_COLUMN, 0.1)), thick(YELLOW_LINE), thin(gray(0.36)), thin(gray(0.36))),
        keynote_table(s, solid(PLUM_HEADER), solid(PINK_COLUMN), Fill::None, thick(PINK_LINE), thin(gray(0.36)), thin(gray(0.36))),
        keynote_table(s, solid(GRAY_HEADER), Fill::None, Fill::None, thick(ink), Some(Stroke { color: ink, width: 1.0, dash: DashStyle::Dot }), thin(gray(0.36))),
        // Вторая страница: заголовок цветом, тело серыми полосами, жирный контур.
        TableStyle {
            look: TableLook {
                header_row_fill: Fill::solid(table_tone(accent(0))),
                header_column_fill: Fill::solid(table_tone(accent(0))),
                footer_fill: Fill::solid(paper),
                body_fill: Fill::solid(gray(0.105)),
                header_text_color: Some(readable_on(table_tone(accent(0)))),
                body_text_color: Some(ink),
                separator: line(ink, 3.0),
            },
            grid: line(gray(0.12), 0.5),
            gridlines: gridlines(false, false, false, false),
            outline: line(ink, 3.0),
            alternating_rows: Some(paper),
        },
        // Тёмные заголовки, серое тело.
        TableStyle {
            look: TableLook {
                header_row_fill: Fill::solid(gray(0.92)),
                header_column_fill: Fill::solid(gray(0.95)),
                footer_fill: Fill::solid(gray(1.0)),
                body_fill: Fill::solid(gray(0.22)),
                header_text_color: Some(paper),
                body_text_color: Some(ink),
                separator: line(paper, 2.0),
            },
            grid: line(paper, 0.5),
            gridlines: TableGridlines::default(),
            outline: None,
            alternating_rows: Some(gray(0.11)),
        },
        // Сетка цветом текста по всем ячейкам, светлый заголовок, серое тело.
        TableStyle {
            look: TableLook {
                header_row_fill: Fill::solid(paper),
                header_column_fill: Fill::None,
                footer_fill: Fill::solid(paper),
                body_fill: Fill::solid(gray(0.19)),
                header_text_color: Some(ink),
                body_text_color: Some(ink),
                separator: line(ink, 3.0),
            },
            grid: line(ink, 0.5),
            gridlines: TableGridlines::default(),
            outline: line(ink, 2.0),
            alternating_rows: None,
        },
        // Только горизонтальные линии, без заливок.
        TableStyle {
            look: TableLook { header_text_color: Some(ink), body_text_color: Some(ink), separator: line(ink, 2.0), ..Default::default() },
            grid: line(gray(0.3), 0.5),
            gridlines: gridlines(true, false, true, true),
            outline: None,
            alternating_rows: None,
        },
        // Заголовок цветом текста, тело без заливки, тонкая сетка.
        TableStyle {
            look: TableLook {
                header_row_fill: Fill::solid(ink),
                footer_fill: Fill::solid(gray(0.12)),
                header_text_color: Some(paper),
                body_text_color: Some(ink),
                ..Default::default()
            },
            grid: line(gray(0.35), 0.5),
            gridlines: TableGridlines::default(),
            outline: None,
            alternating_rows: None,
        },
        // Полосы акцентом без линий.
        TableStyle {
            look: TableLook {
                header_row_fill: Fill::solid(accent(4)),
                header_column_fill: Fill::solid(mix(accent(4), paper, 0.6)),
                footer_fill: Fill::solid(mix(accent(4), paper, 0.6)),
                header_text_color: Some(readable_on(accent(4))),
                body_text_color: Some(ink),
                ..Default::default()
            },
            grid: line(paper, 0.5),
            gridlines: gridlines(false, false, false, false),
            outline: None,
            alternating_rows: Some(mix(accent(4), paper, 0.85)),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn swatches() -> Swatches {
        Swatches { background: Color::WHITE, text: Color::rgb(0x1d, 0x1d, 0x1f), accents: vec![
            Color::rgb(0x0a, 0x84, 0xff),
            Color::rgb(0x30, 0xd1, 0x58),
            Color::rgb(0xff, 0x9f, 0x0a),
            Color::rgb(0xff, 0x45, 0x3a),
            Color::rgb(0xbf, 0x5a, 0xf2),
            Color::rgb(0x64, 0xd2, 0xff),
        ] }
    }

    #[test]
    fn shapes_have_two_pages_of_distinct_styles_and_text_boxes_share_them() {
        assert_eq!(text_box_styles(&swatches()), shape_styles(&swatches()), "у Keynote у текстового блока «Стили фигуры»");
        for (grid, len) in [(shape_styles(&swatches()), 12)] {
            assert_eq!(grid.len(), len);
            for (i, a) in grid.iter().enumerate() {
                for b in &grid[i + 1..] {
                    assert_ne!(a, b);
                }
            }
        }
    }

    #[test]
    fn first_shape_page_is_flat_text_color_then_keynote_fills() {
        let page = shape_styles(&swatches());
        let fills: Vec<_> = page[..6].iter().map(|st| st.fill.clone()).collect();
        let expected: Vec<_> = std::iter::once(swatches().text).chain(KEYNOTE_SHAPE_FILLS).map(Fill::solid).collect();
        assert_eq!(fills, expected);
        assert!(page[..6].iter().all(|st| st.stroke.is_none() && st.shadow.is_none() && st.reflection.is_none()));
    }

    #[test]
    fn twelve_distinct_table_styles_with_readable_header_text() {
        let styles = table_styles(&swatches());
        assert_eq!(styles.len(), 12);
        for (i, a) in styles.iter().enumerate() {
            for b in &styles[i + 1..] {
                assert_ne!(a, b);
            }
            if let (Fill::Solid { color }, Some(text)) = (&a.look.header_row_fill, a.look.header_text_color) {
                let (x, y) = (luminance(*color) + 0.05, luminance(text) + 0.05);
                assert!(x.max(y) / x.min(y) >= 2.5, "стиль {}: {color:?} / {text:?}", i + 1);
            }
        }
    }

    #[test]
    fn first_table_style_is_keynote_black_lines_without_fills() {
        let sw = swatches();
        let first = &table_styles(&sw)[0];
        let ink = |w: f64| Some(Stroke { color: sw.text, width: w, dash: DashStyle::Solid });
        assert_eq!((first.grid.clone(), first.outline.clone(), first.look.separator.clone()), (ink(1.0), ink(1.0), ink(3.0)));
        assert!([&first.look.header_row_fill, &first.look.header_column_fill, &first.look.body_fill, &first.look.footer_fill].iter().all(|f| **f == Fill::None));
        assert_eq!(first.gridlines, TableGridlines::default());
    }

    #[test]
    fn first_table_page_has_keynote_header_colors() {
        use keynote_table::*;
        let headers: Vec<_> = table_styles(&swatches())[1..6].iter().map(|t| t.look.header_row_fill.clone()).collect();
        assert_eq!(headers, [BLUE_HEADER, GREEN_HEADER, ORANGE_HEADER, PLUM_HEADER, GRAY_HEADER].map(Fill::solid));
    }

    #[test]
    fn text_is_readable_on_filled_styles() {
        for style in shape_styles(&swatches()).into_iter().chain(text_box_styles(&swatches())) {
            let (Fill::Solid { color }, Some(text)) = (&style.fill, style.text_color) else { continue };
            let (a, b) = (luminance(*color) + 0.05, luminance(text) + 0.05);
            // 2,5: белый на голубом образце Keynote даёт 2,8 — так у самого Keynote.
            assert!(a.max(b) / a.min(b) >= 2.5, "{color:?} / {text:?}");
        }
    }
}
