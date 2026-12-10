//! «Стили линии», как у Keynote: на первой странице — шесть цветов акцента темы,
//! после них — свои стили документа («Новый набор параметров стиля»).
use mk_model::*;

fn theme(accents: Vec<Color>) -> Theme {
    Theme {
        id: ThemeId("t".into()),
        name: "Тест".into(),
        palette: ThemePalette { background: Color::WHITE, text: Color::BLACK, accents, named: vec![], chart_colors: Vec::new() },
        background: Fill::solid(Color::WHITE),
        text_styles: ThemeTextStyles::default(),
        layouts: vec![],
        char_styles: vec![],
        shape_styles: vec![],
        text_box_styles: vec![],
        table_styles: vec![],
        image_styles: vec![],
        line_styles: vec![],
        own_shape_styles: Vec::new(),
        own_text_box_styles: Vec::new(),
        keynote_image_styles: None,
        theme_image_styles: Vec::new(),
        theme_line_styles: Vec::new(),
        keynote_line_styles: None,
        style_grids_edited: false,
        custom: false,
        list_styles: mk_model::builtin_list_styles(),
        paragraph_styles: Vec::new(),
        role_style_names: Vec::new(),
        style_shortcuts: Vec::new(),
        new_shape_fill: None,
        new_shape_shadow: None,
    }
}

fn solid(color: Color, width: f64) -> Option<Stroke> {
    Some(Stroke { color, width, dash: DashStyle::Solid })
}

#[test]
fn accent_lines_come_first_then_the_documents_own() {
    let accents: Vec<Color> = (0..8).map(|i| Color::rgb(i * 10, 0, 0)).collect();
    let mut t = theme(accents.clone());
    let grid = t.line_style_grid();
    assert_eq!(grid.len(), 6, "шесть первых цветов акцента");
    assert_eq!(grid[2].stroke, solid(accents[2], 1.0), "сплошная 1 пт цветом акцента");
    assert!(grid.iter().all(|s| s.fill == Fill::None && s.shadow.is_none()));
    assert_eq!(theme(vec![]).line_style_grid()[0].stroke, solid(Color::BLACK, 1.0), "без акцентов — цвет текста");

    let own = ObjectStyle { fill: Fill::None, stroke: Some(Stroke { color: Color::rgb(200, 0, 0), width: 3.0, dash: DashStyle::Dash }), ..Default::default() };
    t.line_styles.push(own.clone());
    assert_eq!(t.line_style_grid().len(), 7);
    assert_eq!(t.line_style_grid()[6], own);
}

#[test]
fn line_style_keeps_stroke_shadow_and_the_ends() {
    let mut from = SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 0.0), ShapeGeometry::line(LineEnd::None, LineEnd::Arrow, None), Fill::None);
    if let ObjectContent::Shape(s) = &mut from.content {
        s.stroke = Some(Stroke { color: Color::rgb(200, 0, 0), width: 3.0, dash: DashStyle::Dash });
    }
    from.shadow = Some(Shadow::drop(Color::rgba(0, 0, 0, 128), 0.0, 1.0, 3.0));
    let style = from.line_style().expect("у линии есть стиль линии");
    assert_eq!(style.fill, Fill::None);

    let mut to = SlideObject::shape(Frame::new(0.0, 50.0, 100.0, 0.0), ShapeGeometry::line(LineEnd::None, LineEnd::None, None), Fill::None);
    to.apply_line_style(&style);
    assert_eq!(to.line_style(), Some(style));
    assert_eq!(to.shadow, from.shadow);
    let ObjectContent::Shape(s) = &to.content else { panic!() };
    assert_eq!(s.geometry.line_ends(), Some((LineEnd::None, LineEnd::Arrow)), "концы, как у Keynote, стиль переносит");
    assert!(t_grid_styles_leave_ends(), "стили цветами акцента концы не трогают");

    let open = SlideObject::shape(Frame::new(0.0, 0.0, 10.0, 10.0), ShapeGeometry::path("M0 0 L10 10"), Fill::None);
    assert!(open.line_style().is_some(), "открытый путь пера — тоже линия");
    let rect = SlideObject::shape(Frame::new(0.0, 0.0, 10.0, 10.0), ShapeGeometry::Rectangle, Fill::None);
    assert_eq!(rect.line_style(), None, "у фигуры стиля линии нет");
}

/// Стиль из первой страницы концов не хранит: стрелка линии остаётся.
fn t_grid_styles_leave_ends() -> bool {
    let mut o = SlideObject::shape(Frame::new(0.0, 0.0, 100.0, 0.0), ShapeGeometry::line(LineEnd::Circle, LineEnd::Arrow, None), Fill::None);
    o.apply_line_style(&theme(vec![Color::rgb(1, 2, 3)]).line_style_grid()[0]);
    let ObjectContent::Shape(s) = &o.content else { return false };
    s.geometry.line_ends() == Some((LineEnd::Circle, LineEnd::Arrow))
}
