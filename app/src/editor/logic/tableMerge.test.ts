import { describe, expect, it } from "vitest";

import type { TableObject } from "../../bindings/TableObject";
import { cellPlainText, deleteColumn, deleteRow, insertColumn, insertRow, newTable, setCellText } from "./table";
import { cellPlaces } from "./tableLook";
import { canMerge, canUnmerge, cellIndexAt, mergeCells, unmergeCells } from "./tableMerge";

/** Таблица 3×3 с текстом «r,c» в каждой ячейке. */
function filled(): TableObject {
  let t = newTable(3, 3, { columnWidth: 100, rowHeight: 40 });
  for (let r = 0; r < 3; r++) for (let c = 0; c < 3; c++) t = setCellText(t, r, c, `${r},${c}`);
  return t;
}

/** Сетка: у каждой клетки — текст ячейки, которой она принадлежит. */
const grid = (t: TableObject) => {
  const g = t.rows.map(() => t.columns.map(() => ""));
  for (const p of cellPlaces(t)) for (let r = p.row; r < p.rowEnd; r++) for (let c = p.col; c < p.colEnd; c++) g[r][c] = cellPlainText(p.cell);
  return g;
};

describe("объединить и разъединить ячейки, как в Keynote", () => {
  it("объединение 2×2: одна ячейка на месте левой верхней, закрытые клетки уходят из строк", () => {
    const t = mergeCells(filled(), { row: 0, col: 1, rowEnd: 1, colEnd: 2 });
    const top = cellPlaces(t).find((p) => p.row === 0 && p.col === 1)!;
    expect([top.rowEnd, top.colEnd]).toEqual([2, 3]);
    expect(t.rows.map((r) => r.cells.length)).toEqual([2, 1, 3]);
    expect(grid(t)[2]).toEqual(["2,0", "2,1", "2,2"]);
    expect(grid(t)[1][0]).toBe("1,0");
  });

  it("текст как в Keynote: ячейки строки через табуляцию, строки — абзацами, пустые пропускаются, выравнивание влево", () => {
    let t = setCellText(filled(), 0, 2, "");
    t = mergeCells(t, { row: 0, col: 1, rowEnd: 1, colEnd: 2 });
    const cell = cellPlaces(t).find((p) => p.row === 0 && p.col === 1)!.cell;
    expect(cellPlainText(cell)).toBe("0,1\n1,1\t1,2");
    expect(cell.text.body.paragraphs.map((p) => p.style.align)).toEqual(["left", "left"]);
  });

  it("текст только в одной ячейке — остаётся как был, выравнивание не меняется", () => {
    let t = setCellText(setCellText(filled(), 0, 1, ""), 1, 0, "");
    t = setCellText(t, 1, 1, "");
    const before = cellPlaces(t).find((p) => p.row === 0 && p.col === 0)!.cell.text.body;
    t = mergeCells(t, { row: 0, col: 0, rowEnd: 1, colEnd: 1 });
    expect(cellPlaces(t).find((p) => p.row === 0 && p.col === 0)!.cell.text.body).toEqual(before);
  });

  it("объединить можно прямоугольник больше одной клетки; разъединить — если в нём есть объединённая", () => {
    const t = filled();
    expect(canMerge(t, { row: 0, col: 0, rowEnd: 0, colEnd: 0 })).toBe(false);
    expect(canMerge(t, { row: 0, col: 0, rowEnd: 0, colEnd: 1 })).toBe(true);
    expect(canUnmerge(t, { row: 0, col: 0, rowEnd: 2, colEnd: 2 })).toBe(false);
    const m = mergeCells(t, { row: 0, col: 0, rowEnd: 0, colEnd: 1 });
    expect(canUnmerge(m, { row: 0, col: 0, rowEnd: 0, colEnd: 1 })).toBe(true);
  });

  it("разъединить: текст в левой верхней, остальные клетки — пустые ячейки того же вида", () => {
    const m = mergeCells(filled(), { row: 1, col: 0, rowEnd: 2, colEnd: 1 });
    const t = unmergeCells(m, { row: 1, col: 0, rowEnd: 2, colEnd: 1 });
    expect(t.rows.every((r) => r.cells.length === 3)).toBe(true);
    expect(grid(t)).toEqual([
      ["0,0", "0,1", "0,2"],
      ["1,0\t1,1\n2,0\t2,1", "", "1,2"],
      ["", "", "2,2"],
    ]);
  });

  it("разъединить: флажок слитой ячейки не размножается, оформление — переходит", () => {
    const m = mergeCells(filled(), { row: 0, col: 0, rowEnd: 0, colEnd: 1 });
    m.rows[0].cells[0] = { ...m.rows[0].cells[0], format: { type: "checkbox" }, fill: { type: "solid", color: "#FF0000" } as never };
    const t = unmergeCells(m, { row: 0, col: 0, rowEnd: 0, colEnd: 1 });
    expect(t.rows[0].cells[0].format).toEqual({ type: "checkbox" });
    expect(t.rows[0].cells[1].format).toBeUndefined();
    expect(t.rows[0].cells[1].fill).toEqual(t.rows[0].cells[0].fill);
    const n = mergeCells(filled(), { row: 0, col: 0, rowEnd: 0, colEnd: 1 });
    n.rows[0].cells[0] = { ...n.rows[0].cells[0], format: { type: "percent", decimals: 1 } };
    expect(unmergeCells(n, { row: 0, col: 0, rowEnd: 0, colEnd: 1 }).rows[0].cells[1].format).toEqual({ type: "percent", decimals: 1 });
  });

  it("номер ячейки в строке по клетке сетки — с учётом закрытых клеток", () => {
    const t = mergeCells(filled(), { row: 0, col: 0, rowEnd: 1, colEnd: 1 });
    expect(cellIndexAt(t, 0, 2)).toBe(1);
    expect(cellIndexAt(t, 1, 2)).toBe(0);
    expect(cellIndexAt(t, 1, 1)).toBe(null);
    // Запись текста по клетке сетки попадает в нужную ячейку.
    expect(grid(setCellText(t, 1, 2, "x"))[1][2]).toBe("x");
  });
});

