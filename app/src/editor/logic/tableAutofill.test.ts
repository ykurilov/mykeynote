import { describe, expect, it } from "vitest";

import type { TableObject } from "../../bindings/TableObject";
import cases from "./fixtures/tableAutofillCases.json";
import { cellPlainText, newTable, setCellText } from "./table";
import { autofill, autofillTarget } from "./tableAutofill";
import { mergeCells } from "./tableMerge";

function grid(rows: string[][]): TableObject {
  let t = newTable(rows.length, rows[0].length, { columnWidth: 100, rowHeight: 40 });
  rows.forEach((r, i) => r.forEach((s, j) => (t = setCellText(t, i, j, s))));
  return t;
}
const texts = (t: TableObject) => t.rows.map((r) => r.cells.map(cellPlainText));

describe("автозаполнение, как в Keynote", () => {
  for (const c of cases.cases) {
    it(c.name, () => {
      const [row, col, rowEnd, colEnd] = c.from;
      const t = autofill(grid(c.grid), { row, col, rowEnd, colEnd }, c.dir as "down" | "right", c.count);
      expect(texts(t)).toEqual(c.expect);
    });
  }

  it("вид ячейки едет вместе с текстом", () => {
    let t = grid([["Пункт 1"], [""]]);
    t = { ...t, rows: t.rows.map((r, i) => (i === 0 ? { ...r, cells: [{ ...r.cells[0], fill: { type: "solid", color: "#ff0000" } }] } : r)) };
    const out = autofill(t, { row: 0, col: 0, rowEnd: 0, colEnd: 0 }, "down", 1);
    expect(out.rows[1].cells[0].fill).toEqual({ type: "solid", color: "#ff0000" });
    expect(out.rows[1].height).toBe(40);
  });

  it("объединённые ячейки в исходных или целевых — без изменений", () => {
    const t = mergeCells(grid([["1", "2"], ["", ""], ["", ""]]), { row: 1, col: 0, rowEnd: 1, colEnd: 1 });
    expect(autofill(t, { row: 0, col: 0, rowEnd: 0, colEnd: 1 }, "down", 2)).toBe(t);
  });
});

describe("куда тянут жёлтую точку", () => {
  const sel = { row: 1, col: 1, rowEnd: 2, colEnd: 1 };
  it("вниз — до строки под указателем, вправо — до столбца", () => {
    expect(autofillTarget(sel, "down", { row: 4, col: 0 })).toEqual({ dir: "down", count: 2 });
    expect(autofillTarget(sel, "right", { row: 0, col: 3 })).toEqual({ dir: "right", count: 2 });
  });
  it("внутри выбранного или выше — ничего", () => {
    expect(autofillTarget(sel, "down", { row: 2, col: 1 })).toEqual({ dir: "down", count: 0 });
    expect(autofillTarget(sel, "down", { row: 0, col: 1 })).toEqual({ dir: "down", count: 0 });
  });
});
