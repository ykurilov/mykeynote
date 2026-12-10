// «Формат › Таблица › Выбрать», как в Keynote: строка или столбец выбранных ячеек,
// первое или последнее значение в строке (столбце) и вся область до него.
import type { TableObject } from "../../bindings/TableObject";
import { cellPlainText, toGrid } from "./table";
import type { CellRange } from "./tableLook";

export type TableSelectKind =
  | "row"
  | "column"
  | "firstInRow"
  | "lastInRow"
  | "firstInColumn"
  | "lastInColumn"
  | "toFirstInRow"
  | "toLastInRow"
  | "toFirstInColumn"
  | "toLastInColumn";

/** Новый выбор; null — значения в строке (столбце) нет, выбор прежний. */
export function selectInTable(t: TableObject, r: CellRange, kind: TableSelectKind): CellRange | null {
  const rows = t.rows.length;
  const cols = t.columns.length;
  if (kind === "row") return { row: r.row, rowEnd: r.rowEnd, col: 0, colEnd: cols - 1 };
  if (kind === "column") return { row: 0, rowEnd: rows - 1, col: r.col, colEnd: r.colEnd };
  const grid = toGrid(t);
  const filled = (row: number, col: number) => {
    const slot = grid[row]?.[col];
    return !!slot && "cell" in slot && cellPlainText(slot.cell).trim() !== "";
  };
  const inRow = kind.endsWith("InRow");
  const first = kind === "firstInRow" || kind === "firstInColumn" || kind === "toFirstInRow" || kind === "toFirstInColumn";
  const n = inRow ? cols : rows;
  const order = Array.from({ length: n }, (_, i) => (first ? i : n - 1 - i));
  const hit = order.find((i) => (inRow ? filled(r.row, i) : filled(i, r.col)));
  if (hit === undefined) return null;
  const one = inRow ? { row: r.row, rowEnd: r.row, col: hit, colEnd: hit } : { row: hit, rowEnd: hit, col: r.col, colEnd: r.col };
  if (!kind.startsWith("to")) return one;
  return inRow
    ? { row: r.row, rowEnd: r.row, col: Math.min(hit, r.col), colEnd: Math.max(hit, r.col) }
    : { row: Math.min(hit, r.row), rowEnd: Math.max(hit, r.row), col: r.col, colEnd: r.col };
}
