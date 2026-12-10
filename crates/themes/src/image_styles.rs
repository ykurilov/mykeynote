//! «Стили изображений» тем, как у Keynote 14.5 (замер 06.12: подписи шести плиток и панель
//! «Формат» после щелчка по каждой). Темы с набором «Простой белой» берут `builtin_image_styles`.
//! Рамок изображения Keynote у нас нет (их рисунки — текстуры Apple, ждёт решения автора):
//! на месте рамки ближайшее из обводки и тени.
use mk_model::*;

/// «светлый Серый 96» и «темный Серый 16» палитры Keynote.
const GRAY_96: Color = Color::rgb(245, 245, 245);
const GRAY_16: Color = Color::rgb(41, 41, 41);
/// Кремовые поля рамок «Текстурных» тем.
const CREAM: Color = Color::rgb(242, 240, 232);

fn plain() -> ObjectStyle {
    ObjectStyle { fill: Fill::None, ..Default::default() }
}

fn line(color: Color, width: f64) -> ObjectStyle {
    ObjectStyle { stroke: Some(Stroke { color, width, dash: DashStyle::Solid }), ..plain() }
}

fn reflection(opacity: f64) -> ObjectStyle {
    ObjectStyle { reflection: Some(Reflection { opacity }), ..plain() }
}

/// Тень числами панели Keynote: размытие, сдвиг, непрозрачность в процентах, угол (270° — вниз).
fn with_shadow(style: ObjectStyle, blur: f64, offset: f64, opacity: f64, angle: f64) -> ObjectStyle {
    with_tinted_shadow(style, Color::BLACK, blur, offset, opacity, angle)
}

/// Тень цвета `color` («темный Серый 16» у «Ремесла»).
fn with_tinted_shadow(style: ObjectStyle, color: Color, blur: f64, offset: f64, opacity: f64, angle: f64) -> ObjectStyle {
    let mut shadow = Shadow::drop(Color::rgba(color.r, color.g, color.b, (opacity * 255.0 / 100.0).round() as u8), 0.0, 0.0, blur);
    shadow.set_polar(angle, offset);
    ObjectStyle { shadow: Some(shadow), ..style }
}

fn shadow(blur: f64, offset: f64, opacity: f64, angle: f64) -> ObjectStyle {
    with_shadow(plain(), blur, offset, opacity, angle)
}

/// Рамки изображения Keynote (вкладка «Стиль» → «Обрамление» → «Рамка»).
#[derive(Clone, Copy)]
enum PictureFrame {
    /// «Официальная рамка с тенью»: белые поля, выгнутая тень.
    Official,
    /// «Рамка цветным мелком»: белые поля с фотоуголками.
    ColorChalk,
    /// «Школьная игра»: мягко затемнённые края.
    SchoolPlay,
    /// «Рамка с заголовками»: тонкая светлая линия.
    Captions,
    /// «Венеция 2»: светлые поля с серой линией.
    Venice,
    /// «Твердый переплет»: кремовые поля в серой линии.
    Hardcover,
    /// «Техно» (черная): тонкая тёмная рамка.
    TechnoBlack,
    /// «Водяной знак»: края растворяются в фоне.
    Watermark,
    /// «Клетчатая бумага», «Классная доска»: картинка, прихваченная скотчем.
    Tape,
    /// «Трафаретная печать»: белый рваный край.
    Stencil,
    /// «Рамка из кнопок»: белые поля на кнопке.
    Pushpins,
    /// «Портфолио 2»: тонкая белая рамка.
    PortfolioWhite,
    /// «Портфолио»: чёрная рамка.
    PortfolioBlack,
    /// «Кожаный переплет»: тонкая тёмная линия.
    Leather,
    /// «Блокнот»: листок без видимой рамки.
    Notebook,
    /// «Ретро с полями»: белые поля с загнутыми углами.
    RetroMat,
    /// «Зеленая бумага»: мягко затемнённые края.
    GreenPaper,
    /// «Кривая тень»: выгнутая тень без полей.
    CurvedShadow,
    /// «Раскадровка»: тонкая сине-серая линия.
    Storyboard,
    /// «Художник»: тонкая серая линия.
    Artist,
    /// «Декоративный альбом 2»: тёмная линия на белых полях с выгнутой тенью.
    ScrapbookDark,
    /// «Декоративный альбом»: белые поля с выгнутой тенью.
    Scrapbook,
    /// «Пергамент», «Тканый переплет»: тонкая тёмная линия.
    Parchment,
    /// «Ренессанс»: рваный край с выгнутой тенью.
    Renaissance,
    /// «Антикварная рамка»: кремовые поля (тень — у стиля).
    Antique,
    /// «Марокко»: тёмно-синяя рамка.
    Morocco,
    /// «Классический шелк»: рамки не видно.
    ClassicSilk,
    /// «Ретро»: кремовые поля с фотоуголками.
    RetroCorners,
    /// «Типография»: кремовые поля с мягкой тенью.
    Typography,
    /// «Официальная рамка с полями»: белые поля без тени.
    OfficialMat,
}

