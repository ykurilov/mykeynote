//! Диаграмма, как «Диаграмма» Keynote: вид, данные из окна «Править данные»
//! (строки — категории, столбцы — серии), цвета серий и легенда.
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Color, DashStyle, LineEnd, Stroke};

/// Плоские виды диаграмм Keynote (вкладка «2D»).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ChartKind {
    /// Столбцы.
    Column,
    /// Полосы (горизонтальные столбцы).
    Bar,
    /// Линии.
    Line,
    /// Области.
    Area,
    /// Круговая: первая серия по категориям.
    Pie,
    /// Кольцевая.
    Donut,
    /// Столбцы с накоплением: серии одна над другой.
    StackedColumn,
    /// Полосы с накоплением.
    StackedBar,
    /// Области с накоплением.
    StackedArea,
    /// Точечная («2D‑рассеивания»): у каждой точки X и Y, ось X числовая.
    Scatter,
    /// Пузырьковая («2D‑пузырьковая»): точки по X и Y, площадь пузыря — по размеру точки.
    Bubble,
    /// Смешанная («2D‑смешанная»): у каждой серии свой «Тип серии» — столбцы, линия или область.
    Mixed,
    /// Двухосная («2D‑двухосная»): как смешанная, и у каждой серии своя ось значений — левая Y1 или правая Y2.
    TwoAxis,
}

/// «Тип серии» смешанной диаграммы.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SeriesKind {
    Column,
    Line,
    Area,
}

/// Ось значений серии двухосной диаграммы: левая Y1 или правая Y2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum SeriesAxis {
    Primary,
    Secondary,
}

impl ChartKind {
    /// Круговая или кольцевая: без осей.
    pub fn round(self) -> bool {
        matches!(self, Self::Pie | Self::Donut)
    }
    /// Прямоугольники: столбцы и полосы, обычные и с накоплением.
    pub fn bars(self) -> bool {
        matches!(self, Self::Column | Self::Bar | Self::StackedColumn | Self::StackedBar)
    }
    /// Ось значений вдоль ширины: полосы.
    pub fn horizontal(self) -> bool {
        matches!(self, Self::Bar | Self::StackedBar)
    }
    /// Серии складываются: каждая стоит на сумме предыдущих.
    pub fn stacked(self) -> bool {
        matches!(self, Self::StackedColumn | Self::StackedBar | Self::StackedArea)
    }
    /// Рамка новой диаграммы Keynote на слайде 1920×1080 (x, y, ширина, высота; замер s37, s42):
    /// у линий и областей уже, у полос сдвинута вправо.
    pub fn new_frame(self) -> (f64, f64, f64, f64) {
        match self {
            Self::Line | Self::Area | Self::StackedArea => (178.0, 352.0, 1606.0, 456.0),
            Self::Bar | Self::StackedBar => (237.0, 352.0, 1563.0, 456.0),
            // Круговая и кольцевая — квадрат посередине слайда (s48).
            Self::Pie | Self::Donut => (689.0, 324.0, 542.0, 542.0),
            _ => (178.0, 352.0, 1647.0, 456.0),
        }
    }
    /// Области: обычные и с накоплением.
    pub fn area(self) -> bool {
        matches!(self, Self::Area | Self::StackedArea)
    }
    /// Точки по X и Y: ось X числовая вместо категорий.
    pub fn xy(self) -> bool {
        matches!(self, Self::Scatter | Self::Bubble)
    }
    /// Пузыри: у точки ещё и размер.
    pub fn bubbles(self) -> bool {
        matches!(self, Self::Bubble)
    }
}

