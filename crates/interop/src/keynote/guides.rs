//! Свои направляющие Keynote 14.5 и флажки их показа.
//!
//! `KN.SlideArchive.userDefinedGuideStorage` (поле 36) → `TSD.GuideStorageArchive` (тип 3047):
//! `userDefinedGuides` (поле 1), у каждой `type` (поле 1: 0 — горизонтальная, 1 — вертикальная)
//! и `position` (поле 2, пункты от верхнего или левого края слайда). Так же хранит их шаблон-макет.
//! Вид — `KN.UIStateArchive` (тип 3): `show_slide_guides` (16), `show_template_guides` (17).

use mk_model::{GuideAxis, SlideGuide, ViewSettings};

use super::package::KeynoteArchive;
use super::types::KN_UI_STATE;
use super::wire::ProtoMsg;

const TSD_GUIDE_STORAGE: u32 = 3047;
/// Не больше, чем берёт импорт PPTX.
const MAX_GUIDES: usize = 1000;

/// Свои направляющие слайда или шаблона-макета.
pub(crate) fn read_slide_guides(archive: &KeynoteArchive, slide_msg: &ProtoMsg) -> Vec<SlideGuide> {
    let Some(storage) = slide_msg
        .ref_id(36)
        .and_then(|id| archive.get(id))
        .filter(|o| o.msg_type == TSD_GUIDE_STORAGE)
    else {
        return Vec::new();
    };
    storage
        .msg
        .repeated_msg(1)
        .into_iter()
        .take(MAX_GUIDES)
        .filter_map(|g| {
            let position = g.f32(2)? as f64;
            if !position.is_finite() {
                return None;
            }
            let axis = if g.u64(1) == Some(1) { GuideAxis::Vertical } else { GuideAxis::Horizontal };
            Some(SlideGuide { axis, position })
        })
        .collect()
}

/// Флажки «Скрыть направляющие» и «Показать направляющие на макете слайда», как их оставили в Keynote.
/// Без записанного вида — как у нового документа: свои видны, макета — нет.
pub(crate) fn apply_guides_view(archive: &KeynoteArchive, view: &mut ViewSettings) {
    let Some(ui) = archive.first_of_type(KN_UI_STATE) else { return };
    view.guides_hidden = ui.msg.bool(16) == Some(false);
    view.layout_guides_shown = ui.msg.bool(17) == Some(true);
}
