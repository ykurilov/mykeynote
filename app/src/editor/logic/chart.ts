// Диаграмма в окне: виды «2D» Keynote, образец новой диаграммы и правка
// данных как в окне «Править данные» (строка 0 — имена серий, столбец 0 — категории).
import type { PieSegments } from "../../bindings/PieSegments";
import type { ChartKind } from "../../bindings/ChartKind";
import type { ChartAxes } from "../../bindings/ChartAxes";
import type { ChartLook } from "../../bindings/ChartLook";
import type { ValueLabelPosition } from "../../bindings/ValueLabelPosition";
import type { ChartObject } from "../../bindings/ChartObject";
import type { ChartSeries } from "../../bindings/ChartSeries";
import type { SeriesKind } from "../../bindings/SeriesKind";
import type { SeriesAxis } from "../../bindings/SeriesAxis";
import type { Color } from "../../bindings/Color";
import type { ChartDataOrientation } from "../../bindings/ChartDataOrientation";
import type { ReferenceKind } from "../../bindings/ReferenceKind";
import type { ReferenceLine } from "../../bindings/ReferenceLine";

export const CHART_KINDS: readonly { id: ChartKind; label: string }[] = [
  { id: "column", label: "Столбцы" },
  { id: "bar", label: "Полосы" },
  { id: "line", label: "Линии" },
  { id: "area", label: "Области" },
  { id: "pie", label: "Круговая" },
  { id: "donut", label: "Кольцевая" },
  { id: "stackedColumn", label: "Столбцы с накоплением" },
  { id: "stackedBar", label: "Полосы с накоплением" },
  { id: "stackedArea", label: "Области с накоплением" },
  { id: "scatter", label: "Рассеивания" },
  { id: "bubble", label: "Пузырьковая" },
  { id: "mixed", label: "Смешанная" },
  { id: "twoAxis", label: "Двухосная" },
];

/** Названия в списке «Тип диаграммы» внизу вкладки, как у Keynote. */
export const CHART_TYPE_LABELS: Record<ChartKind, string> = {
  column: "2D‑столбчатая",
  bar: "2D‑полосчатая",
  line: "2D‑линейная",
  area: "2D‑площадная",
  pie: "2D‑круговая",
  donut: "2D‑кольцевая",
  stackedColumn: "2D‑столбчатая (сложенная)",
  stackedBar: "2D‑полосчатая (сложенная)",
  stackedArea: "2D‑площадная (сложенная)",
  scatter: "2D‑рассеивания",
  bubble: "2D‑пузырьковая",
  mixed: "2D‑смешанная",
  twoAxis: "2D‑двухосная",
};

export const isRoundChart = (kind: ChartKind) => kind === "pie" || kind === "donut";
/** Серии одна на другой, как `ChartKind::stacked` в ядре. */
export const isStackedChart = (kind: ChartKind) => kind === "stackedColumn" || kind === "stackedBar" || kind === "stackedArea";
/** Как рисуется серия смешанной, как `series_kind` ядра: свой «Тип серии» или, как у Keynote, первая линией, остальные столбцами. */
export const seriesKindOf = (c: ChartObject, i: number): SeriesKind => c.series[i]?.kind ?? (i === 0 ? "line" : "column");
/** Ось серии двухосной, как `on_secondary` ядра: своя или первая на Y1, остальные на Y2. */
export const seriesAxisOf = (c: ChartObject, i: number): SeriesAxis => c.series[i]?.axis ?? (i === 0 ? "primary" : "secondary");
/** Есть столбцы или полосы: у таких Keynote показывает «Закругленные углы» и «Зазоры». */
export const hasBars = (kind: ChartKind) => !isRoundChart(kind) && kind !== "line" && kind !== "area" && kind !== "stackedArea" && kind !== "scatter" && kind !== "bubble";
/** Ось значений вдоль ширины: полосы. */
export const isHorizontalChart = (kind: ChartKind) => kind === "bar" || kind === "stackedBar";

