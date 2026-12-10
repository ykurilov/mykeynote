//! «Галерея изображений» на слайде, как в Keynote 14.5 (замеры k58): в рамке — текущий кадр
//! с обрезкой по рамке; пустая галерея — серая рамка с подсказкой; под подписью — точки кадров.
use mk_model::{Color, GalleryObject, ImageFit, TextAlign, TextContent, TextRole, Insets, VerticalAlign};

use super::Ctx;
use crate::geometry::ellipse;
use crate::scene::*;

/// Заливка пустой галереи (замер Keynote 14.5: #EEEEF3).
pub const GALLERY_EMPTY_FILL: Color = Color::rgb(238, 238, 243);
/// Точка текущего кадра и остальных (замер k58: 116 и 227).
pub const GALLERY_DOT_CURRENT: Color = Color::rgb(116, 116, 116);
pub const GALLERY_DOT_OTHER: Color = Color::rgb(227, 227, 227);
/// Подсказка пустой галереи.
pub const GALLERY_PROMPT: &str = "Перетащите изображения сюда";

/// Поперечник точки и шаг между центрами, пт (замер k58: 12 и 32 px при 1,9 px/пт).
const DOT: f32 = 6.3;
const DOT_STEP: f32 = 16.8;
/// От низа подписи (или рамки) до центра точек, пт.
const DOT_GAP: f32 = 8.0;

impl Ctx<'_> {
    /// Содержимое рамки: текущий кадр или серая пустая рамка (подсказка — только в редакторе).
    /// На показе — все кадры, каждый своей частью `iK`: показ начинается с первого (он сверху)
    /// и листает их щелчками (Keynote 14.5, k61, k62).
    pub(super) fn gallery_frame(&mut self, g: &GalleryObject, w: f32, h: f32) -> Vec<Node> {
        let rect = PathData::rect(0.0, 0.0, w, h);
        let picture = |img: &mk_model::GalleryImage| {
            vec![Node::Image(ImageNode { media: img.media.clone(), x: 0.0, y: 0.0, width: w, height: h, fit: ImageFit::Cover, scale: None, edit: None })]
        };
        if !self.prompts && !g.images.is_empty() && !g.transition.is_none() {
            // Каждый кадр `iK` обрезает картинку по рамке галереи (ImageFit::Cover), но НЕ держит
            // общую внешнюю обрезку: в Keynote 14.5 при «Смещении внутрь» и «Выцветании и перемещении»
            // уходящий и входящий кадры выезжают за рамку галереи до краёв слайда (замер .mov).
            return g
                .images
                .iter()
                .enumerate()
                .rev()
                .map(|(k, img)| {
                    Node::Group(GroupNode {
                        chart_part: Some(ChartPart::GalleryImage(k as u32)),
                        clip: Some(rect.clone()),
                        children: picture(img),
                        ..Default::default()
                    })
                })
                .collect();
        }
        match g.current_image() {
            Some(img) => vec![Node::Group(GroupNode { clip: Some(rect), children: picture(img), ..Default::default() })],
            None => {
                let mut out = vec![Node::Path(PathNode { path: rect, fill: Some(Paint::Solid(GALLERY_EMPTY_FILL)), stroke: None })];
                if self.prompts {
                    let size = (h * 0.045).clamp(14.0, 28.0);
                    let mut t = TextContent::new(TextRole::Label, GALLERY_PROMPT);
                    t.char_style.font_size = Some(size as f64);
                    t.char_style.color = Some(Color::rgb(142, 142, 147));
                    t.paragraph_style.align = Some(TextAlign::Center);
                    t.paragraph_style.bullet = None;
                    t.insets = Insets::uniform(0.0);
                    t.vertical_align = VerticalAlign::Middle;
                    let children = self.text(&t, 0.0, 0.0, w, h);
                    out.push(Node::Group(GroupNode { prompt: true, children, ..Default::default() }));
                }
                out
            }
        }
    }

    /// Точки кадров по центру под подписью: текущая тёмная. Только в редакторе — на показе их нет.
    pub(super) fn gallery_dots(&self, g: &GalleryObject, w: f32, top: f32) -> Vec<Node> {
        if !self.prompts || g.images.is_empty() {
            return Vec::new();
        }
        let n = g.images.len();
        let current = g.current_index();
        let x0 = w / 2.0 - DOT_STEP * (n - 1) as f32 / 2.0;
        let cy = top + DOT_GAP + DOT / 2.0;
        let dots = (0..n)
            .map(|i| {
                let color = if i == current { GALLERY_DOT_CURRENT } else { GALLERY_DOT_OTHER };
                Node::Path(PathNode { path: ellipse(x0 + DOT_STEP * i as f32, cy, DOT / 2.0, DOT / 2.0), fill: Some(Paint::Solid(color)), stroke: None })
            })
            .collect();
        vec![Node::Group(GroupNode { prompt: true, children: dots, ..Default::default() })]
    }
}
