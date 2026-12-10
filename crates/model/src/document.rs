use std::collections::BTreeSet;

use crate::{MediaId, MediaLibrary, Presentation};

/// Документ целиком: презентация (в истории отмены) и медиафайлы.
#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub presentation: Presentation,
    pub media: MediaLibrary,
}

impl Document {
    /// Все медиафайлы, на которые ссылаются слайды, макеты, фоны и саундтрек.
    pub fn referenced_media(&self) -> BTreeSet<MediaId> {
        let p = &self.presentation;
        let mut out: BTreeSet<MediaId> = p.show.soundtrack.tracks.iter().map(|t| t.media.clone()).collect();
        let mut fill = |f: &crate::Fill| {
            if let crate::Fill::Image { media, .. } = f {
                out.insert(media.clone());
            }
        };
        fill(&p.theme.background);
        for l in &p.theme.layouts {
            if let Some(b) = &l.background {
                fill(b);
            }
        }
        for s in &p.slides {
            if let Some(b) = &s.background {
                fill(b);
            }
        }
        if let Some(audio) = p.recording.as_ref().and_then(|r| r.audio.as_ref()) {
            out.insert(audio.clone());
        }
        for o in p.theme.layouts.iter().flat_map(|l| l.objects.iter()).chain(p.slides.iter().flat_map(|s| s.objects.iter())) {
            for m in o.media_refs() {
                out.insert(m.clone());
            }
        }
        // Свои картинки маркеров в стилях темы: стили текста по ролям и «Стили списков».
        let theme_paragraphs = p.theme.text_styles.all().into_iter().map(|t| &t.paragraph_style).chain(p.theme.list_styles.iter().map(|l| &l.style));
        out.extend(theme_paragraphs.filter_map(|ps| ps.bullet_media()).cloned());
        out
    }
}