/// Серия данных: имя (заголовок столбца в окне данных) и значения по категориям.
/// `None` — пустая ячейка.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChartSeries {
    pub name: String,
    pub values: Vec<Option<f64>>,
    /// X точек у точечной диаграммы, по порядку значений; пусто — 1, 2, 3…
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Option<f64>>>", optional)]
    pub x: Vec<Option<f64>>,
    /// Размеры пузырей пузырьковой по точкам; пусто — все пузыри одного размера.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<Option<f64>>>", optional)]
    pub sizes: Vec<Option<f64>>,
    /// «Тип серии» у смешанной; нет — первая серия линией, остальные столбцами, как у Keynote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<SeriesKind>,
    /// Ось серии у двухосной; нет — первая на Y1, остальные на Y2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub axis: Option<SeriesAxis>,
    /// «Подписи значений» вкладки «Серии»: где писать числа у столбцов и точек; нет — не писать.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub labels: Option<ValueLabelPosition>,
    /// «Тип данных» подписей значений серии.
    #[serde(default, skip_serializing_if = "NumberFormat::is_number")]
    #[ts(as = "Option<NumberFormat>", optional)]
    pub label_format: NumberFormat,
    /// Число в метках значений: «Десятичные знаки», вид минуса, «Разделитель тысяч», «Префикс», «Суффикс», «Автоподбор».
    #[serde(default, skip_serializing_if = "LabelNumber::is_default")]
    #[ts(as = "Option<LabelNumber>", optional)]
    pub label_number: LabelNumber,
    /// «Линии тренда»: «Тип тренда»; нет — без линии.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub trend: Option<TrendLine>,
    /// Настройки линии тренда: «Название», «Порядок», «Период», уравнение и R².
    #[serde(default, skip_serializing_if = "TrendOptions::is_default")]
    #[ts(as = "Option<TrendOptions>", optional)]
    pub trend_options: TrendOptions,
    /// «Погрешности»: какие планки; нет — без них.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error_bars: Option<ErrorBars>,
    /// Размер погрешностей: «Использовать», «Диапазон», «Автоподбор».
    #[serde(default, skip_serializing_if = "ErrorOptions::is_default")]
    #[ts(as = "Option<ErrorOptions>", optional)]
    pub error_options: ErrorOptions,
    /// «Погрешности оси X» у рассеивания (у неё «Погрешности» выше — по оси Y); нет — без них.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub x_error_bars: Option<ErrorBars>,
    /// Размер погрешностей оси X.
    #[serde(default, skip_serializing_if = "ErrorOptions::is_default")]
    #[ts(as = "Option<ErrorOptions>", optional)]
    pub x_error_options: ErrorOptions,
    /// «Символы данных»: «Тип символа»; нет — у рассеивания кружок, у линейной и площадной «Нет», как у Keynote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub symbol: Option<DataSymbol>,
    /// Размер символа — поперечник в единицах слайда; нет — «Авто».
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub symbol_size: Option<f64>,
    /// «Соедин. линии»: точки по порядку данных прямыми или кривой; нет — у рассеивания без линий, у линейной прямая.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub connect: Option<ConnectLine>,
    /// «Показать названия серий данных» у меток рассеивания и пузырьковой: имя серии у каждой точки.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub name_labels: bool,
    /// Толщина линии серии (линейная, смешанная, рассеивание); нет — стандартная толщина.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub line_width: Option<f64>,
}

/// Поперечник символа «Авто» в единицах слайда — как кружки Keynote (замер s31: 14 px на 2x при 54 %).
pub const AUTO_SYMBOL_SIZE: f64 = 13.0;

/// «Тип символа» точек рассеивания, пункты меню Keynote (замер s32).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum DataSymbol {
    /// «Нет»: точки не рисуются.
    None,
    Circle,
    Triangle,
    /// «Треугольник вниз вершиной».
    TriangleDown,
    Square,
    Diamond,
    /// «x».
    Cross,
    Plus,
}

/// «Соедин. линии» рассеивания: «Прямая» или «Кривая» (замер s32).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ConnectLine {
    Straight,
    Curved,
}

impl ChartSeries {
    /// Текст метки значения по «Типу данных» и числу меток серии.
    pub fn label_text(&self, v: f64) -> String {
        let n = &self.label_number;
        ValueAxis {
            number_format: self.label_format,
            decimals: n.decimals,
            thousands: n.thousands,
            negative_parens: n.negative_parens,
            prefix: n.prefix.clone(),
            suffix: n.suffix.clone(),
            ..ValueAxis::default()
        }
        .format(v)
    }
    /// X точки `i` точечной диаграммы: заданный или её номер с 1; пустая ячейка — нет точки.
    pub fn x_at(&self, i: usize) -> Option<f64> {
        if self.x.is_empty() { Some(i as f64 + 1.0) } else { self.x.get(i).copied().flatten() }
    }
    /// «Тип символа» точек: заданный или кружок.
    pub fn symbol_shape(&self) -> DataSymbol {
        self.symbol.unwrap_or(DataSymbol::Circle)
    }
    /// «Тип символа» точек линейной и площадной: заданный или «Нет».
    pub fn line_symbol(&self) -> DataSymbol {
        self.symbol.unwrap_or(DataSymbol::None)
    }
    /// «Соединит. линии» линейной: заданная или «Прямая».
    pub fn line_connect(&self) -> ConnectLine {
        self.connect.unwrap_or(ConnectLine::Straight)
    }
    /// Поперечник символа: заданный или «Авто».
    pub fn symbol_diameter(&self) -> f64 {
        self.symbol_size.filter(|d| *d > 0.0).unwrap_or(AUTO_SYMBOL_SIZE)
    }
    /// Размер пузыря точки `i`: заданный или 1; пустая ячейка — нет пузыря.
    pub fn size_at(&self, i: usize) -> Option<f64> {
        if self.sizes.is_empty() { Some(1.0) } else { self.sizes.get(i).copied().flatten() }
    }
}

/// Настройки «Линии тренда» под «Типом тренда», как у Keynote (замер s29).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct TrendOptions {
    /// «Название»: подпись у линии; нет — без подписи.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    /// «Порядок» полиномиальной линии: 2–6.
    #[ts(as = "Option<u8>", optional)]
    pub order: u8,
    /// «Период» скользящего среднего: число точек, 2 и больше.
    #[ts(as = "Option<u8>", optional)]
    pub period: u8,
    /// «Показывать уравнение».
    #[ts(as = "Option<bool>", optional)]
    pub equation: bool,
    /// «Показывать значение R²».
    #[ts(as = "Option<bool>", optional)]
    pub r_squared: bool,
    /// Цвет линии тренда; нет — цветом серии.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub color: Option<Color>,
    /// Толщина линии тренда; нет — стандартная (2 пт).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub width: Option<f64>,
}

