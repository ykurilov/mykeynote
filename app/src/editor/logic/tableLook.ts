// Вкладки «Таблица» и «Ячейка»: стиль таблицы, заголовки и итоги, линии сетки,
// контур, чередование, размеры строк и столбцов; у ячеек — формат данных,
// рамка и выделение по условию. Чистые функции над TableObject.
import { newCustomFormat } from "./customFormat";
import type { CellBorders } from "../../bindings/CellBorders";
import type { CellFormat } from "../../bindings/CellFormat";
import type { DashStyle } from "../../bindings/DashStyle";
import type { DateStyle } from "../../bindings/DateStyle";
import type { DurationStyle } from "../../bindings/DurationStyle";
import type { DurationUnit } from "../../bindings/DurationUnit";
import type { Fill } from "../../bindings/Fill";
import type { HighlightCondition } from "../../bindings/HighlightCondition";
import type { HighlightRule } from "../../bindings/HighlightRule";
import type { Stroke } from "../../bindings/Stroke";
import type { TableCell } from "../../bindings/TableCell";
import type { TableGridlines } from "../../bindings/TableGridlines";
import type { TableObject } from "../../bindings/TableObject";
import type { TableStyle } from "../../bindings/TableStyle";
import type { TimeStyle } from "../../bindings/TimeStyle";
import { deleteColumn, deleteRow, insertColumn, insertRow } from "./table";

// ---------- Стиль таблицы

/** Как TableObject::apply_style в mk-model: оформление, сетка, контур и
 *  чередование из стиля; свои заливки и рамки ячеек снимаются. */
export function applyTableStyle(t: TableObject, style: TableStyle): TableObject {
  return {
    ...t,
    look: style.look,
    border: style.grid,
    gridlines: style.gridlines,
    outline: style.outline,
    alternatingRows: style.alternatingRows,
    rows: t.rows.map((r) => ({
      ...r,
      cells: r.cells.map((c) => ({ ...c, fill: { type: "none" }, borders: undefined })),
    })),
  };
}

/** Какой стиль темы сейчас у таблицы (номер в списке) — или -1. */
export function currentTableStyle(t: TableObject, styles: TableStyle[]): number {
  const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
  return styles.findIndex((s) => same(s.look, t.look) && same(s.grid, t.border) && same(s.outline, t.outline));
}

// ---------- Заголовки и итоги

export type HeaderPart = "headerRows" | "headerColumns" | "footerRows";

/** Сколько строк заголовков (или итогов) можно в таблице из `rows` строк, когда с другого края
 *  `other` строк: до пяти, и хотя бы одна строка остаётся телом (замер Keynote 02.12).
 *  Зеркало `max_edge_rows` модели: тест держит одни и те же значения с обеих сторон. */
export function maxEdgeRows(rows: number, other: number): number {
  return Math.max(0, Math.min(5, rows - other - 1));
}

/** Число строк-заголовков, столбцов-заголовков или строк итогов: до 5, как в Keynote,
 *  и так, чтобы заголовки и итоги не перекрывали друг друга. */
export function setHeaderCount(t: TableObject, part: HeaderPart, n: number): TableObject {
  const limit =
    part === "headerColumns"
      ? Math.min(5, t.columns.length - 1) // замер Keynote: хотя бы один столбец остаётся телом
      : maxEdgeRows(t.rows.length, part === "headerRows" ? t.footerRows : t.headerRows);
  const value = Math.max(0, Math.min(limit, Math.round(n)));
  return { ...t, [part]: value };
}

// ---------- Строки и столбцы

/** Число строк: новые встают перед итогами, лишние снимаются с конца тела. */
export function setRowCount(t: TableObject, n: number): TableObject {
  let next = t;
  const target = Math.max(1, Math.round(n));
  while (next.rows.length < target) next = insertRow(next, next.rows.length - next.footerRows);
  while (next.rows.length > target) {
    const bodyEnd = next.rows.length - next.footerRows - 1;
    next = deleteRow(next, Math.max(bodyEnd, 0));
  }
  return next;
}

export function setColumnCount(t: TableObject, n: number): TableObject {
  let next = t;
  const target = Math.max(1, Math.round(n));
  while (next.columns.length < target) next = insertColumn(next, next.columns.length);
  while (next.columns.length > target) next = deleteColumn(next, next.columns.length - 1);
  return next;
}