/** Наибольшее значение для шкалы, как `max_value` ядра: с накоплением — наибольшая сумма положительных по категории; у пузырьковой — с запасом ⁸⁄₇, как в отрисовке. */
function dataMax(c: ChartObject): number {
  const own = c.series.filter((_, i) => c.kind !== "twoAxis" || seriesAxisOf(c, i) === "primary");
  const all = Math.max(0, ...own.flatMap((s) => s.values.filter((v): v is number => v !== null)));
  if (c.kind === "bubble") return (all * 8) / 7;
  if (!isStackedChart(c.kind)) return all;
  const n = Math.max(0, ...c.series.map((s) => s.values.length));
  let top = 0;
  for (let i = 0; i < n; i++) top = Math.max(top, c.series.reduce((sum, s) => sum + Math.max(0, s.values[i] ?? 0), 0));
  return top;
}

/** «Сегменты» новой круговой Keynote (замер s48): значения процентами без знаков, метки на 67 % радиуса. */
export const PIE_SEGMENTS: PieSegments = {
  names: false,
  values: true,
  format: "percent",
  number: { decimals: 0, thousands: true, negativeParens: false, prefix: "", suffix: "", autofit: true },
  labelDistance: 67,
  explode: 0,
  rotation: 0,
  // «Линии выноски» новой круговой Keynote: включены, «Прямая», чёрная сплошная 0,5 пт, без концов.
  leader: { show: true, kind: "straight", stroke: { color: "#000000", width: 0.5, dash: "solid" }, start: "none", end: "none" },
};

/** «Сегменты» круговой: свои или, у диаграммы без них, как у Keynote, но без меток (как `pie_segments` ядра). */
/** «Сегменты» диаграммы; «Расстояние от центра» из старых файлов — в пределах Keynote 30–200 % (замер s56). */
export const pieSegments = (c: ChartObject): PieSegments => {
  const s = c.segments ? { ...PIE_SEGMENTS, ...c.segments } : { ...PIE_SEGMENTS, values: false };
  return { ...s, labelDistance: Math.min(200, Math.max(30, s.labelDistance)) };
};

export const withPieSegments = (c: ChartObject, patch: Partial<PieSegments>): ChartObject => ({ ...c, segments: { ...pieSegments(c), ...patch } });

/** Вкладки «Формат» диаграммы, как у Keynote: у круговой и кольцевой «Сегменты» вместо «Оси» и «Серии» (s47). */
export function chartFormatTabs(kind: ChartKind) {
  return isRoundChart(kind)
    ? ([["chart", "Диаграмма"], ["segments", "Сегменты"], ["arrange", "Расстановка"]] as const)
    : ([["chart", "Диаграмма"], ["axes", "Оси"], ["series", "Серии"], ["arrange", "Расстановка"]] as const);
}

/** Новая диаграмма — те же данные, что `ChartObject::sample` в ядре (агент вставляет такую же):
 * 4 месяца и 2 серии; круговая и кольцевая — 6 месяцев одной серии с долями Keynote и метками процентов (s48). */
export function chartSample(kind: ChartKind): ChartObject {
  const round = isRoundChart(kind);
  return {
    kind,
    categories: round ? ["Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь"] : ["Апрель", "Май", "Июнь", "Июль"],
    series: round
      ? [{ name: "Область 1", values: [35, 29, 11, 10, 8, 7] }]
      : [
          { name: "Область 1", values: [17, 26, 53, 96] },
          { name: "Область 2", values: [55, 43, 70, 58] },
        ],
    colors: [],
    // У новой диаграммы Keynote легенда выключена у всех типов, и у круговой тоже (s42).
    legend: false,
    ...(round ? { segments: { ...PIE_SEGMENTS, number: { ...PIE_SEGMENTS.number } } } : {}),
  };
}

/** Число из ячейки: запятая или точка, пробелы между разрядами, «−». Пусто — `null`, не число — `undefined`. */
export function parseChartNumber(text: string): number | null | undefined {
  const t = text.replace(/[\s  ]/g, "").replace("−", "-").replace(",", ".");
  if (!t) return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : undefined;
}

/** Ячейка окна данных (строка 0 — имена серий, столбец 0 — категории); не число в значении — без изменений. */
export function setChartCell(c: ChartObject, row: number, col: number, text: string): ChartObject {
  if (row === 0 && col === 0) return c;
  if (row === 0) return { ...c, series: c.series.map((s, i) => (i === col - 1 ? { ...s, name: text } : s)) };
  if (col === 0) return { ...c, categories: c.categories.map((name, i) => (i === row - 1 ? text : name)) };
  const v = parseChartNumber(text);
  if (v === undefined) return c;
  return { ...c, series: c.series.map((s, i) => (i === col - 1 ? { ...s, values: s.values.map((x, j) => (j === row - 1 ? v : x)) } : s)) };
}

