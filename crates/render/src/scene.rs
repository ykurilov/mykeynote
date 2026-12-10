use std::ops::Range;
use std::sync::Arc;

use mk_model::{image_placement, Color, ImageFit, ImagePlacement, MediaId, ObjectId, Shadow, Size};

/// Готовая к выводу сцена слайда. Координаты — точки слайда, y вниз.
#[derive(Clone, Debug)]
pub struct Scene {
    pub size: Size,
    /// Шрифты, на которые ссылаются [`GlyphRun::font`].
    pub fonts: Vec<SceneFont>,
    pub nodes: Vec<Node>,
}

/// Шрифт сцены: данные файла для встраивания в PDF.
#[derive(Clone)]
pub struct SceneFont {
    pub family: String,
    pub data: Arc<[u8]>,
    /// Номер начертания в коллекции (.ttc).
    pub index: u32,
    pub weight: u16,
    pub(crate) id: cosmic_text::fontdb::ID,
}

impl std::fmt::Debug for SceneFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SceneFont").field("family", &self.family).field("index", &self.index).field("weight", &self.weight).finish()
    }
}

#[derive(Clone, Debug)]
pub enum Node {
    Group(GroupNode),
    Path(PathNode),
    Image(ImageNode),
    Glyphs(GlyphRun),
}

/// Группа. У объекта слайда своя группа с `object`, у абзаца текста — с `paragraph`
/// (по ним показ анимирует появление объектов и абзацев).
#[derive(Clone, Debug)]
pub struct GroupNode {
    pub object: Option<ObjectId>,
    pub paragraph: Option<u32>,
    pub transform: Transform,
    pub opacity: f32,
    /// Обрезка по контуру (в координатах группы).
    pub clip: Option<PathData>,
    pub shadow: Option<Shadow>,
    /// Размытие всей группы (контактная и искривлённая тень): радиус размытия в точках.
    pub blur: f32,
    /// Плавное затухание по вертикали (отражение объекта).
    pub fade: Option<Fade>,
    /// Подсказка пустого заполнителя («Заголовок слайда»): видна только на холсте редактора.
    pub prompt: bool,
    /// Текст появляется по словам или буквам: глифы несут номера слова и буквы.
    pub text_units: bool,
    /// Текст объекта не поместился в последнюю колонку: редактор ставит значок под рамкой.
    pub text_clipped: bool,
    /// Ячейка таблицы (строка, столбец левого верхнего угла).
    pub cell: Option<[u32; 2]>,
    /// Часть диаграммы, появляющаяся отдельно («По сериям», «По наборам»…).
    pub chart_part: Option<ChartPart>,
    /// Бесконечное движение (динамический фон): только в SVG; первый кадр — без сдвига.
    pub drift: Option<Drift>,
    /// Края без сглаживания (фон абзацев): соседние полосы стыкуются без светлой щели.
    /// Под поворотом или наклоном не действует — там ступеньки заметнее щели.
    pub crisp: bool,
    /// Пометка части фигуры/линии для анимации «Прорисовка линии» в показе и экспорте фильма.
    pub line_draw_part: Option<LineDrawPart>,
    pub children: Vec<Node>,
}

/// Часть фигуры или линии для анимации «Прорисовка линии» (`Line Draw`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LineDrawPart {
    Fill,
    Stroke,
    /// Наконечник в начале пути: координаты острия и базовый угол наружу (в градусах).
    HeadStart { tip_x: f32, tip_y: f32, angle_deg: f32 },
    /// Наконечник в конце пути: координаты острия и базовый угол наружу (в градусах).
    HeadEnd { tip_x: f32, tip_y: f32, angle_deg: f32 },
    Text,
}

/// Часть объекта для появления по частям: диаграммы (ключ — как у `Build::chart_steps`)
/// или кадр «Галереи изображений» на показе.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChartPart {
    /// Оси, сетка, подписи осей, легенда, название.
    Background,
    /// То, что у серии без набора: линия, область, линия тренда.
    Series(u32),
    /// Элемент серии в наборе: столбик, точка, доля — с меткой значения и погрешностью.
    Element(u32, u32),
    /// Кадр галереи с его подписью: показ листает их щелчками.
    GalleryImage(u32),
}

impl ChartPart {
    pub fn key(self) -> String {
        match self {
            ChartPart::Background => "bg".into(),
            ChartPart::Series(s) => format!("s{s}-"),
            ChartPart::Element(s, k) => format!("s{s}c{k}"),
            ChartPart::GalleryImage(k) => format!("i{k}"),
        }
    }
}

/// Сдвиг группы на (dx, dy) за `seconds`, по кругу без остановки.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drift {
    pub dx: f32,
    pub dy: f32,
    pub seconds: f32,
}

impl Default for GroupNode {
    fn default() -> Self {
        Self { object: None, paragraph: None, transform: Transform::IDENTITY, opacity: 1.0, clip: None, shadow: None, blur: 0.0, fade: None, prompt: false, text_units: false, text_clipped: false, cell: None, chart_part: None, drift: None, crisp: false, line_draw_part: None, children: Vec::new() }
    }
}

/// Затухание группы по вертикали в её координатах: у `y_from` видно на
/// `opacity`, к `y_to` — полностью прозрачно; вне полосы (`x`, `width` по
/// горизонтали и отрезок `y_from..y_to` по вертикали) группа скрыта.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fade {
    pub x: f32,
    pub width: f32,
    pub y_from: f32,
    pub y_to: f32,
    pub opacity: f32,
}

