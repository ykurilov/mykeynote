// «Вставить › Формула › Сумма (Среднее, Минимум, Максимум, Количество, Произведение)»:
// куда Keynote ставит формулу и какие ячейки она берёт.
import type { TableObject } from "../../bindings/TableObject";
import { cellName } from "./formulaField";
import { parseCellNumber } from "./cellControls";
import { cellAtGrid, cellPlainText, insertColumn, insertRow, setCellText } from "./table";
import type { CellRange } from "./tableLook";

export const QUICK_FORMULAS = ["sum", "average", "min", "max", "count", "product"] as const;
export type QuickFormula = (typeof QUICK_FORMULAS)[number];

const FUNCTION: Record<QuickFormula, string> = {
  sum: "SUM",
  average: "AVERAGE",
  min: "MIN",
  max: "MAX",
  count: "COUNT",
  product: "PRODUCT",
};

/** Формула, которую надо записать в ячейку (`row`, `col`). */
interface FormulaWrite {
  row: number;
  col: number;
  formula: string;
}

/** Таблица с формулами и что выбрать после них (как Keynote: ячейку или новую строку с итогами). */
export interface QuickFormulaResult {
  table: TableObject;
  selection: CellRange;
}

const textAt = (t: TableObject, row: number, col: number) => {
  const c = cellAtGrid(t, row, col);
  return c ? cellPlainText(c.cell).trim() : "";
};

/** Знак валюты или её код рядом с числом: «$5», «-5 $», «5 ₽», «€ 1 200,5», «RUB 5». */
const MONEY = /^([-−+]?)(?:\p{Sc}|[A-Z]{1,3}\p{Sc}|[A-Z]{3})\s*([-−+]?[\d\s\u00a0\u202f.,]+)$|^([-−+]?[\d\s\u00a0\u202f.,]+?)\s*(?:\p{Sc}|[A-Z]{3})$/u;
const isMoney = (s: string) => {
  // Длинный текст деньгами не бывает; отсечка и от квадратичного разбора регуляркой на вставленных простынях.
  if (s.length > 40) return false;
  const m = s.replace(/[\u200e\u200f\u2066-\u2069]/g, "").match(MONEY);
  return m !== null && parseCellNumber(m[2] ?? m[3]) !== null;
};
/** Число для формулы — то, что ядро считает числом или деньгами (`literal` в модели):
 *  «1 000,5», «12.5», «−5», «40%», «$5», «5 ₽». «1.000,50» ядро числом не читает — и мы тоже. */
const isNumber = (s: string) => s !== "" && !s.startsWith("=") && (parseCellNumber(s) !== null || isMoney(s));
const isValue = (s: string) => s.startsWith("=") || isNumber(s);

const range = (f: QuickFormula, r0: number, c0: number, r1: number, c1: number) => {
  const a = cellName(r0, c0);
  const b = cellName(r1, c1);
  return `=${FUNCTION[f]}(${a === b ? a : `${a}:${b}`})`;
};

/** Одна ячейка: значения над ней подряд (до заголовка), а нет — слева от неё. */
function singleCell(t: TableObject, f: QuickFormula, row: number, col: number): FormulaWrite[] {
  let top = row;
  while (top - 1 >= t.headerRows && isValue(textAt(t, top - 1, col))) top--;
  if (top < row) return [{ row, col, formula: range(f, top, col, row - 1, col) }];
  let left = col;
  while (left - 1 >= t.headerColumns && isValue(textAt(t, row, left - 1))) left--;
  if (left < col) return [{ row, col, formula: range(f, row, left, row, col - 1) }];
  return [];
}

/** Своя пустая ячейка (не закрыта объединённой). */
const freeCell = (t: TableObject, row: number, col: number) => cellAtGrid(t, row, col) !== null && textAt(t, row, col) === "";

const write = (t: TableObject, writes: FormulaWrite[]) => writes.reduce((acc, w) => setCellText(acc, w.row, w.col, w.formula), t);

/** Формулы `f` для выбранных ячеек `sel`; некуда и нечего считать — null.
 *  Одна ячейка — формула в ней. Несколько строк — под каждым столбцом выбора, в строке сразу под ним;
 *  занята она (или выбор у нижнего края) — вставляется новая строка под выбором, как у Keynote
 *  (справка Apple), чтобы формула не уходила за чужие данные. Одна строка — так же справа, столбцом. */
export function applyQuickFormula(t: TableObject, sel: CellRange, f: QuickFormula): QuickFormulaResult | null {
  if (sel.row === sel.rowEnd && sel.col === sel.colEnd) {
    const writes = singleCell(t, f, sel.row, sel.col);
    return writes.length ? { table: write(t, writes), selection: sel } : null;
  }
  if (sel.row === sel.rowEnd) {
    const col = sel.colEnd + 1;
    const table = col < t.columns.length && freeCell(t, sel.row, col) ? t : insertColumn(t, col);
    const at = { row: sel.row, col, rowEnd: sel.row, colEnd: col };
    return { table: write(table, [{ row: sel.row, col, formula: range(f, sel.row, sel.col, sel.row, sel.colEnd) }]), selection: at };
  }
  const row = sel.rowEnd + 1;
  const cols = Array.from({ length: sel.colEnd - sel.col + 1 }, (_, i) => sel.col + i);
  const fits = row < t.rows.length && cols.every((c) => freeCell(t, row, c));
  const table = fits ? t : insertRow(t, row);
  const writes = cols.map((col) => ({ row, col, formula: range(f, sel.row, col, sel.rowEnd, col) }));
  return { table: write(table, writes), selection: { row, col: sel.col, rowEnd: row, colEnd: sel.colEnd } };
}

/** Есть ли у таблицы тело — строки между заголовком и итогами (иначе формуле для всей таблицы негде стоять). */
export const hasTableBody = (t: TableObject) => t.rows.length - t.footerRows > t.headerRows;

/** Выбрана таблица целиком: Keynote добавляет строку под телом таблицы, ставит в каждый столбец
 *  формулу по всем его строкам тела (даже если внизу есть пустая строка) и выбирает новую строку.
 *  Клетку новой строки, закрытую объединённой ячейкой, не трогает. Тела нет — null. */
export function quickFormulaForWholeTable(t: TableObject, f: QuickFormula): QuickFormulaResult | null {
  if (!hasTableBody(t)) return null;
  const at = t.rows.length - t.footerRows;
  const table = insertRow(t, at);
  const writes: FormulaWrite[] = [];
  for (let col = t.headerColumns; col < t.columns.length; col++) {
    if (cellAtGrid(table, at, col)) writes.push({ row: at, col, formula: range(f, t.headerRows, col, at - 1, col) });
  }
  return { table: write(table, writes), selection: { row: at, col: 0, rowEnd: at, colEnd: t.columns.length - 1 } };
}
