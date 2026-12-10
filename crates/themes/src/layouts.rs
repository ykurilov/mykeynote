//! Набор макетов темы по образцу «Базовой белой» Keynote (слайд 1920×1080, точки):
//! те же рамки, кегли, начертания, выравнивание и подсказки. В макетах с фото и
//! видео — заполнители-картинки с образцами своих фото (не Apple); в макетах «видео» — карточка камеры.

use mk_model::*;

use crate::{layout_ids, PhotoSet, SamplePhoto};

/// Подсказки пустых заполнителей, как у Keynote.
pub mod prompts {
    pub const PRESENTATION_TITLE: &str = "Заголовок презентации";
    pub const PRESENTATION_SUBTITLE: &str = "Подзаголовок презентации";
    pub const AUTHOR_AND_DATE: &str = "Автор и дата";
    pub const SLIDE_TITLE: &str = "Заголовок слайда";
    pub const SLIDE_SUBTITLE: &str = "Подзаголовок слайда";
    pub const SLIDE_BULLETS: &str = "Текст пункта на слайде";
    pub const SECTION_TITLE: &str = "Заголовок раздела";
    pub const AGENDA_TITLE: &str = "Заголовок повестки дня";
    pub const AGENDA_SUBTITLE: &str = "Подзаголовок повестки дня";
    pub const AGENDA_TOPICS: &str = "Темы повестки дня";
    pub const STATEMENT: &str = "Информационное сообщение";
    pub const FACT: &str = "100\u{a0}%";
    pub const FACT_INFO: &str = "Информация о факте";
    pub const QUOTE: &str = "«Важная цитата»";
    pub const ATTRIBUTION: &str = "Авторство";
}

/// Что от темы нужно макетам.
pub(crate) struct LayoutLook<'a> {
    pub title_font: Option<&'a str>,
    pub body_font: Option<&'a str>,
    /// Заголовки полужирные (у Keynote да; у некоторых наших тем нет).
    pub title_bold: bool,
    /// Выравнивание текста титульного слайда (у Keynote — влево).
    pub title_align: TextAlign,
    /// Межбуквенный интервал заголовков в долях кегля (у «Простой белой» Keynote −0,02).
    pub title_tracking: f64,
    /// Поля рамки текстовых заполнителей (у «Простой белой» Keynote 4 пт).
    pub placeholder_inset: f64,
    /// Интервал заполнителя, если у его стиля своего нет (у Keynote одинарный; `None` — интервал темы).
    pub placeholder_line: Option<f64>,
    /// Кегль заголовка титульного слайда (у Keynote 116).
    pub title_size: f64,
    /// Насыщенность заголовков числом; `None` — по `title_bold`.
    pub title_weight: Option<u16>,
    pub subtitle_weight: Option<u16>,
    /// Насыщенность остального текста обычного начертания (`None` — обычная).
    pub body_weight: Option<u16>,
    /// Сдвиг заголовка и подзаголовка титульного слайда по вертикали.
    pub title_shift: f64,
    /// Подзаголовок титульного слайда над заголовком.
    pub subtitle_above: bool,
    /// «Заголовок и фото» с рамками текста титульного слайда.
    pub title_photo_like_title: bool,
    /// Рамки заголовка и подзаголовка слайдов с заголовком сверху: (y, высота); `None` — как у «Простой белой».
    pub slide_title_frames: Option<[(f64, f64); 2]>,
    /// Кегли заголовка, подзаголовка и пунктов слайдов с заголовком сверху; `None` — 85, 55, 48.
    pub slide_text_sizes: Option<[f64; 3]>,
    /// Подзаголовок и «Автор и дата» титульного слайда: (y, высота, кегль) у каждого; «Автор и дата»
    /// тогда шрифтом заголовка, обычный (как у «Минималистичной темной» Keynote). `None` — как у «Простой белой».
    pub title_slide_lower: Option<[(f64, f64, f64); 2]>,
    /// Пункты в заполнителях: (размер маркера, сдвиг маркера от края, отступ текста от маркера), пт.
    pub bullet_look: Option<(f64, f64, f64)>,
    /// Рамка пунктов слайдов с заголовком сверху: (y, высота); `None` — как у «Простой белой».
    pub bullets_frame: Option<(f64, f64)>,
    /// Заголовки слайдов по центру и по середине рамки, пункты по середине рамки, цитата
    /// с авторством по центру (как у «Градиента» Keynote).
    pub centered_slides: bool,
    /// Образцы фото в заполнителях-картинках.
    pub photos: PhotoSet,
    /// Свои макеты «Градиента» Keynote («Фото — горизонтально» и др.) вдобавок к общим.
    pub gradient_layouts: bool,
    /// Шрифт и начертание подзаголовков (`None` — шрифт основного текста).
    pub subtitle_font: Option<&'a str>,
    pub subtitle_bold: bool,
    /// Цвет заголовка и подзаголовка титульного слайда, если он другой, чем на остальных
    /// (светлый текст поверх фото на светлой теме).
    pub cover_text: Option<Color>,
    /// Левый край текста; правый край симметричен (у Keynote 95).
    pub left: f64,
    /// Украшения титульного слайда и остальных слайдов.
    pub title_decorations: Vec<SlideObject>,
    pub content_decorations: Vec<SlideObject>,
}