impl Default for TrendOptions {
    fn default() -> Self {
        Self { name: None, order: 2, period: 2, equation: false, r_squared: false, color: None, width: None }
    }
}

impl TrendOptions {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// «Тип тренда» Keynote.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TrendLine {
    Linear,
    Logarithmic,
    /// «Полиномиальные»: второй степени.
    Polynomial,
    /// «Степенные».
    Power,
    /// «Экспоненциальные».
    Exponential,
    /// «Скользящие средние»: по двум точкам.
    MovingAverage,
}

/// «Погрешности» Keynote: какие планки рисовать.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ErrorBars {
    /// «Положительные и отрицательные».
    Both,
    Positive,
    Negative,
}

/// «Использовать» у погрешностей Keynote: от чего считается длина планки.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ErrorAmount {
    /// «Общее значение»: ± «Диапазон» в единицах оси.
    Fixed,
    /// «Проценты»: ± «Диапазон» % значения.
    Percent,
    /// «Стандартное отклон.»: ± «Диапазон» стандартных отклонений серии.
    StandardDeviation,
    /// «Стандартная ошибка»: ± «Диапазон» стандартных ошибок серии.
    StandardError,
}

/// Размер погрешностей под их видом, как у Keynote (замер s29): «Использовать», «Диапазон», «Автоподбор».
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ErrorOptions {
    #[ts(as = "Option<ErrorAmount>", optional)]
    pub amount_from: ErrorAmount,
    /// «Диапазон».
    #[ts(as = "Option<f64>", optional)]
    pub amount: f64,
    /// «Автоподбор».
    #[ts(as = "Option<bool>", optional)]
    pub autofit: bool,
}

impl Default for ErrorOptions {
    fn default() -> Self {
        Self { amount_from: ErrorAmount::Fixed, amount: 10.0, autofit: true }
    }
}

impl ErrorOptions {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Половина планки у значения `v` серии `values`.
    pub fn size(&self, v: f64, values: &[Option<f64>]) -> f64 {
        let spread = || {
            let xs: Vec<f64> = values.iter().flatten().copied().collect();
            let n = xs.len().max(1) as f64;
            let mean = xs.iter().sum::<f64>() / n;
            ((xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt(), n)
        };
        let a = self.amount.max(0.0);
        match self.amount_from {
            ErrorAmount::Fixed => a,
            ErrorAmount::Percent => v.abs() * a / 100.0,
            ErrorAmount::StandardDeviation => a * spread().0,
            ErrorAmount::StandardError => { let (s, n) = spread(); a * s / n.sqrt() }
        }
    }
}

/// Место подписи значения у столбца или точки (вкладка «Серии» Keynote).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ValueLabelPosition {
    /// «Снаружи»: над концом столбца (у линий — над точкой).
    Outside,
    /// «Сверху»: внутри у конца столбца.
    Inside,
    /// «По середине»: по центру столбца.
    Center,
    /// «Снизу»: внутри у основания столбца (у линий — под точкой).
    Bottom,
}

impl ValueLabelPosition {
    /// Место, которое Keynote ставит при включении меток: «Сверху».
    pub const KEYNOTE: Self = Self::Inside;
}

/// Число в метках значений серии, как у Keynote (замер s43): свои знаки, тысячи, минус, префикс и суффикс.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct LabelNumber {
    /// «Десятичные знаки»; нет — «Авто».
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub decimals: Option<u8>,
    /// «Разделитель тысяч».
    #[ts(as = "Option<bool>", optional)]
    pub thousands: bool,
    /// Вид минуса «(100)» вместо «-100».
    #[ts(as = "Option<bool>", optional)]
    pub negative_parens: bool,
    #[ts(as = "Option<String>", optional)]
    pub prefix: String,
    #[ts(as = "Option<String>", optional)]
    pub suffix: String,
    /// «Автоподбор»: число шире столбца уменьшается до его ширины.
    #[ts(as = "Option<bool>", optional)]
    pub autofit: bool,
}

impl Default for LabelNumber {
    fn default() -> Self {
        Self { decimals: None, thousands: true, negative_parens: false, prefix: String::new(), suffix: String::new(), autofit: true }
    }
}

