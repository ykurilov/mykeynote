use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{ChartObject, Color, Frame, Insets, MediaId, Size, ObjectId, SlideId, TableObject, TextAlign, TextContent, TextRole};

/// Заливка.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Fill {
    #[default]
    None,
    Solid { color: Color },
    /// Линейный градиент; угол в градусах, 0 — слева направо, 90 — сверху вниз.
    LinearGradient { angle: f64, stops: Vec<GradientStop> },
    /// Радиальный градиент («Сложная заливка градиентом»): от центра рамки к углам.
    RadialGradient { stops: Vec<GradientStop> },
    Image {
        media: MediaId,
        fit: ImageFit,
        /// Масштаб для «Исходный размер» и «Мозаика»: 1.0 — пиксель картинки на точку слайда.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        scale: Option<f64>,
        /// «Сложная заливка изображением»: цвет (с прозрачностью) поверх картинки.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        tint: Option<Color>,
    },
    /// Динамический фон слайда («Фон → Динамический»): движущийся рисунок
    /// по цветам `stops`. `angle` — направление переливов (градусы, как у
    /// линейного градиента), `scale` — размер рисунка, `speed` — скорость
    /// движения 0..=100 (0 — стоит на месте). Остальные поля — ручки
    /// отдельных видов (как в панели Keynote); нет поля — значение вида
    /// по умолчанию (так читаются файлы, сохранённые до этих ручек).
    Dynamic {
        style: DynamicStyle,
        stops: Vec<GradientStop>,
        angle: f64,
        scale: f64,
        speed: f64,
        /// Горы: «Движение» −100..=100 вместо скорости; знак — направление.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        motion: Option<f64>,
        /// Горы: «Высота».
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        height: Option<f64>,
        /// Горы: «Пики».
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        peaks: Option<f64>,
        /// Волны: «Амплитуда».
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        amplitude: Option<f64>,
        /// Волны: «Длина волны».
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        wavelength: Option<f64>,
        /// Переливы и капли: «Сложность».
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        complexity: Option<f64>,
        /// Переливы: «Частота».
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        frequency: Option<f64>,
        /// Капли: «Узор».
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        pattern: Option<f64>,
        /// Волны: цвет фона под волнами.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        background: Option<Color>,
    },
}

/// Рисунок динамического фона.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DynamicStyle {
    /// Атмосферный размытый: переливы цветов, плывущие вдоль угла.
    Blur,
    /// Горы: небо первого цвета и слои гор остальных цветов, плывущие вбок.
    Mountains,
    /// Волны: полосы волн цветов образца поверх цвета фона.
    Waves,
    /// Переливы («Сложность», «Частота»): размытые пятна цветов, перетекающие друг в друга.
    Flow,
    /// Капли: объёмные капли цветов образца на фоне первого цвета.
    Drops,
}

