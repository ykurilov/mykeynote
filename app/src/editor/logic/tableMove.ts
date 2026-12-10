// Перенос строк и столбцов, как в Keynote: выбранные строки (столбцы) едут целиком —
// с высотой (шириной), видом и формулами — на место перед строкой `to` (номер до переноса).
// Строки не уходят из своей части: заголовок, тело и итоги переставляются каждый у себя.
// Объединённую ячейку перенос не режет. Так же — в модели (table/grid/move_lines.rs).
import type { TableObject } from "../../bindings/TableObject";
import { movedLine, shiftTableFormulas } from "./formulaRefs";
import { fromGrid, toGrid } from "./table";
import { cellPlaces } from "./tableLook";

type Part = [number, number];

function movable(parts: Part[], from: number, count: number, to: number): boolean {
  const end = from + count;
  return count > 0 && !(to >= from && to <= end) && parts.some(([s, e]) => s <= from && end <= e && s <= to && to <= e);
}

export function canMoveRows(t: TableObject, from: number, count: number, to: number): boolean {
  const n = t.rows.length;
  const header = Math.min(t.headerRows, n);
  const footer = n - Math.min(t.footerRows, n - header);
  const parts: Part[] = [[0, header], [header, footer], [footer, n]];
  const places = cellPlaces(t);
  const cuts = (x: number) => places.some((p) => p.row < x && x < p.rowEnd);
  return movable(parts, from, count, to) && ![from, from + count, to].some(cuts);
}

export function canMoveColumns(t: TableObject, from: number, count: number, to: number): boolean {
  const n = t.columns.length;
  const header = Math.min(t.headerColumns, n);
  const places = cellPlaces(t);
  const cuts = (x: number) => places.some((p) => p.col < x && x < p.colEnd);
  return movable([[0, header], [header, n]], from, count, to) && ![from, from + count, to].some(cuts);
}

/** Элементы на новых местах: `moved[старое] = новое`. */
function reorder<T>(items: T[], from: number, count: number, to: number): T[] {
  const out = new Array<T>(items.length);
  items.forEach((x, i) => (out[movedLine(i, from, count, to)] = x));
  return out;
}

/** Таблица, где `count` строк с `from` встали перед строкой `to`; нельзя или некуда — null. */
export function moveRows(t: TableObject, from: number, count: number, to: number): TableObject | null {
  if (!canMoveRows(t, from, count, to)) return null;
  return shiftTableFormulas({ ...t, rows: reorder(t.rows, from, count, to) }, { kind: "moveRows", from, count, to });
}

/** Таблица, где `count` столбцов с `from` встали перед столбцом `to`; нельзя или некуда — null. */
export function moveColumns(t: TableObject, from: number, count: number, to: number): TableObject | null {
  if (!canMoveColumns(t, from, count, to)) return null;
  const g = toGrid(t).map((row) => reorder(row, from, count, to));
  const moved = fromGrid(t, g, reorder(t.columns, from, count, to));
  return shiftTableFormulas(moved, { kind: "moveColumns", from, count, to });
}

/** Место переноса при протяжке номера строки (буквы столбца): ближайшая к `offset` граница
 *  строк (столбцов), считая от верхнего (левого) края таблицы, в точках слайда. Туда нельзя
 *  или перенос ничего не меняет — null. */
export function moveTarget(t: TableObject, axis: "rows" | "columns", from: number, count: number, offset: number): number | null {
  // Как в Keynote: пока строки тянут, таблица сомкнута без них — границы считаются по оставшимся.
  const all = axis === "rows" ? t.rows.map((r) => r.height) : t.columns;
  const sizes = all.filter((_, i) => i < from || i >= from + count);
  const edges = sizes.reduce((acc, s) => [...acc, acc[acc.length - 1] + s], [0]);
  const gap = edges.reduce((best, e, i) => (Math.abs(offset - e) < Math.abs(offset - edges[best]) ? i : best), 0);
  const to = gap <= from ? gap : gap + count;
  const ok = axis === "rows" ? canMoveRows(t, from, count, to) : canMoveColumns(t, from, count, to);
  return ok ? to : null;
}
