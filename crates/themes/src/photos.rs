//! Образцы фото в заполнителях-картинках, как у Keynote: свои снимки
//! (сгенерированы для MyKeynote, сюжеты и кадр как у Keynote), сжатые JPEG.
//! Картинка лежит заливкой заполнителя; заполнитель остаётся пустым, и
//! пользовательская картинка встаёт на его место.
use std::sync::OnceLock;

use mk_model::{Fill, ImageFit, MediaId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SamplePhoto {
    /// Половинки авокадо и лайма справа, слева светлая штукатурка (16:9).
    Avocado,
    /// Котлеты с зеленью, помидорами и пюре на чёрной тарелке, светлый камень (4:3).
    CutletPlate,
    /// Зелёная паста с пармезаном на тёмном дереве (4:3).
    Pasta,
    /// Миска с рисом, яйцом и грибами, палочки, бетон (16:9).
    RiceBowl,
    /// «Простая черная»: зелёные горы и долина под тяжёлыми тучами (16:9).
    Highlands,
    /// «Простая черная»: базальтовые скалы у чёрного пляжа (4:3).
    BasaltCoast,
    /// «Простая черная»: одинокая столовая гора, облака переливаются через вершину (4:3).
    CloudMountain,
    /// «Простая черная»: широкий водопад в туманном каньоне (16:9).
    Waterfall,
    /// «Градиент»: горное озеро с отражением снежных вершин и лодкой (16:9).
    MountainLake,
    /// «Градиент»: деревянный причал и красная лодка на озере (4:3).
    LakePier,
    /// «Брифинг»: ряд белых будильников на бирюзовой полке у жёлтой стены (16:9).
    AlarmClocks,
    /// «Брифинг»: четыре цветных ретро-телевизора у бетонной стены (16:9).
    RetroTvs,
    /// «Брифинг»: старый телевизор на ножках у жёлтых обоев с узором (4:3).
    RetroTv,
}

/// Образцы фото макетов темы: титул с фото, «Заголовок и фото (вариант)»,
/// половинные макеты с фото и фото во весь слайд. Как у Keynote, у некоторых тем свои сюжеты.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhotoSet {
    pub title: SamplePhoto,
    pub alt: SamplePhoto,
    pub half: SamplePhoto,
    pub full: SamplePhoto,
}

impl PhotoSet {
    /// Еда, как у «Простой белой» Keynote.
    pub const FOOD: PhotoSet = PhotoSet { title: SamplePhoto::Avocado, alt: SamplePhoto::CutletPlate, half: SamplePhoto::Pasta, full: SamplePhoto::RiceBowl };
    /// Тёмные пейзажи «Простой черной»: белый текст на них читается.
    pub const DARK_LANDSCAPES: PhotoSet = PhotoSet { title: SamplePhoto::Highlands, alt: SamplePhoto::BasaltCoast, half: SamplePhoto::CloudMountain, full: SamplePhoto::Waterfall };
    /// Озеро в горах «Градиента».
    pub const LAKE: PhotoSet = PhotoSet { title: SamplePhoto::MountainLake, alt: SamplePhoto::LakePier, half: SamplePhoto::LakePier, full: SamplePhoto::MountainLake };
    /// Будильники и ретро-телевизоры «Брифинга».
    pub const BRIEFING: PhotoSet = PhotoSet { title: SamplePhoto::AlarmClocks, alt: SamplePhoto::RetroTv, half: SamplePhoto::RetroTv, full: SamplePhoto::RetroTvs };
}

impl SamplePhoto {
    pub const ALL: [SamplePhoto; 13] = [
        Self::Avocado,
        Self::CutletPlate,
        Self::Pasta,
        Self::RiceBowl,
        Self::Highlands,
        Self::BasaltCoast,
        Self::CloudMountain,
        Self::Waterfall,
        Self::MountainLake,
        Self::LakePier,
        Self::AlarmClocks,
        Self::RetroTvs,
        Self::RetroTv,
    ];

    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::Avocado => include_bytes!("../photos/avocado.jpg"),
            Self::CutletPlate => include_bytes!("../photos/cutlets.jpg"),
            Self::Pasta => include_bytes!("../photos/pasta.jpg"),
            Self::RiceBowl => include_bytes!("../photos/bowl.jpg"),
            Self::Highlands => include_bytes!("../photos/black-highlands.jpg"),
            Self::BasaltCoast => include_bytes!("../photos/black-coast.jpg"),
            Self::CloudMountain => include_bytes!("../photos/black-mountain.jpg"),
            Self::Waterfall => include_bytes!("../photos/black-waterfall.jpg"),
            Self::MountainLake => include_bytes!("../photos/gradient-lake.jpg"),
            Self::LakePier => include_bytes!("../photos/gradient-pier.jpg"),
            Self::AlarmClocks => include_bytes!("../photos/briefing-clocks.jpg"),
            Self::RetroTvs => include_bytes!("../photos/briefing-tvs.jpg"),
            Self::RetroTv => include_bytes!("../photos/briefing-tv.jpg"),
        }
    }

    pub fn pixel_size(self) -> (u32, u32) {
        match self {
            Self::Avocado | Self::RiceBowl => (1152, 644),
            Self::CutletPlate | Self::Pasta => (864, 647),
            Self::Highlands | Self::Waterfall | Self::MountainLake | Self::AlarmClocks | Self::RetroTvs => (1280, 720),
            Self::BasaltCoast | Self::CloudMountain | Self::LakePier | Self::RetroTv => (960, 720),
        }
    }

    /// Id — хэш байтов; считается один раз (темы строятся часто).
    pub fn media_id(self) -> MediaId {
        static IDS: OnceLock<Vec<MediaId>> = OnceLock::new();
        let ids = IDS.get_or_init(|| Self::ALL.iter().map(|p| MediaId::for_bytes(p.bytes())).collect());
        ids[Self::ALL.iter().position(|p| *p == self).expect("в ALL")].clone()
    }

    /// Заливка заполнителя: фото заполняет рамку, лишнее обрезается.
    pub fn fill(self) -> Fill {
        Fill::Image { media: self.media_id(), fit: ImageFit::Cover, scale: None, tint: None }
    }
}