const W: f64 = 1920.0;

/// Пустой заполнитель-картинка с образцом фото темы, как у Keynote.
/// Картинка пользователя встаёт на его место.
fn media(x: f64, y: f64, w: f64, h: f64, photo: SamplePhoto) -> SlideObject {
    let mut o = SlideObject::shape(Frame::new(x, y, w, h), ShapeGeometry::Rectangle, photo.fill());
    o.id = ObjectId("ph-media".into());
    o.placeholder = Some(PlaceholderKind::Media);
    o
}

/// Заполнитель живого видео с камеры: тёмная карточка, как у Keynote
/// (силуэт и надписи дорисовывает рендер).
fn camera(x: f64, y: f64, w: f64, h: f64, corner_radius: f64) -> SlideObject {
    let mut o = SlideObject::shape(Frame::new(x, y, w, h), ShapeGeometry::RoundedRectangle { corner_radius }, Fill::solid(Color::rgb(32, 33, 32)));
    o.id = ObjectId("ph-camera".into());
    o.placeholder = Some(PlaceholderKind::LiveVideo);
    o
}

#[derive(Clone, Copy)]
enum Weight {
    Regular,
    Medium,
    Bold,
}

struct Text<'a> {
    kind: PlaceholderKind,
    role: TextRole,
    /// x, y, ширина, высота; x и ширина считаются от `left` темы.
    y: f64,
    h: f64,
    x: Option<(f64, f64)>,
    prompt: &'a str,
    font: Option<&'a str>,
    size: f64,
    weight: Weight,
    align: TextAlign,
    valign: VerticalAlign,
    line: Option<f64>,
    before: f64,
    bullets: bool,
    color: Option<Color>,
}

impl Text<'_> {
    fn object(&self, look: &LayoutLook) -> SlideObject {
        let (left, title_bold, title_tracking) = (look.left, look.title_bold, look.title_tracking);
        let bold = matches!(self.weight, Weight::Bold)
            && match self.kind {
                PlaceholderKind::Title => title_bold,
                PlaceholderKind::Subtitle => look.subtitle_bold,
                _ => true,
            };
        let weight = match self.kind {
            PlaceholderKind::Title => look.title_weight,
            PlaceholderKind::Subtitle => look.subtitle_weight,
            _ if matches!(self.weight, Weight::Regular) => look.body_weight,
            _ => None,
        };
        let font = match self.kind {
            PlaceholderKind::Subtitle => look.subtitle_font.or(self.font),
            _ => self.font,
        };
        let (x, w) = self.x.unwrap_or((left, W - 2.0 * left));
        let mut content = TextContent::new(self.role, self.prompt);
        content.char_style = CharStyle {
            font_size: Some(self.size),
            bold: Some(bold),
            font_weight: weight.or(matches!(self.weight, Weight::Medium).then_some(500)),
            font_family: font.map(str::to_string),
            color: self.color,
            // Сжатие стиля заголовка — у заголовка и у текста, набранного шрифтом заголовка
            // средней насыщенности («Информационное сообщение», «Цитата»), как у Keynote.
            letter_spacing: (title_tracking != 0.0
                && (self.kind == PlaceholderKind::Title || (self.font == look.title_font && matches!(self.weight, Weight::Medium))))
            .then_some(title_tracking * self.size),
            ..Default::default()
        };
        content.paragraph_style.align = Some(self.align);
        // Числа темы: интервал стиля, а без него — интервал заполнителей темы; поля рамки.
        content.paragraph_style.line_spacing = self.line.or(look.placeholder_line);
        content.insets = Insets::uniform(look.placeholder_inset);
        content.paragraph_style.space_before = Some(self.before);
        content.paragraph_style.space_after = Some(0.0);
        if !self.bullets {
            content.paragraph_style.bullet = Some(Bullet::None);
        } else if let Some((size, bullet_indent, text_indent)) = look.bullet_look {
            content.paragraph_style.bullet_size = Some(size);
            content.paragraph_style.bullet_indent = Some(bullet_indent);
            content.paragraph_style.text_indent = Some(text_indent);
        }
        content.vertical_align = self.valign;
        // Как в теме Keynote: длинный текст в заполнителе уменьшается и влезает в рамку
        // (русский «Заголовок слайда» длиннее английского и в половинных макетах иначе переносится).
        if self.kind != PlaceholderKind::SlideNumber {
            content.autofit = AutoFit::ShrinkText;
        }
        let mut o = SlideObject::text(Frame::new(x, self.y, w, self.h), content);
        o.id = ObjectId(format!("ph-{:?}", self.kind).to_lowercase());
        o.placeholder = Some(self.kind);
        o
    }
}

