//! Украшения макетов тем: фигуры под текстом титульного и остальных слайдов.
//! Рисуются только по полям слайда, где нет текста заполнителей, или так,
//! чтобы текст поверх оставался читаемым.

use mk_model::*;

pub(crate) const W: f64 = 1920.0;
pub(crate) const H: f64 = 1080.0;

/// Что теме известно об украшениях: край текста и цвета акцентов.
pub(crate) struct DecoContext {
    pub left: f64,
    pub accents: [Color; 6],
}

/// Украшения титульного слайда и остальных слайдов.
#[derive(Default)]
pub(crate) struct Deco {
    pub title: Vec<SlideObject>,
    pub content: Vec<SlideObject>,
}

pub(crate) fn shape(name: &str, frame: Frame, geometry: ShapeGeometry, fill: Fill) -> SlideObject {
    let mut o = SlideObject::shape(frame, geometry, fill);
    o.id = ObjectId(format!("deco-{name}"));
    o.name = Some(name.to_string());
    o
}

pub(crate) fn rect(name: &str, x: f64, y: f64, w: f64, h: f64, color: Color) -> SlideObject {
    shape(name, Frame::new(x, y, w, h), ShapeGeometry::Rectangle, Fill::solid(color))
}

pub(crate) fn ellipse(name: &str, x: f64, y: f64, w: f64, h: f64, color: Color) -> SlideObject {
    shape(name, Frame::new(x, y, w, h), ShapeGeometry::Ellipse, Fill::solid(color))
}

/// Фото темы в рамке `frame` (см. `textures::theme_photo`).
pub(crate) fn photo(name: &str, frame: Frame, photo: &str) -> SlideObject {
    shape(name, frame, ShapeGeometry::Rectangle, crate::textures::theme_photo(photo))
}

/// Фото темы на весь слайд.
pub(crate) fn full_photo(photo_name: &str) -> SlideObject {
    photo("Фото", Frame::new(0.0, 0.0, W, H), photo_name)
}

/// Фигура без заливки, только обводка.
pub(crate) fn outline(name: &str, frame: Frame, geometry: ShapeGeometry, color: Color, width: f64, dash: DashStyle) -> SlideObject {
    let mut o = shape(name, frame, geometry, Fill::None);
    if let ObjectContent::Shape(s) = &mut o.content {
        s.stroke = Some(Stroke { color, width, dash });
    }
    o
}

/// Рамка по краю слайда на отступе `inset`.
pub(crate) fn frame_outline(name: &str, inset: f64, color: Color, width: f64, dash: DashStyle) -> SlideObject {
    outline(name, Frame::new(inset, inset, W - 2.0 * inset, H - 2.0 * inset), ShapeGeometry::Rectangle, color, width, dash)
}

/// Повёрнутая фигура.
pub(crate) fn rotated(mut o: SlideObject, degrees: f64) -> SlideObject {
    o.frame.rotation = degrees;
    o
}

/// Тот же цвет с прозрачностью `alpha` (0–255).
pub(crate) fn alpha(c: Color, alpha: u8) -> Color {
    Color::rgba(c.r, c.g, c.b, alpha)
}
