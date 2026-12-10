//! Встроенные темы оформления.
//!
//! Договорённость: id макетов одинаковы во всех темах (`title`, `title-body`,
//! `title-only`, `blank`, ...). Поэтому при смене темы слайд остаётся на
//! «том же» макете. Тема может добавить свои макеты сверх общих («Градиент», как у Keynote). Новые темы добавляет этап A.

use mk_model::*;

mod briefing;
mod builtin_media;
mod decor;
mod dynamic;
mod image_styles;
mod layouts;
mod new_shape;
mod pack;
mod photos;
mod slide_size;
mod styles;
mod textures;

pub use dynamic::{dynamic_backgrounds, DynamicBackgroundPreset};
pub use layouts::prompts;
pub use builtin_media::{add_builtin_media, add_builtin_media_for, theme_media};
pub use photos::{PhotoSet, SamplePhoto};
pub use slide_size::{fit, scale_frame, theme_for_size};
pub use textures::ThemeTexture;

/// Размер слайда по умолчанию (16:9).
pub const DEFAULT_SLIDE_SIZE: Size = Size::new(1920.0, 1080.0);

pub mod layout_ids {
    pub const TITLE: &str = "title";
    pub const TITLE_BODY: &str = "title-body";
    pub const TITLE_ONLY: &str = "title-only";
    pub const BULLETS: &str = "bullets";
    pub const SECTION: &str = "section";
    pub const AGENDA: &str = "agenda";
    pub const STATEMENT: &str = "statement";
    pub const BIG_FACT: &str = "big-fact";
    pub const QUOTE: &str = "quote";
    pub const BLANK: &str = "blank";
    pub const TITLE_PHOTO: &str = "title-photo";
    pub const TITLE_PHOTO_ALT: &str = "title-photo-alt";
    pub const TITLE_BULLETS_PHOTO: &str = "title-bullets-photo";
    pub const TITLE_BULLETS_VIDEO_SMALL: &str = "title-bullets-video-small";
    pub const TITLE_BULLETS_VIDEO_LARGE: &str = "title-bullets-video-large";
    pub const PHOTO_3UP: &str = "photo-3up";
    pub const PHOTO: &str = "photo";
    /// Свои макеты «Градиента», как у Keynote; в остальных темах их нет.
    pub const PHOTO_HORIZONTAL: &str = "photo-horizontal";
    pub const TITLE_CENTER: &str = "title-center";
    pub const PHOTO_VERTICAL: &str = "photo-vertical";
    pub const TITLE_TOP: &str = "title-top";

    /// Общий макет для своего макета темы: на него переходит слайд, когда в новой
    /// теме такого макета нет. Как у Keynote 14.5 (замер: «Градиент» → «Простая белая»):
    /// фото — на «Заголовок и фото (вариант)», заголовки — на «Раздел». `None` — макет и так общий.
    pub fn common_layout_for(id: &str) -> Option<&'static str> {
        match id {
            PHOTO_HORIZONTAL | PHOTO_VERTICAL => Some(TITLE_PHOTO_ALT),
            TITLE_CENTER | TITLE_TOP => Some(SECTION),
            _ => None,
        }
    }
}

/// Подсказки пустых заполнителей, как у Keynote. На слайд не копируются:
/// видны только на холсте редактора, пока заполнитель пуст.
pub const TITLE_PROMPT: &str = prompts::SLIDE_TITLE;
pub const SUBTITLE_PROMPT: &str = prompts::SLIDE_SUBTITLE;
pub const BODY_PROMPT: &str = prompts::SLIDE_BULLETS;

/// Все встроенные темы в порядке окна «Выбрать тему».
pub fn builtin_themes() -> Vec<Theme> {
    cached_themes().to_vec()
}

/// Темы строятся один раз: их 53, и окна спрашивают их часто.
fn cached_themes() -> &'static [Theme] {
    static THEMES: std::sync::OnceLock<Vec<Theme>> = std::sync::OnceLock::new();
    THEMES.get_or_init(|| {
        let mut themes = vec![white_theme(), black_theme(), graphite_theme(), ocean_theme(), paper_theme(), accent_theme()];
        themes.extend(pack::themes());
        let order: Vec<&str> = theme_catalog().into_iter().flat_map(|(_, ids)| ids).collect();
        themes.sort_by_key(|t| order.iter().position(|id| *id == t.id.as_str()).unwrap_or(usize::MAX));
        for t in &mut themes {
            t.theme_image_styles = image_styles::theme_image_styles(t.id.as_str()).unwrap_or_default();
        }
        themes
    })
}

/// Разделы окна «Выбрать тему» в порядке Keynote 14.5 и id тем каждого раздела по порядку плиток.
/// Каждая встроенная тема стоит ровно в одном разделе.
pub fn theme_catalog() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        ("Обычные", vec!["white", "black", "classic-white", "plain-white", "plain-black"]),
        ("Динамические", vec!["dynamic-color", "waves-light", "waves-dark", "clouds-light", "clouds-dark", "dynamic-rainbow"]),
        (
            "Минимализм",
            vec!["minimal-light", "graphite", "simple-color", "color-gradient-light", "color-gradient", "ocean", "salon", "portfolio", "silence", "photo-review"],
        ),
        ("Яркие", vec!["multicolor", "showcase", "accent", "academic", "designer", "exhibition"]),
        ("Редакционная статья", vec!["feature-story", "fashion-album", "classic", "editorial", "paper"]),
        ("Портфолио", vec!["technical", "project", "graph-paper", "chalkboard", "photo-portfolio", "leather"]),
        ("Ремесло", vec!["handmade", "improv", "sketch", "kyoto", "felt", "craft"]),
        ("Текстурные", vec!["parchment", "renaissance", "morocco", "book-cloth", "retro", "typography", "harmony", "marble", "concrete"]),
    ]
}

pub fn default_theme() -> Theme {
    white_theme()
}

pub fn theme_by_id(id: &str) -> Option<Theme> {
    cached_themes().iter().find(|t| t.id.as_str() == id).cloned()
}

/// Новая презентация: тема и один титульный слайд с её заполнителями.
pub fn new_presentation(theme: Theme) -> Presentation {
    let layout = theme.layout(&LayoutId::from(layout_ids::TITLE)).cloned().unwrap_or_else(|| theme.layouts[0].clone());
    let slide = Slide::from_layout(&layout);
    Presentation {
        title: "Без названия".to_string(),
        slide_size: DEFAULT_SLIDE_SIZE,
        theme: theme.into(),
        slides: vec![slide.into()],
        show: ShowSettings::default(),
        view: ViewSettings::default(),
        comment_colors: Default::default(),
        recording: None,
        locale: Default::default(), formula_moment: Default::default(), stock_quotes: Default::default(),
    }
}


/// Описание темы: цвета, шрифты, фон и украшения макетов.
struct ThemeSpec {
    id: &'static str,
    name: &'static str,
    background: Color,
    /// Свой фон (например, градиент) вместо сплошного `background`.
    background_fill: Option<Fill>,
    text: Color,
    /// Цвет стиля «Подпись» (`None` — цвет текста).
    caption_color: Option<Color>,
    accents: [Color; 6],
    /// Цвета серий диаграмм (`None` — акценты).
    chart_colors: Option<[Color; 6]>,
    /// Шрифт заголовков (`None` — Inter).
    title_font: Option<&'static str>,
    /// Шрифт основного текста (`None` — Inter).
    body_font: Option<&'static str>,
    title_bold: bool,
    /// Выравнивание заголовка на титульном слайде.
    title_align: TextAlign,
    /// Межбуквенный интервал заголовков в долях кегля.
    title_tracking: f64,
    /// Поля рамки текстовых заполнителей.
    placeholder_inset: f64,
    /// Интервал заполнителя без своего интервала стиля (`None` — интервал темы).
    placeholder_line: Option<f64>,
    /// Левый край текста; правый симметричен.
    margin: f64,
    /// Цвет заголовков и подзаголовков (`None` — цвет текста).
    title_color: Option<Color>,
    subtitle_color: Option<Color>,
    title_italic: bool,
    /// Заголовки прописными.
    title_caps: bool,
    /// Кегль заголовка титульного слайда.
    title_size: f64,
    /// Насыщенность заголовков числом (300 — тонкий, 800 — сверхжирный); `None` — по `title_bold`.
    title_weight: Option<u16>,
    /// Насыщенность подзаголовков и основного текста числом (`None` — обычная).
    subtitle_weight: Option<u16>,
    body_weight: Option<u16>,
    /// Сдвиг заголовка и подзаголовка титульного слайда по вертикали (вниз — плюс).
    title_shift: f64,
    /// Подзаголовок титульного слайда над заголовком.
    subtitle_above: bool,
    /// «Заголовок и фото» с рамками текста титульного слайда (у «Минималистичной темной»
    /// Keynote); иначе заголовок внизу, как у «Простой белой».
    title_photo_like_title: bool,
    /// Рамки заголовка и подзаголовка слайдов с заголовком сверху по вертикали: (y, высота)
    /// у каждого; `None` — рамки «Простой белой».
    slide_title_frames: Option<[(f64, f64); 2]>,
    /// Кегли заголовка, подзаголовка и пунктов слайдов с заголовком сверху (`None` — как у «Простой белой»).
    slide_text_sizes: Option<[f64; 3]>,
    /// Подзаголовок и «Автор и дата» титульного слайда: (y, высота, кегль); «Автор и дата» тогда
    /// шрифтом заголовка, обычный. `None` — как у «Простой белой».
    title_slide_lower: Option<[(f64, f64, f64); 2]>,
    /// Пункты в заполнителях: (размер маркера, сдвиг маркера от края, отступ текста от маркера), пт;
    /// `None` — как у «Простой белой».
    bullet_look: Option<(f64, f64, f64)>,
    /// Рамка пунктов слайдов с заголовком сверху: (y, высота); `None` — как у «Простой белой».
    bullets_frame: Option<(f64, f64)>,
    /// Заголовки слайдов, пункты и цитата по центру, как у «Градиента» Keynote.
    centered_slides: bool,
    /// Образцы фото в заполнителях (`FOOD` — еда, как у «Простой белой»).
    photos: PhotoSet,
    /// Свои макеты «Градиента» Keynote вдобавок к общим.
    gradient_layouts: bool,
    /// Шрифт подзаголовков (`None` — шрифт основного текста).
    subtitle_font: Option<&'static str>,
    subtitle_bold: bool,
    subtitle_italic: bool,
    subtitle_caps: bool,
    /// Цвет заголовка и подзаголовка титульного слайда поверх фото (`None` — как на остальных).
    cover_text: Option<Color>,
    /// Стиль «Надпись» (текст фигуры): насыщенность, жирный, кегль и цвет; `None` — как у «Простой белой»
    /// Keynote: «Средний» 32 пт, белый на тёмной фигуре и чёрный на светлой.
    label_weight: Option<u16>,
    label_bold: bool,
    label_size: Option<f64>,
    label_color: Option<Color>,
    decorations: Decorations,
}

