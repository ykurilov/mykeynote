// Степпер и ползунок в выбранной ячейке таблицы: стрелка — шаг значения,
// протяжка ползунка — живые значения и один закрывающий шаг.
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

vi.mock("../cellActions", () => ({ setActiveCellNumber: vi.fn(async () => true) }));

import "../../styles.css";
import "../editor.css";
import type { CellFormat } from "../../bindings/CellFormat";
import type { SlideObject } from "../../bindings/SlideObject";
import * as actions from "../cellActions";
import { useEditor } from "../editorState";
import { newTable, setCellText } from "../logic/table";
import { updateCells } from "../logic/tableLook";
import { CellControls } from "./CellControls";

const tableObject = (format: CellFormat, text: string): SlideObject => {
  const t = updateCells(setCellText(newTable(2, 2, { columnWidth: 100, rowHeight: 40 }), 0, 1, text), { row: 0, col: 1, rowEnd: 0, colEnd: 1 }, (c) => ({ ...c, format }));
  return { id: "t", frame: { x: 50, y: 50, width: 200, height: 80, rotation: 0 }, content: { type: "table", ...t } } as unknown as SlideObject;
};

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  vi.clearAllMocks();
});

function mount(o: SlideObject) {
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 600px; height: 400px;";
  document.body.append(host);
  root = createRoot(host);
  useEditor.setState({ selectedObjects: ["t"], activeCell: { object: "t", row: 0, col: 1 }, editing: null });
  flushSync(() => root!.render(<CellControls object={o} scale={1} />));
}

test("степпер: стрелки справа в ячейке меняют значение на шаг", () => {
  mount(tableObject({ type: "stepper", min: 0, max: 10, step: 2 }, "4"));
  const up = host!.querySelector<HTMLButtonElement>("[aria-label='Увеличить']")!;
  const r = up.getBoundingClientRect();
  // Ячейка (0,1): x 150…250, y 50…90 — стрелки у правого края.
  expect(r.right).toBeGreaterThan(240);
  expect(r.right).toBeLessThanOrEqual(250);
  up.click();
  host!.querySelector<HTMLButtonElement>("[aria-label='Уменьшить']")!.click();
  expect(vi.mocked(actions.setActiveCellNumber).mock.calls).toEqual([
    [6, true],
    [2, true],
  ]);
});

test("ползунок под ячейкой: протяжка — живые значения, отпустили — один шаг", () => {
  mount(tableObject({ type: "slider", min: 0, max: 100, step: 10 }, "0"));
  const track = host!.querySelector<HTMLElement>("[role='slider']")!;
  const r = track.getBoundingClientRect();
  expect(r.top).toBeGreaterThan(90);
  const at = (f: number) => ({ clientX: r.left + r.width * f, clientY: r.top + r.height / 2, bubbles: true, pointerId: 1 });
  track.dispatchEvent(new PointerEvent("pointerdown", at(0.31)));
  track.dispatchEvent(new PointerEvent("pointermove", at(0.52)));
  track.dispatchEvent(new PointerEvent("pointerup", at(0.7)));
  expect(vi.mocked(actions.setActiveCellNumber).mock.calls).toEqual([
    [30, false],
    [50, false],
    [70, true],
  ]);
});

test("у нескольких выбранных ячеек и без формата — ничего", () => {
  mount(tableObject({ type: "stepper", min: 0, max: 10, step: 1 }, "1"));
  flushSync(() => useEditor.setState({ activeCell: { object: "t", row: 0, col: 0, toRow: 0, toCol: 1 } }));
  expect(host!.querySelector(".cell-stepper")).toBeNull();
  flushSync(() => useEditor.setState({ activeCell: { object: "t", row: 0, col: 0 } }));
  expect(host!.querySelector(".cell-stepper")).toBeNull();
});
