// Строки заголовков из меню номера строки, как в Keynote. У первой строки тела —
// «Добавить строку заголовков выше» и «Преобразовать в строку заголовков», у строк
// заголовков — «Добавить строку заголовков ниже», у остальных строк этих пунктов нет.
// Вид заголовка таблица берёт по числу строк-заголовков. Не больше пяти.
import type { TableObject } from "../../bindings/TableObject";
import { insertRow } from "./table";
import { cellPlaces, maxEdgeRows } from "./tableLook";

const MAX_HEADER_ROWS = 5;

const roomForHeader = (t: TableObject) => t.headerRows < MAX_HEADER_ROWS;
const isFirstBodyRow = (t: TableObject, row: number) => row === t.headerRows && row < t.rows.length - t.footerRows;

export const canAddHeaderRowAbove = (t: TableObject, row: number) => roomForHeader(t) && isFirstBodyRow(t, row);

export const canAddHeaderRowBelow = (t: TableObject, row: number) => roomForHeader(t) && row >= 0 && row < t.headerRows;

/** Первую строку тела можно сделать заголовком, если она не часть ячейки, объединённой по вертикали. */
export function canConvertToHeaderRow(t: TableObject, row: number): boolean {
  // Строка тела становится заголовком — тело не должно опустеть.
  if (t.headerRows >= maxEdgeRows(t.rows.length, t.footerRows) || !isFirstBodyRow(t, row)) return false;
  return !cellPlaces(t).some((p) => p.rowEnd - p.row > 1 && p.row <= row && p.rowEnd > row);
}

/** Пустая строка встаёт последней строкой заголовков. */
export function addHeaderRowAbove(t: TableObject, row: number): TableObject {
  if (!canAddHeaderRowAbove(t, row)) return t;
  return { ...insertRow(t, row), headerRows: t.headerRows + 1 };
}

/** Пустая строка заголовка встаёт прямо под строкой заголовков `row`. */
export function addHeaderRowBelow(t: TableObject, row: number): TableObject {
  if (!canAddHeaderRowBelow(t, row)) return t;
  return { ...insertRow(t, row + 1), headerRows: t.headerRows + 1 };
}

/** Строка остаётся на месте и становится последней строкой заголовков. */
export function convertToHeaderRow(t: TableObject, row: number): TableObject {
  if (!canConvertToHeaderRow(t, row)) return t;
  return { ...t, headerRows: t.headerRows + 1 };
}

/** Как в Keynote, общая высота таблицы `total` не меняется: новая строка получает
 *  высоту `newRowHeight` (одна строка текста), затем все строки, и новая тоже,
 *  ужимаются в одной пропорции. Нижнего предела по высоте текста нет, как у Keynote. */
export function keepTableHeight(t: TableObject, newRow: number, newRowHeight: number, total: number): TableObject {
  const sum = t.rows.reduce((a, r, i) => a + (i === newRow ? newRowHeight : r.height), 0);
  if (sum <= 0) return t;
  const k = total / sum;
  return { ...t, rows: t.rows.map((r, i) => ({ ...r, height: (i === newRow ? newRowHeight : r.height) * k })) };
}