#[derive(Clone, Copy)]
enum Decorations {
    None,
    /// Свои украшения титульного и остальных слайдов.
    Custom(fn(&decor::DecoContext) -> decor::Deco),
}

impl ThemeSpec {
    fn plain(id: &'static str, name: &'static str, background: Color, text: Color, accents: [Color; 6]) -> Self {
        Self {
            id,
            name,
            background,
            background_fill: None,
            text,
            caption_color: None,
            accents,
            chart_colors: None,
            title_font: None,
            body_font: None,
            title_bold: true,
            title_align: TextAlign::Center,
            title_tracking: 0.0,
            placeholder_inset: Insets::default().top,
            placeholder_line: None,
            margin: 95.0,
            title_color: None,
            subtitle_color: None,
            title_italic: false,
            title_caps: false,
            title_size: 116.0,
            title_weight: None,
            subtitle_weight: None,
            body_weight: None,
            title_shift: 0.0,
            subtitle_above: false,
            title_photo_like_title: false,
            slide_title_frames: None,
            slide_text_sizes: None,
            title_slide_lower: None,
            bullet_look: None,
            bullets_frame: None,
            centered_slides: false,
            photos: PhotoSet::FOOD,
            gradient_layouts: false,
            subtitle_font: None,
            subtitle_bold: true,
            subtitle_italic: false,
            subtitle_caps: false,
            cover_text: None,
            label_weight: None,
            label_bold: false,
            label_size: None,
            label_color: None,
            decorations: Decorations::None,
        }
    }
}

const SYSTEM_ACCENTS: [Color; 6] = [
    Color::rgb(0x0a, 0x84, 0xff),
    Color::rgb(0x30, 0xd1, 0x58),
    Color::rgb(0xff, 0x9f, 0x0a),
    Color::rgb(0xff, 0x45, 0x3a),
    Color::rgb(0xbf, 0x5a, 0xf2),
    Color::rgb(0x64, 0xd2, 0xff),
];

/// Цвет «Подписи» белой темы Keynote.
const KEYNOTE_CAPTION_GRAY: Color = Color::rgb(0x5e, 0x5e, 0x5e);

/// Цвета первого стиля диаграмм белой темы Keynote.
const KEYNOTE_CHART_COLORS: [Color; 6] = [
    Color::rgb(71, 159, 248),
    Color::rgb(129, 214, 83),
    Color::rgb(146, 146, 146),
    Color::rgb(239, 189, 64),
    Color::rgb(234, 64, 37),
    Color::rgb(195, 49, 117),
];

/// Тема по умолчанию («Простая белая»); шрифт, как у основной белой темы Keynote, — Helvetica Neue.
fn white_theme() -> Theme {
    let mut theme = build_theme(ThemeSpec {
        title_font: Some("Helvetica Neue"),
        body_font: Some("Helvetica Neue"),
        title_align: TextAlign::Left,
        // Стили «Title» и «Title Small» темы Keynote: трекинг −0,02.
        title_tracking: -0.02,
        // Стиль фигуры заполнителей: поля 4 пт; стили без интервала — одинарный.
        placeholder_inset: 4.0,
        placeholder_line: Some(1.0),
        chart_colors: Some(KEYNOTE_CHART_COLORS),
        // Стиль «Caption» темы Keynote «Основной белый»: серый 0,3704 по всем каналам.
        caption_color: Some(KEYNOTE_CAPTION_GRAY),
        ..ThemeSpec::plain("white", "Простая белая", Color::WHITE, Color::rgb(0, 0, 0), SYSTEM_ACCENTS)
    });
    theme.theme_line_styles = styles::keynote_white_line_styles();
    theme
}

fn black_theme() -> Theme {
    let mut accents = SYSTEM_ACCENTS;
    accents[2] = Color::rgb(0xff, 0xd6, 0x0a);
    let mut theme = build_theme(ThemeSpec {
        title_font: Some("Helvetica Neue"),
        body_font: Some("Helvetica Neue"),
        title_align: TextAlign::Left,
        // Заполнители как у «Простой белой» Keynote: сжатие −0,02, поля 4 пт, одинарный
        // интервал; без них подзаголовки ужимаются, а «Информационное сообщение» переносится.
        title_tracking: -0.02,
        placeholder_inset: 4.0,
        placeholder_line: Some(1.0),
        // Тёмные пейзажи, как у Keynote: белый заголовок титула на них читается.
        photos: PhotoSet::DARK_LANDSCAPES,
        // У Keynote фигура в «Простой черной» белая, «Надпись» на ней чёрная (кадр 05.12).
        label_color: Some(Color::BLACK),
        ..ThemeSpec::plain("black", "Простая черная", Color::BLACK, Color::WHITE, accents)
    });
    // Цитата у черной Keynote на 96 пт ниже, чем у белой (замер кадров 05.12).
    if let Some(quote) = theme.layouts.iter_mut().find(|l| l.id.as_str() == layout_ids::QUOTE) {
        if let Some(o) = quote.objects.iter_mut().find(|o| o.placeholder == Some(PlaceholderKind::Body)) {
            o.frame.y += 96.0;
        }
    }
    theme
}

/// «Минималистичная темная»: сине-серая, тонкий гротеск слева.
fn graphite_theme() -> Theme {
    build_theme(ThemeSpec {
        // Keynote 14.5: Produkt Сверхлегкий в заголовках и Graphik Light в тексте — шрифты
        // приложения Apple; из системных ближе всех по ширине строки Helvetica Neue Thin и Light.
        title_font: Some("Helvetica Neue"),
        body_font: Some("Helvetica Neue"),
        subtitle_font: Some("Helvetica Neue"),
        title_bold: false,
        title_weight: Some(200),
        // Подзаголовок Thin: штрих чуть тоньше, чем у Produkt, но Light заметно жирнее (сверено глазом
        // в одном профиле sRGB); промежуточного начертания у Helvetica Neue нет.
        subtitle_weight: Some(200),
        body_weight: Some(300),
        title_align: TextAlign::Left,
        subtitle_bold: false,
        // Весь текст белый, рамки заголовка и подзаголовка выше, чем у «Простой белой»
        // (сверено по рамкам окна Keynote).
        title_photo_like_title: true,
        // Верх рамок как у Keynote (49 и 182); высота на 4 и 14 пт больше, чем у Keynote (133 и 79):
        // строка Helvetica Neue выше строки Produkt, иначе заголовок и подзаголовок ужимаются.
        slide_title_frames: Some([(49.0, 137.0), (182.0, 93.0)]),
        // Кегли по панели «Текст» Keynote (заголовок 100, пункты 40) и высоте строчных подзаголовка.
        slide_text_sizes: Some([100.0, 58.0, 40.0]),
        // Титул по рамкам окна Keynote: заголовок 124 по высоте строчных, подзаголовок с 579,
        // «Автор и дата» с 966,5 шрифтом заголовка (высота 54 вместо 52 — строка Helvetica Neue выше).
        // Базовая линия заголовка титула как у Keynote: у Helvetica Neue нижний вынос больше,
        // поэтому рамка с нижним краем 571,5 ставила строку на 8 пт выше.
        title_size: 124.0,
        title_shift: 8.0,
        // «Автор и дата» 39 пт: высота строчных и ширина строки как у Produkt 32 пт у Keynote.
        title_slide_lower: Some([(579.0, 158.0, 58.0), (966.5, 62.0, 39.0)]),
        // Точка Helvetica Neue крупнее точки Graphik: размер 0,71 даёт ту же точку (10 пт при
        // тексте 40); у точки Helvetica Neue поле слева шире — маркер на 6 пт левее, текст
        // на 36 пт от него: точка и начало строки как у Keynote (по кадру окна).
        bullet_look: Some((0.71, -6.0, 36.0)),
        ..ThemeSpec::plain(
            "graphite",
            "Минималистичная темная",
            Color::rgb(0x4f, 0x5f, 0x78),
            Color::rgb(0xff, 0xff, 0xff),
            [
                Color::rgb(0x5e, 0xd3, 0xa5),
                Color::rgb(0x6c, 0x9c, 0xff),
                Color::rgb(0xff, 0xc8, 0x57),
                Color::rgb(0xff, 0x7a, 0x6b),
                Color::rgb(0xc3, 0x9b, 0xff),
                Color::rgb(0x9a, 0xa4, 0xb1),
            ],
        )
    })
}

/// «Градиент»: сверху почти чёрный, книзу серо-лиловый; светлый текст по центру.
fn ocean_theme() -> Theme {
    // Стопы по столбцу кадра Keynote 14.5: почти чёрный верх, сине-фиолетовая середина, серый низ.
    let stops = [(0.0, 0x030303), (0.25, 0x030306), (0.37, 0x090928), (0.5, 0x252543), (0.75, 0x4c4c65), (1.0, 0x737385)]
        .map(|(offset, rgb)| GradientStop { midpoint: None, offset, color: Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8) });
    build_theme(ThemeSpec {
        background_fill: Some(Fill::LinearGradient { angle: 90.0, stops: stops.to_vec() }),
        // Как у «Градиента» Keynote: Helvetica Neue обычная, белый текст, заголовки 106 пт по центру.
        title_font: Some("Helvetica Neue"),
        body_font: Some("Helvetica Neue"),
        title_bold: false,
        subtitle_bold: false,
        title_size: 106.0,
        title_shift: -24.0,
        title_slide_lower: Some([(557.0, 80.0, 42.0), (933.85, 50.16, 36.0)]),
        slide_title_frames: Some([(40.0, 236.0), (250.0, 60.0)]),
        slide_text_sizes: Some([106.0, 42.0, 50.0]),
        bullets_frame: Some((286.0, 696.0)),
        centered_slides: true,
        photos: PhotoSet::LAKE,
        gradient_layouts: true,
        ..ThemeSpec::plain(
            "ocean",
            "Градиент",
            stops[3].color,
            Color::rgb(0xff, 0xff, 0xff),
            [
                Color::rgb(0x4f, 0xe3, 0xd0),
                Color::rgb(0xff, 0xd1, 0x66),
                Color::rgb(0xff, 0x8a, 0x80),
                Color::rgb(0x8e, 0xc5, 0xff),
                Color::rgb(0xb3, 0xf0, 0x7a),
                Color::rgb(0xff, 0xff, 0xff),
            ],
        )
    })
}

