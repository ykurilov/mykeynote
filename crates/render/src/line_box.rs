//! Высота строки и место её базовой линии, как у Keynote (замеры T2–T4 ветки text-top-h).
//!
//! Одна формула для всех: вёрстка текста, поле ввода (через команду редактора), автоподбор,
//! замер текста для агента и экспорт «Не менее» в PPTX.
//!
//! Keynote берёт подъём, спуск и зазор строки шрифта (таблица hhea) и округляет каждый до точки:
//! одинарная строка — их сумма. Базовая линия — на точный спуск и зазор выше низа строки
//! и ещё на полточки ниже. «Строки ×N» растягивает подъём со спуском, зазор не множится.
//! Прибавка при N > 1 идёт под строку (замеры T4, B4); убавка при N < 1 — сверху, а верхняя
//! строка колонки не ужимается (замеры Q30, Q38). Первая база от N не зависит (T4).
//! «Точно X»: строка X, база на 0,8·X от верха у любого шрифта, в том числе у первой строки.
use mk_model::{CharStyle, LineSpacingRule};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Подъём, спуск и зазор строки шрифта в долях кегля (спуск — вниз, положительный).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FontLineMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub gap: f32,
}

impl FontLineMetrics {
    /// Запасной путь для шрифта без подъёма и спуска: Helvetica Neue, шрифт Keynote по умолчанию.
    pub const FALLBACK: Self = Self { ascent: 0.952, descent: 0.213, gap: 0.028 };

    /// Метрики, по которым можно верстать: без подъёма и спуска — запасные, отрицательный зазор — ноль.
    pub fn usable(self) -> Self {
        let ok = |v: f32| v.is_finite() && v >= 0.0;
        if !(ok(self.ascent) && ok(self.descent)) || self.ascent + self.descent <= 0.0 {
            return Self::FALLBACK;
        }
        Self { gap: if ok(self.gap) { self.gap } else { 0.0 }, ..self }
    }
}

/// Строка: высота (шаг до следующей строки) и база от её верха, в точках.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct LineBox {
    pub height: f32,
    pub baseline: f32,
}

impl LineBox {
    /// Строка из кусков разных шрифтов и кеглей: база — по самому высокому подъёму,
    /// низ — по самому глубокому спуску.
    pub fn union(self, other: Self) -> Self {
        let baseline = self.baseline.max(other.baseline);
        let below = (self.height - self.baseline).max(other.height - other.baseline);
        Self { height: baseline + below, baseline }
    }
}

/// База одинарной строки ниже точной на полточки (замер T3: 0,46 ± 0,1 на 18 случаях).
const BASELINE_NUDGE: f32 = 0.5;
/// «Точно X»: база на этой доле X от верха строки, у любого шрифта (замер T4).
const EXACT_BASELINE: f32 = 0.8;

/// Где строка в колонке: верхняя или следующая за другой строкой.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinePlace {
    /// Верхняя строка колонки (первая строка текста или перенесённая в новую колонку).
    ColumnTop,
    /// Строка под другой строкой.
    Next,
}

/// Строка шрифта `metrics` кеглем `size` по правилу интервала абзаца
/// (`value` — множитель или точки, как в стиле абзаца, уже с автоподбором).
pub fn line_box(metrics: FontLineMetrics, size: f32, rule: LineSpacingRule, value: f32, place: LinePlace) -> LineBox {
    let m = metrics.usable();
    let size = if size.is_finite() { size.max(0.0) } else { 0.0 };
    // Множитель или точки из файла и инспектора: не число и минус — ноль.
    let value = if value.is_finite() { value.max(0.0) } else { 0.0 };
    let (ascent, descent, gap) = ((m.ascent * size).round(), (m.descent * size).round(), (m.gap * size).round());
    let natural = LineBox { height: ascent + descent + gap, baseline: ascent + descent + gap - (m.descent + m.gap) * size + BASELINE_NUDGE };
    let exact = |x: f32| LineBox { height: x, baseline: EXACT_BASELINE * x + BASELINE_NUDGE };
    match rule {
        LineSpacingRule::Multiple => {
            let height = value * (ascent + descent) + gap;
            let shrink = (natural.height - height).max(0.0);
            match place {
                LinePlace::ColumnTop => LineBox { height: height.max(natural.height), baseline: natural.baseline },
                LinePlace::Next => LineBox { height, baseline: natural.baseline - shrink },
            }
        }
        LineSpacingRule::Exactly => exact(value),
        LineSpacingRule::AtLeast if value > natural.height => exact(value),
        LineSpacingRule::AtLeast => natural,
    }
}

/// Одинарная строка шрифта: её высота — «естественная» для «Не менее» и подсказок инспектора.
pub fn natural_line_height(metrics: FontLineMetrics, size: f32) -> f32 {
    line_box(metrics, size, LineSpacingRule::Multiple, 1.0, LinePlace::ColumnTop).height
}

/// Множитель «Строки ×N», при котором строка под строкой — `height` точек (обратное к line_box:
/// растягиваются подъём со спуском, зазор — нет). Пересчёт «Точно/Не менее» → «Строки» в инспекторе.
pub fn line_multiple_for_height(metrics: FontLineMetrics, size: f32, height: f32) -> f32 {
    let m = metrics.usable();
    let size = if size.is_finite() { size.max(0.0) } else { 0.0 };
    let stretched = (m.ascent * size).round() + (m.descent * size).round();
    if stretched <= 0.0 || !height.is_finite() {
        return 1.0;
    }
    ((height - (m.gap * size).round()) / stretched).max(0.0)
}

/// Строки абзаца одного стиля для поля ввода: верхняя строка колонки, строка под строкой
/// и одинарная строка шрифта (для «Не менее» у мелких кусков и пересчёта правил в инспекторе).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ParagraphLineBoxes {
    pub column_top: LineBox,
    pub next: LineBox,
    pub natural: f32,
    /// Множитель «Строки ×N», при котором строка под строкой — высоты `next` запроса с правилом
    /// «Точно/Не менее» (line_multiple_for_height): инспектор меняет правило без скачка строк.
    pub multiple: f32,
}

/// Запрос строк для поля ввода: стиль куска (кегль уже с автоподбором) и правило интервала
/// абзаца (`value` — множитель или точки, тоже с автоподбором).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LineBoxQuery {
    pub style: CharStyle,
    pub rule: LineSpacingRule,
    pub value: f64,
}
