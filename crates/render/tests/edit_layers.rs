// Слои холста на время ввода текста, как у Keynote: редактируемый объект остаётся на своём месте
// в порядке объектов. Нижний слой — фон, макет и объекты до редактируемого включительно (сам он —
// без текста: текст рисует поле ввода), верхний — только объекты выше него, без фона. Поле ввода
// встаёт между слоями, и полоса-фигура поверх плашки при вводе не пропадает.
use std::sync::{Arc, OnceLock};

use mk_model::*;
use mk_render::*;
use mk_themes::{default_theme, layout_ids, new_presentation};

fn fonts() -> &'static FontLibrary {
    static FONTS: OnceLock<FontLibrary> = OnceLock::new();
    FONTS.get_or_init(FontLibrary::bundled_only)
}

/// Слайд «Что будет сегодня»: плашка с текстом и жёлтая полоса поверх неё, ещё плашка выше.
fn deck() -> (Presentation, ObjectId, ObjectId, ObjectId) {
    let mut p = new_presentation(default_theme());
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.layout = layout_ids::BLANK.into();
    slide.objects.clear();
    let mut plate = SlideObject::shape(Frame::new(160.0, 230.0, 1600.0, 232.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(241, 229, 200)));
    if let ObjectContent::Shape(s) = &mut plate.content {
        s.text = Some(TextContent::new(TextRole::Label, "Мы разберёмся в визуальных стилях игр"));
    }
    let bar = SlideObject::shape(Frame::new(196.0, 306.0, 12.0, 80.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(245, 184, 61)));
    let next = SlideObject::shape(Frame::new(160.0, 502.0, 1600.0, 232.0), ShapeGeometry::Rectangle, Fill::solid(Color::rgb(241, 229, 200)));
    let ids = (plate.id.clone(), bar.id.clone(), next.id.clone());
    slide.objects.extend([plate, bar, next]);
    (p, ids.0, ids.1, ids.2)
}

fn objects(s: &Scene) -> Vec<ObjectId> {
    s.nodes.iter().filter_map(|n| if let Node::Group(g) = n { g.object.clone() } else { None }).collect()
}

fn glyphs(nodes: &[Node]) -> usize {
    nodes.iter().map(|n| match n {
        Node::Glyphs(_) => 1,
        Node::Group(g) => glyphs(&g.children),
        _ => 0,
    }).sum()
}

fn layer(p: &Presentation, object: &ObjectId, part: EditLayer) -> Scene {
    let options = SceneOptions { editing_text: Some(EditingText { object: object.clone(), layer: part }), ..Default::default() };
    slide_scene(p, &p.slides[0], fonts(), &options)
}

#[test]
fn below_layer_keeps_edited_object_without_its_text_and_drops_objects_above() {
    let (p, plate, _, _) = deck();
    let whole = slide_scene(&p, &p.slides[0], fonts(), &SceneOptions::default());
    assert!(glyphs(&whole.nodes) > 0, "у плашки есть текст");
    let below = layer(&p, &plate, EditLayer::Below);
    assert_eq!(objects(&below), vec![plate.clone()], "ниже поля — только объекты до плашки включительно");
    assert_eq!(glyphs(&below.nodes), 0, "текст плашки рисует поле ввода");
    assert!(below.nodes.iter().any(|n| matches!(n, Node::Path(_))), "фон слайда — в нижнем слое");
}

#[test]
fn above_layer_has_only_objects_above_edited_one_and_no_background() {
    let (p, plate, bar, next) = deck();
    let above = layer(&p, &plate, EditLayer::Above);
    assert_eq!(objects(&above), vec![bar, next], "полоса и следующая плашка — поверх поля ввода");
    assert!(above.nodes.iter().all(|n| matches!(n, Node::Group(_))), "без фона: верхний слой прозрачен");
}

#[test]
fn edited_member_of_group_splits_at_its_group() {
    let mut p = new_presentation(default_theme());
    let slide = Arc::make_mut(&mut p.slides[0]);
    slide.layout = layout_ids::BLANK.into();
    slide.objects.clear();
    let mut member = SlideObject::shape(Frame::new(0.0, 0.0, 400.0, 200.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    if let ObjectContent::Shape(s) = &mut member.content {
        s.text = Some(TextContent::new(TextRole::Label, "Текст"));
    }
    let edited = member.id.clone();
    let group = SlideObject::new(Frame::new(0.0, 0.0, 400.0, 200.0), ObjectContent::Group(GroupObject { objects: vec![member] }));
    let group_id = group.id.clone();
    let top = SlideObject::shape(Frame::new(10.0, 10.0, 20.0, 20.0), ShapeGeometry::Rectangle, Fill::solid(Color::BLACK));
    let top_id = top.id.clone();
    slide.objects.extend([group, top]);
    let below = layer(&p, &edited, EditLayer::Below);
    assert_eq!(objects(&below), vec![group_id]);
    assert_eq!(glyphs(&below.nodes), 0);
    assert_eq!(objects(&layer(&p, &edited, EditLayer::Above)), vec![top_id]);
}