impl Fill {
    pub fn solid(color: Color) -> Self {
        Fill::Solid { color }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GradientStop {
    /// 0.0..=1.0
    pub offset: f64,
    pub color: Color,
    /// Маркер середины до следующей точки, как у Keynote: где цвета смешаны пополам,
    /// доля отрезка 0..1. Нет — ровно посередине.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub midpoint: Option<f64>,
}

/// Сколько ровных кусков рисует отрезок со смещённой серединой.
const MIDPOINT_STEPS: usize = 16;

/// Точки градиента для рисования и выгрузки: по смещению, без маркеров середины.
/// Отрезок со смещённой серединой заменяется ровными кусками той же кривой,
/// что у подсказки цвета в CSS: половина цвета — ровно в маркере.
pub fn resolved_gradient_stops(stops: &[GradientStop]) -> Vec<GradientStop> {
    let mut sorted = stops.to_vec();
    sorted.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    let mut out = Vec::with_capacity(sorted.len());
    for (i, a) in sorted.iter().enumerate() {
        out.push(GradientStop { midpoint: None, ..a.clone() });
        let (Some(b), Some(m)) = (sorted.get(i + 1), a.midpoint) else { continue };
        let m = m.clamp(0.01, 0.99);
        let len = b.offset - a.offset;
        if (m - 0.5).abs() < 1e-3 || len <= 0.0 {
            continue;
        }
        let power = 0.5f64.ln() / m.ln();
        let mut steps: Vec<f64> = (1..MIDPOINT_STEPS).map(|k| k as f64 / MIDPOINT_STEPS as f64).collect();
        steps.push(m);
        steps.sort_by(f64::total_cmp);
        steps.dedup_by(|x, y| (*x - *y).abs() < 1e-9);
        for t in steps {
            out.push(GradientStop { offset: a.offset + t * len, color: a.color.mix(b.color, t.powf(power)), midpoint: None });
        }
    }
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ImageFit {
    /// Заполнить рамку, обрезав лишнее.
    #[default]
    Cover,
    /// Вписать целиком.
    Contain,
    /// Растянуть без сохранения пропорций.
    Stretch,
    /// «Исходный размер»: пиксель на точку (с масштабом), по центру рамки.
    Original,
    /// «Мозаика»: плитки исходного размера (с масштабом) от левого верхнего угла.
    Tile,
}

/// Где рисовать картинку-заливку в рамке.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ImagePlacement {
    /// Во всю рамку; как вписать — по `ImageFit` (Cover/Contain/Stretch).
    Frame,
    /// Один прямоугольник внутри рамки (может выходить за неё — обрезается).
    Single { x: f64, y: f64, width: f64, height: f64 },
    /// Повторять плитку такого размера от левого верхнего угла рамки.
    Tile { width: f64, height: f64 },
}

/// Самая мелкая плитка мозаики, точки: защита от миллионов плиток.
const MIN_TILE: f64 = 1.0;

/// Размещение картинки `pixel_size` в рамке w×h — общее для окна, PDF и PPTX.
pub fn image_placement(fit: ImageFit, scale: Option<f64>, pixel_size: (u32, u32), w: f64, h: f64) -> ImagePlacement {
    let k = scale.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(1.0);
    let (iw, ih) = (pixel_size.0.max(1) as f64 * k, pixel_size.1.max(1) as f64 * k);
    match fit {
        ImageFit::Original => ImagePlacement::Single { x: (w - iw) / 2.0, y: (h - ih) / 2.0, width: iw, height: ih },
        ImageFit::Tile => {
            let grow = (MIN_TILE / iw).max(MIN_TILE / ih).max(1.0);
            ImagePlacement::Tile { width: iw * grow, height: ih * grow }
        }
        ImageFit::Cover | ImageFit::Contain | ImageFit::Stretch => ImagePlacement::Frame,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DashStyle {
    #[default]
    Solid,
    Dash,
    Dot,
    /// Длинный штрих (четвёртый в списке Keynote).
    LongDash,
    /// Круглые точки (пятый в списке Keynote): круг толщиной в линию.
    RoundDot,
    /// Кисти списка Keynote — рисуем сами, без текстур: мел (рваные края и зерно).
    Chalk,
    /// Перьевая кисть: острый кончик в начале, к концу сходит на нет.
    Brush,
    /// Каллиграфия: плоское перо под 45°, концы срезаны наискось.
    Calligraphy,
    /// Сухая кисть: несколько прерывистых штрихов.
    DryBrush,
    /// Перо: толщина гуляет, на концах капли.
    Pen,
}

impl DashStyle {
    /// Кисть (рисуется заливкой по своему контуру), а не штрих.
    pub fn is_brush(self) -> bool {
        matches!(self, Self::Chalk | Self::Brush | Self::Calligraphy | Self::DryBrush | Self::Pen)
    }
}

/// Обводка.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Stroke {
    pub color: Color,
    pub width: f64,
    #[serde(default)]
    pub dash: DashStyle,
}

/// Тень под объектом.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Shadow {
    /// Цвет; прозрачность цвета — «Непрозрачность» тени у Keynote.
    pub color: Color,
    /// Сдвиг тени: у Keynote «Сдвиг» по «Углу» (у контактной — вниз от нижнего края).
    pub offset_x: f64,
    pub offset_y: f64,
    /// «Размывание» (у искривлённой не задаётся).
    pub blur: f64,
    /// Вид тени Keynote; нет — обычная («Тень»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<ShadowKind>,
}

impl Shadow {
    /// Обычная тень («Тень» у Keynote).
    pub const fn drop(color: Color, offset_x: f64, offset_y: f64, blur: f64) -> Shadow {
        Shadow { color, offset_x, offset_y, blur, kind: None }
    }

    /// Тень, какой её ставит Keynote при выборе вида (замер Keynote 14):
    /// «Тень» — размывание 5, сдвиг 2, 50 %, угол 270°; «Контактная» — 28, 0, 75 %, перспектива 10°;
    /// «Искривленная» — сдвиг 1, 100 %, угол 270°, слегка вогнутая.
    pub fn keynote(kind: Option<ShadowKind>) -> Shadow {
        let black = |a: f64| Color::rgba(0, 0, 0, (a * 255.0).round() as u8);
        match kind {
            None => Shadow::drop(black(0.5), 0.0, 2.0, 5.0),
            Some(k @ ShadowKind::Contact { .. }) => Shadow { kind: Some(k), ..Shadow::drop(black(0.75), 0.0, 0.0, 28.0) },
            Some(k @ ShadowKind::Curved { .. }) => Shadow { kind: Some(k), ..Shadow::drop(black(1.0), 0.0, 1.0, 0.0) },
        }
    }

    /// «Угол» Keynote в градусах: 0 — вправо, 90 — вверх, 270 — вниз.
    pub fn angle(&self) -> f64 {
        if self.offset_x == 0.0 && self.offset_y == 0.0 {
            return 270.0;
        }
        (-self.offset_y).atan2(self.offset_x).to_degrees().rem_euclid(360.0)
    }

    /// «Сдвиг» Keynote: длина сдвига тени.
    pub fn distance(&self) -> f64 {
        self.offset_x.hypot(self.offset_y)
    }

    /// Задать сдвиг «Углом» и «Сдвигом», как в Keynote.
    pub fn set_polar(&mut self, angle: f64, distance: f64) {
        let a = angle.to_radians();
        let round = |v: f64| (v * 1e6).round() / 1e6;
        self.offset_x = round(distance * a.cos());
        self.offset_y = round(-distance * a.sin());
    }
}

/// Особые виды тени Keynote (вкладка «Стиль» → «Тень»).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ShadowKind {
    /// «Контактная тень»: пятно на полу под объектом; «Перспектива» в градусах.
    Contact { perspective: f64 },
    /// «Искривленная тень»: край тени выгнут; кривизна -1 (вогнутая) … 1 (выпуклая).
    Curved { curve: f64 },
}

/// Отражение объекта под ним, как в Keynote.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Reflection {
    /// Непрозрачность отражения у края объекта, 0..1.
    pub opacity: f64,
}

/// «Заголовок» объекта (Формат → Стиль, внизу, как в Keynote): текст над объектом или под ним.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ObjectTitle {
    pub text: TextContent,
    #[serde(default)]
    pub position: TitlePosition,
}

impl ObjectTitle {
    pub fn new(text: &str) -> Self {
        Self { text: object_label_text(text), position: TitlePosition::Top }
    }
}

/// Где заголовок объекта: «Вверху» или «Внизу» (под объектом, над подписью).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TitlePosition {
    #[default]
    Top,
    Bottom,
}

/// Текст заголовка или подписи объекта: стиль «Подпись» темы, как у Keynote (замер s55) —
/// 16 пт, по левому краю объекта с отступом 4 пт; снизу чуть больше, чтобы заголовок стоял на ~16 пт выше объекта.
pub fn object_label_text(text: &str) -> TextContent {
    let mut t = TextContent::new(TextRole::Caption, text);
    t.paragraph_style.align = Some(TextAlign::Left);
    t.char_style.font_size = Some(16.0);
    t.insets = Insets { top: 4.0, right: 4.0, bottom: 6.0, left: 4.0 };
    t
}

