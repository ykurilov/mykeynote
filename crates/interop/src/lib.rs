//! Обмен файлами — этап B: экспорт PDF и PowerPoint, импорт PowerPoint.
//!
//! Контракты (см. docs/ARCHITECTURE.md):
//! * PDF строится из той же сцены, что и окно: `mk_render::slide_scene` →
//!   `Scene`; глифы пишутся настоящим текстом со встроенным шрифтом
//!   из `Scene::fonts` (krilla), фигуры — векторами, картинки — из `MediaLibrary`.
//! * Импорт PowerPoint возвращает `mk_model::Document`; в ядро он попадает
//!   целиком новым документом (`Workspace::add_document`).

mod background;
mod error;
pub mod images;
pub mod keynote;
pub mod movie;
pub mod pdf;
mod pdf_password;
pub mod pptx;
mod pptx_password;

pub use background::{background_removal_available, remove_background, SubjectFinder, MAX_BACKGROUND_PIXELS};
#[cfg(feature = "test-support")]
pub use background::use_stand_in_subject_finder;
pub use error::{ExportReport, ImportReport, InteropError};
pub use images::{export_images, export_images_replacing, FolderReplace, ImagesExport, ImagesFormat, ImagesOptions};
pub use keynote::{import_keynote, import_keynote_path, import_keynote_path_with_password, import_keynote_with_password, keynote_keychain_id};
pub use movie::{
    export_movie_to_path, export_movie_with_control, export_movie_with_show, resolve_movie_dimensions,
    show_frames::{slide_needs_show, ShowFrameSource, ShowStep, StepStart}, validate_movie_options,
    validate_movie_output_path, MovieCodec, MovieColorSpace, MovieExportStats, MovieFrameRate,
    MovieOptions, MoviePlayback, MovieResolution, SlideRange,
};
pub use pdf::{export_pdf, ImageQuality, PdfOptions, PrintSheet};
pub use pdf_password::protect_pdf;
pub use pptx::{export_pptx, export_pptx_with_fonts, export_pptx_with_report, import_pptx};
pub use pptx_password::protect_pptx;

/// Типы для фронтенда — одним тестом и целыми файлами (см. `mk_model::ts_bindings`).
#[cfg(test)]
mod export_bindings {
    use ts_rs::TS;

    #[test]
    fn export_bindings() {
        mk_model::ts_bindings::publish(|cfg| {
            crate::ExportReport::export_all(cfg)?;
            crate::ImportReport::export_all(cfg)?;
            crate::ImagesFormat::export_all(cfg)?;
            crate::ImagesOptions::export_all(cfg)?;
            crate::MovieCodec::export_all(cfg)?;
            crate::MovieColorSpace::export_all(cfg)?;
            crate::MovieExportStats::export_all(cfg)?;
            crate::MovieFrameRate::export_all(cfg)?;
            crate::MovieOptions::export_all(cfg)?;
            crate::MoviePlayback::export_all(cfg)?;
            crate::MovieResolution::export_all(cfg)?;
            crate::SlideRange::export_all(cfg)?;
            Ok(())
        });
    }
}