/** Как окно «Данные диаграммы» кладёт серии: строками (у Keynote по умолчанию) или столбцами. */
export type { ChartDataOrientation };

const cellText = (v: number | null | undefined) => (v === null || v === undefined ? "" : String(v).replace(".", ","));

/** Таблица окна данных: [0][0] пусто, строка 0 и столбец 0 — подписи, внутри числа. */
export function chartDataTable(c: ChartObject, orientation: ChartDataOrientation): string[][] {
  const byRows = [["", ...c.categories], ...c.series.map((s) => [s.name, ...c.categories.map((_, k) => cellText(s.values[k]))])];
  return orientation === "rows" ? byRows : byRows[0].map((_, col) => byRows.map((row) => row[col]));
}

/**
 * Правка ячейки таблицы окна данных. Первая пустая строка или столбец за таблицей
 * добавляет серию или категорию (как ввод в пустую ячейку у Keynote); пустой ввод туда — без изменений.
 */
export function setChartDataCell(c: ChartObject, orientation: ChartDataOrientation, row: number, col: number, text: string): ChartObject {
  // В координатах setChartCell строка — категория, столбец — серия.
  const [category, series] = orientation === "rows" ? [col, row] : [row, col];
  let next = c;
  if (series === c.series.length + 1 || category === c.categories.length + 1) {
    if (!text.trim()) return c;
    if (series === c.series.length + 1) next = addSeries(next);
    if (category === c.categories.length + 1) next = addCategory(next);
  }
  if (series > next.series.length || category > next.categories.length) return c;
  const done = setChartCell(next, category, series, text);
  return done === next ? c : done;
}

/** Переключатель окна данных «Серии в строках/столбцах», как у Keynote: таблица остаётся,
 * серии и категории меняются местами, выбор хранится в документе (подписи значений серий сбрасываются). */
export function setChartDataOrientation(c: ChartObject, to: ChartDataOrientation): ChartObject {
  if ((c.dataOrientation ?? "rows") === to) return c;
  const { dataOrientation: _old, ...rest } = c;
  return {
    ...rest,
    ...(to === "columns" ? { dataOrientation: to } : {}),
    categories: c.series.map((s) => s.name),
    series: c.categories.map((name, k) => ({ name, values: c.series.map((s) => s.values[k] ?? null) })),
  };
}

export const addCategory = (c: ChartObject): ChartObject => ({
  ...c,
  categories: [...c.categories, `Категория ${c.categories.length + 1}`],
  series: c.series.map((s) => ({ ...s, values: [...s.values, null] })),
});

export const addSeries = (c: ChartObject): ChartObject => ({
  ...c,
  series: [...c.series, { name: `Серия ${c.series.length + 1}`, values: c.categories.map(() => null) }],
});

export function deleteCategory(c: ChartObject, index: number): ChartObject {
  if (c.categories.length <= 1) return c;
  return { ...c, categories: c.categories.filter((_, i) => i !== index), series: c.series.map((s) => ({ ...s, values: s.values.filter((_, i) => i !== index) })) };
}

export function deleteSeries(c: ChartObject, index: number): ChartObject {
  if (c.series.length <= 1) return c;
  return { ...c, series: c.series.filter((_, i) => i !== index), colors: (c.colors ?? []).filter((_, i) => i !== index) };
}

/** Цвета серий (у круговой и кольцевой — долей), как их рисует ядро: свои, иначе акценты темы по кругу. */
/** Цвета серий диаграмм темы: свои (как у Keynote) или акценты. */
export const chartPalette = (palette: { accents: readonly Color[]; chartColors?: readonly Color[] } | undefined): Color[] =>
  [...(palette?.chartColors?.length ? palette.chartColors : (palette?.accents ?? []))];

