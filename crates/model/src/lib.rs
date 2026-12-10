//! Модель документа MyKeynote: чистые данные без логики изменения.
//!
//! Менять документ можно только командами `mk-core`. Здесь — типы, значения
//! по умолчанию и разрешение стилей (каскад «тема → роль → абзац → кусок текста»).

mod animation;
mod chart;
mod color;
mod document;
mod geometry;
mod ids;
mod list_numbering;
mod gallery;
mod live_video;
mod locale;
mod list_styles;
mod media;
mod object_style;
pub use object_style::{builtin_image_styles, builtin_live_video_styles};
mod objects;
mod paragraph_styles;
mod pen;
mod picture_points;
mod picture_size;
mod presentation;
mod slide;
mod style_resolve;
mod table;
mod text;
mod theme;
pub mod ts_bindings;
mod web_video;

pub use animation::*;
pub use chart::*;
pub use color::*;
pub use document::*;
pub use geometry::*;
pub use ids::*;
pub use list_numbering::*;
pub use gallery::*;
pub use live_video::*;
mod locale_regions;
mod locale_formats;
mod locale_currency_signs;
mod currency_signs;
pub use locale::{current_currency, document_currency, Currency, language_regions, region_currency, region_name, sample as locale_sample, set_system_locale, sheet_info as locale_sheet_info, system_tag, DocumentLocale, LocaleOption, LocaleSheetInfo, RegionGroup, LANGUAGES as LOCALE_LANGUAGES};
pub use list_styles::*;
pub use picture_points::picture_point_size;
pub use picture_size::{
    decode_upright, decode_upright_with_profile, encode_jpeg, encode_png, encode_upright_jpeg, jpeg_needs_turning, jpeg_orientation,
    picture_pixel_size, UprightPicture,
};
pub use media::*;
pub use objects::*;
pub use paragraph_styles::*;
pub use pen::*;
pub use presentation::*;
pub use slide::*;
pub use style_resolve::*;
pub use table::*;
pub use text::*;
pub use theme::*;
pub use web_video::*;

/// Версия схемы документа. Увеличивать при несовместимых изменениях и
/// добавлять миграцию в `mk-format`.
/// - 1: исходная схема (`startOnClick` хранился полем на `VideoObject`/`AudioObject`).
/// - 2: автостарт видео и аудио хранится сборкой `startMovie`/`startAudio` («После перехода»),
///   как в Keynote 14; старые файлы версии 1 переносятся при чтении в `mk-format`.
/// - 3: переход слайда играет при уходе с него, как у Keynote (до 3 — при входе); перенос в `mk-format`.
/// - 4: добавлен тип объекта `webVideo` («Видео из интернета» YouTube/Vimeo).
/// - 5: знаки `temperature` и `tint` в настройках изображения приведены к Keynote 14.5
///   (+ холоднее/синее, + зеленее); старые файлы (< 5) инвертируются при чтении в `mk-format`.
/// - 6: «Сохранять пропорции» у картинки решает, тянется ли она пропорционально (до 6 — всегда);
///   картинкам из файлов < 6 флажок ставится при чтении в `mk-format`.
/// - 7: текст подсказки макета больше не пишется в заполнитель; копии подсказок
///   («Заголовок», «Текст») чистятся только в файлах < 7, в новых такой текст ввёл автор.
pub const SCHEMA_VERSION: u32 = 7;

/// Типы для фронтенда — одним тестом и целыми файлами (см. `mk_model::ts_bindings`).
#[cfg(test)]
mod export_bindings {
    use ts_rs::TS;