impl LabelNumber {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChartObject {
    pub kind: ChartKind,
    /// Подписи категорий (строки окна данных).
    pub categories: Vec<String>,
    pub series: Vec<ChartSeries>,
    /// Цвета серий по порядку (у круговой — цвета долей); нет — цвета темы.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<Color>,
    /// «Легенда».
    #[serde(default)]
    pub legend: bool,
    /// Вид из вкладки «Диаграмма»: граница, шрифт, углы, зазоры, фон и обводка.
    #[serde(default, skip_serializing_if = "ChartLook::is_default")]
    #[ts(as = "Option<ChartLook>", optional)]
    pub look: ChartLook,
    /// Вкладка «Оси»: ось значений (Y) и ось категорий (X).
    #[serde(default, skip_serializing_if = "ChartAxes::is_default")]
    #[ts(as = "Option<ChartAxes>", optional)]
    pub axes: ChartAxes,
    /// Окно данных: серии в строках (как по умолчанию у Keynote) или в столбцах.
    #[serde(default, skip_serializing_if = "ChartDataOrientation::is_rows")]
    #[ts(as = "Option<ChartDataOrientation>", optional)]
    pub data_orientation: ChartDataOrientation,
    /// Вкладка «Сегменты» круговой и кольцевой; нет — без меток (диаграммы до неё и из чужих файлов).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub segments: Option<PieSegments>,
}

/// Вкладка Keynote «Сегменты» у круговой и кольцевой (замер s47, s48): метки долей, их число и место, сдвиг и поворот долей.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct PieSegments {
    /// «Названия точек данных»: имя категории у доли.
    pub names: bool,
    /// «Значения».
    pub values: bool,
    /// «Формат данных значений»: «Процентная» — доля от суммы.
    pub format: NumberFormat,
    /// Знаки, тысячи, минус, префикс и суффикс значений.
    pub number: LabelNumber,
    /// «Параметры меток › Расстояние от центра», % радиуса.
    pub label_distance: f64,
    /// «Позиция сегмента › Расстояние от центра», % радиуса: доли отодвигаются от середины.
    pub explode: f64,
    /// «Угол поворота», градусы против часовой стрелки.
    pub rotation: f64,
    /// «Линии выноски»: от края доли к метке, вынесенной наружу.
    pub leader: PieLeaderLines,
    /// Отдельный масштаб кегля подписей долей относительно `VALUE_LABEL_SIZE` (50 пт);
    /// `None` — общий `look.font_scale` диаграммы (легенда и оси остаются на своём масштабе).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label_font_scale: Option<f64>,
}

/// Вид линии выноски Keynote: «Прямая» — от края доли прямо к метке; «Косая» — по биссектрисе доли, затем вбок к метке.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LeaderKind {
    #[default]
    Straight,
    Angled,
}

/// Блок «Линии выноски» вкладки «Сегменты» (замер s48): галочка, вид, обводка и концы.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct PieLeaderLines {
    pub show: bool,
    pub kind: LeaderKind,
    pub stroke: Stroke,
    pub start: LineEnd,
    pub end: LineEnd,
}

impl Default for PieLeaderLines {
    /// Как у новой круговой Keynote: включены, «Прямая», чёрная сплошная 0,5 пт, без концов.
    fn default() -> Self {
        Self { show: true, kind: LeaderKind::Straight, stroke: Stroke { color: Color::rgb(0, 0, 0), width: 0.5, dash: DashStyle::Solid }, start: LineEnd::None, end: LineEnd::None }
    }
}

impl Default for PieSegments {
    /// Как у новой круговой Keynote: значения процентами без знаков после запятой, метки на 67 % радиуса.
    fn default() -> Self {
        Self { names: false, values: true, format: NumberFormat::Percent, number: LabelNumber { decimals: Some(0), ..LabelNumber::default() }, label_distance: 67.0, explode: 0.0, rotation: 0.0, leader: PieLeaderLines::default(), label_font_scale: None }
    }
}

impl PieSegments {
    /// Сегменты диаграммы без своих: всё как у Keynote, но метки выключены.
    pub fn unlabeled() -> Self {
        Self { values: false, ..Self::default() }
    }
    /// Текст метки доли со значением `v` из суммы `total`: имя и/или число строками; пусто — метки нет.
    pub fn label_lines(&self, name: &str, v: f64, total: f64) -> Vec<String> {
        let mut lines = Vec::new();
        if self.names && !name.is_empty() {
            lines.push(name.to_string());
        }
        if self.values {
            let shown = if self.format == NumberFormat::Percent && total > 0.0 { v / total * 100.0 } else { v };
            let n = &self.number;
            lines.push(ValueAxis { number_format: self.format, decimals: n.decimals, thousands: n.thousands, negative_parens: n.negative_parens, prefix: n.prefix.clone(), suffix: n.suffix.clone(), ..ValueAxis::default() }.format(shown));
        }
        lines
    }
}

/// Переключатель окна данных Keynote «Серии в строках» / «Серии в столбцах».
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ChartDataOrientation {
    #[default]
    Rows,
    Columns,
}

impl ChartDataOrientation {
    pub fn is_rows(&self) -> bool {
        *self == Self::Rows
    }
}

/// Оси диаграммы, как вкладка «Оси» Keynote.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartAxes {
    pub value: ValueAxis,
    pub category: CategoryAxis,
}