/// Текстовый заполнитель с полями по умолчанию.
#[allow(clippy::too_many_arguments)]
fn text<'a>(
    kind: PlaceholderKind,
    role: TextRole,
    y: f64,
    h: f64,
    prompt: &'a str,
    font: Option<&'a str>,
    size: f64,
    weight: Weight,
    align: TextAlign,
    valign: VerticalAlign,
) -> Text<'a> {
    Text { kind, role, y, h, x: None, prompt, font, size, weight, align, valign, line: None, before: 0.0, bullets: false, color: None }
}

/// Заголовок, подзаголовок и «Автор и дата» титульного слайда. Рамки «Базовой белой»
/// Keynote; тема сдвигает заголовок с подзаголовком по вертикали или ставит подзаголовок сверху.
fn title_slide_texts<'a>(look: &LayoutLook<'a>) -> Vec<Text<'a>> {
    use PlaceholderKind::*;
    use VerticalAlign::{Bottom, Top};
    let (tf, bf, ta, s) = (look.title_font, look.body_font, look.title_align, look.title_shift);
    // Рамка с нижним краем `bottom` и высотой не больше `h`, но не выше 40 пт от верха слайда.
    let above = |bottom: f64, h: f64| {
        let y = (bottom - h).max(40.0);
        (y, bottom - y)
    };
    let (title, subtitle) = if look.subtitle_above {
        let (sy, sh) = above(442.76 + s, 290.0);
        (
            Text { line: Some(0.8), ..text(Title, TextRole::Title, 452.76 + s, 366.0, prompts::PRESENTATION_TITLE, tf, look.title_size, Weight::Bold, ta, Top) },
            text(Subtitle, TextRole::Subtitle, sy, sh, prompts::PRESENTATION_SUBTITLE, bf, 55.0, Weight::Bold, ta, Bottom),
        )
    } else {
        let (ty, th) = above(568.76 + s, 366.0);
        let (sy, sh, ss) = look.title_slide_lower.map_or((568.76 + s, 150.0, 55.0), |[sub, _]| sub);
        (
            Text { line: Some(0.8), ..text(Title, TextRole::Title, ty, th, prompts::PRESENTATION_TITLE, tf, look.title_size, Weight::Bold, ta, Bottom) },
            text(Subtitle, TextRole::Subtitle, sy, sh, prompts::PRESENTATION_SUBTITLE, bf, ss, Weight::Bold, ta, Top),
        )
    };
    let (title, subtitle) = (Text { color: look.cover_text, ..title }, Text { color: look.cover_text, ..subtitle });
    // Низко опущенный заголовок отодвигает «Автор и дата» к нижнему краю.
    let author_y = 933.85 + (s - 250.0).clamp(0.0, 80.0);
    let author = match look.title_slide_lower {
        Some([_, (y, h, size)]) => text(Body, TextRole::Body, y, h, prompts::AUTHOR_AND_DATE, tf, size, Weight::Regular, ta, Top),
        None => text(Body, TextRole::Body, author_y, 50.16, prompts::AUTHOR_AND_DATE, bf, 36.0, Weight::Bold, ta, Top),
    };
    vec![title, subtitle, author]
}

