// Перенос строк и столбцов — как в модели (crates/model/tests/table_move.rs);
// ссылки формул — в общих случаях fixtures/formulaShiftCases.json.
import { describe, expect, it } from "vitest";

import type { TableObject } from "../../bindings/TableObject";
import { cellPlainText, newTable, setCellText } from "./table";
import { cellPlaces } from "./tableLook";
import { mergeCells } from "./tableMerge";
import { canMoveColumns, moveColumns, moveRows, moveTarget } from "./tableMove";

/** Таблица с текстом «r,c», высота строки r — 40 + r, ширина столбца c — 100 + c. */
function filled(rows: number, cols: number): TableObject {
  let t = newTable(rows, cols, { columnWidth: 100, rowHeight: 40 });
  t = { ...t, headerRows: 0, columns: t.columns.map((_, c) => 100 + c), rows: t.rows.map((r, i) => ({ ...r, height: 40 + i })) };
  for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) t = setCellText(t, r, c, `${r},${c}`);
  return t;
}

const grid = (t: TableObject) => {
  const g = t.rows.map(() => t.columns.map(() => ""));
  for (const p of cellPlaces(t)) for (let r = p.row; r < p.rowEnd; r++) for (let c = p.col; c < p.colEnd; c++) g[r][c] = cellPlainText(p.cell);
  return g;
};

describe("перенос строк и столбцов, как в Keynote", () => {
  it("строки едут целиком, с высотой", () => {
    const t = moveRows(filled(4, 2), 2, 2, 0)!;
    expect(grid(t).map((r) => r[0])).toEqual(["2,0", "3,0", "0,0", "1,0"]);
    expect(t.rows.map((r) => r.height)).toEqual([42, 43, 40, 41]);
  });

  it("столбцы едут целиком, с шириной; объединённая ячейка внутри — вместе с ними", () => {
    const t = moveColumns(mergeCells(filled(2, 4), { row: 0, col: 1, rowEnd: 1, colEnd: 2 }), 1, 2, 4)!;
    const g = grid(t);
    expect(g[0].slice(0, 2)).toEqual(["0,0", "0,3"]);
    expect(g[0][2]).toBe(g[1][3]);
    expect(t.columns).toEqual([100, 103, 101, 102]);
  });

  it("перенос, режущий объединённую ячейку, и уход из своей части — нельзя", () => {
    const merged = mergeCells(filled(4, 3), { row: 1, col: 0, rowEnd: 2, colEnd: 0 });
    expect(moveRows(merged, 2, 1, 0)).toBeNull();
    expect(moveRows(merged, 3, 1, 2)).toBeNull();
    expect(moveRows(merged, 3, 1, 1)).not.toBeNull();
    const parts = { ...filled(5, 1), headerRows: 1, footerRows: 1 };
    expect(moveRows(parts, 4, 1, 1)).toBeNull();
    expect(moveRows(parts, 1, 1, 5)).toBeNull();
    expect(grid(moveRows(parts, 1, 1, 4)!).map((r) => r[0])).toEqual(["0,0", "2,0", "3,0", "1,0", "4,0"]);
    const cols = { ...filled(1, 4), headerColumns: 2 };
    expect(canMoveColumns(cols, 1, 1, 0)).toBe(true);
    expect(canMoveColumns(cols, 3, 1, 1)).toBe(false);
  });

  it("место протяжки — ближайшая граница строк сомкнутой таблицы, как в Keynote; своё место и чужая часть — null", () => {
    const t = { ...filled(4, 3), headerRows: 1 }; // высоты 40, 41, 42, 43
    // Без строки 1 границы 0, 40, 82, 125.
    expect(moveTarget(t, "rows", 1, 1, 120)).toBe(4);
    expect(moveTarget(t, "rows", 1, 1, 85)).toBe(3);
    expect(moveTarget(t, "rows", 1, 1, 45)).toBeNull();
    // Без строки 3 границы 0, 40, 81, 123.
    expect(moveTarget(t, "rows", 3, 1, 85)).toBe(2);
    expect(moveTarget(t, "rows", 3, 1, 10)).toBeNull();
    // Без столбца 0 границы 0, 101, 203.
    expect(moveTarget(t, "columns", 0, 1, 300)).toBe(3);
  });
});