impl ChartAxes {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Ось значений («Значение (Y)»): масштаб, формат чисел, подписи, сетка, линия, название.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ValueAxis {
    /// «Название оси»; нет — не показывать.
    #[ts(optional)]
    pub title: Option<String>,
    /// «Подписи значений» на оси.
    pub labels: bool,
    /// «Основные линии сетки».
    pub gridlines: bool,
    /// «Линия оси».
    pub axis_line: bool,
    /// «Мин.» и «Макс.»; нет — подбирается по данным.
    #[ts(optional)]
    pub min: Option<f64>,
    #[ts(optional)]
    pub max: Option<f64>,
    /// «Основные шаги»: число делений; нет — подбирается.
    #[ts(optional)]
    pub steps: Option<u32>,
    /// «Формат значений»: знаков после запятой (нет — сколько нужно), разделитель разрядов, префикс и суффикс.
    #[ts(optional)]
    pub decimals: Option<u8>,
    pub thousands: bool,
    pub prefix: String,
    pub suffix: String,
    /// «Показывать минимальное значение»: подпись у нижнего деления.
    pub show_min: bool,
    /// «Второстепенные» деления: столько неосновных линий в каждом шаге.
    pub minor_steps: u32,
    /// «Неосновные линии сетки».
    pub minor_gridlines: bool,
    /// «Шкала оси»: линейная или логарифмическая.
    pub scale: AxisScale,
    /// «Тип данных» меток значений.
    pub number_format: NumberFormat,
    /// «Стиль отрицательных чисел»: (100) вместо -100.
    pub negative_parens: bool,
    /// «Угол метки».
    pub label_angle: LabelAngle,
    /// Вид «Основных» и «Неосновных линий сетки»: тип линии, цвет, толщина, тень.
    pub grid: GridLine,
    pub minor_grid: GridLine,
    /// «Деления» у оси.
    pub ticks: TickMarks,
    /// «Базовые линии»: поперёк области построения на уровне среднего, медианы, минимума, максимума или своего значения.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[ts(as = "Option<Vec<ReferenceLine>>", optional)]
    pub reference_lines: Vec<ReferenceLine>,
}

/// Пункт меню «Добавить базовую линию» Keynote.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ReferenceKind {
    Average,
    Median,
    Minimum,
    Maximum,
    /// «Пользовательский»: своё значение.
    Custom,
}

impl ReferenceKind {
    /// Название линии по умолчанию — как пункт меню.
    pub fn label(self) -> &'static str {
        match self {
            Self::Average => "Среднее",
            Self::Median => "Медиана",
            Self::Minimum => "Минимум",
            Self::Maximum => "Максимум",
            Self::Custom => "Пользовательский",
        }
    }
}

/// Базовая линия: вид, название, «Показать название:», «Показать значение:» и значение своей линии.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceLine {
    pub kind: ReferenceKind,
    pub name: String,
    pub show_name: bool,
    pub show_value: bool,
    /// Значение линии «Пользовательский»; у остальных считается по данным.
    #[serde(default)]
    pub value: f64,
    /// Стиль линии (цвет, толщина, пунктир); без него — чёрная 1,75 пт, как у Keynote по умолчанию.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stroke: Option<Stroke>,
    /// «Тень» базовой линии (флажок во вкладке «Базовая линия» Keynote).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(as = "Option<bool>", optional)]
    pub shadow: bool,
}

impl ReferenceLine {
    pub fn new(kind: ReferenceKind) -> Self {
        Self { kind, name: kind.label().to_string(), show_name: true, show_value: false, value: 0.0, stroke: None, shadow: false }
    }

    /// Уровень линии по всем значениям всех серий; без данных — нет.
    pub fn resolve(&self, c: &ChartObject) -> Option<f64> {
        if self.kind == ReferenceKind::Custom {
            return Some(self.value);
        }
        let mut v: Vec<f64> = c.series.iter().flat_map(|s| s.values.iter().flatten().copied()).filter(|v| v.is_finite()).collect();
        if v.is_empty() {
            return None;
        }
        v.sort_by(|a, b| a.total_cmp(b));
        let n = v.len();
        Some(match self.kind {
            ReferenceKind::Average => v.iter().sum::<f64>() / n as f64,
            ReferenceKind::Median => if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 },
            ReferenceKind::Minimum => v[0],
            ReferenceKind::Maximum => v[n - 1],
            ReferenceKind::Custom => unreachable!(),
        })
    }
}

/// «Тип данных» меток значений Keynote; «Нет» — `labels: false` («Создать пользовательский формат…» — нет).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum NumberFormat {
    #[default]
    Number,
    /// «Валюта»: знак и знаков после запятой — по региону документа («₽», два знака).
    Currency,
    /// «Процентная»: значение со знаком «%».
    Percent,
    /// «Дробь»: целая часть и дробь со знаменателем до 9.
    Fraction,
    /// «Научное»: 1,50E+3.
    Scientific,
}

impl NumberFormat {
    pub fn is_number(&self) -> bool {
        *self == Self::Number
    }
}

/// «Угол метки» Keynote («Пользовательский» — нет).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LabelAngle {
    #[default]
    Horizontal,
    LeftVertical,
    LeftDiagonal,
    RightDiagonal,
    RightVertical,
}

impl LabelAngle {
    /// Поворот подписи в градусах (против часовой — минус).
    pub fn degrees(self) -> f32 {
        match self {
            Self::Horizontal => 0.0,
            Self::LeftVertical => -90.0,
            Self::LeftDiagonal => -45.0,
            Self::RightDiagonal => 45.0,
            Self::RightVertical => 90.0,
        }
    }
}

