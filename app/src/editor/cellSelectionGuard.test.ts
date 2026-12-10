// Выбор ячеек за краем таблицы до читателей не доходит: ни холст, ни инспектор, ни меню
// не видят строк, которых в показанном документе нет (замечание R2 к bcd4cf82).
import { afterAll, beforeEach, describe, expect, it } from "vitest";

import type { SlideObject } from "../bindings/SlideObject";
import { useDocument } from "../core/store";
import type { Presentation } from "../core/types";
import { installCellSelectionGuard } from "./cellSelectionGuard";
import { useEditor } from "./editorState";
import { newTable } from "./logic/table";

const table = (rows: number, id = "t"): SlideObject =>
  ({ id, frame: { x: 0, y: 0, width: 300, height: 40 * rows, rotation: 0 }, content: { type: "table", ...newTable(rows, 3, { columnWidth: 100, rowHeight: 40 }) } }) as unknown as SlideObject;
const show = (...objects: SlideObject[]) => useDocument.setState({ presentation: { slides: [{ id: "s", objects }] } as unknown as Presentation });
const group = (...objects: SlideObject[]) => ({ id: "g", content: { type: "group", objects } }) as unknown as SlideObject;

afterAll(installCellSelectionGuard(useEditor));
beforeEach(() => {
  useEditor.setState({ activeCell: null, editing: null, selectedObjects: [] });
  show(table(4));
});

describe("выбор ячеек всегда внутри показанной таблицы", () => {
  it("строки убрали (отмена, удаление) — выбор и правка ячейки за краем сбрасываются", () => {
    useEditor.setState({ selectedObjects: ["t"], activeCell: { object: "t", row: 3, col: 0, toRow: 3, toCol: 2 } });
    show(table(2));
    expect(useEditor.getState().activeCell).toBeNull();
    useEditor.setState({ editing: null });
    show(table(4));
    useEditor.setState({ editing: { kind: "cell", object: "t", row: 3, col: 1 } });
    show(table(3));
    expect(useEditor.getState().editing).toBeNull();
  });

  it("выбор новых строк раньше, чем пришёл документ с ними: до прихода его никто не видит, потом он на месте", () => {
    useEditor.setState({ selectedObjects: ["t"], activeCell: { object: "t", row: 4, col: 0, toRow: 5, toCol: 2 } });
    expect(useEditor.getState().activeCell).toBeNull();
    show(table(6));
    expect(useEditor.getState().activeCell).toEqual({ object: "t", row: 4, col: 0, toRow: 5, toCol: 2 });
  });

  it("правка ячейки новой строки до прихода документа — так же", () => {
    useEditor.setState({ editing: { kind: "cell", object: "t", row: 4, col: 0 } });
    expect(useEditor.getState().editing).toBeNull();
    show(table(5));
    expect(useEditor.getState().editing).toEqual({ kind: "cell", object: "t", row: 4, col: 0 });
  });

  it("пока ждали документ, выбрали другое — отложенный выбор не возвращается", () => {
    useEditor.setState({ selectedObjects: ["t"], activeCell: { object: "t", row: 4, col: 0 } });
    useEditor.getState().selectObjects(["x"]);
    show(table(6));
    expect(useEditor.getState().activeCell).toBeNull();
  });

  it("выбор внутри таблицы, в том числе в группе, не трогается", () => {
    const sel = { object: "t", row: 1, col: 1, toRow: 3, toCol: 2 };
    useEditor.setState({ activeCell: sel });
    expect(useEditor.getState().activeCell).toEqual(sel);
    show(group(table(4)));
    expect(useEditor.getState().activeCell).toEqual(sel);
  });
});