/// Готовый стиль объекта из темы (сетка стилей вверху вкладки «Стиль»).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ObjectStyle {
    #[serde(default)]
    pub fill: Fill,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stroke: Option<Stroke>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shadow: Option<Shadow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reflection: Option<Reflection>,
    /// Цвет текста внутри объекта.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text_color: Option<Color>,
    /// Концы линии [начало, конец] — у своих «Стилей линии», как у Keynote; нет — концы не меняются.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub line_ends: Option<[LineEnd; 2]>,
}

/// Форма фигуры. Размер задаёт рамка объекта.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ShapeGeometry {
    Rectangle,
    RoundedRectangle { corner_radius: f64 },
    Ellipse,
    Triangle,
    Diamond,
    /// Правильный многоугольник.
    Polygon { sides: u32 },
    /// Звезда; `inner_ratio` — радиус впадин относительно внешнего.
    Star { points: u32, inner_ratio: f64 },
    /// Блочная стрелка вправо (поворот — через рамку).
    Arrow,
    /// «Прямоугольный треугольник»: прямой угол внизу слева.
    RightTriangle,
    /// «Двойная стрелка»: блочная стрелка в обе стороны.
    DoubleArrow,
    /// «Облачко с цитатой»: овал во всю рамку, хвостик вниз влево выходит за рамку, как у Keynote.
    QuoteBubble,
    /// «Прямоугольный комментарий»: прямоугольник во всю рамку, хвостик влево за рамку, как у Keynote.
    Callout,
    /// Линия от левого края рамки до правого по её середине.
    /// `bend` — кривая, как у Keynote: на сколько пунктов середина линии
    /// отходит вбок (плюс — вверх рамки); нет — прямая.
    ///
    /// Концы — как в списке «Концы» Keynote. `arrow_start`/`arrow_end` — старая
    /// запись «стрелка есть»; вид конца, если задан, главнее флажка
    /// (см. [`ShapeGeometry::line_ends`]).
    Line {
        arrow_start: bool,
        arrow_end: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        bend: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        start_head: Option<LineEnd>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        end_head: Option<LineEnd>,
        /// Угловая линия («Соединение: Углом» у Keynote): концы в противоположных
        /// углах рамки, путь из отрезков под прямым углом; `bend` тогда не действует.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        elbow: Option<Elbow>,
        /// Соединительная линия Keynote (пункты «Соединительная …»), даже свободная:
        /// у неё зелёная ручка посередине; у простой «Линии» её нет (замер k23).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>", optional)]
        connector: bool,
        /// «Сдвиг» [начало, конец] свободной соединительной линии: Keynote хранит его и без
        /// соединения, концы не двигает (замер k25). При присоединении переходит в соединение.
        #[serde(default, skip_serializing_if = "both_zero")]
        #[ts(as = "Option<[f64; 2]>", optional)]
        offsets: [f64; 2],
    },
    /// Произвольный контур: SVG path в координатах 0..1 по ширине и высоте рамки.
    /// У открытого контура (без Z) — концы, как у линии: «нет» не пишется.
    Path {
        d: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        start_head: Option<LineEnd>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        end_head: Option<LineEnd>,
        /// Контур из сброшенного скруглённого прямоугольника: у Keynote в «Расстановке»
        /// у него остаётся «Радиус угла 0 пт», ввод контур не меняет (замеры k24, k25);
        /// у других контуров строки нет (k24 кольцо, k27 звезда).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        #[ts(as = "Option<bool>", optional)]
        from_rounded_rectangle: bool,
    },
}

/// Путь угловой линии, как bentConnector3 в PowerPoint: от угла рамки по первому
/// направлению до места поворота, поперёк до уровня конца и дальше к противоположному углу.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Elbow {
    /// Начало — у правой стороны рамки (конец — у левой).
    #[serde(default)]
    pub start_right: bool,
    /// Начало — у нижней стороны рамки (конец — у верхней).
    #[serde(default)]
    pub start_bottom: bool,
    /// Первый и последний отрезки вертикальные (иначе горизонтальные).
    #[serde(default)]
    pub vertical: bool,
    /// Место поворота: доля пути от начала к концу по первому направлению.
    pub middle: f64,
    /// Точка прохода соединительной линии в точках слайда (зелёная ручка Keynote):
    /// путь между объектами обходит их через неё.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub via: Option<(f64, f64)>,
    /// Вершины пути в долях рамки, если путь не из трёх отрезков (обход через `via`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<(f64, f64)>>", optional)]
    pub route: Vec<(f64, f64)>,
}

impl Elbow {
    /// Угловая линия из трёх отрезков с поворотом в доле `middle`.
    pub fn new(start_right: bool, start_bottom: bool, vertical: bool, middle: f64) -> Self {
        Elbow { start_right, start_bottom, vertical, middle, via: None, route: Vec::new() }
    }

    /// Та же линия с точкой прохода `via` (обход между соединёнными объектами).
    pub fn with_via(mut self, via: Option<(f64, f64)>) -> Self {
        self.via = via;
        self
    }

    /// Точка прохода новой соединительной линии, как у Keynote: на 50 пт левее и ниже
    /// центра слайда шириной 960 пт (в долях ширины слайда).
    pub fn default_via(slide: Size) -> (f64, f64) {
        let d = slide.width * 50.0 / 960.0;
        (slide.width / 2.0 - d, slide.height / 2.0 + d)
    }

    /// Отступ пути от объектов и длина входа в сторону, как у Keynote: 20 пт на слайде любого
    /// размера (замеры на 960 и 1920 пт).
    pub fn clearance(_slide: Size) -> f64 {
        20.0
    }

    /// Вершины пути в координатах рамки `w`×`h`: начало, повороты, конец.
    pub fn points(&self, w: f64, h: f64) -> Vec<(f64, f64)> {
        if self.route.len() >= 2 {
            return self.route.iter().map(|&(x, y)| (x * w, y * h)).collect();
        }
        let (sx, ex) = if self.start_right { (w, 0.0) } else { (0.0, w) };
        let (sy, ey) = if self.start_bottom { (h, 0.0) } else { (0.0, h) };
        if self.vertical {
            let my = sy + (ey - sy) * self.middle;
            vec![(sx, sy), (sx, my), (ex, my), (ex, ey)]
        } else {
            let mx = sx + (ex - sx) * self.middle;
            vec![(sx, sy), (mx, sy), (mx, ey), (ex, ey)]
        }
    }
}

