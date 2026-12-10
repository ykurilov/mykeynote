import { describe, expect, it } from "vitest";

import type { TableObject } from "../../bindings/TableObject";
import { clearCellsText, rangeRect, showsEmptyCellCaret, tableCellUnder, rulerSelection, selectionFits, selectionRange, stepSelection } from "./cellSelection";
import { newTable, setCellText } from "./table";
import { mergeCells } from "./tableMerge";
import type { SlideObject } from "../../bindings/SlideObject";

// Таблица 4×3, ячейки 100×40.
const grid = (): TableObject => newTable(4, 3, { columnWidth: 100, rowHeight: 40 });
// Ячейка (1,0) объединена на две колонки: в строке 1 две ячейки в массиве.
const merged = (): TableObject => {
  const t = grid();
  const row = t.rows[1];
  return { ...t, rows: t.rows.map((r, i) => (i === 1 ? { ...row, cells: [{ ...row.cells[0], colSpan: 2 }, row.cells[2]] } : r)) };
};
const sel = (row: number, col: number, toRow?: number, toCol?: number) => ({ object: "t", row, col, toRow, toCol });

describe("прямоугольник выбранных ячеек", () => {
  it("выбор за краем таблицы не помещается: новые строки выбраны раньше, чем пришла таблица с ними", () => {
    expect(selectionFits(grid(), sel(3, 0, 3, 2))).toBe(true);
    expect(selectionFits(grid(), sel(4, 0, 4, 2))).toBe(false);
    expect(selectionFits(grid(), sel(0, 3))).toBe(false);
    expect(selectionFits(grid(), sel(-1, 0))).toBe(false);
  });

  it("одна ячейка", () => {
    expect(selectionRange(grid(), sel(2, 1))).toEqual({ row: 2, col: 1, rowEnd: 2, colEnd: 1 });
  });

  it("углы в любом порядке", () => {
    expect(selectionRange(grid(), sel(3, 2, 1, 0))).toEqual({ row: 1, col: 0, rowEnd: 3, colEnd: 2 });
  });

  it("объединённая ячейка попадает целиком", () => {
    expect(selectionRange(merged(), sel(0, 1, 1, 1))).toEqual({ row: 0, col: 0, rowEnd: 1, colEnd: 1 });
  });

  it("прямоугольник на слайде — от первой до последней ячейки", () => {
    expect(rangeRect(grid(), { row: 1, col: 1, rowEnd: 2, colEnd: 2 })).toEqual({ x: 100, y: 40, width: 200, height: 80 });
  });
});

describe("стрелки", () => {
  it("двигают одну ячейку и упираются в край", () => {
    expect(stepSelection(grid(), sel(0, 0), 0, 1, false)).toEqual(sel(0, 1));
    expect(stepSelection(grid(), sel(0, 0), -1, 0, false)).toEqual(sel(0, 0));
    expect(stepSelection(grid(), sel(3, 2), 1, 0, false)).toEqual(sel(3, 2));
  });

  it("с Shift тянут второй угол, первый на месте", () => {
    const a = stepSelection(grid(), sel(1, 1), 1, 0, true);
    expect(a).toEqual(sel(1, 1, 2, 1));
    expect(stepSelection(grid(), a, 0, 1, true)).toEqual(sel(1, 1, 2, 2));
  });

  it("без Shift выбор диапазона схлопывается в соседнюю ячейку от второго угла", () => {
    expect(stepSelection(grid(), sel(0, 0, 2, 1), 0, 1, false)).toEqual(sel(2, 2));
  });

  it("объединённую ячейку перешагивают целиком", () => {
    expect(stepSelection(merged(), sel(1, 0), 0, 1, false)).toEqual(sel(1, 2));
    expect(stepSelection(merged(), sel(1, 2), 0, -1, false)).toEqual(sel(1, 0));
  });
});