/// «Тип линии» сетки Keynote; «Нет» — линии сетки выключены.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LineStyle {
    /// «Сплошная обводка».
    #[default]
    Solid,
    /// «Обводка из средних тире».
    Dash,
    /// «Обводка из закругленных тире».
    RoundDash,
}

/// Вид линий сетки: тип, цвет (нет — серый по тексту темы), толщина в пт и «Тень».
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct GridLine {
    pub style: LineStyle,
    #[ts(optional)]
    pub color: Option<Color>,
    pub width: f64,
    pub shadow: bool,
}

impl Default for GridLine {
    fn default() -> Self {
        Self { style: LineStyle::Solid, color: None, width: 1.0, shadow: false }
    }
}

/// «Деления» оси Keynote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TickMarks {
    #[default]
    None,
    Inside,
    Center,
    Outside,
}

/// «Метки категорий» Keynote: какие подписи писать («Нет» — `labels: false`;
/// «Интервалы пользовательских категорий» — нет).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CategoryLabels {
    /// «Автоподбор меток категорий»: тесные подписи прореживаются.
    #[default]
    Auto,
    /// «Показать все метки категорий».
    All,
    /// «Показать последнюю категорию»: автоподбор и всегда последняя.
    Last,
}

/// «Шкала оси» Keynote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AxisScale {
    #[default]
    Linear,
    Logarithmic,
}

impl Default for ValueAxis {
    fn default() -> Self {
        Self { title: None, labels: true, gridlines: true, axis_line: false, min: None, max: None, steps: None, decimals: None, thousands: false, prefix: String::new(), suffix: String::new(), show_min: true, minor_steps: 1, minor_gridlines: false, scale: AxisScale::Linear, number_format: NumberFormat::Number, negative_parens: false, label_angle: LabelAngle::Horizontal, grid: GridLine::default(), minor_grid: GridLine::default(), ticks: TickMarks::None, reference_lines: Vec::new() }
    }
}

/// Ось категорий («Категория (X)»): названия категорий, сетка, линия, название.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct CategoryAxis {
    #[ts(optional)]
    pub title: Option<String>,
    /// «Названия категорий».
    pub labels: bool,
    pub gridlines: bool,
    pub axis_line: bool,
    /// «Названия серий»: имя серии под каждым столбцом.
    pub series_names: bool,
    /// «Метки категорий»: автоподбор, все или с последней.
    pub label_mode: CategoryLabels,
    pub label_angle: LabelAngle,
    /// Вид «Линий сетки» между категориями.
    pub grid: GridLine,
    pub ticks: TickMarks,
}

impl Default for CategoryAxis {
    fn default() -> Self {
        Self { title: None, labels: true, gridlines: false, axis_line: true, series_names: false, label_mode: CategoryLabels::Auto, label_angle: LabelAngle::Horizontal, grid: GridLine::default(), ticks: TickMarks::None }
    }
}

impl ValueAxis {
    /// Число по «Типу данных» и «Формату значений» оси: «1 234,5», префикс и суффикс.
    pub fn format(&self, v: f64) -> String {
        let body = match self.number_format {
            NumberFormat::Scientific => scientific(v, self.decimals.unwrap_or(2)),
            NumberFormat::Fraction => fraction(v),
            NumberFormat::Number | NumberFormat::Percent => self.grouped(v.abs(), self.decimals),
            NumberFormat::Currency => self.grouped(v.abs(), Some(self.decimals.unwrap_or(crate::locale::current_currency().digits))),
        };
        let body = match self.number_format {
            NumberFormat::Currency => format!("{body}\u{a0}{}", crate::locale::current_currency().symbol),
            NumberFormat::Percent => format!("{body}\u{a0}%"),
            _ => body,
        };
        let signed = matches!(self.number_format, NumberFormat::Number | NumberFormat::Currency | NumberFormat::Percent) && v < 0.0 && body.chars().any(|c| c.is_ascii_digit() && c != '0');
        let body = match (signed, self.negative_parens) {
            (true, true) => format!("({body})"),
            (true, false) => format!("-{body}"),
            _ => body,
        };
        format!("{}{body}{}", self.prefix, self.suffix)
    }

    /// Неотрицательное число: знаки после запятой (нет — сколько нужно, до двух), разделитель разрядов.
    fn grouped(&self, v: f64, decimals: Option<u8>) -> String {
        let body = match decimals {
            // Обычное округление half-away-from-zero, как у Keynote (7,5 → 8, 22,5 → 23, 1,005 → 1,01).
            Some(d) => crate::table::format_fixed_half_away(v, d as usize),
            None => plain_dot(v),
        };
        let (int, frac) = match body.split_once('.') {
            Some((i, f)) => (i.to_string(), Some(f.to_string())),
            None => (body, None),
        };
        let plain = frac.as_ref().map_or(int.clone(), |f| format!("{int}.{f}"));
        if let Some(s) = crate::locale::number_text(&plain, self.thousands) {
            return s;
        }
        let int = if self.thousands { group_thousands(&int) } else { int };
        match frac {
            Some(f) => format!("{int},{f}"),
            None => int,
        }
    }
}