export function chartColors(c: ChartObject, accents: readonly Color[]): Color[] {
  const count = isRoundChart(c.kind) ? c.categories.length : c.series.length;
  return Array.from({ length: count }, (_, i) => c.colors?.[i] ?? accents[i % Math.max(accents.length, 1)] ?? "#000000");
}

/** Свой цвет серии (доли) `index`; остальные закрепляются такими, какими видны. */
export function setChartColor(c: ChartObject, index: number, color: Color, accents: readonly Color[]): ChartObject {
  const colors = chartColors(c, accents);
  colors[index] = color;
  return { ...c, colors };
}

/** Вид диаграммы по умолчанию — как у ядра (`ChartLook::default`). */
export const DEFAULT_CHART_LOOK: ChartLook = {
  border: false,
  bold: false,
  italic: false,
  fontScale: 1,
  cornerRadius: 0,
  outerCornersOnly: false,
  barGap: 0.1,
  setGap: 0.4,
  bubbleSize: "area",
  negativeBubbles: false,
};

export const chartLook = (c: ChartObject): ChartLook => ({ ...DEFAULT_CHART_LOOK, ...c.look });

const sameLook = (a: ChartLook, b: ChartLook) =>
  (Object.keys({ ...a, ...b }) as (keyof ChartLook)[]).every((k) => JSON.stringify(a[k] ?? null) === JSON.stringify(b[k] ?? null));

/** Поменять часть вида; вид по умолчанию не хранится (как в файле ядра). */
export function withChartLook(c: ChartObject, patch: Partial<ChartLook>): ChartObject {
  const look = { ...chartLook(c), ...patch };
  for (const k of Object.keys(look) as (keyof ChartLook)[]) if (look[k] === undefined) delete look[k];
  const { look: _old, ...rest } = c;
  return sameLook(look, DEFAULT_CHART_LOOK) ? rest : { ...rest, look };
}

export const CHART_STYLES_PER_PAGE = 6;

const hex = (c: string) => {
  const m = /^#?([0-9a-f]{6})/i.exec(c);
  const n = m ? parseInt(m[1], 16) : 0;
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};
const toHex = (rgb: number[]) => "#" + rgb.map((v) => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, "0")).join("");
/** Смесь цветов: t = 0 — `a`, 1 — `b`. */
const mix = (a: string, b: string, t: number) => {
  const [x, y] = [hex(a), hex(b)];
  return toHex(x.map((v, i) => v + (y[i] - v) * t));
};
/** Шесть оттенков одного цвета от светлого к тёмному, как второй стиль Keynote (замер s47): чуть светлее, сам цвет, четыре темнее до почти чёрного. */
const shades = (c: string) => [mix(c, "#ffffff", 0.25), c].concat([0.27, 0.52, 0.65, 0.82].map((t) => mix(c, "#000000", t)));

/**
 * Стили диаграммы (сетка вверху вкладки, две страницы по шесть): свои наборы
 * цветов из акцентов темы — сами акценты, оттенки синего, зелёные, тёплые,
 * лиловые, серые; на второй странице те же наборы мягче.
 */
export function chartStyles(accents: readonly string[]): string[][] {
  const a = (i: number) => (accents.length ? accents[i % accents.length] : "#808080").slice(0, 7).toLowerCase();
  const own = Array.from({ length: 6 }, (_, i) => a(i));
  // Наборы 3–6 — по замеру плиток Keynote (s47, круговая: цвета долей по порядку); у зелёного первый — второй акцент темы.
  const warm = ["#efbd40", "#f09837", "#ec612a", "#db3b26", "#a62a17", "#7d1e0f"];
  const purple = ["#bb3979", "#7a448c", "#de68a5", "#8c275c", "#9672c5", "#b998e3"];
  const grey = ["#53585e", "#7a8088", "#a8abaf", "#1d1d1e", "#8e939e", "#323232"];
  const green = [a(1), "#357975", "#54ae32", "#6ce4cf", "#306f1d", "#4ba59d"];
  const page = [own, shades(a(0)), green, warm, purple, grey];
  return [...page, ...page.map((p) => p.map((c) => mix(c, "#ffffff", 0.35)))];
}

