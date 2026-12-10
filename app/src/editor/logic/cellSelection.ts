// Выбор ячеек таблицы на холсте, как в Keynote: щелчок по ячейке выбранной
// таблицы выбирает её, протяжка и Shift-щелчок — прямоугольник ячеек,
// стрелки двигают выбор, с Shift — тянут его второй угол. Объединённая
// ячейка всегда попадает в выбор целиком.
import type { TableCell } from "../../bindings/TableCell";
import type { TableObject } from "../../bindings/TableObject";
import type { Rect } from "./geometry";
import type { SlideObject } from "../../bindings/SlideObject";
import type { Point } from "./geometry";
import { cellAt, cellRect } from "./table";
import { cellPlaces, updateCells, type CellPlace, type CellRange } from "./tableLook";

/** Выбранные ячейки таблицы `object`: первый угол (`row`, `col`) — где
 *  начали выбор, второй (`toRow`, `toCol`) — куда дотянули; нет — одна ячейка.
 *  Номера — места в сетке (строка и столбец), не номера в массиве строки. */
export interface CellSelection {
  object: string;
  row: number;
  col: number;
  toRow?: number;
  toCol?: number;
}

function placeAt(t: TableObject, row: number, col: number): CellPlace | undefined {
  return cellPlaces(t).find((p) => row >= p.row && row < p.rowEnd && col >= p.col && col < p.colEnd);
}

/** Начало ячейки, которой принадлежит клетка (`row`, `col`): у объединённой — её левый верхний угол. */
export function cellOrigin(t: TableObject, row: number, col: number): { row: number; col: number } {
  const p = placeAt(t, row, col);
  return p ? { row: p.row, col: p.col } : { row, col };
}

/** Оба угла выбора — в таблице. Нет — когда выбор поставлен раньше, чем пришла таблица
 *  с новыми строками (столбцами): ядро присылает документ после ответа на правку. */
export function selectionFits(t: TableObject, s: CellSelection): boolean {
  const inRows = (r: number) => r >= 0 && r < t.rows.length;
  const inCols = (c: number) => c >= 0 && c < t.columns.length;
  return inRows(s.row) && inRows(s.toRow ?? s.row) && inCols(s.col) && inCols(s.toCol ?? s.col);
}

/** Прямоугольник выбранных ячеек (концы включительно), расширенный так,
 *  чтобы объединённые ячейки входили целиком. */
export function selectionRange(t: TableObject, s: CellSelection): CellRange {
  const r: CellRange = {
    row: Math.min(s.row, s.toRow ?? s.row),
    col: Math.min(s.col, s.toCol ?? s.col),
    rowEnd: Math.max(s.row, s.toRow ?? s.row),
    colEnd: Math.max(s.col, s.toCol ?? s.col),
  };
  const places = cellPlaces(t);
  for (let changed = true; changed; ) {
    changed = false;
    for (const p of places) {
      const touches = p.row <= r.rowEnd && p.rowEnd - 1 >= r.row && p.col <= r.colEnd && p.colEnd - 1 >= r.col;
      if (!touches) continue;
      const next = { row: Math.min(r.row, p.row), col: Math.min(r.col, p.col), rowEnd: Math.max(r.rowEnd, p.rowEnd - 1), colEnd: Math.max(r.colEnd, p.colEnd - 1) };
      if (next.row !== r.row || next.col !== r.col || next.rowEnd !== r.rowEnd || next.colEnd !== r.colEnd) {
        Object.assign(r, next);
        changed = true;
      }
    }
  }
  return r;
}

/** Прямоугольник ячеек в точках от левого верхнего угла таблицы. */
export function rangeRect(t: TableObject, r: CellRange): Rect {
  const a = cellRect(t, r.row, r.col);
  const b = cellRect(t, r.rowEnd, r.colEnd);
  return { x: a.x, y: a.y, width: b.x + b.width - a.x, height: b.y + b.height - a.y };
}

/** Стрелка: шаг на (`dRow`, `dCol`). Без `extend` выбор становится одной
 *  соседней ячейкой второго угла, с `extend` второй угол сдвигается. */
export function stepSelection(t: TableObject, s: CellSelection, dRow: number, dCol: number, extend: boolean): CellSelection {
  const rows = t.rows.length;
  const cols = t.columns.length;
  const fromRow = s.toRow ?? s.row;
  const fromCol = s.toCol ?? s.col;
  const here = placeAt(t, fromRow, fromCol);
  let row = fromRow;
  let col = fromCol;
  if (here) {
    if (dRow > 0) row = here.rowEnd;
    else if (dRow < 0) row = here.row - 1;
    if (dCol > 0) col = here.colEnd;
    else if (dCol < 0) col = here.col - 1;
  }
  row = Math.max(0, Math.min(rows - 1, row));
  col = Math.max(0, Math.min(cols - 1, col));
  const there = placeAt(t, row, col);
  if (there) {
    // В объединённую ячейку входим её началом по оси шага, другую ось оставляем.
    if (dCol !== 0) col = there.col;
    if (dRow !== 0) row = there.row;
  }
  if (!extend) return { object: s.object, row, col, toRow: undefined, toCol: undefined };
  return { ...s, toRow: row, toCol: col };
}

/** Delete по выбранным ячейкам: текст стирается, вид ячеек и текста остаётся. */
export function clearCellsText(t: TableObject, r: CellRange): TableObject {
  return updateCells(t, r, (c) => {
    const first = c.text.body.paragraphs[0];
    return {
      ...c,
      text: { ...c.text, body: { paragraphs: [{ runs: [{ text: "", style: first?.runs[0]?.style ?? {} }], style: first?.style ?? {}, level: 0 }] } },
    };
  });
}

/** Щелчок по букве столбца (`columns`) или номеру строки (`rows`) на линейке:
 *  выбран весь столбец или строка; с Shift — от начала текущего выбора в этой таблице. */
export function rulerSelection(
  t: TableObject,
  object: string,
  cur: CellSelection | null,
  axis: "columns" | "rows",
  index: number,
  extend: boolean,
): CellSelection {
  const from = extend && cur?.object === object ? (axis === "columns" ? cur.col : cur.row) : index;
  const lastRow = t.rows.length - 1;
  const lastCol = t.columns.length - 1;
  return axis === "columns"
    ? { object, row: 0, col: from, toRow: lastRow, toCol: index }
    : { object, row: from, col: 0, toRow: index, toCol: lastCol };
}

/** Ячейка таблицы под точкой слайда, если сверху лежит таблица (не повёрнутая и не закреплённая). */
export function tableCellUnder(objects: SlideObject[], p: Point): { object: string; row: number; col: number } | null {
  for (let i = objects.length - 1; i >= 0; i--) {
    const o = objects[i];
    const f = o.frame;
    if (p.x < f.x || p.x > f.x + f.width || p.y < f.y || p.y > f.y + f.height) continue;
    if (o.content.type !== "table" || o.locked || f.rotation !== 0) return null;
    const c = cellAt(o.content, { x: p.x - f.x, y: p.y - f.y });
    if (!c) return null;
    const at = cellOrigin(o.content, c.row, c.col);
    return { object: o.id, row: at.row, col: at.col };
  }
  return null;
}

/** Курсор в выбранной пустой ячейке, как у Keynote; у ячейки с картинкой его нет (замер 01.12). */
export function showsEmptyCellCaret(cell: TableCell): boolean {
  if (cell.fill?.type === "image") return false;
  return !cell.text.body.paragraphs.some((p) => p.runs.some((run) => run.text.length > 0));
}