fn frame(f: PictureFrame) -> ObjectStyle {
    let curved = |s: ObjectStyle| ObjectStyle { shadow: Some(Shadow::keynote(Some(ShadowKind::Curved { curve: -0.12 }))), ..s };
    match f {
        PictureFrame::Official | PictureFrame::RetroMat => curved(line(Color::WHITE, 12.0)),
        PictureFrame::ColorChalk => line(Color::WHITE, 12.0),
        PictureFrame::SchoolPlay | PictureFrame::Watermark | PictureFrame::Notebook | PictureFrame::GreenPaper => plain(),
        PictureFrame::CurvedShadow => curved(plain()),
        PictureFrame::Storyboard => line(Color::rgb(110, 130, 170), 1.0),
        PictureFrame::Artist => line(Color::rgb(150, 150, 150), 1.0),
        PictureFrame::ScrapbookDark => curved(line(Color::BLACK, 3.0)),
        PictureFrame::Scrapbook => curved(line(Color::WHITE, 8.0)),
        PictureFrame::Captions => line(Color::rgb(222, 222, 222), 1.0),
        PictureFrame::Venice => line(Color::rgb(236, 237, 239), 12.0),
        PictureFrame::Hardcover => line(CREAM, 12.0),
        PictureFrame::TechnoBlack => line(Color::rgb(40, 40, 40), 4.0),
        PictureFrame::Tape => ObjectStyle { shadow: Some(Shadow::keynote(None)), ..plain() },
        PictureFrame::Stencil => line(Color::WHITE, 6.0),
        PictureFrame::Pushpins => line(Color::WHITE, 8.0),
        PictureFrame::PortfolioWhite => line(Color::WHITE, 3.0),
        PictureFrame::PortfolioBlack => line(Color::BLACK, 8.0),
        PictureFrame::Leather | PictureFrame::Parchment => line(Color::rgb(90, 90, 90), 1.0),
        PictureFrame::Renaissance => curved(plain()),
        PictureFrame::Antique => line(CREAM, 6.0),
        PictureFrame::Morocco => line(Color::rgb(40, 50, 80), 6.0),
        PictureFrame::ClassicSilk => plain(),
        PictureFrame::RetroCorners => line(CREAM, 12.0),
        PictureFrame::Typography => ObjectStyle { shadow: Some(Shadow::keynote(None)), ..line(CREAM, 8.0) },
        PictureFrame::OfficialMat => line(Color::WHITE, 8.0),
    }
}

