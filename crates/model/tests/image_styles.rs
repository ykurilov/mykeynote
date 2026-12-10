//! «Стили изображений»: шесть стилей Keynote, не зависящих от темы, и свои стили документа после них.
use mk_model::*;

fn image(stroke: Option<Stroke>) -> SlideObject {
    let mut img = ImageObject::new(MediaId("m".into()));
    img.stroke = stroke;
    SlideObject::new(Frame::new(0.0, 0.0, 100.0, 80.0), ObjectContent::Image(img))
}

fn theme() -> Theme {
    Theme {
        id: ThemeId("t".into()),
        name: "Тест".into(),
        palette: ThemePalette { background: Color::WHITE, text: Color::BLACK, accents: vec![], named: vec![], chart_colors: Vec::new() },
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

#[test]
fn six_keynote_styles_come_first_then_the_documents_own() {
    let builtin = builtin_image_styles();
    assert_eq!(builtin.len(), 6);
    assert!(builtin.iter().all(|s| s.fill == Fill::None), "стиль картинки её не закрашивает");
    let mut theme = theme();
    assert_eq!(theme.image_style_grid(), builtin);
    let own = ObjectStyle { stroke: Some(Stroke { color: Color::rgb(255, 0, 0), width: 5.0, dash: DashStyle::Solid }), ..Default::default() };
    theme.image_styles.push(own.clone());
    assert_eq!(theme.image_style_grid().len(), 7);
    assert_eq!(theme.image_style_grid()[6], own);
}

#[test]
fn image_style_is_taken_from_one_picture_and_laid_on_another() {
    let mut from = image(Some(Stroke { color: Color::rgb(0, 0, 255), width: 3.0, dash: DashStyle::Dash }));
    from.shadow = Some(Shadow::drop(Color::rgba(0, 0, 0, 128), 2.0, 4.0, 6.0));
    from.reflection = Some(Reflection { opacity: 0.3 });
    let style = from.image_style().expect("у картинки есть стиль");
    assert_eq!(style.fill, Fill::None);
    let mut to = image(None);
    to.apply_image_style(&style);
    assert_eq!(to.image_style(), Some(style));
    assert_eq!(to.shadow, from.shadow);
    let shape = SlideObject::shape(Frame::new(0.0, 0.0, 10.0, 10.0), ShapeGeometry::Rectangle, Fill::None);
    assert_eq!(shape.image_style(), None, "у фигуры стиля картинки нет");
}

/// Шесть встроенных стилей изображений в ядре те же, что в редакторе (`builtinImageStyles` в styles.ts):
/// обе стороны сверяются с одним общим файлом.
#[test]
fn builtin_image_styles_match_the_editor_table() {
    let shared: Vec<mk_model::ObjectStyle> =
        serde_json::from_str(include_str!("../../../app/src/editor/logic/fixtures/builtinImageStyles.json")).unwrap();
    assert_eq!(mk_model::builtin_image_styles(), shared);
}

/// Шесть встроенных стилей видеотрансляции в ядре те же, что в редакторе (`builtinLiveVideoStyles` в styles.ts):
/// обе стороны сверяются с одним общим файлом.
#[test]
fn builtin_live_video_styles_match_the_editor_table() {
    let shared: Vec<mk_model::ObjectStyle> =
        serde_json::from_str(include_str!("../../../app/src/editor/logic/fixtures/builtinLiveVideoStyles.json")).unwrap();
    assert_eq!(mk_model::builtin_live_video_styles(), shared);
}
