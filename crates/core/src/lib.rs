//! Ядро MyKeynote — единственный источник правды.
//!
//! * [`Command`] — все изменения документа (интерфейс, агент, импорт).
//! * [`Session`] — один документ и его история отмены/повтора.
//! * [`Workspace`] — открытые документы, файлы и рассылка событий
//!   [`WorkspaceEvent`] всем подписчикам (окно, агентский пульт).

mod apply;
mod clipboard_media;
mod command;
mod connections;
mod elbow_route;
mod error;
mod events;
mod colors;
mod file_log;
pub mod file_size;
mod file_size_media;
mod fonts;
mod layouts;
mod list_styles;
mod media_file;
mod outline;
mod paragraph_styles;
mod style_shortcuts;
mod picture;
mod quotes;
mod search;
mod session;
mod slide_size;
mod theme_change;
pub mod user_shapes;
pub mod user_themes;
mod versions;
mod web_video;
mod workspace;

pub use command::*;
pub use elbow_route::route_elbow;
pub use error::*;
pub use events::*;
pub use file_log::FileLog;
pub use quotes::start_quote_loading;
pub use file_size::{FileSizeEstimate, MovieReduceFormat, MovieReduceQuality, ReduceFileSizeCounts, ReduceFileSizeOptions};
pub use fonts::{used_fonts, FontReplacement, UsedFont};
pub use search::{find_text, replace_text, SearchQuery, TextMatch, TextPlace};
pub use media_file::{
    movie_needs_ios_optimization, optimize_movie_entry, optimize_movie_entry_with_control,
    prepare_audio, prepare_audio_path, prepare_audio_path_with, prepare_audio_path_with_control,
    prepare_audio_with, prepare_video, prepare_video_path, prepare_video_path_with,
    prepare_video_path_with_control, prepare_video_with, video_needs_compatibility_conversion,
    ConversionNote, MediaInsertOptions, OptimizeMoviesResult, PreparedAudio, PreparedVideo,
    VideoConversionReason, MAX_MEDIA_FILE_BYTES,
};
pub use picture::{prepare_picture, prepare_picture_with, PreparedPicture};
pub use session::*;
pub use slide_size::resized;
pub use theme_change::{theme_change_command, theme_change_command_sized, ThemeChange};
pub use user_shapes::{default_shapes_folder, UserShape};
pub use user_themes::{default_themes_folder, UserTheme};
pub use versions::{default_versions_folder, VersionInfo};
pub use style_shortcuts::style_exists;
pub use web_video::{fetch_web_video_metadata, preview_web_video, PreparedWebVideo, PreparedWebVideoRaw, WebVideoPreview};
pub use workspace::*;
pub use mk_format::FileKind;

/// «Система» в «Язык и регион…» — язык и регион этого компьютера («ru-ID»).
pub fn adopt_system_locale() {
    if let Some(tag) = sys_locale::get_locale() {
        mk_model::set_system_locale(&tag);
    }
}

/// Экспорт TypeScript-типов ядра выполняется тестом `export_bindings_*` ts-rs.
#[cfg(test)]
mod bindings {}

/// Типы для фронтенда — одним тестом и целыми файлами (см. `mk_model::ts_bindings`).
#[cfg(test)]
mod export_bindings {
    use ts_rs::TS;

    #[test]
    fn export_bindings() {
        mk_model::ts_bindings::publish(|cfg| {
            crate::AlignEdge::export_all(cfg)?;
            crate::ChangeSummary::export_all(cfg)?;
            crate::Command::export_all(cfg)?;
            crate::CommandResult::export_all(cfg)?;
            crate::DistributeAxis::export_all(cfg)?;
            crate::DocId::export_all(cfg)?;
            crate::DocumentChanged::export_all(cfg)?;
            crate::DocumentSummary::export_all(cfg)?;
            crate::ExecOptions::export_all(cfg)?;
            crate::FileSizeEstimate::export_all(cfg)?;
            crate::MediaInsertOptions::export_all(cfg)?;
            crate::OptimizeMoviesResult::export_all(cfg)?;
            crate::ReduceFileSizeCounts::export_all(cfg)?;
            crate::ReduceFileSizeOptions::export_all(cfg)?;
            crate::FontReplacement::export_all(cfg)?;
            crate::HistoryState::export_all(cfg)?;
            crate::ListStyleRename::export_all(cfg)?;
            crate::ObjectFrame::export_all(cfg)?;
            crate::Origin::export_all(cfg)?;
            crate::PreparedWebVideo::export_all(cfg)?;
            crate::WebVideoPreview::export_all(cfg)?;
            crate::SearchQuery::export_all(cfg)?;
            crate::TextMatch::export_all(cfg)?;
            crate::TextPlace::export_all(cfg)?;
            crate::UsedFont::export_all(cfg)?;
            crate::UserShape::export_all(cfg)?;
            crate::UserTheme::export_all(cfg)?;
            crate::VersionInfo::export_all(cfg)?;
            crate::WorkspaceEvent::export_all(cfg)?;
            Ok(())
        });
    }
}