/// Шесть стилей изображений темы `id`; `None` — набор «Простой белой» (`builtin_image_styles`).
pub(crate) fn theme_image_styles(id: &str) -> Option<Vec<ObjectStyle>> {
    use PictureFrame::*;
    let (white, black) = (Color::WHITE, Color::BLACK);
    let drop = || shadow(20.0, 10.0, 70.0, 270.0);
    let gray_lifted = || with_shadow(line(GRAY_96, 2.0), 4.0, 2.0, 70.0, 300.0);
    let white_lifted = || with_shadow(line(white, 2.0), 4.0, 2.0, 70.0, 300.0);
    let dark = || vec![plain(), line(GRAY_96, 1.0), reflection(0.823), frame(ColorChalk), frame(SchoolPlay), line(white, 6.0)];
    let light = || vec![plain(), reflection(0.5), drop(), line(black, 2.0), gray_lifted(), frame(Official)];
    Some(match id {
        "black" | "plain-black" | "clouds-dark" | "designer" => dark(),
        "plain-white" | "editorial" | "silence" | "photo-review" => light(),
        "ocean" => vec![plain(), reflection(0.5), drop(), line(white, 1.0), frame(SchoolPlay), frame(Official)],
        "salon" => vec![plain(), reflection(0.5), frame(Captions), shadow(10.0, 6.0, 60.0, 268.0), frame(Venice), frame(Official)],
        "portfolio" => vec![plain(), frame(Captions), shadow(10.0, 6.0, 60.0, 268.0), reflection(0.5), frame(Hardcover), frame(Official)],
        "accent" => vec![plain(), line(white, 9.0), drop(), line(black, 2.0), white_lifted(), frame(Official)],
        "exhibition" => vec![plain(), frame(Hardcover), frame(RetroMat), line(black, 2.0), gray_lifted(), frame(Official)],
        "classic" => vec![plain(), frame(Official), shadow(15.0, 8.0, 40.0, 270.0), line(black, 2.0), gray_lifted(), reflection(0.5)],
        "paper" => vec![plain(), frame(Official), frame(Hardcover), line(black, 2.0), gray_lifted(), frame(Captions)],
        "technical" => vec![plain(), frame(TechnoBlack), drop(), line(black, 2.0), gray_lifted(), frame(Official)],
        "project" => vec![plain(), reflection(0.5), drop(), line(black, 2.0), gray_lifted(), frame(Watermark)],
        "graph-paper" => vec![plain(), frame(Tape), drop(), line(black, 2.0), gray_lifted(), frame(Official)],
        "chalkboard" => vec![plain(), line(white, 7.0), frame(Official), with_shadow(frame(Tape), 5.0, 1.0, 50.0, 270.0), frame(Stencil), frame(Pushpins)],
        "photo-portfolio" => vec![plain(), frame(PortfolioWhite), frame(PortfolioBlack), frame(ColorChalk), frame(Captions), frame(Official)],
        "leather" => vec![plain(), frame(Leather), drop(), line(black, 2.0), gray_lifted(), frame(Official)],
        "handmade" => vec![plain(), frame(Notebook), shadow(8.0, 3.0, 50.0, 270.0), line(black, 2.0), gray_lifted(), frame(Official)],
        "improv" => vec![plain(), line(Color::rgb(238, 238, 238), 6.0), frame(GreenPaper), line(black, 2.0), gray_lifted(), frame(Official)],
        "sketch" => vec![shadow(10.0, 6.0, 75.0, 315.0), frame(Official), frame(Hardcover), line(black, 2.0), gray_lifted(), frame(Captions)],
        "kyoto" => vec![plain(), frame(CurvedShadow), with_shadow(frame(Storyboard), 3.0, 2.0, 70.0, 0.0), line(black, 2.0), gray_lifted(), frame(Official)],
        "felt" => vec![plain(), frame(Artist), drop(), line(black, 2.0), gray_lifted(), frame(Official)],
        "craft" => vec![
            plain(),
            with_tinted_shadow(line(white, 8.0), GRAY_16, 3.0, 4.0, 75.0, 270.0),
            with_tinted_shadow(plain(), GRAY_16, 5.0, 4.0, 50.0, 270.0),
            frame(ScrapbookDark),
            frame(Scrapbook),
            line(white, 5.0),
        ],
        "parchment" => vec![plain(), frame(Parchment), drop(), frame(Stencil), gray_lifted(), frame(Official)],
        "renaissance" => vec![
            frame(GreenPaper),
            frame(Renaissance),
            plain(),
            frame(Official),
            with_shadow(frame(Antique), 4.0, 2.0, 40.0, 270.0),
            frame(Stencil),
        ],
        "morocco" => vec![plain(), frame(Morocco), frame(Venice), frame(ClassicSilk), gray_lifted(), frame(Official)],
        "book-cloth" => vec![plain(), frame(Hardcover), frame(RetroMat), line(black, 2.0), gray_lifted(), frame(Official)],
        "retro" => vec![plain(), frame(Parchment), frame(ColorChalk), line(black, 2.0), gray_lifted(), frame(Official)],
        "typography" => vec![plain(), frame(RetroCorners), frame(RetroMat), line(black, 2.0), gray_lifted(), frame(Official)],
        "harmony" => vec![plain(), frame(Typography), drop(), line(black, 2.0), gray_lifted(), frame(Official)],
        "marble" => vec![
            plain(),
            with_shadow(frame(Antique), 5.0, 3.0, 50.0, 270.0),
            frame(ColorChalk),
            frame(OfficialMat),
            frame(Official),
            frame(Stencil),
        ],
        "concrete" => vec![plain(), frame(OfficialMat), drop(), line(black, 2.0), gray_lifted(), frame(Official)],
        _ => return None,
    })
}
