// Жёлтая точка автозаполнения на рамке выбранных ячеек, как в Keynote: середина нижней
// и правой кромок, видна при наведении; пока тянут — жёлтая рамка заполняемых ячеек.
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";
import { useEditor } from "../editorState";
import { newTable } from "../logic/table";
import { CellSelectionOutline } from "./SlideCanvas";

const table = newTable(4, 3, { columnWidth: 100, rowHeight: 40 });
const object = { id: "t", frame: { x: 60, y: 60, width: 300, height: 160, rotation: 0 }, content: { type: "table", ...table } } as unknown as SlideObject;

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
});

function mount(fill: { dir: "down" | "right"; count: number } | null, onFillDot = vi.fn()) {
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 600px; height: 400px;";
  document.body.append(host);
  root = createRoot(host);
  // Выбрана ячейка B1.
  useEditor.setState({ selectedObjects: ["t"], activeCell: { object: "t", row: 0, col: 1 }, editing: null });
  flushSync(() =>
    root!.render(
      <svg width={600} height={400}>
        <CellSelectionOutline object={object} scale={1} fill={fill} onFillDot={onFillDot} />
      </svg>,
    ),
  );
  return onFillDot;
}

const centre = (el: Element) => {
  const r = el.getBoundingClientRect();
  return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
};

test("точки — посередине нижней и правой кромок, без наведения не видны, тянут вниз и вправо", () => {
  const onFillDot = mount(null);
  const down = host!.querySelector("[aria-label='Автозаполнение вниз']")!;
  const right = host!.querySelector("[aria-label='Автозаполнение вправо']")!;
  // B1: x 160…260, y 60…100.
  expect(centre(down.querySelector(".cell-autofill__dot")!)).toEqual({ x: 210, y: 101.5 });
  expect(centre(right.querySelector(".cell-autofill__dot")!)).toEqual({ x: 261.5, y: 80 });
  expect(getComputedStyle(down.querySelector(".cell-autofill__dot")!).opacity).toBe("0");
  down.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }));
  expect(onFillDot).toHaveBeenCalledWith(expect.anything(), "down");
  right.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }));
  expect(onFillDot).toHaveBeenLastCalledWith(expect.anything(), "right");
});

test("пока тянут вниз на две строки — точка видна, жёлтая рамка вокруг B2:B3", () => {
  mount({ dir: "down", count: 2 });
  const dot = host!.querySelector(".cell-autofill--active .cell-autofill__dot")!;
  expect(getComputedStyle(dot).opacity).toBe("1");
  const r = host!.querySelector(".cell-autofill-target")!.getBoundingClientRect();
  expect([r.left, r.top, r.right, r.bottom].map(Math.round)).toEqual([159, 99, 262, 182]);
});