// ---------- Линии сетки

export const ALL_GRIDLINES: TableGridlines = {
  bodyHorizontal: true,
  bodyVertical: true,
  headerRows: true,
  headerColumns: true,
  footerRows: true,
};

export function gridlinesOf(t: TableObject): TableGridlines {
  return t.gridlines ?? ALL_GRIDLINES;
}

export function setGridline(t: TableObject, key: keyof TableGridlines, on: boolean): TableObject {
  return { ...t, gridlines: { ...gridlinesOf(t), [key]: on } };
}

// ---------- Размер шрифта

/** Шаги размера шрифта кнопок «A A», как в Keynote (в пунктах слайда). */
const FONT_STEPS = [8, 9, 10, 11, 12, 13, 14, 16, 18, 20, 22, 24, 28, 32, 36, 40, 44, 48, 54, 60, 64, 72, 80, 88, 96, 108, 120, 144];

export function stepFontSize(size: number, dir: 1 | -1): number {
  if (dir > 0) return FONT_STEPS.find((s) => s > size + 0.01) ?? Math.round(size * 1.2);
  return [...FONT_STEPS].reverse().find((s) => s < size - 0.01) ?? Math.max(1, Math.round(size / 1.2));
}

/** Увеличить или уменьшить шрифт всех ячеек; `base` — итоговый размер ячейки по стилям темы. */
export function stepTableFont(t: TableObject, dir: 1 | -1, base: (c: TableCell) => number): TableObject {
  const step = (c: TableCell): TableCell => {
    const size = stepFontSize(c.text.charStyle.fontSize ?? base(c), dir);
    return {
      ...c,
      text: {
        ...c.text,
        charStyle: { ...c.text.charStyle, fontSize: size },
        body: {
          paragraphs: c.text.body.paragraphs.map((p) => ({
            ...p,
            runs: p.runs.map((r) => (r.style.fontSize === undefined ? r : { ...r, style: { ...r.style, fontSize: stepFontSize(r.style.fontSize, dir) } })),
          })),
        },
      },
    };
  };
  return { ...t, rows: t.rows.map((r) => ({ ...r, cells: r.cells.map(step) })) };
}

// ---------- Контур

export type OutlineKind = "none" | DashStyle;

export function outlineKind(t: TableObject): OutlineKind {
  return t.outline && t.outline.width > 0 ? t.outline.dash : "none";
}

export function setOutline(t: TableObject, kind: OutlineKind, fallbackColor: string): TableObject {
  if (kind === "none") return { ...t, outline: undefined, titleInOutline: false };
  const base: Stroke = t.outline ?? { color: fallbackColor, width: 2, dash: "solid" };
  return { ...t, outline: { ...base, dash: kind } };
}

// ---------- Размер строк и столбцов

/** Задать высоту строк `rows` (не меньше 1 pt). */
export function setRowHeights(t: TableObject, rows: number[], height: number): TableObject {
  const h = Math.max(1, height);
  return { ...t, rows: t.rows.map((r, i) => (rows.includes(i) ? { ...r, height: h } : r)) };
}

export function setColumnWidths(t: TableObject, cols: number[], width: number): TableObject {
  const w = Math.max(1, width);
  return { ...t, columns: t.columns.map((c, i) => (cols.includes(i) ? w : c)) };
}

/** Общее значение списка или «несколько». */
export function common(values: number[]): number | "mixed" {
  if (!values.length) return "mixed";
  return values.every((v) => Math.abs(v - values[0]) < 0.01) ? values[0] : "mixed";
}

// ---------- Ячейки: где стоят и какие выбраны

/** Место ячейки в сетке (как TableObject::layout в mk-model): строка `row`,
 *  номер в массиве строки `index`, столбец `col`; концы `rowEnd`/`colEnd` — не включая.
 *  Ячейки, накрытые объединением сверху, в массиве строки пропущены. */
export interface CellPlace {
  row: number;
  index: number;
  col: number;
  rowEnd: number;
  colEnd: number;
  cell: TableCell;
}