/// Конец линии — список «Концы» Keynote в его порядке.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LineEnd {
    #[default]
    None,
    /// Залитая стрелка.
    Arrow,
    /// Залитый круг.
    Circle,
    /// Залитый ромб.
    Diamond,
    /// Открытая стрелка — две черты.
    OpenArrow,
    /// Стрелка с вырезом сзади.
    BarbedArrow,
    /// Залитый квадрат.
    Square,
    /// Пустой квадрат.
    OpenSquare,
    /// Пустой круг.
    OpenCircle,
    /// Обратная стрелка: остриё смотрит внутрь линии.
    InvertedArrow,
    /// Поперечная черта.
    Bar,
}

impl LineEnd {
    /// Все концы в порядке списка Keynote.
    pub const ALL: [LineEnd; 11] = [
        LineEnd::None,
        LineEnd::Arrow,
        LineEnd::Circle,
        LineEnd::Diamond,
        LineEnd::OpenArrow,
        LineEnd::BarbedArrow,
        LineEnd::Square,
        LineEnd::OpenSquare,
        LineEnd::OpenCircle,
        LineEnd::InvertedArrow,
        LineEnd::Bar,
    ];

    /// Имя конца — как в JSON документа.
    pub fn key(self) -> &'static str {
        match self {
            LineEnd::None => "none",
            LineEnd::Arrow => "arrow",
            LineEnd::Circle => "circle",
            LineEnd::Diamond => "diamond",
            LineEnd::OpenArrow => "openArrow",
            LineEnd::BarbedArrow => "barbedArrow",
            LineEnd::Square => "square",
            LineEnd::OpenSquare => "openSquare",
            LineEnd::OpenCircle => "openCircle",
            LineEnd::InvertedArrow => "invertedArrow",
            LineEnd::Bar => "bar",
        }
    }

    pub fn from_key(key: &str) -> Option<LineEnd> {
        LineEnd::ALL.into_iter().find(|e| e.key() == key)
    }

    /// Наконечник рисуется контуром (пустой), а не заливкой.
    pub fn is_open(self) -> bool {
        matches!(self, LineEnd::OpenArrow | LineEnd::OpenSquare | LineEnd::OpenCircle | LineEnd::Bar)
    }
}

impl ShapeGeometry {
    /// Размер новой фигуры из «Вставить › Фигура» Keynote 14 (замер k23), как у редактора
    /// (NEW_SHAPE_SIZE в app/src/editor/logic/objects.ts); прочие — 100×100.
    pub fn new_shape_size(&self) -> (f64, f64) {
        match self {
            ShapeGeometry::DoubleArrow => (110.0, 100.0),
            ShapeGeometry::Star { .. } | ShapeGeometry::Polygon { .. } => (110.0, 110.0),
            ShapeGeometry::QuoteBubble => (130.0, 64.0),
            _ => (100.0, 100.0),
        }
    }

    /// Прямая линия с концами `start` и `end`; флажки стрелок — в лад с видом.
    pub fn line(start: LineEnd, end: LineEnd, bend: Option<f64>) -> Self {
        let mut g = ShapeGeometry::Line { arrow_start: false, arrow_end: false, bend, start_head: None, end_head: None, elbow: None, connector: false, offsets: [0.0, 0.0] };
        g.set_line_ends(start, end);
        g
    }

    /// Та же линия, угловая (`Some`) или нет; у угловой изгиба нет.
    pub fn with_elbow(mut self, path: Option<Elbow>) -> Self {
        if let ShapeGeometry::Line { bend, elbow, .. } = &mut self {
            if path.is_some() {
                *bend = None;
            }
            *elbow = path;
        }
        self
    }

    /// Концы линии: вид, если записан, иначе стрелка по старому флажку.
    pub fn line_ends(&self) -> Option<(LineEnd, LineEnd)> {
        match self {
            ShapeGeometry::Line { arrow_start, arrow_end, start_head, end_head, .. } => {
                let of = |head: &Option<LineEnd>, arrow: bool| head.unwrap_or(if arrow { LineEnd::Arrow } else { LineEnd::None });
                Some((of(start_head, *arrow_start), of(end_head, *arrow_end)))
            }
            ShapeGeometry::Path { start_head, end_head, .. } if self.is_open_path() => Some((start_head.unwrap_or_default(), end_head.unwrap_or_default())),
            _ => None,
        }
    }

    /// Контур заготовок «Основных» Keynote без своей формулы рисования:
    /// SVG path в долях рамки `w`×`h` (наконечники стрелки держат пропорции при любой рамке).
    pub fn preset_outline(&self, w: f64, h: f64) -> Option<String> {
        let f = |v: f64| format!("{}", (v * 10_000.0).round() / 10_000.0);
        Some(match self {
            ShapeGeometry::RightTriangle => "M0 0L0 1L1 1Z".into(),
            ShapeGeometry::DoubleArrow => {
                // Замер Keynote (рамка 110×100): наконечник — 0,4 ширины, древко — треть высоты.
                let head = if w > 0.0 { ((h * 0.8).min(w * 0.4) / w).clamp(0.0, 0.5) } else { 0.25 };
                let (a, b) = (f(head), f(1.0 - head));
                format!("M0 0.5L{a} 0L{a} 0.34L{b} 0.34L{b} 0L1 0.5L{b} 1L{b} 0.66L{a} 0.66L{a} 1Z")
            }
            ShapeGeometry::QuoteBubble => {
                "M0.316 0.9649C0.5547 1.0594 0.8262 0.9577 0.9441 0.7297C1.0621 0.5016 0.9881 0.2213 0.773 0.0811C0.5579 -0.0591 0.2716 -0.0136 0.1105 0.1864C-0.0505 0.3864 -0.0339 0.6758 0.149 0.8561L0.005 1.2Z".into()
            }
            ShapeGeometry::Callout => "M0 0L1 0L1 1L0 1L0 0.6L-0.2 0.5L0 0.4Z".into(),
            _ => return None,
        })
    }

    /// Контур без замыкания (нет Z) — у него, как у линии, есть концы.
    pub fn is_open_path(&self) -> bool {
        matches!(self, ShapeGeometry::Path { d, .. } if !d.contains(['Z', 'z']))
    }