describe("строки и столбцы рядом с объединёнными ячейками", () => {
  const merged = () => mergeCells(filled(), { row: 0, col: 0, rowEnd: 1, colEnd: 1 });

  it("новый столбец внутри объединённой — она шире, остальные строки получают пустую ячейку", () => {
    const t = insertColumn(merged(), 1);
    expect(t.columns).toHaveLength(4);
    expect(grid(t)).toEqual([
      ["0,0\t0,1\n1,0\t1,1", "0,0\t0,1\n1,0\t1,1", "0,0\t0,1\n1,0\t1,1", "0,2"],
      ["0,0\t0,1\n1,0\t1,1", "0,0\t0,1\n1,0\t1,1", "0,0\t0,1\n1,0\t1,1", "1,2"],
      ["2,0", "", "2,1", "2,2"],
    ]);
  });

  it("новая строка внутри объединённой — она выше", () => {
    const t = insertRow(merged(), 1);
    expect(grid(t).map((r) => r[2])).toEqual(["0,2", "", "1,2", "2,2"]);
    expect(grid(t)[1][0]).toBe(grid(t)[0][0]);
  });

  it("новый столбец справа от объединённой не трогает её", () => {
    const t = insertColumn(merged(), 2);
    expect(grid(t)[0]).toEqual(["0,0\t0,1\n1,0\t1,1", "0,0\t0,1\n1,0\t1,1", "", "0,2"]);
  });

  it("удалить столбец, через который идёт объединённая, — она уже; её первый столбец — текст остаётся", () => {
    expect(grid(deleteColumn(merged(), 1))).toEqual([
      ["0,0\t0,1\n1,0\t1,1", "0,2"],
      ["0,0\t0,1\n1,0\t1,1", "1,2"],
      ["2,0", "2,2"],
    ]);
    expect(grid(deleteColumn(merged(), 0))[0]).toEqual(["0,0\t0,1\n1,0\t1,1", "0,2"]);
  });

  it("удалить строку, через которую идёт объединённая, — она ниже", () => {
    const t = deleteRow(merged(), 0);
    expect(grid(t)).toEqual([
      ["0,0\t0,1\n1,0\t1,1", "0,0\t0,1\n1,0\t1,1", "1,2"],
      ["2,0", "2,1", "2,2"],
    ]);
  });
});