export function cellPlaces(t: TableObject): CellPlace[] {
  const rows = t.rows.length;
  const cols = t.columns.length;
  const taken = t.rows.map(() => new Array<boolean>(cols).fill(false));
  const out: CellPlace[] = [];
  t.rows.forEach((r, row) => {
    let col = 0;
    for (let index = 0; index < r.cells.length; index++) {
      while (col < cols && taken[row][col]) col++;
      if (col >= cols) break;
      const cell = r.cells[index];
      const colEnd = Math.min(cols, col + Math.max(1, cell.colSpan));
      const rowEnd = Math.min(rows, row + Math.max(1, cell.rowSpan));
      for (let rr = row; rr < rowEnd; rr++) for (let cc = col; cc < colEnd; cc++) taken[rr][cc] = true;
      out.push({ row, index, col, rowEnd, colEnd, cell });
      col = colEnd;
    }
  });
  return out;
}

/** Прямоугольник выбранных ячеек (концы включительно). */
export interface CellRange {
  row: number;
  col: number;
  rowEnd: number;
  colEnd: number;
}

/** Все ячейки таблицы — если ни одна не выбрана, правки «Ячейки» идут на всю таблицу. */
export function wholeTable(t: TableObject): CellRange {
  return { row: 0, col: 0, rowEnd: t.rows.length - 1, colEnd: t.columns.length - 1 };
}

const inRange = (r: CellRange, p: CellPlace) => p.row >= r.row && p.row <= r.rowEnd && p.col >= r.col && p.col <= r.colEnd;

export function cellsIn(t: TableObject, r: CellRange): CellPlace[] {
  return cellPlaces(t).filter((p) => inRange(r, p));
}

function mapPlaces(t: TableObject, f: (p: CellPlace) => TableCell): TableObject {
  const places = cellPlaces(t);
  return {
    ...t,
    rows: t.rows.map((row, ri) => ({
      ...row,
      cells: row.cells.map((c, index) => {
        const p = places.find((q) => q.row === ri && q.index === index);
        return p ? f(p) : c;
      }),
    })),
  };
}

export function updateCells(t: TableObject, r: CellRange, f: (c: TableCell) => TableCell): TableObject {
  return mapPlaces(t, (p) => (inRange(r, p) ? f(p.cell) : p.cell));
}

/** Значение, общее для всех ячеек, или «несколько». */
export function commonOf<T>(cells: TableCell[], get: (c: TableCell) => T): T | "mixed" {
  if (!cells.length) return "mixed";
  const first = JSON.stringify(get(cells[0]) ?? null);
  return cells.every((c) => JSON.stringify(get(c) ?? null) === first) ? get(cells[0]) : "mixed";
}

// ---------- Формат данных

export type FormatKind = "auto" | CellFormat["type"];

export const FORMAT_KINDS: { value: FormatKind; label: string }[] = [
  { value: "auto", label: "Авто" },
  { value: "number", label: "Число" },
  { value: "currency", label: "Валюта" },
  { value: "percent", label: "Проценты" },
  { value: "fraction", label: "Дробь" },
  { value: "scientific", label: "Научный" },
  { value: "text", label: "Текст" },
  { value: "dateTime", label: "Дата и время" },
  { value: "duration", label: "Длительность" },
  { value: "checkbox", label: "Флажок" },
  { value: "starRating", label: "Оценка звёздами" },
  { value: "slider", label: "Ползунок" },
  { value: "stepper", label: "Степпер" },
  { value: "popupMenu", label: "Всплывающее меню" },
];

export const DATE_STYLES: { value: DateStyle; label: string }[] = [
  { value: "none", label: "Нет" },
  { value: "short", label: "28.11.26" },
  { value: "numeric", label: "28.11.2026" },
  { value: "medium", label: "28 нояб. 2026 г." },
  { value: "long", label: "28 ноября 2026 г." },
  { value: "full", label: "суббота, 28 ноября 2026 г." },
];

export const TIME_STYLES: { value: TimeStyle; label: string }[] = [
  { value: "none", label: "Нет" },
  { value: "short", label: "14:30" },
  { value: "medium", label: "14:30:15" },
];

export const DURATION_STYLES: { value: DurationStyle; label: string }[] = [
  { value: "compact", label: "0:00:00" },
  { value: "short", label: "0нед 0д 0ч 0м 0с" },
  { value: "full", label: "0 недель 0 дней 0 часов" },
];

