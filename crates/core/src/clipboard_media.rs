//! Медиафайлы буфера обмена: слайды и объекты переносятся между документами
//! вместе со своими картинками, видео и звуком.
//!
//! Буфер общий для всех окон и живёт дольше документа-источника: вставить
//! можно и после того, как источник закрыт. Байты общие (`Arc`), копия дешёвая.
use std::collections::{BTreeMap, BTreeSet};

use parking_lot::Mutex;

use mk_model::*;

use crate::Command;

#[derive(Default)]
pub(crate) struct ClipboardMedia(Mutex<BTreeMap<MediaId, MediaEntry>>);

impl ClipboardMedia {
    /// Запомнить медиа скопированного (прежнее содержимое буфера забывается).
    pub(crate) fn replace(&self, entries: Vec<MediaEntry>) {
        *self.0.lock() = entries.into_iter().map(|e| (e.info.id.clone(), e)).collect();
    }

    /// Медиа из буфера, на которые ссылается команда вставки.
    ///
    /// Команда может быть любой формы (пакет, вставка в макет), поэтому ссылки
    /// ищутся по всем строкам команды: id медиа — хеш содержимого, случайно
    /// совпасть с другой строкой он не может.
    pub(crate) fn for_command(&self, cmd: &Command) -> Vec<MediaEntry> {
        let store = self.0.lock();
        if store.is_empty() {
            return Vec::new();
        }
        let mut found = BTreeSet::new();
        if let Ok(value) = serde_json::to_value(cmd) {
            collect_strings(&value, &mut |s| {
                if let Some((id, _)) = store.get_key_value(&MediaId(s.to_string())) {
                    found.insert(id.clone());
                }
            });
        }
        found.iter().filter_map(|id| store.get(id).cloned()).collect()
    }
}

fn collect_strings(value: &serde_json::Value, f: &mut impl FnMut(&str)) {
    match value {
        serde_json::Value::String(s) => f(s),
        serde_json::Value::Array(items) => items.iter().for_each(|v| collect_strings(v, f)),
        serde_json::Value::Object(map) => map.values().for_each(|v| collect_strings(v, f)),
        _ => {}
    }
}

/// На какие медиафайлы ссылаются слайды (объекты и фон) и объекты.
pub(crate) fn media_refs(slides: &[Slide], objects: &[SlideObject]) -> Vec<MediaId> {
    let mut out = BTreeSet::new();
    for slide in slides {
        out.extend(slide.objects.iter().flat_map(|o| o.media_refs()).cloned());
        if let Some(Fill::Image { media, .. }) = &slide.background {
            out.insert(media.clone());
        }
    }
    out.extend(objects.iter().flat_map(|o| o.media_refs()).cloned());
    out.into_iter().collect()
}
