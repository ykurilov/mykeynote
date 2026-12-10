import { beforeEach, describe, expect, it, vi } from "vitest";

import { newTable } from "./logic/table";

const table = { id: "t", frame: { x: 0, y: 0, width: 300, height: 160, rotation: 0 }, content: { type: "table", ...newTable(4, 3, { columnWidth: 100, rowHeight: 40 }) } };
const updates: unknown[] = [];
vi.mock("./actions", () => ({
  currentSlide: () => ({ id: "s", objects: [table] }),
  seal: async () => {},
  updateObjects: async (edit: (o: unknown) => unknown) => void updates.push(edit(table)),
}));

const { cellEditingDone, clearSelectedCells, fillSelectedCellsWithImage, setActiveCellNumber, dragCellsTo, editActiveCell, leaveCells, selectCell, startCellFormula, stepCells } = await import("./cellActions");
const { useEditor } = await import("./editorState");

beforeEach(() => {
  updates.length = 0;
  useEditor.setState({ selectedObjects: [], activeCell: null, editing: null });
});

describe("выбор ячеек на холсте", () => {
  it("щелчок, протяжка и Shift-щелчок", () => {
    selectCell("t", 1, 1, false);
    expect(useEditor.getState()).toMatchObject({ selectedObjects: ["t"], activeCell: { object: "t", row: 1, col: 1 } });
    dragCellsTo(2, 2);
    expect(useEditor.getState().activeCell).toMatchObject({ row: 1, col: 1, toRow: 2, toCol: 2 });
    selectCell("t", 3, 0, true);
    expect(useEditor.getState().activeCell).toMatchObject({ row: 1, col: 1, toRow: 3, toCol: 0 });
  });

  it("стрелки, Return — ввод в первой ячейке, Esc после ввода — ячейка снова выбрана", () => {
    selectCell("t", 0, 0, false);
    expect(stepCells(1, 0, false)).toBe(true);
    expect(useEditor.getState().activeCell).toMatchObject({ row: 1, col: 0 });
    expect(editActiveCell()).toBe(true);
    expect(useEditor.getState()).toMatchObject({ activeCell: null, editing: { kind: "cell", object: "t", row: 1, col: 0 } });
    cellEditingDone("t", 1, 0);
    expect(useEditor.getState()).toMatchObject({ editing: null, activeCell: { object: "t", row: 1, col: 0 } });
  });

  it("«=» у выбранной ячейки — редактор формулы с чистого листа", () => {
    selectCell("t", 1, 1, false);
    expect(startCellFormula()).toBe(true);
    expect(useEditor.getState()).toMatchObject({ activeCell: null, editing: { kind: "cell", object: "t", row: 1, col: 1, formula: true } });
  });

  it("ввод уже снят щелчком по холсту — выбор не возвращается", () => {
    useEditor.setState({ editing: null, activeCell: null });
    cellEditingDone("t", 1, 0);
    expect(useEditor.getState().activeCell).toBeNull();
  });

  it("Esc снимает выбор ячеек вместе с таблицей, как в Keynote; без ячеек — не наше", () => {
    selectCell("t", 0, 0, false);
    expect(leaveCells()).toBe(true);
    expect(useEditor.getState()).toMatchObject({ selectedObjects: [], activeCell: null });
    expect(leaveCells()).toBe(false);
    expect(stepCells(0, 1, false)).toBe(false);
  });

  it("Delete стирает текст выбранных ячеек, а не таблицу", async () => {
    selectCell("t", 0, 0, false);
    dragCellsTo(0, 1);
    expect(await clearSelectedCells()).toBe(true);
    expect(updates).toHaveLength(1);
  });
});

describe("ползунок и степпер в ячейке", () => {
  it("число пишется в выбранную ячейку", async () => {
    selectCell("t", 2, 1, false);
    expect(await setActiveCellNumber(7.5, true)).toBe(true);
    const next = updates[0] as typeof table;
    const row = (next.content as unknown as { rows: { cells: { text: { body: { paragraphs: { runs: { text: string }[] }[] } } }[] }[] }).rows[2];
    expect(row.cells[1].text.body.paragraphs[0].runs[0].text).toBe("7.5");
  });

  it("без выбранной ячейки — ничего", async () => {
    expect(await setActiveCellNumber(1, true)).toBe(false);
    expect(updates).toHaveLength(0);
  });
});

describe("картинка в ячейке", () => {
  type Cells = { rows: { cells: { fill: unknown }[] }[] };
  it("вставленная картинка становится заливкой выбранных ячеек", async () => {
    selectCell("t", 1, 1, false);
    dragCellsTo(2, 1);
    expect(await fillSelectedCellsWithImage("m1")).toBe(true);
    expect(updates).toHaveLength(1);
    const rows = ((updates[0] as typeof table).content as unknown as Cells).rows;
    const image = { type: "image", media: "m1", fit: "contain" };
    expect([rows[1].cells[1].fill, rows[2].cells[1].fill]).toEqual([image, image]);
    expect(rows[1].cells[0].fill).not.toEqual(image);
    expect(useEditor.getState().activeCell).toMatchObject({ row: 1, col: 1, toRow: 2, toCol: 1 });
  });

  it("ячейки не выбраны — картинка идёт на слайд как обычно", async () => {
    expect(await fillSelectedCellsWithImage("m1")).toBe(false);
    expect(updates).toHaveLength(0);
  });
});