    /// Скруглённые внешние углы обводки (`round`), как в Keynote 14 на толстых рамках замкнутых фигур.
    /// Линии и открытые пути пера остаются с острыми соединениями; порог 8 пт наш (в Keynote 14 замерены 6 и 12 пт).
    pub fn uses_round_stroke_join(&self, stroke: Option<&Stroke>) -> bool {
        !matches!(self, ShapeGeometry::Line { .. }) && !self.is_open_path() && stroke.is_some_and(|st| st.width >= 8.0)
    }

    /// Произвольный контур без концов.
    pub fn path(d: impl Into<String>) -> Self {
        ShapeGeometry::Path { d: d.into(), start_head: None, end_head: None, from_rounded_rectangle: false }
    }

    /// Ставит концы линии. Стрелка и «нет» пишутся старыми флажками — такой
    /// файл читает и прежняя версия; остальные виды — полем вида.
    pub fn set_line_ends(&mut self, start: LineEnd, end: LineEnd) {
        if self.is_open_path() {
            if let ShapeGeometry::Path { start_head, end_head, .. } = self {
                let head = |e: LineEnd| (e != LineEnd::None).then_some(e);
                *start_head = head(start);
                *end_head = head(end);
            }
            return;
        }
        if let ShapeGeometry::Line { arrow_start, arrow_end, start_head, end_head, .. } = self {
            let head = |e: LineEnd| (!matches!(e, LineEnd::None | LineEnd::Arrow)).then_some(e);
            *arrow_start = start != LineEnd::None;
            *arrow_end = end != LineEnd::None;
            *start_head = head(start);
            *end_head = head(end);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ShapeObject {
    pub geometry: ShapeGeometry,
    #[serde(default)]
    pub fill: Fill,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stroke: Option<Stroke>,
    /// Текст внутри фигуры.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text: Option<TextContent>,
    /// Соединительная линия (только у линии): концы держатся за два объекта
    /// слайда, ядро ведёт линию за ними.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub connection: Option<LineConnection>,
}

/// Какие объекты соединяет линия: от `start` к `end`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LineConnection {
    pub start: ObjectId,
    pub end: ObjectId,
    /// «Сдвиг» Keynote у начала: на сколько пунктов конец линии отступает от объекта.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[ts(as = "Option<f64>", optional)]
    pub start_offset: f64,
    /// «Сдвиг» у конца линии.
    #[serde(default, skip_serializing_if = "is_zero")]
    #[ts(as = "Option<f64>", optional)]
    pub end_offset: f64,
}

impl LineConnection {
    /// Соединение без сдвига.
    pub fn new(start: ObjectId, end: ObjectId) -> Self {
        LineConnection { start, end, start_offset: 0.0, end_offset: 0.0 }
    }
}

fn both_zero(v: &[f64; 2]) -> bool {
    v[0] == 0.0 && v[1] == 0.0
}

impl ShapeObject {
    /// Присоединить линию к объектам (`Some`) или сделать простой линией (`None`).
    /// «Сдвиг», сохранённый у свободной соединительной линии, переходит в соединение,
    /// если у нового соединения своего сдвига нет.
    pub fn set_connection(&mut self, connection: Option<LineConnection>) {
        let ShapeGeometry::Line { connector, offsets, .. } = &mut self.geometry else {
            self.connection = connection;
            return;
        };
        self.connection = connection.map(|mut c| {
            if c.start_offset == 0.0 && c.end_offset == 0.0 {
                (c.start_offset, c.end_offset) = (offsets[0], offsets[1]);
            }
            c
        });
        *connector = self.connection.is_some();
        *offsets = [0.0, 0.0];
    }

    /// Линия отпущена от объектов (конец потянули, объект удалён): остаётся свободной
    /// соединительной и хранит свой «Сдвиг», как у Keynote (k25).
    pub fn detach(&mut self) {
        let Some(c) = self.connection.take() else { return };
        if let ShapeGeometry::Line { connector, offsets, .. } = &mut self.geometry {
            *connector = true;
            *offsets = [c.start_offset, c.end_offset];
        }
    }

    /// «Сдвиг» [начало, конец]: у соединения, а у свободной соединительной — свой.
    pub fn line_offsets(&self) -> [f64; 2] {
        match (&self.connection, &self.geometry) {
            (Some(c), _) => [c.start_offset, c.end_offset],
            (None, ShapeGeometry::Line { offsets, .. }) => *offsets,
            _ => [0.0, 0.0],
        }
    }
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// Текстовый блок. Обычно без заливки, но заливку и обводку можно задать.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextObject {
    pub text: TextContent,
    #[serde(default)]
    pub fill: Fill,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stroke: Option<Stroke>,
}

/// Обрезка картинки: доли от исходного размера, 0..1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Crop {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Crop {
    /// Обрезка «заполнить»: картинка с пропорциями `aspect` (ширина / высота)
    /// закрывает рамку целиком, лишнее поровну срезается с двух сторон.
    /// `None`, если пропорции совпадают.
    pub fn cover(frame_width: f64, frame_height: f64, aspect: f64) -> Option<Crop> {
        if !(frame_width > 0.0 && frame_height > 0.0 && aspect > 0.0) {
            return None;
        }
        let fa = frame_width / frame_height;
        if (fa - aspect).abs() <= 1e-3 {
            return None;
        }
        Some(if aspect > fa {
            let cut = (1.0 - fa / aspect) / 2.0;
            Crop { left: cut, top: 0.0, right: cut, bottom: 0.0 }
        } else {
            let cut = (1.0 - aspect / fa) / 2.0;
            Crop { left: 0.0, top: cut, right: 0.0, bottom: cut }
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ImageObject {
    pub media: MediaId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub crop: Option<Crop>,
    /// «Маска с фигурой»: картинка видна только внутри этой фигуры, вписанной
    /// в рамку; обводка идёт по её контуру. `None` — прямоугольная маска.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mask_shape: Option<ShapeGeometry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stroke: Option<Stroke>,
    /// Описание для людей и агентов (alt).
    #[serde(default)]
    pub description: String,
    /// Имя исходного файла («Файл» во вкладке «Изображение»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub file_name: Option<String>,
    /// «Настройки изображения»: экспозиция, насыщенность, уровни и прочее.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub adjustments: Option<ImageAdjustments>,
    /// «Мгновенная альфа»: убранные области цвета, по порядку щелчков.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<AlphaCut>>", optional)]
    pub alpha_cuts: Vec<AlphaCut>,
    /// «Удалить фон»: исходный файл, а `media` — вырез с прозрачным фоном.
    /// «Сбросить фон» возвращает исходный.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub original_media: Option<MediaId>,
}

impl ImageObject {
    pub fn new(media: MediaId) -> Self {
        Self { media, crop: None, mask_shape: None, stroke: None, description: String::new(), file_name: None, adjustments: None, alpha_cuts: Vec::new(), original_media: None }
    }

    /// Нужна ли обработка пикселей (регулировки или Мгновенная альфа).
    pub fn is_processed(&self) -> bool {
        self.adjustments.as_ref().is_some_and(|a| !a.is_neutral()) || !self.alpha_cuts.is_empty()
    }
}

/// Регулировки картинки, как в окне Keynote «Настройки изображения». Ноль
/// (у уровней — 0 и 1) — без изменений. Двусторонние — от −1 до 1
/// (−100…100 % в окне), односторонние — от 0 до 1.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ImageAdjustments {
    /// Экспозиция, −1..1.
    pub exposure: f64,
    /// Контрастность, −1..1.
    pub contrast: f64,
    /// Насыщенность, −1..1 (−1 — чёрно-белая).
    pub saturation: f64,
    /// Светлые участки: приглушить пересвет, 0..1.
    pub highlights: f64,
    /// Тени: высветлить тёмное, 0..1.
    pub shadows: f64,
    /// Резкость, 0..1.
    pub sharpness: f64,
    /// Удаление шума, 0..1.
    pub denoise: f64,
    /// Температура (как в Keynote): −1 теплее (желтее), 1 холоднее (синее).
    pub temperature: f64,
    /// Оттенок (как в Keynote): −1 пурпурнее, 1 зеленее.
    pub tint: f64,
    /// Уровни: яркость, которая станет чёрной, 0..1.
    pub black_level: f64,
    /// Уровни: яркость, которая станет белой, 0..1 (больше `black_level`).
    pub white_level: f64,
}

impl Default for ImageAdjustments {
    fn default() -> Self {
        Self { exposure: 0.0, contrast: 0.0, saturation: 0.0, highlights: 0.0, shadows: 0.0, sharpness: 0.0, denoise: 0.0, temperature: 0.0, tint: 0.0, black_level: 0.0, white_level: 1.0 }
    }
}

impl ImageAdjustments {
    /// Ничего не меняет.
    pub fn is_neutral(&self) -> bool {
        *self == Self::default()
    }
}

/// Щелчок «Мгновенной альфы»: цвет в точке (`x`, `y` — доли ширины и высоты
/// исходной картинки) и похожие на него становятся прозрачными.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AlphaCut {
    pub x: f64,
    pub y: f64,
    /// Насколько далёкие цвета убрать, 0..1 (в окне — протяжка мышью).
    pub tolerance: f64,
    /// `false` — только связная область от точки; `true` — этот цвет по всей
    /// картинке (в Keynote — протяжка с Option).
    #[serde(default)]
    pub everywhere: bool,
}

/// Группа. Рамки вложенных объектов — в координатах слайда; рамка группы
/// охватывает их. Ядро двигает и масштабирует вложенные объекты вместе с
/// рамкой группы; поворот и отражение группы применяются ко всей группе.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GroupObject {
    pub objects: Vec<SlideObject>,
}

/// Повтор видео и звука, как в Keynote («Повторять»).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum MediaRepeat {
    /// «Нет»: проиграть один раз.
    #[default]
    None,
    /// «Зациклить»: повторять по кругу.
    Loop,
    /// «Зациклить вперед-назад»: проиграть вперёд и обратно.
    LoopBackAndForth,
}

fn default_media_volume() -> f64 {
    1.0
}

/// Фильм (видео) на слайде, как в Keynote 14.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct VideoObject {
    pub media: MediaId,
    /// Кадр-заставка (картинка в медиатеке): рисуется в редакторе, миниатюрах, PDF и PPTX.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub poster: Option<MediaId>,
    /// Время кадра-заставки, мс.
    #[serde(default)]
    pub poster_time_ms: u64,
    /// Полная длительность файла, мс.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub duration_ms: Option<u64>,
    /// Громкость 0..=1.
    #[serde(default = "default_media_volume")]
    pub volume: f64,
    /// «Воспроизвести фильм на нескольких слайдах».
    #[serde(default)]
    pub play_across_slides: bool,
    /// «Повторять»: нет / зациклить / зациклить вперёд-назад.
    #[serde(default)]
    pub repeat: MediaRepeat,
    /// Начало обрезки, мс.
    #[serde(default)]
    pub trim_start_ms: u64,
    /// Конец обрезки, мс (`None` — до конца файла).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub trim_end_ms: Option<u64>,
    /// Обрамление (вкладка «Стиль»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stroke: Option<Stroke>,
    /// Имя исходного файла («Свойства файла»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub file_name: Option<String>,
    /// Описание (alt).
    #[serde(default)]
    pub description: String,
}