    #[test]
    fn export_bindings() {
        crate::ts_bindings::publish(|cfg| {
            crate::Acceleration::export_all(cfg)?;
            crate::AlphaCut::export_all(cfg)?;
            crate::AudioObject::export_all(cfg)?;
            crate::AutoFit::export_all(cfg)?;
            crate::AxisScale::export_all(cfg)?;
            crate::BubbleSize::export_all(cfg)?;
            crate::Build::export_all(cfg)?;
            crate::BuildDelivery::export_all(cfg)?;
            crate::BuildEffect::export_all(cfg)?;
            crate::BuildId::export_all(cfg)?;
            crate::BuildPhase::export_all(cfg)?;
            crate::BuildTrigger::export_all(cfg)?;
            crate::Bullet::export_all(cfg)?;
            crate::BulletPicture::export_all(cfg)?;
            crate::Capitalization::export_all(cfg)?;
            crate::CategoryAxis::export_all(cfg)?;
            crate::CategoryLabels::export_all(cfg)?;
            crate::CellBorders::export_all(cfg)?;
            crate::CellFormat::export_all(cfg)?;
            crate::CharStyle::export_all(cfg)?;
            crate::ChartAxes::export_all(cfg)?;
            crate::ChartDataOrientation::export_all(cfg)?;
            crate::ChartKind::export_all(cfg)?;
            crate::ChartLook::export_all(cfg)?;
            crate::ChartObject::export_all(cfg)?;
            crate::ChartSeries::export_all(cfg)?;
            crate::Color::export_all(cfg)?;
            crate::CommentId::export_all(cfg)?;
            crate::ConnectLine::export_all(cfg)?;
            crate::Crop::export_all(cfg)?;
            crate::Currency::export_all(cfg)?;
            crate::DashStyle::export_all(cfg)?;
            crate::DataSymbol::export_all(cfg)?;
            crate::DateStyle::export_all(cfg)?;
            crate::Direction::export_all(cfg)?;
            crate::DocumentLocale::export_all(cfg)?;
            crate::DurationStyle::export_all(cfg)?;
            crate::DurationUnit::export_all(cfg)?;
            crate::DynamicStyle::export_all(cfg)?;
            crate::Elbow::export_all(cfg)?;
            crate::Emphasis::export_all(cfg)?;
            crate::ErrorAmount::export_all(cfg)?;
            crate::ErrorBars::export_all(cfg)?;
            crate::ErrorOptions::export_all(cfg)?;
            crate::Fill::export_all(cfg)?;
            crate::Frame::export_all(cfg)?;
            crate::GradientStop::export_all(cfg)?;
            crate::GridLine::export_all(cfg)?;
            crate::GroupObject::export_all(cfg)?;
            crate::HighlightCondition::export_all(cfg)?;
            crate::HighlightRule::export_all(cfg)?;
            crate::ImageAdjustments::export_all(cfg)?;
            crate::ImageFit::export_all(cfg)?;
            crate::ImageObject::export_all(cfg)?;
            crate::Insets::export_all(cfg)?;
            crate::LabelAngle::export_all(cfg)?;
            crate::LabelNumber::export_all(cfg)?;
            crate::Layout::export_all(cfg)?;
            crate::LayoutId::export_all(cfg)?;
            crate::LeaderKind::export_all(cfg)?;
            crate::Ligatures::export_all(cfg)?;
            crate::LineConnection::export_all(cfg)?;
            crate::LineDrawDirection::export_all(cfg)?;
            crate::LineEnd::export_all(cfg)?;
            crate::LineSpacingRule::export_all(cfg)?;
            crate::LineStyle::export_all(cfg)?;
            crate::ListNumberFormat::export_all(cfg)?;
            crate::LocaleOption::export_all(cfg)?;
            crate::LocaleSheetInfo::export_all(cfg)?;
            crate::MediaInfo::export_all(cfg)?;
            crate::MediaRepeat::export_all(cfg)?;
            crate::NamedCharStyle::export_all(cfg)?;
            crate::NamedColor::export_all(cfg)?;
            crate::NamedListStyle::export_all(cfg)?;
            crate::NamedParagraphStyle::export_all(cfg)?;
            crate::NumberFormat::export_all(cfg)?;
            crate::NumberKind::export_all(cfg)?;
            crate::NumberWrap::export_all(cfg)?;
            crate::ObjectContent::export_all(cfg)?;
            crate::ObjectId::export_all(cfg)?;
            crate::ObjectStyle::export_all(cfg)?;
            crate::ObjectStyleGrid::export_all(cfg)?;
            crate::ObjectTitle::export_all(cfg)?;
            crate::Paragraph::export_all(cfg)?;
            crate::ParagraphRange::export_all(cfg)?;
            crate::ParagraphBorder::export_all(cfg)?;
            crate::ParagraphStyle::export_all(cfg)?;
            crate::PathPoint::export_all(cfg)?;
            crate::PieLeaderLines::export_all(cfg)?;
            crate::PieSegments::export_all(cfg)?;
            crate::PlaceholderKind::export_all(cfg)?;
            crate::Presentation::export_all(cfg)?;
            crate::PresentationKind::export_all(cfg)?;
            crate::RecordingEvent::export_all(cfg)?;
            crate::RefShift::export_all(cfg)?;
            crate::ReferenceKind::export_all(cfg)?;
            crate::ReferenceLine::export_all(cfg)?;
            crate::Reflection::export_all(cfg)?;
            crate::RegionGroup::export_all(cfg)?;
            crate::RoleStyleName::export_all(cfg)?;
            crate::SeriesAxis::export_all(cfg)?;
            crate::SeriesKind::export_all(cfg)?;
            crate::Shadow::export_all(cfg)?;
            crate::ShadowKind::export_all(cfg)?;
            crate::ShapeGeometry::export_all(cfg)?;
            crate::ShapeObject::export_all(cfg)?;
            crate::ShowRecording::export_all(cfg)?;
            crate::ShowSettings::export_all(cfg)?;
            crate::Size::export_all(cfg)?;
            crate::Slide::export_all(cfg)?;
            crate::SlideComment::export_all(cfg)?;
            crate::CommentColor::export_all(cfg)?;
            crate::AuthorColor::export_all(cfg)?;
            crate::SlideGuide::export_all(cfg)?;
            crate::SlideId::export_all(cfg)?;
            crate::SlideObject::export_all(cfg)?;
            crate::Soundtrack::export_all(cfg)?;
            crate::SoundtrackMode::export_all(cfg)?;
            crate::SoundtrackTrack::export_all(cfg)?;
            crate::Stroke::export_all(cfg)?;
            crate::StyleKind::export_all(cfg)?;
            crate::StyleShortcut::export_all(cfg)?;
            crate::TableCell::export_all(cfg)?;
            crate::TableGridlines::export_all(cfg)?;
            crate::TableLook::export_all(cfg)?;
            crate::TableObject::export_all(cfg)?;
            crate::TableRow::export_all(cfg)?;
            crate::TableStyle::export_all(cfg)?;
            crate::TextAlign::export_all(cfg)?;
            crate::TextAnimation::export_all(cfg)?;
            crate::TextBody::export_all(cfg)?;
            crate::TextDirection::export_all(cfg)?;
            crate::TextContent::export_all(cfg)?;
            crate::TextObject::export_all(cfg)?;
            crate::TextOrder::export_all(cfg)?;
            crate::TextOutline::export_all(cfg)?;
            crate::TextRole::export_all(cfg)?;
            crate::TextRun::export_all(cfg)?;
            crate::TextScript::export_all(cfg)?;
            crate::TextShadow::export_all(cfg)?;
            crate::TextStyle::export_all(cfg)?;
            crate::TextUnit::export_all(cfg)?;
            crate::Theme::export_all(cfg)?;
            crate::ThemeId::export_all(cfg)?;
            crate::ThemePalette::export_all(cfg)?;
            crate::ThemeTextStyles::export_all(cfg)?;
            crate::TickMarks::export_all(cfg)?;
            crate::TimeStyle::export_all(cfg)?;
            crate::TitlePosition::export_all(cfg)?;
            crate::Transition::export_all(cfg)?;
            crate::ZoomMotion::export_all(cfg)?;
            crate::SwooshFrom::export_all(cfg)?;
            crate::RevolveCorner::export_all(cfg)?;
            crate::TransitionEffect::export_all(cfg)?;
            crate::TransitionTrigger::export_all(cfg)?;
            crate::TrendLine::export_all(cfg)?;
            crate::TrendOptions::export_all(cfg)?;
            crate::ValueAxis::export_all(cfg)?;
            crate::ValueLabelPosition::export_all(cfg)?;
            crate::VerticalAlign::export_all(cfg)?;
            crate::VideoObject::export_all(cfg)?;
            crate::GalleryObject::export_all(cfg)?;
            crate::GalleryImage::export_all(cfg)?;
            crate::GalleryDirection::export_all(cfg)?;
            crate::GalleryTransition::export_all(cfg)?;
            crate::ViewSettings::export_all(cfg)?;
            crate::WebVideoObject::export_all(cfg)?;
            crate::WebVideoProvider::export_all(cfg)?;
            Ok(())
        });
    }
}