describe("Delete по выбранным ячейкам", () => {
  it("стирает текст только в них, вид ячеек остаётся", () => {
    let t = setCellText(grid(), 0, 0, "a");
    t = setCellText(t, 0, 1, "b");
    t = setCellText(t, 2, 2, "c");
    const out = clearCellsText(t, { row: 0, col: 0, rowEnd: 1, colEnd: 1 });
    const text = (r: number, c: number) => out.rows[r].cells[c].text.body.paragraphs.map((p) => p.runs.map((x) => x.text).join("")).join("\n");
    expect([text(0, 0), text(0, 1), text(2, 2)]).toEqual(["", "", "c"]);
    expect(out.rows[0].cells[0].fill).toEqual(t.rows[0].cells[0].fill);
  });
});

describe("щелчок по букве или номеру на линейке выбирает столбец или строку", () => {
  it("буква — весь столбец, номер — вся строка", () => {
    expect(rulerSelection(grid(), "t", null, "columns", 1, false)).toEqual({ object: "t", row: 0, col: 1, toRow: 3, toCol: 1 });
    expect(rulerSelection(grid(), "t", null, "rows", 2, false)).toEqual({ object: "t", row: 2, col: 0, toRow: 2, toCol: 2 });
  });
  it("с Shift — от уже выбранного столбца до щёлкнутого", () => {
    const cur = rulerSelection(grid(), "t", null, "columns", 2, false);
    expect(rulerSelection(grid(), "t", cur, "columns", 0, true)).toEqual({ object: "t", row: 0, col: 2, toRow: 3, toCol: 0 });
  });
  it("Shift без выбора в этой таблице — как обычный щелчок", () => {
    expect(rulerSelection(grid(), "t", sel(1, 1), "rows", 3, true)).toEqual({ object: "t", row: 1, col: 0, toRow: 3, toCol: 2 });
    expect(rulerSelection(grid(), "t", { ...sel(1, 1), object: "x" }, "rows", 3, true)).toEqual({ object: "t", row: 3, col: 0, toRow: 3, toCol: 2 });
  });
});

describe("ячейка под брошенной картинкой", () => {
  const frame = { x: 100, y: 50, width: 300, height: 160, rotation: 0 };
  const table = (t: TableObject, extra: Partial<SlideObject> = {}) => ({ id: "t", frame, content: { type: "table", ...t }, ...extra }) as unknown as SlideObject;
  const box = { id: "b", frame: { x: 0, y: 0, width: 150, height: 100, rotation: 0 }, content: { type: "shape" } } as unknown as SlideObject;

  it("точка над таблицей — её ячейка; объединённая — её левый верхний угол", () => {
    expect(tableCellUnder([table(grid())], { x: 250, y: 145 })).toEqual({ object: "t", row: 2, col: 1 });
    const merged = mergeCells(grid(), { row: 1, col: 1, rowEnd: 2, colEnd: 2 });
    expect(tableCellUnder([table(merged)], { x: 380, y: 160 })).toEqual({ object: "t", row: 1, col: 1 });
  });

  it("сверху другой объект, закреплённая таблица или мимо — нет ячейки", () => {
    expect(tableCellUnder([table(grid()), box], { x: 120, y: 60 })).toBeNull();
    expect(tableCellUnder([table(grid(), { locked: true })], { x: 250, y: 145 })).toBeNull();
    expect(tableCellUnder([table(grid())], { x: 20, y: 20 })).toBeNull();
  });
});

describe("курсор в пустой выбранной ячейке", () => {
  it("есть у пустой ячейки, нет у ячейки с текстом и у ячейки с картинкой (замер Keynote 01.12)", () => {
    let t = newTable(2, 2, { columnWidth: 100, rowHeight: 40 });
    const empty = t.rows[0].cells[0]!;
    expect(showsEmptyCellCaret(empty)).toBe(true);
    t = setCellText(t, 0, 1, "а");
    expect(showsEmptyCellCaret(t.rows[0].cells[1]!)).toBe(false);
    expect(showsEmptyCellCaret({ ...empty, fill: { type: "image", media: "m1", fit: "contain" } } as typeof empty)).toBe(false);
  });
});