impl VideoObject {
    pub fn new(media: MediaId) -> Self {
        Self {
            media,
            poster: None,
            poster_time_ms: 0,
            duration_ms: None,
            volume: default_media_volume(),
            play_across_slides: false,
            repeat: MediaRepeat::None,
            trim_start_ms: 0,
            trim_end_ms: None,
            stroke: None,
            file_name: None,
            description: String::new(),
        }
    }
}

/// Звук (аудио) на слайде, как в Keynote 14.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AudioObject {
    pub media: MediaId,
    /// Полная длительность файла, мс.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub duration_ms: Option<u64>,
    /// Громкость 0..=1.
    #[serde(default = "default_media_volume")]
    pub volume: f64,
    /// «Воспроизвести аудио на нескольких слайдах».
    #[serde(default)]
    pub play_across_slides: bool,
    /// «Повторять»: нет / зациклить / зациклить вперёд-назад.
    #[serde(default)]
    pub repeat: MediaRepeat,
    /// Начало обрезки, мс.
    #[serde(default)]
    pub trim_start_ms: u64,
    /// Конец обрезки, мс (`None` — до конца файла).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub trim_end_ms: Option<u64>,
    /// Имя исходного файла («Свойства файла»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub file_name: Option<String>,
    /// Описание (alt).
    #[serde(default)]
    pub description: String,
}

