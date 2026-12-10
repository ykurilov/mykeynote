//! Встроенные картинки тем: образцы фото в заполнителях, фактуры фонов и фото украшений.
//!
//! Как у Keynote, документ несёт только картинки своей темы и своих слайдов, а не всех
//! тем сразу: в медиатеку кладётся лишь то, на что он ссылается. Байты лежат в программе
//! один раз и делятся между документами (`MediaEntry` держит их по `Arc`).
use std::sync::OnceLock;

use mk_model::{Document, MediaEntry, MediaId, MediaLibrary, Theme};

/// Все встроенные картинки; хэши и разбор размеров — один раз за запуск, при первой нужде.
fn library() -> &'static MediaLibrary {
    static LIBRARY: OnceLock<MediaLibrary> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let mut media = MediaLibrary::default();
        for p in crate::SamplePhoto::ALL {
            media.insert(p.bytes().to_vec(), "image/jpeg", Some(p.pixel_size()));
        }
        crate::textures::add_theme_textures(&mut media);
        media
    })
}

/// Положить в `media` встроенные картинки из `needed`, которых там ещё нет.
/// Чужие id (картинки пользователя) пропускаются.
pub fn add_builtin_media<'a>(media: &mut MediaLibrary, needed: impl IntoIterator<Item = &'a MediaId>) {
    for id in needed {
        if !media.contains(id) {
            if let Some(entry) = library().get(id) {
                media.insert_entry(entry.clone());
            }
        }
    }
}

/// Встроенные картинки, на которые ссылается документ: фон и макеты темы, слайды.
/// Нужно новому документу и файлу, который ссылается на образцы, не храня их.
pub fn add_builtin_media_for(document: &mut Document) {
    let needed = document.referenced_media();
    add_builtin_media(&mut document.media, &needed);
}

/// Встроенные картинки темы (фон, фоны и украшения макетов, образцы фото): их добавляют
/// в документ при смене темы, до самой смены.
pub fn theme_media(theme: &Theme) -> Vec<MediaEntry> {
    let document = Document { presentation: crate::new_presentation(theme.clone()), media: MediaLibrary::default() };
    document.referenced_media().iter().filter_map(|id| library().get(id).cloned()).collect()
}

/// Все встроенные картинки (для проверок).
#[cfg(test)]
pub(crate) fn all_builtin_media() -> MediaLibrary {
    library().clone()
}