/// Целое — без дробной части, иначе до двух знаков без хвостовых нулей, через точку.
fn plain_dot(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = crate::table::format_fixed_half_away(v, 2);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// 1,50E+3: мантисса с `d` знаками и порядок.
fn scientific(v: f64, d: u8) -> String {
    if v == 0.0 {
        let zero = crate::table::format_fixed_half_away(0.0, d as usize);
        return format!("{}E+0", crate::locale::number_text(&zero, false).unwrap_or_else(|| zero.replace('.', ",")));
    }
    let mut exp = v.abs().log10().floor() as i32;
    let mut m = v / 10f64.powi(exp);
    let mut mantissa = crate::table::format_fixed_half_away(m, d as usize);
    if mantissa.trim_start_matches('-').starts_with("10") {
        exp += 1;
        m /= 10.0;
        mantissa = crate::table::format_fixed_half_away(m, d as usize);
    }
    let sign = if exp < 0 { '-' } else { '+' };
    let mantissa = crate::locale::number_text(&mantissa, false).unwrap_or_else(|| mantissa.replace('.', ","));
    format!("{mantissa}E{sign}{}", exp.abs())
}

/// «2 1/2»: целая часть и ближайшая дробь со знаменателем до 9.
fn fraction(v: f64) -> String {
    let neg = v < 0.0;
    let a = v.abs();
    let mut whole = a.trunc();
    let rest = a - whole;
    let (mut num, mut den) = (0u32, 1u32);
    let mut best = rest;
    for d in 2..=9u32 {
        let n = (rest * d as f64).round() as u32;
        let err = (rest - n as f64 / d as f64).abs();
        if err < best - 1e-12 {
            (num, den, best) = (n, d, err);
        }
    }
    if rest > 0.5 && (1.0 - rest) < best {
        (num, den) = (0, 1);
        whole += 1.0;
    }
    if num == den {
        whole += 1.0;
        num = 0;
    }
    let sign = if neg { "-" } else { "" };
    match (whole as i64, num) {
        (w, 0) => format!("{sign}{w}"),
        (0, n) => format!("{sign}{n}/{den}"),
        (w, n) => format!("{sign}{w} {n}/{den}"),
    }
}

fn group_thousands(int: &str) -> String {
    let (sign, digits) = int.strip_prefix('-').map_or(("", int), |d| ("-", d));
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('\u{a0}');
        }
        out.push(ch);
    }
    format!("{sign}{out}")
}

/// Настройки вида диаграммы, как вкладка «Диаграмма» Keynote.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
pub struct ChartLook {
    /// «Граница»: рамка вокруг области построения.
    pub border: bool,
    /// «Шрифт диаграммы»; нет — шрифт темы.
    #[ts(optional)]
    pub font_family: Option<String>,
    pub bold: bool,
    pub italic: bool,
    /// Насыщенность шрифта подписей из файла (100..900); `None` — наследовать от темы.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub font_weight: Option<u16>,
    /// Множитель кегля подписей (кнопки «A» и «A» Keynote).
    pub font_scale: f64,
    /// «Закругленные углы»: 0..1, 1 — радиус в половину ширины столбца.
    pub corner_radius: f64,
    /// «Только внешние углы».
    pub outer_corners_only: bool,
    /// «Зазоры»: между столбцами серии и между наборами, доля ширины столбца.
    pub bar_gap: f64,
    pub set_gap: f64,
    /// «Стиль фона и границ»: заливка и обводка всей диаграммы.
    #[ts(optional)]
    pub background: Option<Color>,
    #[ts(optional)]
    pub stroke: Option<Stroke>,
    /// «Данные пузырька» пузырьковой: «Представлять значения размеров, используя:» площадь или диаметр.
    pub bubble_size: BubbleSize,
    /// «Показывать отрицательные пузырьки»: пузыри с размером меньше нуля — контуром.
    pub negative_bubbles: bool,
}

/// Чем пузырь передаёт размер: площадью (как у Keynote по умолчанию) или диаметром.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BubbleSize {
    #[default]
    Area,
    Diameter,
}

impl Default for ChartLook {
    fn default() -> Self {
        Self {
            border: false,
            font_family: None,
            bold: false,
            italic: false,
            font_weight: None,
            font_scale: 1.0,
            corner_radius: 0.0,
            outer_corners_only: false,
            bar_gap: 0.1,
            set_gap: 0.4,
            background: None,
            stroke: None,
            bubble_size: BubbleSize::Area,
            negative_bubbles: false,
        }
    }
}

