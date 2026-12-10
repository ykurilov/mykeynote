// @vitest-environment happy-dom
// Инспектор таблицы при вводе в ячейку: выбор ячейки читается из состояния без
// бесконечной перерисовки (раньше двойной щелчок по ячейке ронял всё окно).
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it } from "vitest";
import type { SlideObject } from "../../../bindings/SlideObject";
import { useEditor } from "../../editorState";
import { newTable } from "../../logic/table";
import { useActiveCell } from "./activeCell";

const table = (id: string) => ({ id, content: { type: "table", ...newTable(4, 3, { columnWidth: 100, rowHeight: 40 }) } }) as unknown as SlideObject;

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
const seen: unknown[] = [];
function Probe({ object }: { object?: SlideObject }) {
  seen.push(useActiveCell(object));
  return null;
}
const mount = (object?: SlideObject) => {
  const host = document.createElement("div");
  root = createRoot(host);
  act(() => root!.render(createElement(Probe, { object })));
};

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  seen.length = 0;
  useEditor.setState({ editing: null, activeCell: null });
});

describe("useActiveCell", () => {
  it("ввод в ячейку: строка и столбец ячейки, окно не падает", () => {
    useEditor.setState({ editing: { kind: "cell", object: "t", row: 1, col: 2 }, activeCell: null });
    expect(() => mount(table("t"))).not.toThrow();
    expect(seen.at(-1)).toEqual({ row: 1, col: 2 });
  });

  it("выбранные ячейки своей таблицы; чужая таблица — ничего", () => {
    useEditor.setState({ editing: null, activeCell: { object: "t", row: 0, col: 0, toRow: 2, toCol: 1 } });
    mount(table("t"));
    expect(seen.at(-1)).toEqual({ object: "t", row: 0, col: 0, toRow: 2, toCol: 1 });
    act(() => root?.unmount());
    mount(table("other"));
    expect(seen.at(-1)).toBeNull();
  });

  it("без таблицы — ячейка любой", () => {
    useEditor.setState({ editing: { kind: "cell", object: "t", row: 3, col: 0 }, activeCell: null });
    expect(() => mount()).not.toThrow();
    expect(seen.at(-1)).toEqual({ row: 3, col: 0 });
  });

  it("выбор за краем таблицы — как ничего: новые строки выбраны раньше, чем ядро прислало таблицу с ними", () => {
    useEditor.setState({ editing: null, activeCell: { object: "t", row: 4, col: 0, toRow: 4, toCol: 2 } });
    expect(() => mount(table("t"))).not.toThrow();
    expect(seen.at(-1)).toBeNull();
  });
});