export const DURATION_UNITS: { value: DurationUnit; label: string }[] = [
  { value: "weeks", label: "Недели" },
  { value: "days", label: "Дни" },
  { value: "hours", label: "Часы" },
  { value: "minutes", label: "Минуты" },
  { value: "seconds", label: "Секунды" },
];

export const CURRENCIES = [
  { value: "₽", label: "Российский рубль (₽)" },
  { value: "$", label: "Доллар США ($)" },
  { value: "€", label: "Евро (€)" },
  { value: "£", label: "Фунт стерлингов (£)" },
  { value: "¥", label: "Японская иена (¥)" },
  { value: "₸", label: "Казахстанский тенге (₸)" },
  { value: "₴", label: "Украинская гривна (₴)" },
] as const;

/** Точность дроби: 9/99/999 — «до одной, двух, трёх цифр», иначе — знаменатель. */
export const FRACTIONS = [
  { value: "9", label: "До одной цифры (5/8)" },
  { value: "99", label: "До двух цифр (23/24)" },
  { value: "999", label: "До трёх цифр (100/101)" },
  { value: "2", label: "Половины (1/2)" },
  { value: "4", label: "Четверти (2/4)" },
  { value: "8", label: "Восьмые (4/8)" },
  { value: "16", label: "Шестнадцатые (8/16)" },
  { value: "10", label: "Десятые (5/10)" },
  { value: "100", label: "Сотые (50/100)" },
] as const;

export function formatKind(f: CellFormat | undefined): FormatKind {
  return f?.type ?? "auto";
}

/** Новый формат того вида: числа после запятой и разделитель берутся из прежнего, если были. */
/** Валюта документа по умолчанию для «Валюты»: знак и число знаков региона. */
export type DefaultCurrency = { symbol: string; digits: number };

/** Пункты «Валюты»: валюта региона документа первой, если её нет в общем списке. */
export function currencyOptions(region: { symbol: string; code: string }): { value: string; label: string }[] {
  const list: { value: string; label: string }[] = [...CURRENCIES];
  return list.some((c) => c.value === region.symbol) ? list : [{ value: region.symbol, label: `${region.code} (${region.symbol})` }, ...list];
}

export function formatOf(kind: FormatKind, prev?: CellFormat, currency: DefaultCurrency = { symbol: "₽", digits: 2 }): CellFormat | undefined {
  const decimals = prev && "decimals" in prev && typeof prev.decimals === "number" ? prev.decimals : undefined;
  const thousands = prev && "thousands" in prev ? prev.thousands : undefined;
  switch (kind) {
    case "auto":
      return undefined;
    case "number":
      return { type: "number", decimals: decimals ?? 0, thousands: thousands ?? false };
    case "currency":
      return { type: "currency", symbol: prev?.type === "currency" ? prev.symbol : currency.symbol, decimals: decimals ?? currency.digits, thousands: thousands ?? true };
    case "percent":
      return { type: "percent", decimals: decimals ?? 0 };
    case "fraction":
      return { type: "fraction", denominator: 9 };
    case "scientific":
      return { type: "scientific", decimals: decimals ?? 2 };
    case "text":
      return { type: "text" };
    case "checkbox":
      return { type: "checkbox" };
    case "starRating":
      return { type: "starRating" };
    case "slider":
    case "stepper": {
      const range = prev && (prev.type === "slider" || prev.type === "stepper") ? prev : { min: 0, max: 100, step: 1 };
      return { type: kind, min: range.min, max: range.max, step: range.step, decimals: decimals ?? 0 };
    }
    case "popupMenu":
      return { type: "popupMenu", items: ["Пункт 1", "Пункт 2", "Пункт 3"], startBlank: false };
    case "dateTime":
      return { type: "dateTime", date: "long", time: "none" };
    case "duration":
      return { type: "duration", style: "short" };
    case "custom":
      return prev?.type === "custom" ? prev : newCustomFormat("number");
  }
}

// ---------- Рамка

/** Девять кнопок «Рамки» Keynote: какие края выбранных ячеек меняются. */
export type BorderPlace =
  | "all"
  | "inner"
  | "outer"
  | "left"
  | "innerVertical"
  | "right"
  | "top"
  | "innerHorizontal"
  | "bottom";

