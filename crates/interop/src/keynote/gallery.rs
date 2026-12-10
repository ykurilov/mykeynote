//! Галерея изображений Keynote 14+ → `ObjectContent::Gallery`.
//!
//! Keynote хранит галерею как `TSD.ImageArchive` (видимый кадр в поле `data`) с расширением
//! `TSA.GalleryInfo` (поле 200): `items` (1) → `TSA.GalleryItem` (картинка `image_data` 3,
//! `adjusted_image_data` 6, подпись `caption_storage` 8, описание `accessibility_description` 9),
//! `caption_mode` (2: 0 — подписей нет, 1 — своя для каждого, 2 — единая), общая подпись `caption_storage` (3).
//! Смены кадров — сборки `Content` с эффектами `apple:gallery-*` (см. `animation.rs`): направление —
//! `AnimationAttributesArchive.direction`, дистанция — `BuildAttributesArchive.custom_travel_distance` (35).

use mk_model::{
    gallery_caption_placeholder, GalleryDirection, GalleryImage, GalleryObject, GalleryTransition, ObjectContent,
    SlideObject, TextContent, TextRole,
};

use super::import::Importer;
use super::shapes::parse_drawable_base;
use super::text::read_text_content;
use super::wire::ProtoMsg;

/// Режимы подписи `TSA.GalleryCaptionMode`: 0 — подписей нет, 2 — одна на все кадры.
const CAPTION_MODE_NONE: u32 = 0;
const CAPTION_MODE_ALL_IMAGES: u32 = 2;

/// Собрать объект-галерею из `TSD.ImageArchive` с `GalleryInfo` (`info`).
pub(crate) fn import_gallery(
    imp: &mut Importer<'_>,
    img_arc: &ProtoMsg,
    info: &ProtoMsg,
    offset: (f64, f64),
) -> Option<SlideObject> {
    let drawable = img_arc.msg(1)?;
    let base = parse_drawable_base(&drawable, offset);
    let shown_data = img_arc.data_ref_id(11);

    let mut g = GalleryObject::new();
    let caption_mode = info.u32(2);
    let captions_allowed = caption_mode != Some(CAPTION_MODE_NONE);
    g.caption_per_image = caption_mode != Some(CAPTION_MODE_ALL_IMAGES);
    // Без сборок смены кадра галерея в Keynote не листается («Нет»); сборки слайда поставят эффект.
    g.transition = GalleryTransition::None;

    // Номера видимого кадра в файле нет — только его картинка (`data`, 11). Если картинка
    // повторяется, видимым считаем первый совпавший кадр.
    let mut current = None;
    for item_id in info.repeated_ref_ids(1) {
        let Some(item) = imp.archive.get(item_id) else { continue };
        let item = item.msg.clone();
        let Some(data_id) = item.data_ref_id(6).or_else(|| item.data_ref_id(3)) else { continue };
        let Some(media) = imp.media_from_data_id(data_id) else { continue };
        if current.is_none() && shown_data.is_some() && (item.data_ref_id(3) == shown_data || item.data_ref_id(6) == shown_data) {
            current = Some(g.images.len());
        }
        let mut image = GalleryImage::new(media);
        image.file_name = imp.archive.data_by_id.get(&item.data_ref_id(3).unwrap_or(data_id)).map(|a| {
            if !a.display_name.is_empty() { a.display_name.clone() } else { a.file_name.clone() }
        });
        image.description = item.str(9).unwrap_or_default().trim().to_string();
        image.caption = item.ref_id(8).filter(|_| captions_allowed).and_then(|sid| caption_text(imp, sid));
        g.images.push(image);
    }
    let current = current.unwrap_or(0);
    g.current = current as u32;

    // «Подпись» включена — значит, режим подписи не «нет» (замер Keynote 14.5: галочка «Подпись»
    // пишет только `caption_mode`; `DrawableArchive.caption` у галереи и с подписью остаётся пустой
    // заглушкой). Текст видимой подписи — у видимого кадра или общий.
    let caption_on = captions_allowed;
    let caption = if !caption_on {
        None
    } else if g.caption_per_image {
        Some(g.images.get_mut(current).and_then(|i| i.caption.take()).unwrap_or_else(gallery_caption_placeholder))
    } else {
        Some(info.ref_id(3).and_then(|sid| caption_text(imp, sid)).unwrap_or_else(gallery_caption_placeholder))
    };
    if !g.caption_per_image {
        for image in &mut g.images {
            image.caption = None;
        }
    }

    let mut obj = SlideObject::new(base.geom.frame, ObjectContent::Gallery(g));
    obj.caption = caption;
    obj.locked = base.locked;
    obj.lock_aspect = true;
    Some(obj)
}

/// Текст подписи из `TSWP.StorageArchive`; пустой — нет подписи.
fn caption_text(imp: &mut Importer<'_>, storage_id: u64) -> Option<TextContent> {
    read_text_content(imp, storage_id, TextRole::Caption, &Default::default()).filter(|t| !t.body.text().trim().is_empty())
}

/// Эффект смены кадра галереи по сборке Keynote `apple:gallery-*`; `None` — не эффект галереи.
/// `direction` — `AnimationAttributesArchive.direction`; `travel` — `custom_travel_distance`, доля 0..1
/// (Keynote 14.5 пишет `0.4` при «Дистанции перемещения» 40 % и не пишет поле при 100 %).
pub(crate) fn gallery_transition(effect: &str, duration_ms: u32, direction: u32, travel: Option<f64>) -> Option<GalleryTransition> {
    let direction = gallery_direction(direction);
    Some(match effect.trim().to_ascii_lowercase().as_str() {
        "apple:gallery-appear" => GalleryTransition::Appear,
        "apple:gallery-dissolve" => GalleryTransition::Dissolve { duration_ms },
        "apple:gallery-fade-and-move" => GalleryTransition::FadeAndMove {
            duration_ms,
            direction,
            travel_distance: travel
                .filter(|d| d.is_finite())
                .map_or(mk_model::GALLERY_TRAVEL_DISTANCE_DEFAULT, |d| (d * 100.0).clamp(0.0, 100.0)),
        },
        "apple:gallery-move" => GalleryTransition::MoveIn { duration_ms, direction },
        _ => return None,
    })
}

/// Код направления Keynote → направление смены кадра: `11` — «Слева направо» (замер Keynote 14.5),
/// иначе «Справа налево» (по умолчанию Keynote поле не пишет).
fn gallery_direction(code: u32) -> GalleryDirection {
    if code == GALLERY_DIRECTION_LEFT_TO_RIGHT {
        GalleryDirection::Right
    } else {
        GalleryDirection::Left
    }
}

const GALLERY_DIRECTION_LEFT_TO_RIGHT: u32 = 11;
