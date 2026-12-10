// Строки (столбцы), вытянутые за таблицу на холст, становятся новой таблицей, как в Keynote
// (замер 01.12): они уходят из таблицы целиком — с высотой (шириной), видом и формулами,
// новая таблица — с теми же столбцами (строками) и видом. Строки заголовка и итогов остаются
// заголовком и итогами. Ссылки внутри вынесенного едут за ним; ссылки, которые разошлись по
// двум таблицам, — «#REF!», как при удалении строк. Отпущенные на другую таблицу — встают в неё
// на ближайшую к указателю границу (замер 01.12): со своим видом, высотой (шириной), а цель
// дорастает пустыми ячейками до их числа столбцов (строк). Так же — в модели (table/grid/move_lines.rs).
import type { TableObject } from "../../bindings/TableObject";
import type { Point } from "./geometry";
import { deleteColumn, deleteRow, fromGrid, insertColumn, insertRow, toGrid } from "./table";
import { cellPlaces } from "./tableLook";
import { withoutShiftMark } from "./tableRefShifts";

type Axis = "rows" | "columns";

const cutsAt = (t: TableObject, axis: Axis, x: number) =>
  cellPlaces(t).some((p) => (axis === "rows" ? p.row < x && x < p.rowEnd : p.col < x && x < p.colEnd));

/** Можно ли вынести `count` строк (столбцов) с `from`: не все, внутри таблицы, без разреза объединённой ячейки. */
export function canExtractLines(t: TableObject, axis: Axis, from: number, count: number): boolean {
  const n = axis === "rows" ? t.rows.length : t.columns.length;
  if (count < 1 || from < 0 || from + count > n || count >= n) return false;
  return !cutsAt(t, axis, from) && !cutsAt(t, axis, from + count);
}

/** Таблица без вынесенных строк (столбцов) и новая таблица из них; нельзя — null. */
export function extractLines(t: TableObject, axis: Axis, from: number, count: number): { rest: TableObject; piece: TableObject } | null {
  if (!canExtractLines(t, axis, from, count)) return null;
  const remove = axis === "rows" ? deleteRow : deleteColumn;
  const n = axis === "rows" ? t.rows.length : t.columns.length;
  let rest = t;
  for (let i = 0; i < count; i++) rest = remove(rest, from);
  // Новая таблица — та же, без всего остального: с конца, потом с начала.
  let piece = t;
  for (let i = n - 1; i >= from + count; i--) piece = remove(piece, i);
  for (let i = 0; i < from; i++) piece = remove(piece, 0);
  // Сдвиги ссылок помечают таблицу для соседей; у новой таблицы соседи на неё не ссылаются.
  return { rest, piece: withoutShiftMark(piece) };
}

/** Указатель протяжки ушёл за таблицу, сомкнутую без поднятых строк (столбцов), дальше `margin`
 *  (полоса линейки): отпустить — значит вынести их в новую таблицу. Точки слайда. */
export function pulledOut(t: TableObject, frame: Point, axis: Axis, from: number, count: number, p: Point, margin: number): boolean {
  const lifted = (i: number) => i >= from && i < from + count;
  const width = t.columns.reduce((s, w, i) => s + (axis === "columns" && lifted(i) ? 0 : w), 0);
  const height = t.rows.reduce((s, r, i) => s + (axis === "rows" && lifted(i) ? 0 : r.height), 0);
  return p.x < frame.x - margin || p.x > frame.x + width + margin || p.y < frame.y - margin || p.y > frame.y + height + margin;
}


/** Цель `target` со строками (столбцами) таблицы `piece`, вставленными перед `at`; нельзя — null.
 *  Сдвиги ссылок цели остаются меткой на ней (tableRefShifts.ts). */
export function insertLinesInto(target: TableObject, piece: TableObject, axis: Axis, at: number): TableObject | null {
  const rows = axis === "rows";
  const n = rows ? target.rows.length : target.columns.length;
  if (at < 0 || at > n || cutsAt(target, axis, at)) return null;
  let t = target;
  let p = withoutShiftMark(piece);
  // Цель дорастает до размера куска поперёк вставки, кусок — до размера цели.
  if (rows) {
    while (t.columns.length < p.columns.length) {
      const i = t.columns.length;
      t = insertColumn(t, i);
      t = { ...t, columns: t.columns.map((w, c) => (c === i ? p.columns[i] : w)) };
    }
    while (p.columns.length < t.columns.length) p = insertColumn(p, p.columns.length);
  } else {
    while (t.rows.length < p.rows.length) {
      const i = t.rows.length;
      t = insertRow(t, i);
      t = { ...t, rows: t.rows.map((r, k) => (k === i ? { ...r, height: p.rows[i].height } : r)) };
    }
    while (p.rows.length < t.rows.length) p = insertRow(p, p.rows.length);
  }
  // Кусок сдвигается на место вставки (его формулы едут с ним), в цели — пустые строки под него.
  const count = rows ? p.rows.length : p.columns.length;
  for (let i = 0; i < at; i++) p = rows ? insertRow(p, 0) : insertColumn(p, 0);
  for (let i = 0; i < count; i++) t = rows ? insertRow(t, at) : insertColumn(t, at);
  const g = toGrid(t);
  const pg = toGrid(p);
  const heights = t.rows.map((r) => r.height);
  const columns = [...t.columns];
  for (let i = at; i < at + count; i++) {
    if (rows) {
      g[i] = pg[i];
      heights[i] = p.rows[i].height;
    } else {
      g.forEach((row, r) => (row[i] = pg[r][i]));
      columns[i] = p.columns[i];
    }
  }
  return fromGrid(t, g, columns, heights);
}

/** Место вставки в таблицу под указателем: ближайшая граница строк (столбцов), не режущая
 *  объединённую ячейку; указатель мимо таблицы — null. Точки слайда. */
export function dropIndex(t: TableObject, frame: Point, axis: Axis, p: Point): number | null {
  const width = t.columns.reduce((s, w) => s + w, 0);
  const height = t.rows.reduce((s, r) => s + r.height, 0);
  if (p.x < frame.x || p.x > frame.x + width || p.y < frame.y || p.y > frame.y + height) return null;
  const sizes = axis === "rows" ? t.rows.map((r) => r.height) : t.columns;
  const pos = axis === "rows" ? p.y - frame.y : p.x - frame.x;
  let best: number | null = null;
  let edge = 0;
  for (let i = 0; i <= sizes.length; i++) {
    if (!cutsAt(t, axis, i) && (best === null || Math.abs(pos - edge) < Math.abs(pos - edgeOf(sizes, best)))) best = i;
    edge += sizes[i] ?? 0;
  }
  return best;
}

const edgeOf = (sizes: number[], i: number) => sizes.slice(0, i).reduce((s, x) => s + x, 0);