export const BORDER_PLACES: { value: BorderPlace; label: string }[] = [
  { value: "all", label: "Все границы" },
  { value: "inner", label: "Внутренние границы" },
  { value: "outer", label: "Внешние границы" },
  { value: "left", label: "Левая граница" },
  { value: "innerVertical", label: "Внутренние вертикальные границы" },
  { value: "right", label: "Правая граница" },
  { value: "top", label: "Верхняя граница" },
  { value: "innerHorizontal", label: "Внутренние горизонтальные границы" },
  { value: "bottom", label: "Нижняя граница" },
];

type Side = keyof CellBorders;

/** Какие края ячейки `p` входят в выбранное место рамки диапазона `r`. */
export function sidesFor(place: BorderPlace, r: CellRange, p: Pick<CellPlace, "row" | "col" | "rowEnd" | "colEnd">): Side[] {
  const top = p.row <= r.row;
  const bottom = p.rowEnd - 1 >= r.rowEnd;
  const left = p.col <= r.col;
  const right = p.colEnd - 1 >= r.colEnd;
  const outer = place === "all" || place === "outer";
  const innerH = place === "all" || place === "inner" || place === "innerHorizontal";
  const innerV = place === "all" || place === "inner" || place === "innerVertical";
  const on: Record<Side, boolean> = {
    top: top ? outer || place === "top" : innerH,
    bottom: bottom ? outer || place === "bottom" : innerH,
    left: left ? outer || place === "left" : innerV,
    right: right ? outer || place === "right" : innerV,
  };
  return (["top", "right", "bottom", "left"] as Side[]).filter((s) => on[s]);
}

const OPPOSITE: Record<Side, Side> = { top: "bottom", bottom: "top", left: "right", right: "left" };

/** Задать линию (undefined — как в стиле таблицы, ширина 0 — без линии) на выбранном месте рамки.
 *  Соседи за краем диапазона получают ту же линию на общем крае: иначе их своя
 *  рамка перекрыла бы новую (у общего края важнее нижняя и правая ячейка). */
export function setBorders(t: TableObject, r: CellRange, place: BorderPlace, stroke: Stroke | undefined): TableObject {
  const places = cellPlaces(t);
  const inside = places.filter((p) => inRange(r, p));
  const outerSides = (["top", "right", "bottom", "left"] as Side[]).filter((s) => inside.some((p) => sidesFor(place, r, p).includes(s) && touches(p, r, s)));
  const set = (c: TableCell, sides: Side[]): TableCell => {
    if (!sides.length) return c;
    const b: CellBorders = { ...(c.borders ?? {}) };
    for (const s of sides) {
      if (stroke) b[s] = stroke;
      else delete b[s];
    }
    return { ...c, borders: b.top || b.right || b.bottom || b.left ? b : undefined };
  };
  return mapPlaces(t, (p) => {
    if (inRange(r, p)) return set(p.cell, sidesFor(place, r, p));
    const sides = outerSides.filter((s) => neighbour(p, r, s)).map((s) => OPPOSITE[s]);
    return set(p.cell, sides);
  });
}

/** Лежит ли край `s` ячейки на краю диапазона. */
function touches(p: CellPlace, r: CellRange, s: Side): boolean {
  if (s === "top") return p.row <= r.row;
  if (s === "bottom") return p.rowEnd - 1 >= r.rowEnd;
  if (s === "left") return p.col <= r.col;
  return p.colEnd - 1 >= r.colEnd;
}

/** Ячейка снаружи примыкает к краю `s` диапазона. */
function neighbour(p: CellPlace, r: CellRange, s: Side): boolean {
  const colsMeet = p.col <= r.colEnd && p.colEnd - 1 >= r.col;
  const rowsMeet = p.row <= r.rowEnd && p.rowEnd - 1 >= r.row;
  if (s === "top") return colsMeet && p.rowEnd === r.row;
  if (s === "bottom") return colsMeet && p.row === r.rowEnd + 1;
  if (s === "left") return rowsMeet && p.colEnd === r.col;
  return rowsMeet && p.col === r.colEnd + 1;
}