pub(crate) fn keynote_layouts(look: &LayoutLook) -> Vec<Layout> {
    use PlaceholderKind::*;
    use TextAlign::{Center, Left};
    use VerticalAlign::{Bottom, Middle, Top};
    let (tf, bf) = (look.title_font, look.body_font);
    // Общие рамки слайдов с заголовком сверху.
    let [(title_y, title_h), (subtitle_y, subtitle_h)] = look.slide_title_frames.unwrap_or([(85.0, 113.0), (186.85, 73.6)]);
    let [title_size, subtitle_size, bullets_size] = look.slide_text_sizes.unwrap_or([85.0, 55.0, 48.0]);
    let (bullets_y, bullets_h) = look.bullets_frame.unwrap_or((334.53, 650.08));
    let centered = look.centered_slides;
    let (slide_align, slide_valign) = if centered { (Center, Middle) } else { (Left, Top) };
    let slide_title = || Text { line: Some(0.8), ..text(Title, TextRole::Title, title_y, title_h, prompts::SLIDE_TITLE, tf, title_size, Weight::Bold, slide_align, slide_valign) };
    let slide_subtitle = || text(Subtitle, TextRole::Subtitle, subtitle_y, subtitle_h, prompts::SLIDE_SUBTITLE, bf, subtitle_size, Weight::Bold, slide_align, Top);
    let bullets_valign = if centered { Middle } else { Top };
    // У «Градиента» Keynote рамка пунктов на 44 пт правее поля заголовка (замер кадров 05.12).
    let bullets_left = if centered { look.left + 44.0 } else { look.left };
    let bullets = || Text {
        line: Some(0.9),
        before: 45.0,
        bullets: true,
        x: centered.then(|| (bullets_left, W - 2.0 * bullets_left)),
        ..text(Body, TextRole::Body, bullets_y, bullets_h, prompts::SLIDE_BULLETS, bf, bullets_size, Weight::Regular, Left, bullets_valign)
    };
    // Номер слайда: 18 пт по центру у нижнего края.
    let number = text(SlideNumber, TextRole::Caption, 1033.5, 26.0, "#", bf, 18.0, Weight::Regular, Center, Bottom);
    let number = Text { x: Some((W / 2.0 - 60.0, 120.0)), ..number };

    let ta = look.title_align;
    let with_media = |id: &str, name: &str, title_slide: bool, pictures: Vec<SlideObject>, texts: Vec<Text>| {
        let mut objects = if title_slide { look.title_decorations.clone() } else { look.content_decorations.clone() };
        // Картинки ниже текста: на «Заголовке и фото» текст лежит поверх фото.
        objects.extend(pictures.into_iter().enumerate().map(|(n, mut o)| {
            if n > 0 {
                o.id = ObjectId(format!("ph-media-{}", n + 1));
            }
            o
        }));
        objects.extend(texts.iter().map(|t| t.object(look)));
        objects.push(number.object(look));
        Layout { id: id.into(), name: name.into(), background: None, objects, hidden_placeholders: Vec::new(), guides: Vec::new() }
    };
    let layout = |id: &str, name: &str, title_slide: bool, texts: Vec<Text>| with_media(id, name, title_slide, vec![], texts);
    // Половинные макеты: текст слева до середины слайда, картинка справа.
    let half = Some((look.left, W / 2.0 - 95.0 - look.left));
    // У тем с заголовком по центру (как «Градиент» Keynote) заголовок идёт на всю ширину,
    // под ним пункты слева и картинка справа.
    let half_texts = || {
        if centered {
            vec![slide_title(), slide_subtitle(), Text { x: Some((bullets_left, 930.0 - bullets_left)), ..bullets() }]
        } else {
            vec![
                Text { x: half, ..slide_title() },
                Text { x: half, ..slide_subtitle() },
                Text { x: half, h: 650.13, ..bullets() },
            ]
        }
    };
    let half_picture = |x: f64, y: f64, w: f64, h: f64| if centered { (994.0, bullets_y, 790.0, bullets_h) } else { (x, y, w, h) };
    let (px, py, pw, ph) = half_picture(960.0, 99.51, 859.6, 880.96);
    let (vx, vy, vw, vh) = half_picture(960.0, 100.0, 860.0, 881.0);
    let mut layouts = vec![
        layout(
            layout_ids::TITLE,
            "Заголовок",
            true,
            title_slide_texts(look),
        ),
        with_media(
            layout_ids::TITLE_PHOTO,
            "Заголовок и\u{a0}фото",
            true,
            vec![media(0.0, 0.0, W, 1080.0, look.photos.title)],
            if look.title_photo_like_title {
                title_slide_texts(look)
            } else {
                vec![
                    Text { line: Some(0.8), ..text(Title, TextRole::Title, 561.0, 366.0, prompts::PRESENTATION_TITLE, tf, 116.0, Weight::Bold, ta, Bottom) },
                    text(Subtitle, TextRole::Subtitle, 914.17, 87.95, prompts::PRESENTATION_SUBTITLE, bf, 55.0, Weight::Bold, ta, Top),
                    Text { x: Some((look.left + 0.09, W - 2.0 * look.left - 0.19)), ..text(Body, TextRole::Body, 87.1, 50.16, prompts::AUTHOR_AND_DATE, bf, 36.0, Weight::Bold, ta, Top) },
                ]
            },
        ),
        with_media(
            layout_ids::TITLE_PHOTO_ALT,
            "Заголовок и\u{a0}фото (вариант)",
            false,
            vec![media(960.0, 100.0, 860.0, 880.0, look.photos.alt)],
            vec![
                Text { x: half, line: Some(0.8), ..text(Title, TextRole::Title, 100.0, 463.17, prompts::SLIDE_TITLE, tf, 85.0, Weight::Bold, Left, Bottom) },
                Text { x: half, ..text(Subtitle, TextRole::Subtitle, 555.95, 424.05, prompts::SLIDE_SUBTITLE, bf, 55.0, Weight::Bold, Left, Top) },
            ],
        ),
        layout(layout_ids::TITLE_BODY, "Заголовок и пункты", false, vec![slide_title(), slide_subtitle(), bullets()]),
        layout(layout_ids::BULLETS, "Пункты", false, vec![bullets()]),
        with_media(layout_ids::TITLE_BULLETS_PHOTO, "Заголовок, пункты и фото", false, vec![media(px, py, pw, ph, look.photos.half)], half_texts()),
        with_media(layout_ids::TITLE_BULLETS_VIDEO_SMALL, "Заголовок, пункты, видео\u{a0}— мелко", false, vec![camera(1320.84, 480.65, 500.0, 500.0, 19.0)], half_texts()),
        with_media(layout_ids::TITLE_BULLETS_VIDEO_LARGE, "Заголовок, пункты, видео\u{a0}— крупно", false, vec![camera(vx, vy, vw, vh, 0.0)], half_texts()),
        layout(
            layout_ids::SECTION,
            "Раздел",
            false,
            vec![Text { line: Some(0.8), ..text(Title, TextRole::Title, 357.0, 366.0, prompts::SECTION_TITLE, tf, 116.0, Weight::Medium, Left, Middle) }],
        ),
        layout(layout_ids::TITLE_ONLY, "Только заголовок", false, vec![slide_title(), slide_subtitle()]),
        layout(
            layout_ids::AGENDA,
            "Повестка дня",
            false,
            vec![
                Text { prompt: prompts::AGENDA_TITLE, ..slide_title() },
                Text { prompt: prompts::AGENDA_SUBTITLE, ..slide_subtitle() },
                Text { before: 18.0, ..text(Body, TextRole::Body, 334.53, 650.08, prompts::AGENDA_TOPICS, bf, 55.0, Weight::Regular, Left, Top) },
            ],
        ),
        layout(
            layout_ids::STATEMENT,
            "Информационное сообщение",
            false,
            vec![Text { line: Some(0.8), ..text(Body, TextRole::Body, 387.47, 305.06, prompts::STATEMENT, tf, 116.0, Weight::Medium, Center, Middle) }],
        ),
        layout(
            layout_ids::BIG_FACT,
            "Важный факт",
            false,
            vec![
                Text { line: Some(0.8), ..text(Body, TextRole::Body, 84.72, 570.2, prompts::FACT, tf, 250.0, Weight::Bold, Center, Bottom) },
                text(Subtitle, TextRole::Subtitle, 650.57, 73.6, prompts::FACT_INFO, bf, 55.0, Weight::Bold, Center, Top),
            ],
        ),
        layout(
            layout_ids::QUOTE,
            "Цитата",
            false,
            if centered {
                // «Градиент» Keynote: цитата 54 пт и авторство 36 пт по центру слайда (замер 05.12).
                vec![
                    Text { line: Some(0.9), ..text(Body, TextRole::Body, 360.0, 302.07, prompts::QUOTE, tf, 54.0, Weight::Regular, Center, Middle) },
                    text(Subtitle, TextRole::Subtitle, 700.0, 50.16, prompts::ATTRIBUTION, bf, 36.0, Weight::Bold, Center, Top),
                ]
            } else {
                vec![
                    Text { line: Some(0.9), x: Some((look.left + 43.1, W - 2.0 * look.left - 86.21)), ..text(Body, TextRole::Body, 388.97, 302.07, prompts::QUOTE, tf, 85.0, Weight::Medium, Left, Top) },
                    Text { x: Some((look.left + 96.34, W - 2.0 * look.left - 139.44)), ..text(Subtitle, TextRole::Subtitle, 840.59, 50.16, prompts::ATTRIBUTION, bf, 36.0, Weight::Bold, Left, Top) },
                ]
            },
        ),
        with_media(
            layout_ids::PHOTO_3UP,
            "Фото (3\u{a0}шт.)",
            false,
            vec![media(1241.0, 100.0, 584.52, 426.0, look.photos.full), media(1241.0, 558.95, 584.53, 426.4, look.photos.alt), media(95.37, 100.0, 1115.63, 885.33, look.photos.half)],
            vec![],
        ),
        with_media(layout_ids::PHOTO, "Фото", false, vec![media(0.0, 0.0, W, 1080.0, look.photos.full)], vec![]),
        // Скрытые заголовок и текст «Пустого», как у Keynote (замер 30.11): «Заголовок и пункты»
        // в левой половине — ширина (W − 2·поле) / 2 − 40.
        Layout {
            hidden_placeholders: [slide_title(), bullets()].into_iter().map(|t| Text { x: Some((look.left, (W - 2.0 * look.left) / 2.0 - 40.0)), ..t }.object(look)).collect(),
            ..layout(layout_ids::BLANK, "Пустой", false, vec![])
        },
    ];
    if look.gradient_layouts {
        // Макеты «Градиента» Keynote 14.5, которых нет среди общих (замер кадров 05.12): заголовок
        // 106 пт и подзаголовок 42 пт по центру. Встают после «Заголовка и фото (вариант)», как в меню Keynote.
        let centered_text = |kind, role, y, h, prompt, font, size, valign| Text { line: Some(0.8), ..text(kind, role, y, h, prompt, font, size, Weight::Bold, Center, valign) };
        let title = |y, h, size, valign| centered_text(Title, TextRole::Title, y, h, prompts::SLIDE_TITLE, tf, size, valign);
        let subtitle = |y, h| Text { line: None, ..centered_text(Subtitle, TextRole::Subtitle, y, h, prompts::SLIDE_SUBTITLE, bf, 42.0, Top) };
        let column = Some((138.0, 792.0));
        let extra = [
            with_media(
                layout_ids::PHOTO_HORIZONTAL,
                "Фото\u{a0}— горизонтально",
                false,
                vec![media(228.0, 68.0, 1464.0, 656.0, look.photos.title)],
                vec![title(760.0, 160.0, title_size, Middle), subtitle(905.0, 70.0)],
            ),
            layout(layout_ids::TITLE_CENTER, "Заголовок\u{a0}— по центру", false, vec![title(420.0, 260.0, title_size, Middle)]),
            with_media(
                layout_ids::PHOTO_VERTICAL,
                "Фото\u{a0}— вертикально",
                false,
                vec![media(984.0, 81.0, 810.0, 915.0, look.photos.alt)],
                vec![Text { x: column, ..title(81.0, 470.0, 80.0, Bottom) }, Text { x: column, ..subtitle(552.0, 447.0) }],
            ),
            layout(layout_ids::TITLE_TOP, "Заголовок\u{a0}— сверху", false, vec![slide_title()]),
        ];
        let at = layouts.iter().position(|l| l.id.as_str() == layout_ids::TITLE_PHOTO_ALT).map_or(0, |i| i + 1);
        layouts.splice(at..at, extra);
        // Как у «Градиента» Keynote: у слайдов с пунктами подзаголовок скрыт и появляется
        // галочкой «Подзаголовок»; у половинных — в левой колонке, чтобы не лечь на фото.
        let with_bullets = [layout_ids::TITLE_BODY, layout_ids::TITLE_BULLETS_PHOTO, layout_ids::TITLE_BULLETS_VIDEO_SMALL, layout_ids::TITLE_BULLETS_VIDEO_LARGE];
        for l in layouts.iter_mut().filter(|l| with_bullets.contains(&l.id.as_str())) {
            let Some(i) = l.objects.iter().position(|o| o.placeholder == Some(Subtitle)) else { continue };
            let mut o = l.objects.remove(i);
            if l.id.as_str() != layout_ids::TITLE_BODY {
                o.frame.x = bullets_left;
                o.frame.width = 930.0 - bullets_left;
            }
            l.hidden_placeholders.push(o);
        }
    }
    layouts
}