impl ChartLook {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

impl ChartObject {
    /// Кнопка окна данных Keynote «Серии в строках/столбцах»: таблица остаётся,
    /// а категории и серии меняются местами. Подписи значений серий сбрасываются.
    pub fn set_data_orientation(&mut self, to: ChartDataOrientation) {
        if self.data_orientation == to {
            return;
        }
        let names: Vec<String> = self.series.iter().map(|s| s.name.clone()).collect();
        let series = self
            .categories
            .iter()
            .enumerate()
            .map(|(k, name)| ChartSeries { name: name.clone(), values: self.series.iter().map(|s| s.values.get(k).copied().flatten()).collect(), labels: None, ..Default::default() })
            .collect();
        self.categories = names;
        self.series = series;
        self.data_orientation = to;
    }

    /// Диаграмма по умолчанию, как новая диаграмма Keynote: 4 месяца, 2 серии; круговая и кольцевая —
    /// 6 месяцев одной серии с долями Keynote (s48: 35, 29, 11, 10, 8 и 7 %) и метками процентов.
    pub fn sample(kind: ChartKind) -> Self {
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let series = |name: &str, v: &[f64]| ChartSeries { name: name.into(), values: v.iter().map(|x| Some(*x)).collect(), labels: None, ..Default::default() };
        let round = kind.round();
        Self {
            kind,
            categories: if round { names(&["Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь"]) } else { names(&["Апрель", "Май", "Июнь", "Июль"]) },
            series: if round {
                vec![series("Область 1", &[35.0, 29.0, 11.0, 10.0, 8.0, 7.0])]
            } else {
                vec![series("Область 1", &[17.0, 26.0, 53.0, 96.0]), series("Область 2", &[55.0, 43.0, 70.0, 58.0])]
            },
            colors: Vec::new(),
            // У новой диаграммы Keynote легенда выключена у всех типов, и у круговой тоже (s42).
            legend: false,
            look: ChartLook::default(),
            axes: ChartAxes::default(),
            data_orientation: ChartDataOrientation::Rows,
            segments: round.then(PieSegments::default),
        }
    }

    /// «Сегменты» круговой: свои или без меток.
    /// «Сегменты» для показа; «Расстояние от центра» из старых файлов — в пределах Keynote 30–200 % (замер s56).
    pub fn pie_segments(&self) -> PieSegments {
        let mut s = self.segments.clone().unwrap_or_else(PieSegments::unlabeled);
        s.label_distance = s.label_distance.clamp(30.0, 200.0);
        s
    }

    /// Наибольший X точек (0, если точек нет).
    pub fn max_x(&self) -> f64 {
        self.series.iter().flat_map(|s| (0..s.values.len()).filter(|i| s.values[*i].is_some()).filter_map(|i| s.x_at(i))).fold(0.0_f64, f64::max)
    }

    /// Как рисуется серия `s`: у смешанной — её «Тип серии» (по умолчанию, как у Keynote, первая линией, остальные столбцами), у остальных — вид диаграммы.
    pub fn series_kind(&self, s: usize) -> ChartKind {
        if !matches!(self.kind, ChartKind::Mixed | ChartKind::TwoAxis) {
            return self.kind;
        }
        let default = if s == 0 { SeriesKind::Line } else { SeriesKind::Column };
        match self.series.get(s).and_then(|x| x.kind).unwrap_or(default) {
            SeriesKind::Column => ChartKind::Column,
            SeriesKind::Line => ChartKind::Line,
            SeriesKind::Area => ChartKind::Area,
        }
    }

    /// Серия `s` на правой оси Y2: только у двухосной.
    pub fn on_secondary(&self, s: usize) -> bool {
        self.kind == ChartKind::TwoAxis && self.series.get(s).and_then(|x| x.axis).unwrap_or(if s == 0 { SeriesAxis::Primary } else { SeriesAxis::Secondary }) == SeriesAxis::Secondary
    }

    /// Наибольшее значение серий правой оси Y2 (0, если их нет).
    pub fn max_secondary(&self) -> f64 {
        self.series.iter().enumerate().filter(|(s, _)| self.on_secondary(*s)).flat_map(|(_, x)| x.values.iter().flatten()).fold(0.0_f64, |m, v| m.max(*v))
    }

    /// Наибольший размер пузыря среди точек со значением (0, если пузырей нет).
    pub fn max_size(&self) -> f64 {
        let negative = self.look.negative_bubbles;
        self.series.iter().flat_map(|s| (0..s.values.len()).filter(|i| s.values[*i].is_some()).filter_map(|i| s.size_at(i))).map(|v| if negative { v.abs() } else { v }).fold(0.0_f64, f64::max)
    }

    /// Наибольшее значение среди серий (0, если данных нет); с накоплением — наибольшая сумма по категории.
    pub fn max_value(&self) -> f64 {
        if self.kind.stacked() {
            let n = self.series.iter().map(|s| s.values.len()).max().unwrap_or(0);
            return (0..n)
                .map(|i| self.series.iter().filter_map(|s| s.values.get(i).copied().flatten()).filter(|v| *v > 0.0).sum::<f64>())
                .fold(0.0_f64, f64::max);
        }
        // У двухосной шкала Y1 — только по сериям левой оси.
        self.series.iter().enumerate().filter(|(s, _)| !self.on_secondary(*s)).flat_map(|(_, x)| x.values.iter().flatten()).fold(0.0_f64, |m, v| m.max(*v))
    }
}