/** Своя линия, общая для краёв выбранного места рамки; undefined — своей линии нет. */
export function bordersShown(t: TableObject, r: CellRange, place: BorderPlace): Stroke | undefined | "mixed" {
  const found: (Stroke | undefined)[] = [];
  for (const p of cellsIn(t, r)) for (const s of sidesFor(place, r, p)) found.push(p.cell.borders?.[s]);
  if (!found.length) return undefined;
  const first = JSON.stringify(found[0] ?? null);
  return found.every((s) => JSON.stringify(s ?? null) === first) ? found[0] : "mixed";
}

/** Готовые «Стили границ»: линия и её вид. */
export const BORDER_STYLES: { label: string; stroke: (ink: string) => Stroke | undefined }[] = [
  { label: "Тонкая сплошная", stroke: (ink) => ({ color: ink, width: 0.5, dash: "solid" }) },
  { label: "Средняя сплошная", stroke: (ink) => ({ color: ink, width: 2, dash: "solid" }) },
  { label: "Толстая сплошная", stroke: (ink) => ({ color: ink, width: 4, dash: "solid" }) },
  { label: "Пунктир", stroke: (ink) => ({ color: ink, width: 1, dash: "dash" }) },
  { label: "Точки", stroke: (ink) => ({ color: ink, width: 1, dash: "dot" }) },
  { label: "Без границы", stroke: () => ({ color: "#00000000", width: 0, dash: "solid" }) },
  { label: "Как в стиле таблицы", stroke: () => undefined },
];

// ---------- Заливка ячеек

export function cellFill(c: TableCell): Fill {
  return c.fill;
}

// ---------- Выделение по условию

export type ConditionKind = HighlightCondition["type"];

export const CONDITIONS: { value: ConditionKind; label: string; args: "value" | "range" | "text" | "none" }[] = [
  { value: "equal", label: "Равно", args: "value" },
  { value: "notEqual", label: "Не равно", args: "value" },
  { value: "greaterThan", label: "Больше чем", args: "value" },
  { value: "greaterOrEqual", label: "Больше или равно", args: "value" },
  { value: "lessThan", label: "Меньше чем", args: "value" },
  { value: "lessOrEqual", label: "Меньше или равно", args: "value" },
  { value: "between", label: "Между", args: "range" },
  { value: "notBetween", label: "Не между", args: "range" },
  { value: "textIs", label: "Текст — это", args: "text" },
  { value: "textIsNot", label: "Текст — не это", args: "text" },
  { value: "textStartsWith", label: "Начинается с", args: "text" },
  { value: "textEndsWith", label: "Заканчивается на", args: "text" },
  { value: "textContains", label: "Содержит", args: "text" },
  { value: "textNotContains", label: "Не содержит", args: "text" },
  { value: "blank", label: "Пустая ячейка", args: "none" },
  { value: "notBlank", label: "Не пустая ячейка", args: "none" },
];

/** Сменить вид условия, сохранив введённые число или текст, где можно. */
export function conditionOf(kind: ConditionKind, prev?: HighlightCondition): HighlightCondition {
  const value = prev && "value" in prev ? prev.value : prev && "from" in prev ? prev.from : 0;
  const to = prev && "to" in prev ? prev.to : value + 10;
  const text = prev && "text" in prev ? prev.text : "";
  const args = CONDITIONS.find((c) => c.value === kind)?.args ?? "none";
  if (args === "value") return { type: kind, value } as HighlightCondition;
  if (args === "range") return { type: kind, from: value, to } as HighlightCondition;
  if (args === "text") return { type: kind, text } as HighlightCondition;
  return { type: kind } as HighlightCondition;
}

/** Новое правило: «Больше чем 0», красный текст — как первое правило Keynote. */
export function newRule(): HighlightRule {
  return { condition: { type: "greaterThan", value: 0 }, textColor: "#d70015", bold: false, italic: false };
}

/** Правила выделения, общие для ячеек диапазона (иначе — «несколько»). */
export function rulesOf(t: TableObject, r: CellRange): HighlightRule[] | "mixed" {
  return commonOf(
    cellsIn(t, r).map((p) => p.cell),
    (c) => c.highlights ?? [],
  );
}

export function setRules(t: TableObject, r: CellRange, rules: HighlightRule[]): TableObject {
  return updateCells(t, r, (c) => ({ ...c, highlights: rules.length ? rules : undefined }));
}
