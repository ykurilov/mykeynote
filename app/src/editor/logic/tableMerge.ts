// «Таблица › Объединить ячейки» и «Разъединить ячейки», как в Keynote: выбранный
// прямоугольник становится одной ячейкой на месте левой верхней; текст ячеек одной
// строки — через табуляцию, строки — абзацами, влево; разъединение оставляет текст в левой верхней.
import type { Paragraph } from "../../bindings/Paragraph";
import type { TableCell } from "../../bindings/TableCell";
import type { TableObject } from "../../bindings/TableObject";
import { cellIndexAt, fromGrid, toGrid, type GridSlot } from "./table";
import type { CellRange } from "./tableLook";

export { cellIndexAt };

const CONTROLS = new Set(["checkbox", "starRating", "slider", "stepper", "popupMenu"]);

/** Формат для пустой ячейки после разъединения: вид числа переходит, флажок, звёзды, ползунок, степпер и меню — нет. */
const formatForEmpty = (c: TableCell) => (c.format && CONTROLS.has(c.format.type) ? undefined : c.format);

const hasText = (c: TableCell) => c.text.body.paragraphs.some((p) => p.runs.some((r) => r.text.length > 0));

/** Прямоугольник больше одной клетки. */
export function canMerge(t: TableObject, r: CellRange): boolean {
  return r.rowEnd < t.rows.length && r.colEnd < t.columns.length && (r.rowEnd > r.row || r.colEnd > r.col);
}

/** В прямоугольнике есть объединённая ячейка. */
export function canUnmerge(t: TableObject, r: CellRange): boolean {
  return origins(toGrid(t), r).some(({ cell }) => cell.colSpan > 1 || cell.rowSpan > 1);
}

function origins(g: GridSlot[][], r: CellRange) {
  const out: { row: number; col: number; cell: TableCell }[] = [];
  for (let row = r.row; row <= r.rowEnd; row++)
    for (let col = r.col; col <= r.colEnd; col++) {
      const slot = g[row]?.[col];
      if (slot && "cell" in slot) out.push({ row, col, cell: slot.cell });
    }
  return out;
}

/** Объединить прямоугольник `r` (концы включительно; объединённые ячейки должны входить в него целиком). */
export function mergeCells(t: TableObject, r: CellRange): TableObject {
  if (!canMerge(t, r)) return t;
  const g = toGrid(t);
  const cells = origins(g, r);
  const first = cells.find((c) => c.row === r.row && c.col === r.col)?.cell ?? cells[0]?.cell;
  if (!first) return t;
  const filled = cells.filter((c) => hasText(c.cell));
  const paragraphs = filled.length > 1 ? joinedLikeKeynote(filled) : (filled[0] ?? { cell: first }).cell.text.body.paragraphs;
  for (let row = r.row; row <= r.rowEnd; row++) for (let col = r.col; col <= r.colEnd; col++) g[row][col] = { by: [r.row, r.col] };
  g[r.row][r.col] = { cell: { ...first, text: { ...first.text, body: { paragraphs } }, colSpan: r.colEnd - r.col + 1, rowSpan: r.rowEnd - r.row + 1 } };
  return fromGrid(t, g);
}

/** Как в Keynote: ячейки одной строки — один абзац через табуляцию, строки — абзацами,
 *  выравнивание влево. Абзацы внутри ячейки остаются, следующая ячейка продолжает последний. */
function joinedLikeKeynote(filled: { row: number; cell: TableCell }[]): Paragraph[] {
  const out: Paragraph[] = [];
  let row = -1;
  for (const { row: r, cell } of filled) {
    const newRow = r !== row;
    row = r;
    cell.text.body.paragraphs.forEach((p, j) => {
      if (newRow || j > 0) {
        out.push({ ...p, runs: p.runs.map((x) => ({ ...x })), style: { ...p.style, align: "left" } });
        return;
      }
      const last = out[out.length - 1];
      last.runs = [...last.runs, { text: "\t", style: { ...(last.runs[last.runs.length - 1]?.style ?? {}) } }, ...p.runs.map((x) => ({ ...x }))];
    });
  }
  return out;
}

/** Разъединить все объединённые ячейки, задетые прямоугольником `r`. */
export function unmergeCells(t: TableObject, r: CellRange): TableObject {
  const g = toGrid(t);
  const all = origins(g, { row: 0, col: 0, rowEnd: g.length - 1, colEnd: t.columns.length - 1 });
  const touched = all.filter(({ row, col, cell }) => row <= r.rowEnd && row + cell.rowSpan > r.row && col <= r.colEnd && col + cell.colSpan > r.col);
  for (const { row, col, cell } of touched) {
    if (cell.colSpan < 2 && cell.rowSpan < 2) continue;
    const empty: TableCell = { ...cell, text: { ...cell.text, body: { paragraphs: [{ runs: [{ text: "", style: cell.text.body.paragraphs[0]?.runs[0]?.style ?? {} }], style: cell.text.body.paragraphs[0]?.style ?? {}, level: 0 }] } }, format: formatForEmpty(cell), colSpan: 1, rowSpan: 1 };
    for (let rr = row; rr < row + cell.rowSpan; rr++) for (let cc = col; cc < col + cell.colSpan; cc++) g[rr][cc] = { cell: { ...empty } };
    g[row][col] = { cell: { ...cell, colSpan: 1, rowSpan: 1 } };
  }
  return fromGrid(t, g);
}
