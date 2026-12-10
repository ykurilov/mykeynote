//! Фоны-картинки встроенных тем: свои текстуры (сгенерированы для MyKeynote,
//! клетчатая бумага нарисована программой), сжатые JPEG и одна PNG-плитка.
//! Лежат в медиатеке документа рядом с образцами фото: в файл попадают,
//! только если тема документа на них ссылается.
use std::sync::OnceLock;

use mk_model::{Fill, ImageFit, MediaId, MediaLibrary};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeTexture {
    Parchment,
    Fresco,
    BookCloth,
    Marble,
    Concrete,
    Chalkboard,
    Leather,
    SketchPaper,
    Washi,
    Felt,
    Burlap,
    /// Плитка клетчатой бумаги 300×300: клетка 30 пт, крупная клетка — 150.
    GraphPaper,
}

impl ThemeTexture {
    pub const ALL: [ThemeTexture; 12] = [
        Self::Parchment,
        Self::Fresco,
        Self::BookCloth,
        Self::Marble,
        Self::Concrete,
        Self::Chalkboard,
        Self::Leather,
        Self::SketchPaper,
        Self::Washi,
        Self::Felt,
        Self::Burlap,
        Self::GraphPaper,
    ];

    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::Parchment => include_bytes!("../textures/parchment.jpg"),
            Self::Fresco => include_bytes!("../textures/fresco.jpg"),
            Self::BookCloth => include_bytes!("../textures/linen.jpg"),
            Self::Marble => include_bytes!("../textures/marble.jpg"),
            Self::Concrete => include_bytes!("../textures/concrete.jpg"),
            Self::Chalkboard => include_bytes!("../textures/chalkboard.jpg"),
            Self::Leather => include_bytes!("../textures/leather.jpg"),
            Self::SketchPaper => include_bytes!("../textures/sketch.jpg"),
            Self::Washi => include_bytes!("../textures/washi.jpg"),
            Self::Felt => include_bytes!("../textures/felt.jpg"),
            Self::Burlap => include_bytes!("../textures/burlap.jpg"),
            Self::GraphPaper => include_bytes!("../textures/graph.png"),
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Self::GraphPaper => "image/png",
            _ => "image/jpeg",
        }
    }

    pub fn pixel_size(self) -> (u32, u32) {
        match self {
            Self::GraphPaper => (300, 300),
            _ => (1600, 900),
        }
    }

    /// Id — хэш байтов; считается один раз (темы строятся часто).
    pub fn media_id(self) -> MediaId {
        static IDS: OnceLock<Vec<MediaId>> = OnceLock::new();
        let ids = IDS.get_or_init(|| Self::ALL.iter().map(|t| MediaId::for_bytes(t.bytes())).collect());
        ids[Self::ALL.iter().position(|t| *t == self).expect("в ALL")].clone()
    }

    /// Заливка фона: текстура на весь слайд, клетчатая бумага — плитками.
    pub fn fill(self) -> Fill {
        let (fit, scale) = match self {
            Self::GraphPaper => (ImageFit::Tile, Some(1.0)),
            _ => (ImageFit::Cover, None),
        };
        Fill::Image { media: self.media_id(), fit, scale, tint: None }
    }
}

/// Фото титульных слайдов тем: свои снимки (сгенерированы для MyKeynote, сюжет
/// придуман для роли и настроения темы), JPEG 1280×720. Откуда каждое — `textures/README.md`.
const THEME_PHOTOS: [(&str, &[u8]); 28] = [
    ("salon", include_bytes!("../textures/photos/salon.jpg")),
    ("portfolio", include_bytes!("../textures/photos/portfolio.jpg")),
    ("photo-review", include_bytes!("../textures/photos/photo-review.jpg")),
    ("multicolor", include_bytes!("../textures/photos/multicolor.jpg")),
    ("showcase", include_bytes!("../textures/photos/showcase.jpg")),
    ("academic", include_bytes!("../textures/photos/academic.jpg")),
    ("feature-story", include_bytes!("../textures/photos/feature-story.jpg")),
    ("fashion-album", include_bytes!("../textures/photos/fashion-album.jpg")),
    ("classic", include_bytes!("../textures/photos/classic.jpg")),
    ("editorial", include_bytes!("../textures/photos/editorial.jpg")),
    ("paper", include_bytes!("../textures/photos/paper.jpg")),
    ("technical", include_bytes!("../textures/photos/technical.jpg")),
    ("project", include_bytes!("../textures/photos/project.jpg")),
    ("graph-paper", include_bytes!("../textures/photos/graph-paper.jpg")),
    ("chalkboard", include_bytes!("../textures/photos/chalkboard.jpg")),
    ("photo-portfolio", include_bytes!("../textures/photos/photo-portfolio.jpg")),
    ("handmade", include_bytes!("../textures/photos/handmade.jpg")),
    ("improv", include_bytes!("../textures/photos/improv.jpg")),
    ("kyoto", include_bytes!("../textures/photos/kyoto.jpg")),
    ("felt", include_bytes!("../textures/photos/felt.jpg")),
    ("craft", include_bytes!("../textures/photos/craft.jpg")),
    ("renaissance", include_bytes!("../textures/photos/renaissance.jpg")),
    ("morocco", include_bytes!("../textures/photos/morocco.jpg")),
    ("book-cloth", include_bytes!("../textures/photos/book-cloth.jpg")),
    ("retro", include_bytes!("../textures/photos/retro.jpg")),
    ("typography", include_bytes!("../textures/photos/typography.jpg")),
    ("harmony", include_bytes!("../textures/photos/harmony.jpg")),
    ("marble", include_bytes!("../textures/photos/marble.jpg")),
];

/// Фото, которые новые темы уже не ставят, но на них ссылаются прежние документы:
/// файл хранит только ссылку на встроенную картинку. Титул «Академической» до 05.12.
pub(crate) const RETIRED_THEME_PHOTOS: [&str; 1] = ["academic"];

pub(crate) const THEME_PHOTO_SIZE: (u32, u32) = (1280, 720);

/// Имена и байты фото тем.
pub(crate) fn theme_photos() -> impl Iterator<Item = (&'static str, &'static [u8])> {
    THEME_PHOTOS.iter().copied()
}

/// Id фото темы по имени; хэши считаются один раз.
pub(crate) fn theme_photo_id(name: &str) -> MediaId {
    static IDS: OnceLock<Vec<MediaId>> = OnceLock::new();
    let ids = IDS.get_or_init(|| THEME_PHOTOS.iter().map(|(_, b)| MediaId::for_bytes(b)).collect());
    ids[THEME_PHOTOS.iter().position(|(n, _)| *n == name).unwrap_or_else(|| panic!("нет фото темы {name}"))].clone()
}

/// Заливка фото темы: снимок заполняет рамку, лишнее обрезается.
pub(crate) fn theme_photo(name: &str) -> Fill {
    Fill::Image { media: theme_photo_id(name), fit: ImageFit::Cover, scale: None, tint: None }
}

/// Положить все текстуры и фото тем в медиатеку (повторно — без копий); см. `builtin_media`.
pub(crate) fn add_theme_textures(media: &mut MediaLibrary) {
    for t in ThemeTexture::ALL {
        if !media.contains(&t.media_id()) {
            media.insert(t.bytes().to_vec(), t.mime(), Some(t.pixel_size()));
        }
    }
    for (name, bytes) in theme_photos() {
        if !media.contains(&theme_photo_id(name)) {
            media.insert(bytes.to_vec(), "image/jpeg", Some(THEME_PHOTO_SIZE));
        }
    }
}