impl AudioObject {
    pub fn new(media: MediaId) -> Self {
        Self {
            media,
            duration_ms: None,
            volume: default_media_volume(),
            play_across_slides: false,
            repeat: MediaRepeat::None,
            trim_start_ms: 0,
            trim_end_ms: None,
            file_name: None,
            description: String::new(),
        }
    }
}

/// Содержимое объекта.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ObjectContent {
    Text(TextObject),
    Shape(ShapeObject),
    Image(ImageObject),
    Video(VideoObject),
    WebVideo(crate::WebVideoObject),
    LiveVideo(crate::LiveVideoObject),
    /// «Галерея изображений».
    Gallery(crate::GalleryObject),
    Audio(AudioObject),
    Table(TableObject),
    Group(GroupObject),
    Chart(ChartObject),
}

/// Роль заполнителя из макета (как «Заголовок» и «Основной текст» в Keynote).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PlaceholderKind {
    Title,
    Subtitle,
    Body,
    /// Номер слайда: текст заполнителя при показе заменяется номером.
    SlideNumber,
    Media,
    /// Живое видео с камеры (макеты «видео» у Keynote). Само видео с камеры пока не
    /// показывается: на его месте карточка «Камера по умолчанию / Видео выключено».
    LiveVideo,
}

/// Ссылка объекта («Формат › Добавить ссылку», Cmd‑K): куда ведёт щелчок по нему в показе.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
#[ts(export)]
pub enum ObjectLink {
    /// «Следующий слайд» — так Keynote ставит ссылку по Cmd‑K.
    NextSlide,
    PreviousSlide,
    FirstSlide,
    LastSlide,
    /// «Последний просмотренный слайд»: назад по истории показа.
    LastViewedSlide,
    /// «Слайд [номер]»: слайд по id — ссылка идёт за ним, когда слайды переставляют.
    Slide { slide: SlideId },
    /// «Завершение слайд‑шоу».
    EndShow,
    /// «Веб‑страница»: адрес как его ввели («example.com»); пустой — ссылка ещё не задана.
    WebPage { url: String },
    /// «E‑mail»: «Кому» и необязательная «Тема».
    Email {
        to: String,
        #[serde(default)]
        subject: String,
    },
    /// «Номер телефона».
    Phone { number: String },
}

/// Объект на слайде.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SlideObject {
    pub id: ObjectId,
    /// Имя для людей и агентов («Логотип», «График продаж»).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    pub frame: Frame,
    #[serde(default = "full_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shadow: Option<Shadow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub placeholder: Option<PlaceholderKind>,
    /// Зеркально по горизонтали (слева направо).
    #[serde(default)]
    pub flip_horizontal: bool,
    /// Зеркально по вертикали (сверху вниз).
    #[serde(default)]
    pub flip_vertical: bool,
    /// «Сохранять пропорции» при изменении размера.
    #[serde(default)]
    pub lock_aspect: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reflection: Option<Reflection>,
    /// «Заголовок» объекта.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub title: Option<ObjectTitle>,
    /// «Подпись» объекта: текст под ним (ниже заголовка, если тот тоже внизу).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub caption: Option<TextContent>,
    /// Ссылка: щелчок по объекту в показе ведёт туда.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub link: Option<ObjectLink>,
    pub content: ObjectContent,
}


fn full_opacity() -> f64 {
    1.0
}

impl SlideObject {
    pub fn new(frame: Frame, content: ObjectContent) -> Self {
        // Как в Keynote: у картинки, фильма, веб-видео и видеотрансляции (кроме «Настроить») «Сохранять пропорции» включено сразу.
        let lock_aspect = matches!(
            content,
            ObjectContent::Image(_)
                | ObjectContent::Video(_)
                | ObjectContent::WebVideo(_)
                | ObjectContent::LiveVideo(_)
                | ObjectContent::Gallery(_)
        );
        Self {
            id: ObjectId::random(),
            name: None,
            frame,
            opacity: 1.0,
            locked: false,
            shadow: None,
            placeholder: None,
            flip_horizontal: false,
            flip_vertical: false,
            lock_aspect,
            reflection: None,
            title: None,
            caption: None,
            link: None,
            content,
        }
    }

    pub fn text(frame: Frame, text: TextContent) -> Self {
        Self::new(frame, ObjectContent::Text(TextObject { text, fill: Fill::None, stroke: None }))
    }

    pub fn shape(frame: Frame, geometry: ShapeGeometry, fill: Fill) -> Self {
        Self::new(frame, ObjectContent::Shape(ShapeObject { geometry, fill, stroke: None, text: None, connection: None }))
    }

    pub fn image(frame: Frame, media: MediaId) -> Self {
        Self::new(frame, ObjectContent::Image(ImageObject::new(media)))
    }

    pub fn video(frame: Frame, video: VideoObject) -> Self {
        Self::new(frame, ObjectContent::Video(video))
    }

    pub fn web_video(frame: Frame, web_video: crate::WebVideoObject) -> Self {
        Self::new(frame, ObjectContent::WebVideo(web_video))
    }

    pub fn live_video(frame: Frame, live_video: crate::LiveVideoObject) -> Self {
        Self::new(frame, ObjectContent::LiveVideo(live_video))
    }

    pub fn gallery(frame: Frame, gallery: crate::GalleryObject) -> Self {
        Self::new(frame, ObjectContent::Gallery(gallery))
    }

    pub fn audio(frame: Frame, audio: AudioObject) -> Self {
        Self::new(frame, ObjectContent::Audio(audio))
    }