/// «Кремовая бумага»: кремовая страница, фото сверху, тонкий гротеск прописными над линией.
fn paper_theme() -> Theme {
    build_theme(ThemeSpec {
        title_font: Some("Helvetica Neue"),
        body_font: Some("Helvetica Neue"),
        title_bold: false,
        title_weight: Some(300),
        title_caps: true,
        title_size: 96.0,
        title_align: TextAlign::Left,
        title_shift: 340.0,
        subtitle_bold: false,
        decorations: Decorations::Custom(|_| decor::Deco {
            title: vec![
                decor::photo("Фото", Frame::new(100.0, 110.0, 1770.0, 630.0), "paper"),
                decor::rect("Линия", 100.0, 1025.0, 1770.0, 2.0, Color::rgb(0xc8, 0xc0, 0xa0)),
            ],
            content: Vec::new(),
        }),
        ..ThemeSpec::plain(
            "paper",
            "Кремовая бумага",
            Color::rgb(0xfb, 0xf2, 0xd5),
            Color::rgb(0x8c, 0x87, 0x73),
            [
                Color::rgb(0xc0, 0x5a, 0x37),
                Color::rgb(0x5b, 0x7f, 0x5a),
                Color::rgb(0xd9, 0xa4, 0x41),
                Color::rgb(0x46, 0x6a, 0x8f),
                Color::rgb(0x8c, 0x5a, 0x7a),
                Color::rgb(0x8a, 0x7d, 0x6b),
            ],
        )
    })
}

/// «Брифинг»: сине-зелёная, белый жирный гротеск прописными между двумя линиями.
fn accent_theme() -> Theme {
    // «Брифинг» Keynote 14.5: Helvetica Neue полужирная, заголовки прописными по центру, поля
    // текста 161 пт; фоны, линии и цвет текста по видам макетов — в `briefing`.
    let mut theme = build_theme(ThemeSpec {
        title_font: Some("Helvetica Neue"),
        body_font: Some("Helvetica Neue"),
        title_caps: true,
        title_size: 114.0,
        title_shift: -40.0,
        subtitle_above: true,
        title_photo_like_title: true,
        subtitle_color: Some(briefing::LIME),
        title_color: Some(Color::WHITE),
        margin: 161.0,
        slide_title_frames: Some([(96.0, 135.0), (231.0, 70.0)]),
        slide_text_sizes: Some([94.0, 36.0, 36.0]),
        bullets_frame: Some((325.0, 504.0)),
        // Будильники и ретро-телевизоры, как у Keynote.
        photos: PhotoSet::BRIEFING,
        ..ThemeSpec::plain(
            "accent",
            "Брифинг",
            briefing::TEAL,
            briefing::INK,
            [
                briefing::LIME,
                Color::rgb(0xff, 0x5a, 0x1f),
                Color::rgb(0x12, 0xb8, 0x86),
                Color::rgb(0xff, 0xb8, 0x00),
                Color::rgb(0x8b, 0x3d, 0xff),
                Color::rgb(0xff, 0xff, 0xff),
            ],
        )
    });
    briefing::dress(&mut theme.layouts);
    theme
}

fn char_style(size: f64, bold: bool, color: Color, font: Option<&str>) -> CharStyle {
    CharStyle { font_size: Some(size), bold: Some(bold), color: Some(color), font_family: font.map(str::to_string), ..Default::default() }
}


/// Стили символов темы (окно «Стили символов»), как у тем Keynote: «Ссылка», «Жирный», «Курсив»,
/// «Подчеркивание», «Красный, жирный».
fn default_char_styles() -> Vec<NamedCharStyle> {
    let named = |name: &str, style: CharStyle| NamedCharStyle { name: name.to_string(), style };
    vec![
        named("Ссылка", CharStyle { underline: Some(true), ..Default::default() }),
        named("Жирный", CharStyle { bold: Some(true), ..Default::default() }),
        named("Курсив", CharStyle { italic: Some(true), ..Default::default() }),
        named("Подчеркивание", CharStyle { underline: Some(true), ..Default::default() }),
        named("Красный, жирный", CharStyle { bold: Some(true), color: Some(Color::rgb(0xee, 0x22, 0x0c)), ..Default::default() }),
    ]
}

