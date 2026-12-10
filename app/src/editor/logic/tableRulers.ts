// Линейки выбранной таблицы, как в Keynote: над таблицей полоса с буквами
// столбцов, слева — с номерами строк, на их пересечении кружок переноса.
// Выбранные ячейки подсвечивают свои столбцы и строки. Размеры полос — в
// точках экрана (замер Keynote), положение — по рамке таблицы на холсте.
import type { Frame } from "../../bindings/Frame";
import type { TableObject } from "../../bindings/TableObject";
import type { Point, Rect } from "./geometry";
import { selectionRange, type CellSelection } from "./cellSelection";

/** Толщина полосы и её отступ от таблицы, точки экрана. */
const BAR = 17;
const COLUMN_BAR_GAP = 9.5;
const ROW_BAR_GAP = 11.5;
/** Центр кружка переноса от левого верхнего угла таблицы. */
const GRIP = { dx: -20, dy: -18 };
/** Центр кружков «‖» и «=» от конца полосы: отступ 8,5 и радиус 10,5. */
const ADD_OFFSET = 19;

/** `lifted` — строка (столбец) сейчас в протяжке: на линейке её нет, остальные сомкнуты. */
/** `on` — бледная подсветка под выбранными ячейками; `whole` — выбрана целая строка (столбец), номер залит целиком. */
export type RulerCell = { label: string; on: boolean; whole: boolean; lifted: boolean };
/** Строки или столбцы, которые тянут на новое место. */
export type LiftedRulerLines = { axis: "rows" | "columns"; from: number; count: number };
export type TableRulers = {
  columnBar: Rect;
  rowBar: Rect;
  columns: (RulerCell & { x: number; width: number })[];
  rows: (RulerCell & { y: number; height: number })[];
  grip: Point;
  /** Кружок «‖» — протяжкой добавляет столбцы; «=» — строки. */
  addColumn: Point;
  addRow: Point;
  /** Границы справа от каждой буквы и под каждым номером: протяжка меняет размер. */
  columnDividers: { index: number; x: number }[];
  rowDividers: { index: number; y: number }[];
};

/** A, B, …, Z, AA, AB, … */
export function columnLabel(i: number): string {
  let s = "";
  for (let n = i + 1; n > 0; n = Math.floor((n - 1) / 26)) s = String.fromCharCode(65 + ((n - 1) % 26)) + s;
  return s;
}

/** Линейки таблицы `t` в рамке `frame` при масштабе холста `scale`; у повёрнутой таблицы их нет. */
/** Пока строки (столбцы) тянут, как в Keynote: их на линейке нет, остальные сомкнуты с прежними номерами, подсветки выбора нет. */
export function tableRulers(t: TableObject, frame: Frame, scale: number, sel: CellSelection | null, lifted: LiftedRulerLines | null = null): TableRulers | null {
  if (frame.rotation !== 0) return null;
  const range = sel && !lifted ? selectionRange(t, sel) : null;
  // Целые строки (столбцы), как в Keynote: залит их номер, другая линейка без подсветки.
  const wholeRows = !!range && range.col === 0 && range.colEnd === t.columns.length - 1 && !(range.row === 0 && range.rowEnd === t.rows.length - 1);
  const wholeColumns = !!range && range.row === 0 && range.rowEnd === t.rows.length - 1 && !(range.col === 0 && range.colEnd === t.columns.length - 1);
  const isLifted = (axis: LiftedRulerLines["axis"], i: number) => !!lifted && lifted.axis === axis && i >= lifted.from && i < lifted.from + lifted.count;
  const left = frame.x * scale;
  const top = frame.y * scale;
  let x = left;
  const columns = t.columns.map((w, i) => {
    const gone = isLifted("columns", i);
    const c = { label: columnLabel(i), x, width: gone ? 0 : w * scale, on: !!range && !wholeRows && !wholeColumns && i >= range.col && i <= range.colEnd, whole: wholeColumns && i >= range!.col && i <= range!.colEnd, lifted: gone };
    x += c.width;
    return c;
  });
  let y = top;
  const rows = t.rows.map((r, i) => {
    const gone = isLifted("rows", i);
    const c = { label: String(i + 1), y, height: gone ? 0 : r.height * scale, on: !!range && !wholeRows && !wholeColumns && i >= range.row && i <= range.rowEnd, whole: wholeRows && i >= range!.row && i <= range!.rowEnd, lifted: gone };
    y += c.height;
    return c;
  });
  const columnBar = { x: left, y: top - COLUMN_BAR_GAP - BAR, width: x - left, height: BAR };
  const rowBar = { x: left - ROW_BAR_GAP - BAR, y: top, width: BAR, height: y - top };
  return {
    columnBar,
    rowBar,
    columns,
    rows,
    grip: { x: left + GRIP.dx, y: top + GRIP.dy },
    addColumn: { x: x + ADD_OFFSET, y: columnBar.y + BAR / 2 },
    addRow: { x: rowBar.x + BAR / 2, y: y + ADD_OFFSET },
    columnDividers: columns.flatMap((c, index) => (c.lifted ? [] : [{ index, x: c.x + c.width }])),
    rowDividers: rows.flatMap((c, index) => (c.lifted ? [] : [{ index, y: c.y + c.height }])),
  };
}

/** Призрак протяжки строк (столбцов): кусок таблицы до подъёма и его ярлычок на линейке, точки экрана.
 *  У повёрнутой таблицы линеек нет, тянуть не за что — нет и призрака (Keynote таблицы не поворачивает). */
export function liftedPiece(t: TableObject, frame: Frame, scale: number, lifted: LiftedRulerLines): { piece: Rect; tab: Rect } | null {
  const rulers = tableRulers(t, frame, scale, null);
  if (!rulers) return null;
  const { columnBar: cb, rowBar: rb } = rulers;
  const last = lifted.from + lifted.count - 1;
  if (lifted.axis === "rows") {
    const [a, b] = [rulers.rows[lifted.from], rulers.rows[last]];
    const piece = { x: cb.x, y: a.y, width: cb.width, height: b.y + b.height - a.y };
    return { piece, tab: { x: rb.x, y: piece.y, width: rb.width, height: piece.height } };
  }
  const [a, b] = [rulers.columns[lifted.from], rulers.columns[last]];
  const piece = { x: a.x, y: rb.y, width: b.x + b.width - a.x, height: rb.height };
  return { piece, tab: { x: piece.x, y: cb.y, width: piece.width, height: cb.height } };
}
