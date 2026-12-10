//! «Стили линии» белой темы, как в Keynote 14 (замер k28, k34): шесть стилей темы, не цвета акцента.
use mk_model::*;

fn stroke(dash: DashStyle, width: f64, hex: u32) -> Option<Stroke> {
    Some(Stroke { color: Color::rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8), width, dash })
}

#[test]
fn white_theme_line_styles_are_the_six_keynote_ones() {
    let t = mk_themes::theme_by_id("white").unwrap();
    let strokes: Vec<_> = t.line_style_grid().into_iter().map(|s| s.stroke).collect();
    assert_eq!(strokes, vec![
        stroke(DashStyle::Solid, 2.0, 0x000000),
        stroke(DashStyle::Solid, 2.0, 0x00a5d1),
        stroke(DashStyle::Chalk, 6.0, 0xec1500),
        stroke(DashStyle::Chalk, 6.0, 0x000000),
        stroke(DashStyle::Solid, 2.0, 0x728685),
        stroke(DashStyle::RoundDot, 3.0, 0x000000),
    ]);
    assert_eq!(t.keynote_line_styles, None, "это стили темы, документ их не менял");
}

#[test]
fn other_themes_keep_accent_lines() {
    let t = mk_themes::theme_by_id("black").unwrap();
    let grid = t.line_style_grid();
    assert_eq!(grid.len(), 6);
    assert_eq!(grid[0].stroke, Some(Stroke { color: t.palette.accents[0], width: 1.0, dash: DashStyle::Solid }));
}