    /// Копия заполнителя макета для слайда, как в Keynote: тот же вид и стиль,
    /// но без текста. Текст макета — подсказка («Заголовок слайда»): её рисует
    /// только холст редактора. Номер слайда сохраняет «#».
    pub fn placeholder_copy(&self) -> SlideObject {
        let mut o = self.clone();
        if o.placeholder.is_some() && o.placeholder != Some(PlaceholderKind::SlideNumber) {
            if let Some(t) = o.text_content_mut() {
                t.body.clear_keeping_style();
            }
        }
        o
    }

    /// Пустой текстовый блок (не заполнитель): как у Keynote, на холсте в нём видна подсказка
    /// «Текст», а миниатюры, показ и выгрузка её не рисуют.
    pub fn is_empty_text_box(&self) -> bool {
        self.placeholder.is_none() && matches!(&self.content, ObjectContent::Text(t) if t.text.role == TextRole::TextBox && t.text.body.is_empty())
    }

    /// Пустой заполнитель: на холсте вместо него видна подсказка макета.
    pub fn is_empty_placeholder(&self) -> bool {
        self.placeholder.is_some_and(|k| k != PlaceholderKind::SlideNumber) && self.text_content().is_some_and(|t| t.body.is_empty())
    }

    /// Заполнитель-картинка, в который картинку ещё не поставили: на холсте
    /// у него кнопка выбора картинки, а щелчок или перетаскивание картинки его заменяют.
    pub fn is_empty_media_placeholder(&self) -> bool {
        self.placeholder == Some(PlaceholderKind::Media) && !matches!(self.content, ObjectContent::Image(_))
    }

    /// Поставить картинку в рамку объекта, как «Заменить изображение» в Keynote:
    /// рамка та же, картинка её заполняет (лишнее обрезается). Обводка и описание
    /// прежней картинки сохраняются.
    pub fn place_image(&mut self, media: MediaId, pixel_size: Option<(u32, u32)>) {
        let aspect = pixel_size.filter(|(w, h)| *w > 0 && *h > 0).map(|(w, h)| w as f64 / h as f64);
        let crop = aspect.and_then(|a| Crop::cover(self.frame.width, self.frame.height, a));
        let (stroke, description) = match &self.content {
            ObjectContent::Image(i) => (i.stroke.clone(), i.description.clone()),
            other => {
                // Новая картинка в рамке не-картинки — с «Сохранять пропорции», как любая вставленная.
                self.lock_aspect = true;
                // Обводка заполнителя-фото переходит на картинку, как у Keynote (белая рамка «Брифинга»).
                let stroke = match other {
                    ObjectContent::Shape(s) if self.placeholder == Some(PlaceholderKind::Media) => s.stroke.clone(),
                    _ => None,
                };
                (stroke, String::new())
            }
        };
        self.content = ObjectContent::Image(ImageObject { crop, stroke, description, ..ImageObject::new(media) });
    }

    /// Рамка картинки сменила пропорции (смена макета): обрезка «заполнить»
    /// пересчитывается под новую рамку. Пропорции картинки восстанавливаются
    /// из прежней рамки и прежней обрезки: видимая часть повторяла рамку.
    pub fn refit_image_crop(&mut self, old_frame: &Frame) {
        let ObjectContent::Image(img) = &mut self.content else { return };
        if old_frame.width <= 0.0 || old_frame.height <= 0.0 || (old_frame.width == self.frame.width && old_frame.height == self.frame.height) {
            return;
        }
        let c = img.crop.unwrap_or(Crop { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 });
        let (vw, vh) = (1.0 - c.left - c.right, 1.0 - c.top - c.bottom);
        if vw <= 0.0 || vh <= 0.0 {
            return;
        }
        let aspect = old_frame.width / old_frame.height * vh / vw;
        img.crop = Crop::cover(self.frame.width, self.frame.height, aspect);
    }

    /// Текст объекта, если он есть (текстовый блок или фигура с текстом).
    pub fn text_content(&self) -> Option<&TextContent> {
        match &self.content {
            ObjectContent::Text(t) => Some(&t.text),
            ObjectContent::Shape(s) => s.text.as_ref(),
            _ => None,
        }
    }

    pub fn text_content_mut(&mut self) -> Option<&mut TextContent> {
        match &mut self.content {
            ObjectContent::Text(t) => Some(&mut t.text),
            ObjectContent::Shape(s) => s.text.as_mut(),
            _ => None,
        }
    }

    /// Медиафайлы, на которые ссылается объект.
    pub fn media_refs(&self) -> Vec<&MediaId> {
        let mut out = Vec::new();
        match &self.content {
            ObjectContent::Image(i) => {
                out.push(&i.media);
                if let Some(original) = &i.original_media {
                    out.push(original);
                }
            }
            ObjectContent::Video(v) => {
                out.push(&v.media);
                if let Some(p) = &v.poster {
                    out.push(p);
                }
            }
            ObjectContent::WebVideo(wv) => {
                if let Some(p) = &wv.poster {
                    out.push(p);
                }
            }
            ObjectContent::LiveVideo(lv) => {
                if let Some(Fill::Image { media, .. }) = &lv.background {
                    out.push(media);
                }
            }
            ObjectContent::Gallery(g) => out.extend(g.images.iter().map(|i| &i.media)),
            ObjectContent::Audio(a) => out.push(&a.media),
            ObjectContent::Shape(s) => {
                if let Fill::Image { media, .. } = &s.fill {
                    out.push(media)
                }
                out.extend(s.text.iter().flat_map(|t| t.bullet_media()));
            }
            ObjectContent::Text(t) => {
                if let Fill::Image { media, .. } = &t.fill {
                    out.push(media)
                }
                out.extend(t.text.bullet_media());
            }
            ObjectContent::Group(g) => {
                for o in &g.objects {
                    out.extend(o.media_refs());
                }
            }
            ObjectContent::Chart(_) => {}
            ObjectContent::Table(t) => {
                for row in &t.rows {
                    for c in &row.cells {
                        if let Fill::Image { media, .. } = &c.fill {
                            out.push(media)
                        }
                        out.extend(c.text.bullet_media());
                    }
                }
            }
        }
        out
    }
}