fn build_theme(p: ThemeSpec) -> Theme {
    let keynote_shape = new_shape::keynote_new_shape(p.id);
    let body_font = p.body_font.unwrap_or(FALLBACK_FONT_FAMILY);
    let text_styles = ThemeTextStyles {
        default: TextStyle {
            char_style: CharStyle {
                font_family: Some(body_font.to_string()),
                font_weight: p.body_weight,
                font_size: Some(36.0),
                bold: Some(false),
                italic: Some(false),
                underline: Some(false),
                strikethrough: Some(false),
                color: Some(p.text),
                letter_spacing: Some(0.0),
                ..Default::default()
            },
            paragraph_style: ParagraphStyle {
                align: Some(TextAlign::Left),
                line_spacing: Some(1.1),
                space_before: Some(0.0),
                space_after: Some(12.0),
                bullet: Some(Bullet::None),
                indent_per_level: Some(48.0),
                ..Default::default()
            },
        },
        title: TextStyle {
            char_style: CharStyle {
                italic: p.title_italic.then_some(true),
                capitalization: p.title_caps.then_some(Capitalization::AllCaps),
                font_weight: p.title_weight,
                ..char_style(96.0, p.title_bold, p.title_color.unwrap_or(p.text), p.title_font)
            },
            ..Default::default()
        },
        // «Подзаголовок» Keynote — полужирный, как подзаголовок в макетах.
        subtitle: TextStyle {
            char_style: CharStyle {
                italic: p.subtitle_italic.then_some(true),
                capitalization: p.subtitle_caps.then_some(Capitalization::AllCaps),
                font_weight: p.subtitle_weight,
                ..char_style(48.0, p.subtitle_bold, p.subtitle_color.unwrap_or(p.text), p.subtitle_font)
            },
            ..Default::default()
        },
        body: TextStyle {
            char_style: char_style(44.0, false, p.text, None),
            paragraph_style: ParagraphStyle { bullet: Some(Bullet::Char { char: "•".into() }), ..Default::default() },
        },
        caption: TextStyle { char_style: char_style(24.0, false, p.caption_color.unwrap_or(p.text), None), ..Default::default() },
        label: TextStyle { char_style: char_style(32.0, false, p.text, None), ..Default::default() },
        // Текстовый блок с кнопки «Текст», как «Основной текст» Keynote: кегль 48, строки 0,9,
        // 45 пт перед абзацем, без пунктов, по левому краю.
        text_box: TextStyle {
            char_style: CharStyle { font_weight: p.body_weight, ..char_style(48.0, false, p.text, Some(body_font)) },
            paragraph_style: ParagraphStyle {
                align: Some(TextAlign::Left),
                line_spacing: Some(0.9),
                space_before: Some(45.0),
                space_after: Some(0.0),
                bullet: Some(Bullet::None),
                text_indent: Some(mk_model::TEXT_BOX_TEXT_INDENT),
                ..Default::default()
            },
        },
        // «Надпись» текста фигуры, Keynote 14.5 (кадры 05.12): по центру, строки 1, без интервалов
        // и пунктов; шрифт и цвет — как у Keynote ([`new_shape`]), без замера — шрифт текста темы
        // и цвет, контрастный к первому акценту.
        shape: Some(TextStyle {
            char_style: {
                let color = keynote_shape.as_ref().map(|s| s.1).or(p.label_color).unwrap_or_else(|| styles::readable_on(p.accents[0]));
                match new_shape::keynote_label_font(p.id) {
                    Some((family, weight, size, caps)) => CharStyle {
                        font_weight: Some(weight),
                        capitalization: caps.then_some(Capitalization::AllCaps),
                        ..char_style(size, weight >= 600, color, Some(family))
                    },
                    None => CharStyle { font_weight: Some(p.label_weight.unwrap_or(500)), ..char_style(p.label_size.unwrap_or(32.0), p.label_bold, color, None) },
                }
            },
            paragraph_style: ParagraphStyle {
                align: Some(TextAlign::Center),
                line_spacing: Some(1.0),
                space_before: Some(0.0),
                space_after: Some(0.0),
                bullet: Some(Bullet::None),
                ..Default::default()
            },
        }),
    };

    let left = p.margin;
    let (mut title_decorations, mut content_decorations) = (Vec::new(), Vec::new());
    match p.decorations {
        Decorations::None => {}
        Decorations::Custom(make) => {
            let deco = make(&decor::DecoContext { left, accents: p.accents });
            (title_decorations, content_decorations) = (deco.title, deco.content);
        }
    }
    let layouts = layouts::keynote_layouts(&layouts::LayoutLook {
        title_font: p.title_font,
        body_font: p.body_font,
        title_bold: p.title_bold,
        title_align: p.title_align,
        title_tracking: p.title_tracking,
        placeholder_inset: p.placeholder_inset,
        placeholder_line: p.placeholder_line,
        title_size: p.title_size,
        title_weight: p.title_weight,
        subtitle_weight: p.subtitle_weight,
        body_weight: p.body_weight,
        title_shift: p.title_shift,
        subtitle_above: p.subtitle_above,
        title_photo_like_title: p.title_photo_like_title,
        slide_title_frames: p.slide_title_frames,
        slide_text_sizes: p.slide_text_sizes,
        title_slide_lower: p.title_slide_lower,
        bullet_look: p.bullet_look,
        bullets_frame: p.bullets_frame,
        centered_slides: p.centered_slides,
        photos: p.photos,
        gradient_layouts: p.gradient_layouts,
        subtitle_font: p.subtitle_font,
        subtitle_bold: p.subtitle_bold,
        cover_text: p.cover_text,
        left,
        title_decorations,
        content_decorations,
    });

    let paragraph_styles = mk_model::paragraph_styles_from_roles(&text_styles);
    let swatches = styles::Swatches { background: p.background, text: p.text, accents: p.accents.to_vec() };
    Theme {
        id: ThemeId(p.id.to_string()),
        name: p.name.to_string(),
        palette: ThemePalette { background: p.background, text: p.text, accents: p.accents.to_vec(), named: vec![], chart_colors: p.chart_colors.map(|c| c.to_vec()).unwrap_or_default() },
        background: p.background_fill.unwrap_or(Fill::solid(p.background)),
        text_styles,
        layouts,
        char_styles: default_char_styles(),
        shape_styles: styles::shape_styles(&swatches),
        text_box_styles: styles::text_box_styles(&swatches),
        table_styles: styles::table_styles(&swatches),
        image_styles: Vec::new(),
        line_styles: Vec::new(),
        own_shape_styles: Vec::new(),
        own_text_box_styles: Vec::new(),
        keynote_image_styles: None,
        theme_image_styles: Vec::new(),
        theme_line_styles: Vec::new(),
        keynote_line_styles: None,
        style_grids_edited: false,
        custom: false,
        list_styles: mk_model::builtin_list_styles(),
        paragraph_styles,
        role_style_names: Vec::new(),
        style_shortcuts: Vec::new(),
        new_shape_fill: keynote_shape.map(|s| s.0),
        new_shape_shadow: new_shape::keynote_new_shape_shadow(p.id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_holds_every_builtin_theme_once_in_keynote_section_order() {
        let catalog = theme_catalog();
        let names: Vec<_> = catalog.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, ["Обычные", "Динамические", "Минимализм", "Яркие", "Редакционная статья", "Портфолио", "Ремесло", "Текстурные"]);
        let mut listed: Vec<_> = catalog.iter().flat_map(|(_, ids)| ids.iter().copied()).collect();
        let mut builtin: Vec<_> = builtin_themes().into_iter().map(|t| t.id.0).collect();
        listed.sort();
        builtin.sort();
        assert_eq!(listed, builtin.iter().map(String::as_str).collect::<Vec<_>>(), "каждая тема ровно в одном разделе");
    }

    #[test]
    fn catalog_sections_hold_as_many_themes_as_keynote_and_old_ids_stay() {
        let counts: Vec<_> = theme_catalog().iter().map(|(_, ids)| ids.len()).collect();
        assert_eq!(counts, [5, 6, 10, 6, 5, 6, 6, 9], "плиток в разделах, как у Keynote 14.5");
        // На прежние id ссылаются сохранённые документы.
        for id in ["white", "black", "graphite", "ocean", "paper", "accent"] {
            assert!(theme_by_id(id).is_some(), "нет темы {id}");
        }
        let order: Vec<_> = builtin_themes().into_iter().map(|t| t.id.0).collect();
        let listed: Vec<_> = theme_catalog().into_iter().flat_map(|(_, ids)| ids).collect();
        assert_eq!(order, listed, "темы идут в порядке окна «Выбрать тему»");
    }

    #[test]
    fn theme_textures_are_small_and_come_with_sample_photos() {
        let total: usize = ThemeTexture::ALL.iter().map(|t| t.bytes().len()).sum();
        assert!(total <= 4_000_000, "все текстуры вместе {total} байт");
        let lib = builtin_media::all_builtin_media();
        for t in ThemeTexture::ALL {
            let e = lib.get(&t.media_id()).expect("текстура в медиатеке");
            assert_eq!((e.info.mime.as_str(), e.info.pixel_size), (t.mime(), Some(t.pixel_size())));
        }
        // Каждая картинка фона и украшений темы есть в медиатеке, и каждая текстура кому-то нужна.
        let textures: std::collections::HashSet<_> = ThemeTexture::ALL.iter().map(|t| t.media_id()).collect();
        let mut used = std::collections::HashSet::new();
        for t in builtin_themes() {
            let decorations = t.layouts.iter().flat_map(|l| &l.objects).filter_map(|o| match &o.content {
                ObjectContent::Shape(s) => Some(&s.fill),
                _ => None,
            });
            for fill in std::iter::once(&t.background).chain(decorations) {
                if let Fill::Image { media, .. } = fill {
                    assert!(lib.contains(media), "{}", t.name);
                    if textures.contains(media) {
                        used.insert(media.clone());
                    }
                }
            }
        }
        assert_eq!(used.len(), ThemeTexture::ALL.len());
    }

    #[test]
    fn theme_photos_are_small_used_by_themes_and_come_with_sample_photos() {
        let photos: Vec<_> = textures::theme_photos().collect();
        let total: usize = ThemeTexture::ALL.iter().map(|t| t.bytes().len()).sum::<usize>() + photos.iter().map(|(_, b)| b.len()).sum::<usize>();
        assert!(total <= 4_000_000, "текстуры и фото тем вместе {total} байт");
        let lib = builtin_media::all_builtin_media();
        let mut used = std::collections::HashSet::new();
        for t in builtin_themes() {
            for l in &t.layouts {
                for o in &l.objects {
                    if let ObjectContent::Shape(s) = &o.content {
                        if let Fill::Image { media, .. } = &s.fill {
                            assert!(lib.contains(media), "{}: картинка украшения в медиатеке", t.name);
                            used.insert(media.clone());
                        }
                    }
                }
            }
        }
        for (name, bytes) in photos {
            assert!(bytes.len() < 150_000, "фото {name} сжато");
            let e = lib.get(&textures::theme_photo_id(name)).expect("фото темы в медиатеке");
            assert_eq!((e.info.mime.as_str(), e.info.pixel_size), ("image/jpeg", Some(textures::THEME_PHOTO_SIZE)));
            let retired = textures::RETIRED_THEME_PHOTOS.contains(&name);
            assert!(used.contains(&textures::theme_photo_id(name)) != retired, "фото {name}: нужно теме или только прежним документам");
        }
    }

    #[test]
    fn new_document_carries_only_pictures_of_its_own_theme() {
        let all = builtin_media::all_builtin_media();
        for t in builtin_themes() {
            let mut doc = Document { presentation: new_presentation(t.clone()), media: MediaLibrary::default() };
            add_builtin_media_for(&mut doc);
            let referenced = doc.referenced_media();
            let held: Vec<_> = doc.media.iter().map(|e| e.info.id.clone()).collect();
            assert!(held.iter().all(|id| referenced.contains(id)), "{}: в документе картинки чужих тем", t.name);
            assert!(referenced.iter().filter(|id| all.contains(id)).all(|id| doc.media.contains(id)), "{}: нет своей картинки", t.name);
            let mut ids: Vec<_> = theme_media(&t).into_iter().map(|e| e.info.id).collect();
            ids.sort();
            assert_eq!(ids, held, "{}: картинки темы для смены темы — те же", t.name);
        }
        // Простая белая: только образцы фото своих макетов, без фактур и фото украшений.
        let mut white = Document { presentation: new_presentation(default_theme()), media: MediaLibrary::default() };
        add_builtin_media_for(&mut white);
        assert_eq!(white.media.iter().count(), 4, "четыре фото еды");
    }

    #[test]
    fn theme_by_id_and_builtin_themes_build_themes_once() {
        let a = cached_themes().as_ptr();
        let _ = theme_by_id("white");
        let _ = builtin_themes();
        assert_eq!(cached_themes().as_ptr(), a, "темы строятся один раз");
        assert_eq!(theme_by_id("ocean").map(|t| t.name), Some("Градиент".to_string()));
    }

    #[test]
    fn text_box_style_is_keynote_body_text_of_the_theme() {
        // «Основной текст» Keynote у блока с кнопки «Текст»: шрифт темы 48 пт, строки 0,9,
        // 45 пт перед абзацем, 0 после, по левому краю, без пунктов.
        let t = theme_by_id("white").unwrap();
        let tb = &t.text_styles.text_box;
        assert_eq!(tb.char_style.font_family.as_deref(), Some("Helvetica Neue"));
        assert_eq!(tb.char_style.font_size, Some(48.0));
        assert_eq!(tb.char_style.bold, Some(false));
        let p = &tb.paragraph_style;
        assert_eq!((p.align, p.line_spacing, p.space_before, p.space_after), (Some(TextAlign::Left), Some(0.9), Some(45.0), Some(0.0)));
        assert_eq!(p.bullet, Some(Bullet::None));
        for t in builtin_themes() {
            assert_eq!(t.text_styles.for_role(TextRole::TextBox).char_style.font_size, Some(48.0), "{}", t.name);
        }
    }

    #[test]
    fn every_theme_has_two_pages_of_shape_and_text_box_styles() {
        for t in builtin_themes() {
            assert_eq!(t.shape_styles.len(), 12, "{}", t.name);
            assert_eq!(t.text_box_styles.len(), 12, "{}", t.name);
            assert_eq!(t.table_styles.len(), 12, "{}", t.name);
        }
    }

    #[test]
    fn all_builtin_themes_share_layout_ids() {
        let themes = builtin_themes();
        let ids = |t: &Theme| t.layouts.iter().map(|l| l.id.clone()).collect::<Vec<_>>();
        let common = ids(&themes[0]);
        let gradient_own = [layout_ids::PHOTO_HORIZONTAL, layout_ids::TITLE_CENTER, layout_ids::PHOTO_VERTICAL, layout_ids::TITLE_TOP];
        for t in &themes {
            // Общие id в общем порядке у всех; сверх них — только свои макеты «Градиента», как у Keynote.
            let shared: Vec<_> = ids(t).into_iter().filter(|id| common.contains(id)).collect();
            assert_eq!(shared, common, "тема {}", t.name);
            let own: Vec<_> = ids(t).into_iter().filter(|id| !common.contains(id)).collect();
            let expected: Vec<LayoutId> = if t.id.0 == "ocean" { gradient_own.iter().map(|&id| LayoutId::from(id)).collect() } else { vec![] };
            assert_eq!(own, expected, "тема {}", t.name);
        }
    }

    #[test]
    fn new_presentation_has_title_slide_with_fresh_placeholder_ids() {
        let p = new_presentation(default_theme());
        assert_eq!(p.slides.len(), 1);
        let s = &p.slides[0];
        assert_eq!(s.layout.as_str(), layout_ids::TITLE);
        assert_eq!(s.objects.len(), 3, "заголовок, подзаголовок и «Автор и дата», как в Keynote");
        assert!(s.objects.iter().all(|o| o.id.as_str().starts_with("o_")));
        assert_eq!(s.objects[0].placeholder, Some(PlaceholderKind::Title));
    }

    #[test]
    fn there_are_several_builtin_themes_with_unique_ids_and_names() {
        let themes = builtin_themes();
        assert!(themes.len() >= 6, "встроенных тем {}", themes.len());
        let mut ids: Vec<_> = themes.iter().map(|t| t.id.as_str().to_string()).collect();
        let mut names: Vec<_> = themes.iter().map(|t| t.name.clone()).collect();
        ids.sort();
        ids.dedup();
        names.sort();
        names.dedup();
        assert_eq!(ids.len(), themes.len());
        assert_eq!(names.len(), themes.len());
        for t in &themes {
            assert_eq!(theme_by_id(t.id.as_str()).as_ref(), Some(t));
        }
    }

    #[test]
    fn default_theme_has_text_layouts_of_keynote_basic_white_in_its_order() {
        let t = default_theme();
        let names: Vec<_> = t.layouts.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Заголовок",
                "Заголовок и\u{a0}фото",
                "Заголовок и\u{a0}фото (вариант)",
                "Заголовок и пункты",
                "Пункты",
                "Заголовок, пункты и фото",
                "Заголовок, пункты, видео\u{a0}— мелко",
                "Заголовок, пункты, видео\u{a0}— крупно",
                "Раздел",
                "Только заголовок",
                "Повестка дня",
                "Информационное сообщение",
                "Важный факт",
                "Цитата",
                "Фото (3\u{a0}шт.)",
                "Фото",
                "Пустой"
            ]
        );
        let tb = t.layout(&LayoutId::from(layout_ids::TITLE_BODY)).unwrap();
        let frame = |k| {
            let f = tb.placeholders().find(|o| o.placeholder == Some(k)).unwrap().frame;
            (f.x, f.y, f.width, f.height)
        };
        assert_eq!(frame(PlaceholderKind::Title), (95.0, 85.0, 1730.0, 113.0));
        assert_eq!(frame(PlaceholderKind::Subtitle), (95.0, 186.85, 1730.0, 73.6));
        assert_eq!(frame(PlaceholderKind::Body), (95.0, 334.53, 1730.0, 650.08));
        let body = tb.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Body)).unwrap().text_content().unwrap();
        assert_eq!((body.char_style.font_size, body.paragraph_style.line_spacing, body.paragraph_style.space_before), (Some(48.0), Some(0.9), Some(45.0)));
        assert_eq!(t.palette.text, Color::rgb(0, 0, 0), "текст «Базовой белой» чёрный");
    }

    #[test]
    fn media_placeholders_show_own_sample_photos_like_keynote() {
        // Как у Keynote: в пустом заполнителе-картинке — образец фото темы (свои снимки,
        // сюжеты и кадр как у Keynote); заполнитель остаётся заполнителем.
        let id = |p: SamplePhoto| MediaId::for_bytes(p.bytes());
        let photos = |t: &Theme, layout: &str| -> Vec<MediaId> {
            let l = t.layout(&LayoutId::from(layout)).unwrap();
            l.placeholders()
                .filter(|o| o.placeholder == Some(PlaceholderKind::Media))
                .map(|o| {
                    assert!(o.is_empty_media_placeholder(), "{layout}: заполнитель остаётся пустым");
                    match &o.content {
                        ObjectContent::Shape(ShapeObject { fill: Fill::Image { media, fit: ImageFit::Cover, .. }, .. }) => media.clone(),
                        other => panic!("{layout}: ждали фигуру с фото, а там {other:?}"),
                    }
                })
                .collect()
        };
        // Свои сюжеты, как у Keynote: тёмные пейзажи у черной, озеро у «Градиента», будильники
        // и телевизоры у «Брифинга»; у остальных еда, как у «Простой белой».
        for t in builtin_themes() {
            let set = match t.id.0.as_str() {
                "black" => PhotoSet::DARK_LANDSCAPES,
                "ocean" => PhotoSet::LAKE,
                "accent" => PhotoSet::BRIEFING,
                _ => PhotoSet::FOOD,
            };
            assert_eq!(photos(&t, layout_ids::TITLE_PHOTO), [id(set.title)], "{}", t.name);
            assert_eq!(photos(&t, layout_ids::TITLE_PHOTO_ALT), [id(set.alt)], "{}", t.name);
            assert_eq!(photos(&t, layout_ids::TITLE_BULLETS_PHOTO), [id(set.half)], "{}", t.name);
            assert_eq!(photos(&t, layout_ids::PHOTO_3UP), [id(set.full), id(set.alt), id(set.half)], "{}", t.name);
            assert_eq!(photos(&t, layout_ids::PHOTO), [id(set.full)], "{}", t.name);
        }
        let lib = builtin_media::all_builtin_media();
        for p in SamplePhoto::ALL {
            let e = lib.get(&id(p)).expect("образец в медиатеке");
            assert_eq!((e.info.mime.as_str(), e.info.pixel_size), ("image/jpeg", Some(p.pixel_size())));
            assert!(p.bytes().len() < 400_000, "фото сжато");
        }
    }

    #[test]
    fn photo_and_video_layouts_have_media_placeholders_of_keynote_basic_white() {
        let t = default_theme();
        let media = |id: &str| -> Vec<(f64, f64, f64, f64)> {
            let l = t.layout(&LayoutId::from(id)).unwrap_or_else(|| panic!("нет макета {id}"));
            l.placeholders().filter(|o| o.placeholder == Some(PlaceholderKind::Media)).map(|o| (o.frame.x, o.frame.y, o.frame.width, o.frame.height)).collect()
        };
        assert_eq!(media(layout_ids::PHOTO), [(0.0, 0.0, 1920.0, 1080.0)]);
        assert_eq!(media(layout_ids::TITLE_PHOTO), [(0.0, 0.0, 1920.0, 1080.0)]);
        assert_eq!(media(layout_ids::TITLE_PHOTO_ALT), [(960.0, 100.0, 860.0, 880.0)]);
        assert_eq!(media(layout_ids::TITLE_BULLETS_PHOTO), [(960.0, 99.51, 859.6, 880.96)]);
        // В макетах «видео» — заполнитель камеры (живое видео), как в Keynote: тёмная карточка.
        let camera = |id: &str| -> Vec<(f64, f64, f64, f64)> {
            let l = t.layout(&LayoutId::from(id)).unwrap();
            assert!(l.placeholders().all(|o| o.placeholder != Some(PlaceholderKind::Media)), "{id}: картинке здесь не место");
            l.placeholders().filter(|o| o.placeholder == Some(PlaceholderKind::LiveVideo)).map(|o| (o.frame.x, o.frame.y, o.frame.width, o.frame.height)).collect()
        };
        assert_eq!(camera(layout_ids::TITLE_BULLETS_VIDEO_SMALL), [(1320.84, 480.65, 500.0, 500.0)]);
        assert_eq!(camera(layout_ids::TITLE_BULLETS_VIDEO_LARGE), [(960.0, 100.0, 860.0, 881.0)]);
        // Заполнители текста уменьшают текст под рамку, номер слайда — нет.
        for l in &default_theme().layouts {
            for o in l.placeholders() {
                if let ObjectContent::Text(t) = &o.content {
                    let want = if o.placeholder == Some(PlaceholderKind::SlideNumber) { AutoFit::None } else { AutoFit::ShrinkText };
                    assert_eq!(t.text.autofit, want, "{} {:?}", l.name, o.placeholder);
                }
            }
        }
        assert_eq!(media(layout_ids::PHOTO_3UP), [(1241.0, 100.0, 584.52, 426.0), (1241.0, 558.95, 584.53, 426.4), (95.37, 100.0, 1115.63, 885.33)]);
        // Заполнитель-картинка пуст: это фигура, а не картинка, и он ниже текста.
        let tp = t.layout(&LayoutId::from(layout_ids::TITLE_PHOTO)).unwrap();
        let ph = tp.placeholders().next().unwrap();
        assert_eq!(ph.placeholder, Some(PlaceholderKind::Media));
        assert!(ph.is_empty_media_placeholder());
        let title = tp.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap();
        assert_eq!((title.frame.x, title.frame.y, title.frame.width, title.frame.height), (95.0, 561.0, 1730.0, 366.0));
        // Текст половинных макетов — в левой половине.
        let tbp = t.layout(&LayoutId::from(layout_ids::TITLE_BULLETS_PHOTO)).unwrap();
        let body = tbp.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Body)).unwrap();
        assert_eq!((body.frame.x, body.frame.width), (95.0, 770.0));
        let alt = t.layout(&LayoutId::from(layout_ids::TITLE_PHOTO_ALT)).unwrap();
        let sub = alt.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Subtitle)).unwrap();
        assert_eq!((sub.frame.y, sub.frame.height), (555.95, 424.05));
        assert_eq!(sub.text_content().unwrap().body.text(), prompts::SLIDE_SUBTITLE);
        // Заголовок «Заголовок и фото (вариант)» — кегль стиля «Title Small» и его трекинг −0,02.
        let alt_title = alt.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap();
        let cs = &alt_title.text_content().unwrap().char_style;
        assert_eq!(cs.font_size, Some(85.0));
        assert!((cs.letter_spacing.unwrap() + 1.7).abs() < 1e-9);
        // Трекинг только у заголовков: подзаголовок без него.
        assert_eq!(sub.text_content().unwrap().char_style.letter_spacing, None);
        // Поля рамки 4 пт и одинарный интервал, где у стиля темы его нет: «Автор и дата» 36 пт влезает в рамку 50 пт.
        let sc = sub.text_content().unwrap();
        assert_eq!((sc.insets.top, sc.insets.left, sc.paragraph_style.line_spacing), (4.0, 4.0, Some(1.0)));
        // Это числа «Простой белой» (и «Простой черной», как у Keynote), а не общие: у остальных тем свои поля, интервал и трекинг.
        for other in builtin_themes().into_iter().filter(|o| o.id != t.id && o.id.0 != "black") {
            let alt = other.layout(&LayoutId::from(layout_ids::TITLE_PHOTO_ALT)).unwrap();
            for c in alt.placeholders().filter(|o| o.placeholder != Some(PlaceholderKind::SlideNumber)).filter_map(|o| o.text_content()) {
                assert_eq!((c.insets, c.char_style.letter_spacing), (Insets::default(), None), "{}", other.name);
                assert_ne!(c.paragraph_style.line_spacing, Some(1.0), "{}", other.name);
            }
        }
    }

    #[test]
    fn default_title_slide_matches_keynote_basic_white() {
        let t = default_theme();
        let l = t.layout(&LayoutId::from(layout_ids::TITLE)).unwrap();
        assert_eq!(l.name, "Заголовок");
        let ph = |k| l.placeholders().find(|o| o.placeholder == Some(k)).unwrap_or_else(|| panic!("нет {k:?}"));
        let title = ph(PlaceholderKind::Title);
        assert_eq!((title.frame.x, title.frame.y, title.frame.width, title.frame.height), (95.0, 202.76, 1730.0, 366.0));
        let tc = title.text_content().unwrap();
        assert_eq!(tc.body.text(), prompts::PRESENTATION_TITLE);
        assert_eq!(tc.paragraph_style.align, Some(TextAlign::Left));
        assert_eq!((tc.char_style.font_size, tc.char_style.bold), (Some(116.0), Some(true)));
        assert_eq!(tc.char_style.font_family.as_deref(), Some("Helvetica Neue"));
        let sub = ph(PlaceholderKind::Subtitle).text_content().unwrap();
        assert_eq!((sub.body.text().as_str(), sub.char_style.bold, sub.paragraph_style.align), (prompts::PRESENTATION_SUBTITLE, Some(true), Some(TextAlign::Left)));
        assert_eq!(ph(PlaceholderKind::Body).text_content().unwrap().body.text(), prompts::AUTHOR_AND_DATE);
    }

    #[test]
    fn default_theme_matches_keynote_font_and_prompts() {
        let t = default_theme();
        assert_eq!(t.text_styles.default.char_style.font_family.as_deref(), Some("Helvetica Neue"));
        assert_eq!(t.text_styles.title.char_style.font_family.as_deref(), Some("Helvetica Neue"));
        let tb = t.layout(&LayoutId::from(layout_ids::TITLE_BODY)).unwrap();
        let prompt = |k| tb.placeholders().find(|o| o.placeholder == Some(k)).map(|o| o.text_content().unwrap().body.text());
        assert_eq!(prompt(PlaceholderKind::Title).as_deref(), Some(TITLE_PROMPT));
        assert_eq!(prompt(PlaceholderKind::Subtitle).as_deref(), Some(SUBTITLE_PROMPT));
        assert_eq!(prompt(PlaceholderKind::Body).as_deref(), Some(BODY_PROMPT));
    }

    /// Сверка колоды с Keynote 14.5 (05.12): «Информационное сообщение» и «Цитата» набраны
    /// стилем заголовка со сжатием −0,02, как сам заголовок; «Повестка дня» — без маркеров.
    #[test]
    fn statement_and_quote_are_tracked_like_titles_and_agenda_has_no_bullets() {
        let t = default_theme();
        let body = |id: &str| {
            let l = t.layout(&LayoutId::from(id)).unwrap();
            l.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Body)).unwrap().text_content().unwrap().clone()
        };
        for (id, size) in [(layout_ids::STATEMENT, 116.0), (layout_ids::QUOTE, 85.0)] {
            assert_eq!(body(id).char_style.letter_spacing, Some(-0.02 * size), "{id}");
        }
        assert_eq!(body(layout_ids::TITLE_BODY).char_style.letter_spacing, None, "пункты не сжаты");
        assert_eq!(body(layout_ids::AGENDA).paragraph_style.bullet, Some(mk_model::Bullet::None), "темы повестки без маркеров");
    }

    #[test]
    fn title_photo_text_sits_where_the_title_slide_has_it_in_minimal_dark_like_keynote() {
        // Keynote 14.5, «Минималистичная темная»: у «Заголовка и фото» рамки текста титула,
        // заголовок посередине; у «Простой белой» заголовок внизу.
        let frames = |t: &Theme, id: &str| -> Vec<_> {
            let l = t.layout(&LayoutId::from(id)).unwrap();
            l.placeholders().filter(|o| matches!(o.placeholder, Some(PlaceholderKind::Title | PlaceholderKind::Subtitle | PlaceholderKind::Body))).map(|o| (o.placeholder, o.frame.y, o.frame.height)).collect()
        };
        let dark = theme_by_id("graphite").unwrap();
        assert_eq!(frames(&dark, layout_ids::TITLE_PHOTO), frames(&dark, layout_ids::TITLE));
        let white = default_theme();
        assert_ne!(frames(&white, layout_ids::TITLE_PHOTO), frames(&white, layout_ids::TITLE));
    }

    #[test]
    fn minimal_dark_slide_title_boxes_and_white_text_match_keynote() {
        // Keynote 14.5, «Минималистичная темная», «Заголовок и пункты»: рамки окна Keynote
        // в точках слайда, весь текст белый.
        let t = theme_by_id("graphite").unwrap();
        let tb = t.layout(&LayoutId::from(layout_ids::TITLE_BODY)).unwrap();
        let frame = |k| {
            let f = tb.placeholders().find(|o| o.placeholder == Some(k)).unwrap().frame;
            (f.y, f.height)
        };
        assert_eq!(frame(PlaceholderKind::Title), (49.0, 137.0));
        assert_eq!(frame(PlaceholderKind::Subtitle), (182.0, 93.0));
        assert_eq!(t.palette.text, Color::rgb(0xff, 0xff, 0xff));
        let white = default_theme();
        let wtb = white.layout(&LayoutId::from(layout_ids::TITLE_BODY)).unwrap();
        assert_eq!(wtb.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap().frame.y, 85.0, "«Простая белая» не меняется");
    }

    #[test]
    fn minimal_dark_uses_thin_system_grotesque_close_to_keynote_fonts() {
        // У Keynote Produkt Сверхлегкий в заголовках и Graphik Light в тексте — шрифты
        // приложения Apple; ближе всех по ширине строки из системных Helvetica Neue Thin и Light.
        let t = theme_by_id("graphite").unwrap();
        let tb = t.layout(&LayoutId::from(layout_ids::TITLE_BODY)).unwrap();
        let look = |k| {
            let c = tb.placeholders().find(|o| o.placeholder == Some(k)).unwrap().text_content().unwrap().char_style.clone();
            (c.font_family, c.font_weight, c.bold)
        };
        let hn = Some("Helvetica Neue".to_string());
        assert_eq!(look(PlaceholderKind::Title), (hn.clone(), Some(200), Some(false)));
        let size = |k| tb.placeholders().find(|o| o.placeholder == Some(k)).unwrap().text_content().unwrap().char_style.font_size;
        assert_eq!([size(PlaceholderKind::Title), size(PlaceholderKind::Subtitle), size(PlaceholderKind::Body)], [Some(100.0), Some(58.0), Some(40.0)]);
        assert_eq!(look(PlaceholderKind::Subtitle), (hn.clone(), Some(200), Some(false)));
        assert_eq!(look(PlaceholderKind::Body), (hn.clone(), Some(300), Some(false)));
        let st = &t.text_styles;
        assert_eq!((st.title.char_style.font_weight, st.subtitle.char_style.font_weight), (Some(200), Some(200)));
        assert_eq!((st.default.char_style.font_family.clone(), st.default.char_style.font_weight), (hn, Some(300)));
        let white = default_theme();
        let wb = white.layout(&LayoutId::from(layout_ids::TITLE_BODY)).unwrap();
        let body = wb.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Body)).unwrap().text_content().unwrap();
        assert_eq!(body.char_style.font_weight, None, "«Простая белая» не меняется");
        // Титул по рамкам окна Keynote: подзаголовок с 579, «Автор и дата» с 966,5 шрифтом заголовка.
        let title = t.layout(&LayoutId::from(layout_ids::TITLE)).unwrap();
        let ph = |k| title.placeholders().find(|o| o.placeholder == Some(k)).unwrap();
        let tsize = |k| ph(k).text_content().unwrap().char_style.font_size;
        assert_eq!([tsize(PlaceholderKind::Title), tsize(PlaceholderKind::Subtitle), tsize(PlaceholderKind::Body)], [Some(124.0), Some(58.0), Some(39.0)]);
        assert_eq!((ph(PlaceholderKind::Subtitle).frame.y, ph(PlaceholderKind::Body).frame.y), (579.0, 966.5));
        let tf = ph(PlaceholderKind::Title).frame;
        assert!((tf.y + tf.height - 576.76).abs() < 1e-9, "базовая линия заголовка титула на 8 пт ниже, как у Keynote");
        // Точка пункта как у Keynote: меньше, текст ближе; у «Простой белой» без изменений.
        let point = |t: &Theme| {
            let ps = &t.layout(&LayoutId::from(layout_ids::TITLE_BODY)).unwrap().placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Body)).unwrap().text_content().unwrap().paragraph_style;
            (ps.bullet_size, ps.bullet_indent, ps.text_indent)
        };
        assert_eq!(point(&t), (Some(0.71), Some(-6.0), Some(36.0)));
        assert_eq!(point(&white), (None, None, None));
        let author = ph(PlaceholderKind::Body).text_content().unwrap().char_style.clone();
        assert_eq!((author.font_family.as_deref(), author.bold), (Some("Helvetica Neue"), Some(false)));
    }

    #[test]
    fn caption_is_gray_in_white_theme_like_keynote() {
        let caption = |t: &Theme| t.paragraph_style(paragraph_style_names::CAPTION).unwrap().style.char_style.color;
        assert_eq!(caption(&default_theme()), Some(Color::rgb(0x5e, 0x5e, 0x5e)), "«Подпись» белой темы — серая, как у Keynote");
        let black = theme_by_id("black").unwrap();
        assert_eq!(caption(&black), black.text_styles.default.char_style.color, "у чёрной темы — цвет текста, как у Keynote");
    }

    #[test]
    fn gradient_centers_slide_titles_and_bullets_like_keynote() {
        // Замер «Градиента» Keynote 14.5: Helvetica Neue обычная, белый текст, заголовок слайда
        // 106 пт по центру рамки 40–276, пункты 50 пт по середине рамки 286–982, цитата по центру.
        let t = theme_by_id("ocean").unwrap();
        assert_eq!(t.palette.text, Color::rgb(255, 255, 255));
        let ph = |layout: &str, k: PlaceholderKind| {
            let l = t.layout(&LayoutId::from(layout)).unwrap();
            let o = l.placeholders().find(|o| o.placeholder == Some(k)).unwrap().clone();
            let c = o.text_content().unwrap().clone();
            (o.frame, c)
        };
        for layout in [layout_ids::TITLE_BODY, layout_ids::TITLE_ONLY] {
            let (f, c) = ph(layout, PlaceholderKind::Title);
            assert_eq!((f.y, f.height), (40.0, 236.0), "{layout}");
            assert_eq!(c.paragraph_style.align, Some(TextAlign::Center), "{layout}");
            assert_eq!(c.vertical_align, VerticalAlign::Middle, "{layout}");
            assert_eq!(c.char_style.font_size, Some(106.0));
            assert_eq!(c.char_style.font_family.as_deref(), Some("Helvetica Neue"));
            assert_eq!(c.char_style.bold, Some(false));
        }
        let (f, c) = ph(layout_ids::TITLE_BODY, PlaceholderKind::Body);
        assert_eq!((f.y, f.height), (286.0, 696.0));
        assert_eq!(c.vertical_align, VerticalAlign::Middle);
        assert_eq!(c.char_style.font_size, Some(50.0));
        let (_, quote) = ph(layout_ids::QUOTE, PlaceholderKind::Body);
        assert_eq!(quote.paragraph_style.align, Some(TextAlign::Center));
        let (_, author) = ph(layout_ids::QUOTE, PlaceholderKind::Subtitle);
        assert_eq!(author.paragraph_style.align, Some(TextAlign::Center));
        // Свои макеты Keynote после «Заголовка и фото (вариант)»: фото в рамке, заголовок по центру.
        let names: Vec<_> = t.layouts.iter().map(|l| l.id.as_str()).skip(3).take(4).collect();
        assert_eq!(names, [layout_ids::PHOTO_HORIZONTAL, layout_ids::TITLE_CENTER, layout_ids::PHOTO_VERTICAL, layout_ids::TITLE_TOP]);
        let (f, c) = ph(layout_ids::PHOTO_HORIZONTAL, PlaceholderKind::Title);
        assert_eq!((f.y, c.paragraph_style.align), (760.0, Some(TextAlign::Center)));
        let l = t.layout(&LayoutId::from(layout_ids::PHOTO_HORIZONTAL)).unwrap();
        let f = l.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Media)).unwrap().frame;
        assert_eq!((f.x, f.y, f.width, f.height), (228.0, 68.0, 1464.0, 656.0));
        // «Заголовок, пункты и фото»: заголовок на всю ширину, ниже пункты слева и фото справа.
        let l = t.layout(&LayoutId::from(layout_ids::TITLE_BULLETS_PHOTO)).unwrap();
        let (title, _) = ph(layout_ids::TITLE_BULLETS_PHOTO, PlaceholderKind::Title);
        assert_eq!((title.y, title.width), (40.0, 1920.0 - 2.0 * title.x));
        let (body, _) = ph(layout_ids::TITLE_BULLETS_PHOTO, PlaceholderKind::Body);
        assert_eq!((body.y, body.x, body.x + body.width), (286.0, title.x + 44.0, 930.0), "пункты на 44 пт правее поля, как у Keynote");
        // Подзаголовок у слайдов с пунктами скрыт, как у Keynote; у половинных — левее фото.
        for id in [layout_ids::TITLE_BODY, layout_ids::TITLE_BULLETS_PHOTO, layout_ids::TITLE_BULLETS_VIDEO_SMALL, layout_ids::TITLE_BULLETS_VIDEO_LARGE] {
            let l = t.layout(&LayoutId::from(id)).unwrap();
            assert!(l.placeholders().all(|o| o.placeholder != Some(PlaceholderKind::Subtitle)), "{id}: подзаголовок скрыт");
            let sub = l.hidden_placeholders.iter().find(|o| o.placeholder == Some(PlaceholderKind::Subtitle)).expect("скрытый подзаголовок").frame;
            if let Some(m) = l.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Media)) {
                assert!(sub.x + sub.width <= m.frame.x, "{id}: подзаголовок {sub:?} левее фото {:?}", m.frame);
            }
        }
        let (full, _) = ph(layout_ids::TITLE_BODY, PlaceholderKind::Body);
        assert_eq!((full.x, full.width), (title.x + 44.0, 1920.0 - 2.0 * (title.x + 44.0)));
        let f = l.placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Media)).unwrap().frame;
        assert_eq!((f.x, f.y, f.width, f.height), (994.0, 286.0, 790.0, 696.0));
        let Fill::LinearGradient { stops, .. } = &t.background else { panic!("градиент") };
        assert_eq!((stops[0].color, stops.last().unwrap().color), (Color::rgb(3, 3, 3), Color::rgb(0x73, 0x73, 0x85)));
    }

    #[test]
    fn academic_cover_is_flat_navy_without_photo_like_keynote() {
        // Замер «Академической» Keynote 14.5 (кадр 05.12): титул — ровный #000031 без фото,
        // салатовая линия над подзаголовком. Фото у Keynote только на макетах с фото.
        let t = theme_by_id("academic").unwrap();
        let title = t.layout(&LayoutId::from(layout_ids::TITLE)).unwrap();
        assert_eq!(title.background, Some(Fill::solid(Color::rgb(0, 0, 0x31))));
        let names: Vec<_> = title.decorations().map(|o| o.name.clone()).collect();
        assert!(!names.iter().any(|n| n.as_deref() == Some("Фото")), "{names:?}");
        assert!(names.iter().any(|n| n.as_deref() == Some("Линия")), "{names:?}");
        assert_eq!(t.layout(&LayoutId::from(layout_ids::TITLE_BODY)).unwrap().background, None);
    }

    #[test]
    fn academic_cover_texts_and_lines_are_keynote() {
        // Замер титула «Академической» Keynote 14.5 (кадр a3-3, 05.12), в пунктах слайда:
        // салатовая #cbf656 линия 50–1871 толщиной 9 над заголовком (y 741) и 3 под ним (y 958);
        // подзаголовок салатовый сверху, заголовок белый между линиями, «АВТОР И ДАТА» салатовым
        // жирным прописными под нижней линией. Рамки текста — с x 46 шириной 1828.
        let t = theme_by_id("academic").unwrap();
        let title = t.layout(&LayoutId::from(layout_ids::TITLE)).unwrap();
        let lines: Vec<_> = title.decorations().filter(|o| o.name.as_deref() == Some("Линия")).map(|o| (o.frame.x, o.frame.y, o.frame.width, o.frame.height)).collect();
        assert_eq!(lines, vec![(50.0, 741.0, 1821.0, 9.0), (50.0, 958.0, 1821.0, 3.0)]);
        let lime = Color::rgb(0xcb, 0xf6, 0x56);
        assert!(title.decorations().filter(|o| o.name.as_deref() == Some("Линия")).all(|o| matches!(&o.content, ObjectContent::Shape(s) if s.fill == Fill::solid(lime))));
        let ph = |k| title.placeholders().find(|o| o.placeholder == Some(k)).unwrap();
        let (sub, head, author) = (ph(PlaceholderKind::Subtitle), ph(PlaceholderKind::Title), ph(PlaceholderKind::Body));
        for o in [sub, head, author] {
            assert_eq!((o.frame.x, o.frame.width), (46.0, 1828.0));
        }
        assert!(sub.frame.y < 100.0 && sub.frame.y + sub.frame.height < 741.0, "подзаголовок сверху");
        assert!(head.frame.y >= 741.0 && head.frame.y + head.frame.height <= 958.0, "заголовок между линиями");
        assert!(author.frame.y >= 961.0, "«Автор и дата» под нижней линией");
        let cs = |o: &SlideObject| o.text_content().unwrap().char_style.clone();
        assert_eq!(cs(sub).color, Some(lime));
        assert_eq!(cs(sub).bold, Some(false));
        assert_eq!(cs(head).color, Some(Color::rgb(0xff, 0xff, 0xff)));
        assert_eq!(cs(author).color, Some(lime));
        assert_eq!((cs(author).bold, cs(author).capitalization), (Some(true), Some(Capitalization::AllCaps)));
    }

    #[test]
    fn briefing_layouts_have_keynote_backgrounds_lines_and_text_colors() {
        // Замер «Брифинга» Keynote 14.5 (кадры 05.12): у макетов свои фоны, цвет линий сверху
        // и снизу и цвет текста; пункты — серый шеврон и тёмно-бирюзовый полужирный текст.
        let t = theme_by_id("accent").unwrap();
        let layout = |id: &str| t.layout(&LayoutId::from(id)).unwrap().clone();
        let background = |id: &str| match layout(id).background.unwrap_or(t.background.clone()) {
            Fill::Solid { color } => color,
            other => panic!("{id}: {other:?}"),
        };
        let lines = |id: &str| -> Vec<(f64, Color)> {
            layout(id)
                .decorations()
                .filter(|o| o.frame.width > 1700.0 && o.frame.height < 8.0)
                .map(|o| match &o.content {
                    ObjectContent::Shape(s) => match &s.fill {
                        Fill::Solid { color } => (o.frame.y, *color),
                        other => panic!("{id}: {other:?}"),
                    },
                    _ => panic!("{id}: линия не фигура"),
                })
                .collect()
        };
        let color = |id: &str, k: PlaceholderKind| layout(id).placeholders().find(|o| o.placeholder == Some(k)).unwrap().text_content().unwrap().char_style.color;
        let rgb = Color::rgb;
        let (teal, blush, lemon, pink) = (rgb(0x5e, 0x80, 0x8d), rgb(0xfd, 0xf5, 0xf2), rgb(0xf3, 0xf5, 0xb8), rgb(0xf7, 0xcd, 0xc7));
        for (id, bg, line) in [
            (layout_ids::TITLE, teal, rgb(0x2c, 0x59, 0x6e)),
            (layout_ids::SECTION, teal, rgb(0xed, 0xef, 0x61)),
            (layout_ids::TITLE_BODY, blush, rgb(0x38, 0x2d, 0x4e)),
            (layout_ids::TITLE_ONLY, blush, rgb(0x38, 0x2d, 0x4e)),
            (layout_ids::TITLE_BULLETS_PHOTO, blush, rgb(0x38, 0x2d, 0x4e)),
            (layout_ids::STATEMENT, lemon, rgb(0x56, 0x79, 0x8c)),
            (layout_ids::BIG_FACT, lemon, rgb(0x56, 0x79, 0x8c)),
            (layout_ids::QUOTE, pink, rgb(0x24, 0x58, 0x6d)),
        ] {
            assert_eq!(background(id), bg, "{id}");
            let l = lines(id);
            assert_eq!(l.len(), 2, "{id}: линии сверху и снизу");
            assert!(l.iter().all(|(_, c)| *c == line), "{id}: {l:?}");
            assert_eq!(l[0].0, 70.0, "{id}");
        }
        // Подвал титула: нижняя линия выше, между «Темой», «Автором и датой» и «Местом» две черты.
        assert_eq!(lines(layout_ids::TITLE)[1].0, 948.0);
        let dividers = layout(layout_ids::TITLE).decorations().filter(|o| o.frame.height > 50.0 && o.frame.width < 8.0).count();
        assert_eq!(dividers, 2);
        assert_eq!(layout(layout_ids::TITLE_PHOTO).decorations().filter(|o| o.frame.height > 50.0 && o.frame.width < 8.0).count(), 2);
        // Цвет текста.
        let lime = Some(rgb(0xed, 0xef, 0x61));
        assert_eq!(color(layout_ids::TITLE, PlaceholderKind::Subtitle), lime);
        assert_eq!(color(layout_ids::TITLE, PlaceholderKind::Body), lime);
        assert_eq!(color(layout_ids::SECTION, PlaceholderKind::Title), lime);
        assert_eq!(color(layout_ids::TITLE_BODY, PlaceholderKind::Title), Some(rgb(0x53, 0x4b, 0x62)));
        assert_eq!(color(layout_ids::STATEMENT, PlaceholderKind::Body), Some(rgb(0x27, 0x55, 0x6c)));
        assert_eq!(color(layout_ids::QUOTE, PlaceholderKind::Subtitle), Some(teal));
        // Пункты: шеврон.
        let bullets = layout(layout_ids::TITLE_BODY).placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Body)).unwrap().text_content().unwrap().clone();
        assert!(matches!(&bullets.paragraph_style.bullet, Some(Bullet::Char { char }) if char == "❯"), "{:?}", bullets.paragraph_style.bullet);
        assert_eq!(bullets.paragraph_style.bullet_color, Some(rgb(0x5e, 0x5e, 0x5e)));
        assert_eq!((bullets.char_style.bold, bullets.char_style.color), (Some(true), Some(rgb(0x24, 0x50, 0x66))));
        // Шеврон крупный, текст в 54 пт от его отступа; на половинных макетах пункты правее заголовка.
        assert_eq!((bullets.paragraph_style.bullet_size, bullets.paragraph_style.text_indent), (Some(1.8), Some(54.0)));
        let half = |k| layout(layout_ids::TITLE_BULLETS_PHOTO).placeholders().find(|o| o.placeholder == Some(k)).unwrap().frame;
        assert_eq!(half(PlaceholderKind::Body).x, half(PlaceholderKind::Title).x + 57.0);
        // Заголовок левой колонки прижат к низу рамки, строки реже; фото в белой рамке 8 пт.
        let half_title = layout(layout_ids::TITLE_BULLETS_PHOTO).placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap().text_content().unwrap().clone();
        assert_eq!((half_title.vertical_align, half_title.paragraph_style.line_spacing), (VerticalAlign::Bottom, Some(0.84)));
        let photo = layout(layout_ids::TITLE_BULLETS_PHOTO).placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Media)).unwrap().clone();
        assert_eq!(photo.frame, Frame::new(1077.0, 147.5, 784.0, 785.0));
        assert!(matches!(&photo.content, ObjectContent::Shape(s) if s.stroke.as_ref().is_some_and(|st| st.color == Color::WHITE && st.width == 8.0)));
        // Подзаголовок у слайдов с пунктами скрыт, как у Keynote, и включается галочкой.
        for id in [layout_ids::TITLE_BODY, layout_ids::TITLE_BULLETS_PHOTO, layout_ids::TITLE_BULLETS_VIDEO_SMALL, layout_ids::TITLE_BULLETS_VIDEO_LARGE] {
            let l = layout(id);
            assert!(l.placeholders().all(|o| o.placeholder != Some(PlaceholderKind::Subtitle)), "{id}");
            assert!(l.hidden_placeholders.iter().any(|o| o.placeholder == Some(PlaceholderKind::Subtitle)), "{id}");
        }
        // Заголовки слайдов по центру, Helvetica Neue.
        let title = layout(layout_ids::TITLE_BODY).placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Title)).unwrap().text_content().unwrap().clone();
        assert_eq!(title.paragraph_style.align, Some(TextAlign::Center));
        assert_eq!(title.char_style.font_family.as_deref(), Some("Helvetica Neue"));
        // «Фото»: фото на белом паспарту по рамке линий, без линий.
        assert!(lines(layout_ids::PHOTO).is_empty());
        assert_eq!(background(layout_ids::PHOTO), blush);
    }

    #[test]
    fn simple_black_placeholders_match_simple_white_like_keynote() {
        // У Keynote 14.5 «Простая черная» — та же «Простая белая» в обратных цветах: сжатие
        // заголовка, поля рамки 4 пт и одинарный интервал; без них текст ужимается и переносится.
        let look = |t: &Theme, layout: &str, k: PlaceholderKind| {
            let l = t.layout(&LayoutId::from(layout)).unwrap();
            let c = l.placeholders().find(|o| o.placeholder == Some(k)).unwrap().text_content().unwrap().clone();
            (c.insets, c.paragraph_style.line_spacing, c.char_style.letter_spacing, c.char_style.font_size, c.paragraph_style.align)
        };
        let (white, black) = (default_theme(), theme_by_id("black").unwrap());
        for (layout, k) in [
            (layout_ids::TITLE_BODY, PlaceholderKind::Title),
            (layout_ids::TITLE_BODY, PlaceholderKind::Subtitle),
            (layout_ids::TITLE_BODY, PlaceholderKind::Body),
            (layout_ids::STATEMENT, PlaceholderKind::Body),
            (layout_ids::QUOTE, PlaceholderKind::Body),
        ] {
            assert_eq!(look(&black, layout, k), look(&white, layout, k), "{layout} {k:?}");
        }
        let quote_y = |t: &Theme| t.layout(&LayoutId::from(layout_ids::QUOTE)).unwrap().placeholders().find(|o| o.placeholder == Some(PlaceholderKind::Body)).unwrap().frame.y;
        assert_eq!(quote_y(&black), quote_y(&white) + 96.0, "цитата черной ниже, как у Keynote");
    }

    #[test]
    fn default_theme_charts_use_keynote_chart_colors() {
        let t = default_theme();
        assert_eq!(&t.palette.chart_colors()[..2], &[Color::rgb(71, 159, 248), Color::rgb(129, 214, 83)]);
        let black = builtin_themes().into_iter().find(|t| t.name == "Простая черная").unwrap();
        assert_eq!(black.palette.chart_colors(), &black.palette.accents[..]);
    }

    #[test]
    fn every_theme_has_title_and_body_placeholders_and_readable_palette() {
        for t in builtin_themes() {
            let tb = t.layout(&LayoutId::from(layout_ids::TITLE_BODY)).expect("макет «Заголовок и текст»");
            let kinds: Vec<_> = tb.placeholders().filter_map(|o| o.placeholder).collect();
            assert!(kinds.contains(&PlaceholderKind::Title) && kinds.contains(&PlaceholderKind::Body), "тема {}", t.name);
            assert_ne!(t.palette.background, t.palette.text, "тема {}", t.name);
            assert!(t.palette.accents.len() >= 4, "тема {}", t.name);
        }
    }

    #[test]
    fn new_themes_differ_in_look_not_only_in_color() {
        let themes = builtin_themes();
        assert!(themes.iter().any(|t| matches!(t.background, Fill::LinearGradient { .. })), "нужна тема с градиентным фоном");
        assert!(themes.iter().any(|t| t.layouts.iter().any(|l| l.decorations().next().is_some())), "нужна тема с украшениями макета");
        let title_fonts: std::collections::HashSet<_> =
            themes.iter().filter_map(|t| t.text_styles.title.char_style.font_family.clone().or(t.text_styles.default.char_style.font_family.clone())).collect();
        assert!(title_fonts.len() >= 2, "у тем должны быть разные шрифты заголовков");
    }

    #[test]
    fn every_theme_offers_character_styles_with_unique_names() {
        for t in builtin_themes() {
            assert!(t.char_styles.len() >= 4, "у темы {} мало стилей символов", t.name);
            let mut names: Vec<_> = t.char_styles.iter().map(|s| s.name.clone()).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), t.char_styles.len(), "тема {}", t.name);
            let names: Vec<_> = t.char_styles.iter().map(|s| s.name.as_str()).collect();
            assert_eq!(names, ["Ссылка", "Жирный", "Курсив", "Подчеркивание", "Красный, жирный"], "тема {}", t.name);
        }
    }
}