/** Оси по умолчанию — как у ядра (`ChartAxes::default`). */
export const DEFAULT_CHART_AXES: ChartAxes = {
  value: {
    labels: true, gridlines: true, axisLine: false, thousands: false, prefix: "", suffix: "", showMin: true, minorSteps: 1, minorGridlines: false, scale: "linear",
    numberFormat: "number", negativeParens: false, labelAngle: "horizontal", grid: { style: "solid", width: 1, shadow: false }, minorGrid: { style: "solid", width: 1, shadow: false }, ticks: "none",
  },
  category: { labels: true, gridlines: false, axisLine: true, seriesNames: false, labelMode: "auto", labelAngle: "horizontal", grid: { style: "solid", width: 1, shadow: false }, ticks: "none" },
};

export const chartAxes = (c: ChartObject): ChartAxes => ({
  value: { ...DEFAULT_CHART_AXES.value, ...c.axes?.value },
  category: { ...DEFAULT_CHART_AXES.category, ...c.axes?.category },
});

const dropUndefined = <T extends object>(o: T): T => Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined)) as T;
/** Запись без пустых полей и с ключами по алфавиту на всех уровнях: для сравнения с умолчанием. */
const canonical = (v: unknown): unknown =>
  v && typeof v === "object" && !Array.isArray(v)
    ? Object.fromEntries(Object.entries(v).filter(([, x]) => x !== undefined).sort(([a], [b]) => a.localeCompare(b)).map(([k, x]) => [k, canonical(x)]))
    : v;
const same = (a: object, b: object) => JSON.stringify(canonical(a)) === JSON.stringify(canonical(b));

/** Поменять часть осей; `undefined` у поля — убрать (авто). Оси по умолчанию не хранятся. */
export function withChartAxes(c: ChartObject, patch: { value?: Partial<ChartAxes["value"]>; category?: Partial<ChartAxes["category"]> }): ChartObject {
  const cur = chartAxes(c);
  const axes = { value: dropUndefined({ ...cur.value, ...patch.value }), category: dropUndefined({ ...cur.category, ...patch.category }) };
  const { axes: _old, ...rest } = c;
  return same(axes.value, DEFAULT_CHART_AXES.value) && same(axes.category, DEFAULT_CHART_AXES.category) ? rest : { ...rest, axes };
}

/** Пункты меню «Добавить базовую линию» Keynote; название новой линии — как пункт. */
export const REFERENCE_KINDS: readonly { value: ReferenceKind; label: string }[] = [
  { value: "average", label: "Среднее" },
  { value: "median", label: "Медиана" },
  { value: "minimum", label: "Минимум" },
  { value: "maximum", label: "Максимум" },
  { value: "custom", label: "Пользовательский" },
];

/** Уровень базовой линии по всем значениям всех серий (как `ReferenceLine::resolve`); без данных — null. */
export function referenceValue(c: ChartObject, line: ReferenceLine): number | null {
  if (line.kind === "custom") return line.value;
  const v = c.series.flatMap((s) => s.values).filter((x): x is number => typeof x === "number" && Number.isFinite(x)).sort((a, b) => a - b);
  const n = v.length;
  if (!n) return null;
  if (line.kind === "average") return v.reduce((a, b) => a + b, 0) / n;
  if (line.kind === "median") return n % 2 ? v[(n - 1) / 2] : (v[n / 2 - 1] + v[n / 2]) / 2;
  return line.kind === "minimum" ? v[0] : v[n - 1];
}

/** Базовые линии оси значений целиком; пустой список убирает поле. */
export const withReferenceLines = (c: ChartObject, lines: ReferenceLine[]): ChartObject =>
  withChartAxes(c, { value: { referenceLines: lines.length ? lines : undefined } });

/** Доля оси значений (0 — начало, 1 — конец), где отрисовка кладёт базовую линию; вне шкалы или без данных — null. */
export function referenceLineFraction(c: ChartObject, line: ReferenceLine): number | null {
  const v = referenceValue(c, line);
  if (v === null) return null;
  const f = valueFraction(c, v);
  return f < -1e-9 || f > 1 + 1e-9 ? null : Math.min(1, Math.max(0, f));
}

