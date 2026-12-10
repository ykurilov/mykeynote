//! Отрисовка слайда — одна для всех: редактор, показ, экспорт PDF, снимок для агента.
//!
//! Конвейер: `Presentation + Slide` → [`slide_scene`] → [`Scene`] (список
//! геометрии, картинок и уже разложенных глифов) → вывод:
//! * [`scene_to_svg`] — SVG, текст контурами глифов (редактор, миниатюры, показ);
//! * [`rasterize_png`] — PNG через resvg из того же SVG (снимок для агента);
//! * PDF (этап B, `mk-interop`) — из той же сцены, глифы как настоящий текст
//!   с встроенным шрифтом: данные шрифтов лежат в [`Scene::fonts`].
//!
//! Вёрстка текста выполняется один раз здесь (cosmic-text), поэтому перенос
//! строк и положение каждого глифа совпадают во всех выводах.

mod build;
mod color;
mod combine;
mod build_stage;
mod dynamic;
mod fonts;
mod gallery_transition;
mod geometry;
pub use geometry::handles_reset_d;
mod icc;
mod image_edit;
mod line_box;
mod line_draw;
mod raster;
mod scene;
mod svg;
mod text;
mod text_ink;
pub use text_ink::{slide_text_ink, InkPiece, InkRect, ObjectTextInk, ParagraphInk};

pub use build::{GALLERY_DOT_CURRENT, GALLERY_DOT_OTHER, GALLERY_EMPTY_FILL, GALLERY_PROMPT};
pub use build::{chart_scales, fill_scene, layout_scene, slide_scene, EditLayer, EditingText, LiftedLines, LineAxis, SceneOptions, ChartScales};
pub use combine::{break_apart, combine_shapes, CombineFailure, shape_combinable, CombinedShape, ShapeCombine, MAX_OUTLINE_POINTS};
pub use build_stage::{stage_scene, BuildStage, StagePose, DIMMED_OPACITY};
pub use fonts::{FontFace, FontLibrary};
pub use gallery_transition::{apply_gallery_transition_to_scene, gallery_transition_frame, gallery_transition_frame_spans, gallery_travel_spans, GalleryTransitionFrame, GalleryTransitionOverlay};
pub use line_box::{line_box, line_multiple_for_height, natural_line_height, FontLineMetrics, LineBox, LineBoxQuery, LinePlace, ParagraphLineBoxes};
pub use line_draw::{apply_line_draw_to_scene, line_draw_frame, sample_path, trim_path, HeadFrame, LineDrawFrame, LineDrawOverlay};
pub use image_edit::{apply_edit, auto_enhance, decode_media, luminance_histogram, processed_image, ImageEdit, ProcessedImage};
pub use raster::{audio_badge_png, bullet_picture_png, clipboard_picture_png, fill_png, rasterize_png, rasterize_rgba, video_placeholder_png, RenderError};
pub use scene::*;
pub use color::{p3_to_srgb, p3_to_srgb_keep_hue, srgb_to_p3};
pub use icc::display_p3_icc;
pub use svg::{scene_to_svg, MediaHref, SvgColors, SvgOptions, SHADOW_FILTER_MERGE};
pub use text::{measure_cell_text, measure_text, measure_text_box_size, paragraph_line_boxes, place_shape_text, place_text, style_natural_line_height, text_fit_scale, TextMeasure, TextPlacement};

/// Типы для фронтенда — одним тестом и целыми файлами (см. `mk_model::ts_bindings`).
#[cfg(test)]
mod export_bindings {
    use ts_rs::TS;

    #[test]
    fn export_bindings() {
        mk_model::ts_bindings::publish(|cfg| {
            crate::BuildStage::export_all(cfg)?;
            crate::CombineFailure::export_all(cfg)?;
            crate::CombinedShape::export_all(cfg)?;
            crate::FontFace::export_all(cfg)?;
            crate::LiftedLines::export_all(cfg)?;
            crate::EditingText::export_all(cfg)?;
            crate::LineAxis::export_all(cfg)?;
            crate::LineBoxQuery::export_all(cfg)?;
            crate::ParagraphLineBoxes::export_all(cfg)?;
            crate::ShapeCombine::export_all(cfg)?;
            crate::StagePose::export_all(cfg)?;
            Ok(())
        });
    }
}
