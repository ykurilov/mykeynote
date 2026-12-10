//! Сетки стилей объектов, как у Keynote: стили темы, затем свои стили документа и «+».
//! Стиль темы можно вновь определить и удалить — у картинок и линий тогда документ
//! хранит свой список вместо стилей Keynote.
use mk_model::*;

fn theme() -> Theme {
    Theme {
        id: ThemeId("t".into()),
        name: "Тест".into(),
        palette: ThemePalette { background: Color::WHITE, text: Color::BLACK, accents: vec![Color::rgb(1, 0, 0), Color::rgb(2, 0, 0)], named: vec![], chart_colors: Vec::new() },
        background: Fill::solid(Color::WHITE),
        text_styles: ThemeTextStyles::default(),
        layouts: vec![],
        char_styles: vec![],
        shape_styles: vec![red(), red()],
        text_box_styles: vec![red()],
        table_styles: vec![],
        image_styles: vec![],
        line_styles: vec![],
        own_shape_styles: vec![],
        own_text_box_styles: vec![],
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

fn red() -> ObjectStyle {
    ObjectStyle { fill: Fill::solid(Color::rgb(200, 0, 0)), ..Default::default() }
}

fn blue() -> ObjectStyle {
    ObjectStyle { fill: Fill::solid(Color::rgb(0, 0, 200)), ..Default::default() }
}

#[test]
fn own_shape_and_text_box_styles_come_after_the_themes() {
    let mut t = theme();
    t.set_styles(ObjectStyleGrid::Shape, true, vec![blue()]);
    assert_eq!(t.style_grid(ObjectStyleGrid::Shape), vec![red(), red(), blue()]);
    assert_eq!(t.theme_styles(ObjectStyleGrid::Shape).len(), 2);
    assert_eq!(t.own_styles(ObjectStyleGrid::Shape), &[blue()]);
    t.set_styles(ObjectStyleGrid::TextBox, true, vec![blue()]);
    assert_eq!(t.style_grid(ObjectStyleGrid::TextBox), vec![red(), blue()]);
}

#[test]
fn redefined_theme_styles_replace_keynotes_for_images_and_lines() {
    let mut t = theme();
    let keynote_lines = t.theme_styles(ObjectStyleGrid::Line);
    assert_eq!(keynote_lines, t.line_style_grid());
    t.set_styles(ObjectStyleGrid::Line, false, vec![blue()]);
    assert_eq!(t.keynote_line_styles, Some(vec![blue()]));
    assert_eq!(t.line_style_grid(), vec![blue()]);

    assert_eq!(t.theme_styles(ObjectStyleGrid::Image), builtin_image_styles());
    t.set_styles(ObjectStyleGrid::Image, false, vec![]);
    assert!(t.image_style_grid().is_empty(), "все стили Keynote удалены");

    t.set_styles(ObjectStyleGrid::Shape, false, vec![blue()]);
    assert_eq!(t.shape_styles, vec![blue()]);
}

#[test]
fn grid_of_an_object() {
    let shape = SlideObject::shape(Frame::new(0.0, 0.0, 10.0, 10.0), ShapeGeometry::Rectangle, Fill::None);
    let line = SlideObject::shape(Frame::new(0.0, 0.0, 10.0, 0.0), ShapeGeometry::line(LineEnd::None, LineEnd::None, None), Fill::None);
    assert_eq!(ObjectStyleGrid::of(&shape), Some(ObjectStyleGrid::Shape));
    assert_eq!(ObjectStyleGrid::of(&line), Some(ObjectStyleGrid::Line));
    let mut text = SlideObject::text(Frame::new(0.0, 0.0, 10.0, 10.0), TextContent::new(TextRole::Body, "т"));
    assert_eq!(ObjectStyleGrid::of(&text), Some(ObjectStyleGrid::TextBox));
    text.placeholder = Some(PlaceholderKind::Title);
    assert_eq!(ObjectStyleGrid::of(&text), Some(ObjectStyleGrid::Shape), "заполнитель макета берёт стили фигуры, как в Keynote");
    assert_eq!(shape.grid_style(), shape.style());
    assert_eq!(line.grid_style(), line.line_style());
}

#[test]
fn old_documents_read_without_the_new_fields() {
    let json = serde_json::to_value(theme()).unwrap();
    for key in ["ownShapeStyles", "ownTextBoxStyles", "keynoteImageStyles", "keynoteLineStyles", "styleGridsEdited"] {
        assert!(json.get(key).is_none(), "пустое не пишется: {key}");
    }
    let back: Theme = serde_json::from_value(json).unwrap();
    assert_eq!(back, theme());
}