#[derive(Clone, Debug)]
pub struct PathNode {
    pub path: PathData,
    pub fill: Option<Paint>,
    pub stroke: Option<StrokePaint>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Solid(Color),
    /// Линейный градиент в координатах группы.
    LinearGradient { x1: f32, y1: f32, x2: f32, y2: f32, stops: Vec<(f32, Color)> },
    /// Круг с центром (cx, cy) и радиусом r; точки — от центра к краю.
    RadialGradient { cx: f32, cy: f32, r: f32, stops: Vec<(f32, Color)> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct StrokePaint {
    pub color: Color,
    pub width: f32,
    /// Штрих: длины чёрточек и пробелов; пусто — сплошная.
    pub dash: Vec<f32>,
    /// Круглые концы у каждой чёрточки — так рисуются круглые точки.
    pub round: bool,
    /// Скруглённые внешние углы толстых обводок фигур (как у Keynote на рамке ≥ 8 пт).
    pub round_join: bool,
}

/// Картинка в прямоугольнике. `fit` — как вписать её пропорции в прямоугольник
/// (`Stretch` — растянуть ровно на него; `Cover` — заполнить, обрезав лишнее
/// по краям прямоугольника; `Contain` — вписать целиком). Дополнительную
/// обрезку задаёт `clip` родительской группы.
#[derive(Clone, Debug)]
pub struct ImageNode {
    pub media: MediaId,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub fit: ImageFit,
    /// Масштаб «Исходного размера» и «Мозаики» (`None` — 100%).
    pub scale: Option<f64>,
    /// Регулировки и Мгновенная альфа картинки-объекта: выводится не файл,
    /// а [`crate::processed_image`].
    pub edit: Option<crate::ImageEdit>,
}

impl ImageNode {
    /// Размещение по размеру картинки в пикселях (если он известен).
    pub fn placement(&self, pixel_size: Option<(u32, u32)>) -> ImagePlacement {
        match pixel_size {
            Some(px) => image_placement(self.fit, self.scale, px, self.width as f64, self.height as f64),
            None => ImagePlacement::Frame,
        }
    }
}

/// Глифы одного шрифта, кегля и цвета на одной строке.
#[derive(Clone, Debug)]
pub struct GlyphRun {
    /// Индекс в [`Scene::fonts`].
    pub font: usize,
    pub size: f32,
    pub color: Color,
    /// Текст строки (для PDF: копирование и поиск текста).
    pub text: String,
    pub glyphs: Vec<Glyph>,
    /// Курсив, которого нет в шрифте, — наклон 14°.
    pub synthetic_italic: bool,
    /// Обводка букв поверх заливки («Контурный» у текста).
    pub outline: Option<StrokePaint>,
}

#[derive(Clone, Debug)]
pub struct Glyph {
    pub id: u16,
    /// Точка начала глифа на базовой линии.
    pub x: f32,
    pub y: f32,
    /// Ширина (продвижение).
    pub advance: f32,
    /// Байтовый диапазон в [`GlyphRun::text`].
    pub text_range: Range<usize>,
    /// Номер слова и номер буквы в тексте объекта (показ по словам и буквам).
    pub unit: Option<[u32; 2]>,
}

/// Аффинное преобразование: `x' = a*x + c*y + e`, `y' = b*x + d*y + f`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform {
    pub const IDENTITY: Transform = Transform { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };

    pub fn translate(x: f32, y: f32) -> Self {
        Transform { e: x, f: y, ..Self::IDENTITY }
    }

    /// Поворот на `deg` по часовой стрелке вокруг точки (cx, cy).
    pub fn rotate_about(deg: f32, cx: f32, cy: f32) -> Self {
        let (s, c) = deg.to_radians().sin_cos();
        Transform { a: c, b: s, c: -s, d: c, e: cx - c * cx + s * cy, f: cy - s * cx - c * cy }
    }

    /// Зеркало внутри прямоугольника w×h: по горизонтали и/или вертикали.
    pub fn flip(horizontal: bool, vertical: bool, w: f32, h: f32) -> Self {
        let (a, e) = if horizontal { (-1.0, w) } else { (1.0, 0.0) };
        let (d, f) = if vertical { (-1.0, h) } else { (1.0, 0.0) };
        Transform { a, d, e, f, ..Self::IDENTITY }
    }

    /// Сначала `self`, потом `then`.
    pub fn then(&self, t: &Transform) -> Transform {
        Transform {
            a: t.a * self.a + t.c * self.b,
            b: t.b * self.a + t.d * self.b,
            c: t.a * self.c + t.c * self.d,
            d: t.b * self.c + t.d * self.d,
            e: t.a * self.e + t.c * self.f + t.e,
            f: t.b * self.e + t.d * self.f + t.f,
        }
    }

    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)
    }

    pub fn is_identity(&self) -> bool {
        *self == Self::IDENTITY
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathEl {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    QuadTo(f32, f32, f32, f32),
    CubicTo(f32, f32, f32, f32, f32, f32),
    Close,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PathData(pub Vec<PathEl>);

impl PathData {
    pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Self {
        PathData(vec![PathEl::MoveTo(x, y), PathEl::LineTo(x + w, y), PathEl::LineTo(x + w, y + h), PathEl::LineTo(x, y + h), PathEl::Close])
    }
}