/** Доля оси значений (Y1) у значения, как `scale` отрисовки, без обрезки краями. */
export function valueFraction(c: ChartObject, v: number): number {
  const a = chartAxes(c).value;
  let f: number;
  if (a.scale === "logarithmic") {
    // Как log_range отрисовки: от степени 10 под наименьшим положительным до степени над наибольшим.
    const pos = c.series.flatMap((s) => s.values).filter((x): x is number => typeof x === "number" && x > 0);
    const lo = a.min !== undefined && a.min > 0 ? a.min : pos.length ? 10 ** Math.floor(Math.log10(Math.min(...pos))) : 1;
    const hi = a.max !== undefined && a.max > lo ? a.max : 10 ** Math.ceil(Math.log10(Math.max(lo * 10, ...pos)));
    f = v <= 0 ? -1 : (Math.log10(v) - Math.log10(lo)) / (Math.log10(hi) - Math.log10(lo));
  } else {
    const { min, max } = autoValueRange(c);
    f = (v - min) / (max - min);
  }
  return f;
}

/** Серии, к которым относится правка: все или по номерам. */
export type SeriesPick = "all" | number[];
const picked = (c: ChartObject, which: SeriesPick) => (which === "all" ? c.series.map((_, i) => i) : which);

/** «Подписи значений» у выбранных серий (одинаковые у всех или "mixed"). */
export function seriesLabels(c: ChartObject, which: SeriesPick): ValueLabelPosition | undefined | "mixed" {
  const values = picked(c, which).map((i) => c.series[i]?.labels);
  return values.every((v) => v === values[0]) ? values[0] : "mixed";
}

export function withSeriesLabels(c: ChartObject, which: SeriesPick, labels: ValueLabelPosition | undefined): ChartObject {
  const set = new Set(picked(c, which));
  return {
    ...c,
    series: c.series.map((s, i) => {
      if (!set.has(i)) return s;
      const { labels: _l, ...rest } = s;
      return labels ? { ...rest, labels } : rest;
    }),
  };
}

/** Одинаковое у выбранных серий поле (или "mixed"). */
export function seriesField<K extends keyof ChartSeries>(c: ChartObject, which: SeriesPick, key: K): ChartSeries[K] | "mixed" {
  const values = picked(c, which).map((i) => c.series[i]?.[key]);
  return values.every((v) => v === values[0]) ? values[0] : "mixed";
}

/** Поменять поле у выбранных серий; `undefined` — убрать (умолчание). */
export function withSeriesField<K extends keyof ChartSeries>(c: ChartObject, which: SeriesPick, key: K, value: ChartSeries[K] | undefined): ChartObject {
  const set = new Set(picked(c, which));
  return {
    ...c,
    series: c.series.map((s, i) => {
      if (!set.has(i)) return s;
      const { [key]: _old, ...rest } = s;
      return (value === undefined ? rest : { ...rest, [key]: value }) as ChartSeries;
    }),
  };
}

/** Шаг «круглым» числом (1, 2, 2,5, 5 × 10ⁿ) и число делений — как `value_ticks` ядра. */
export function valueTicks(max: number): [number, number] {
  if (max <= 0) return [1, 4];
  const raw = max / 4;
  const pow = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * pow).find((s) => s >= raw) ?? 10 * pow;
  return [step, Math.max(1, Math.ceil(max / step))];
}

/** Шкала правой оси двухосной, как в ядре: от нуля, `ticks` делений круглым шагом — метки на сетке левой оси. */
export function secondaryTicks(max: number, ticks: number): [number, number] {
  const n = Math.max(1, ticks);
  const raw = Math.max(0, max) / n;
  if (raw <= 0) return [1, n];
  const pow = 10 ** Math.floor(Math.log10(raw));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * pow).find((s) => s >= raw * (1 - 1e-9)) ?? 10 * pow;
  return [step, n];
}

/** Масштаб оси значений, который ядро подберёт само (для подсказок «Мин.», «Макс.», «Шаги»). */
export function autoValueRange(c: ChartObject): { min: number; max: number; steps: number } {
  const a = chartAxes(c).value;
  const min = a.min ?? 0;
  const top = dataMax(c);
  if (a.max !== undefined && a.max > min) return { min, max: a.max, steps: a.steps ?? valueTicks(a.max - min)[1] };
  const [step, ticks] = valueTicks(Math.max(0, top - min));
  return { min, max: min + step * ticks, steps: a.steps ?? ticks };
}
