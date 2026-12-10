// Значок ошибки формулы: щелчок по треугольнику посреди выбранной ячейки — подсказка с причиной.
import { afterEach, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";
import { useEditor } from "../editorState";
import { newTable, setCellText } from "../logic/table";
import { prefetchTableValues } from "../tableValues";
import { CellErrorSign } from "./CellErrorSign";

const WHY = "Невозможно делить числа на ноль.";
const table = setCellText(setCellText(newTable(2, 2, { columnWidth: 100, rowHeight: 40 }), 0, 1, "=1/0"), 0, 0, "5");
const object = { id: "t", frame: { x: 50, y: 50, width: 200, height: 80, rotation: 0 }, content: { type: "table", ...table } } as unknown as SlideObject;

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
});

async function mount(col: number, height = 400) {
  await prefetchTableValues(table, async () => ({ values: [["5", "Ошибка"], ["", ""]], errors: [[null, WHY], [null, null]] }));
  host = document.createElement("div");
  host.style.cssText = `position: absolute; left: 0; top: 0; width: 600px; height: ${height}px;`;
  document.body.append(host);
  root = createRoot(host);
  useEditor.setState({ selectedObjects: ["t"], activeCell: { object: "t", row: 0, col }, editing: null });
  flushSync(() => root!.render(<CellErrorSign object={object} scale={1} />));
}

test("щелчок по значку посреди ячейки показывает причину, повторный — прячет", async () => {
  await mount(1);
  const sign = host!.querySelector<HTMLButtonElement>("[aria-label='Ошибка формулы']")!;
  const r = sign.getBoundingClientRect();
  // Ячейка (0,1): x 150…250, y 50…90 — значок по центру.
  expect(Math.round(r.left + r.width / 2)).toBe(200);
  expect(Math.round(r.top + r.height / 2)).toBe(70);
  expect(host!.querySelector("[role='tooltip']")).toBeNull();
  flushSync(() => sign.click());
  expect(host!.querySelector("[role='tooltip']")?.textContent).toBe(WHY);
  flushSync(() => sign.click());
  expect(host!.querySelector("[role='tooltip']")).toBeNull();
});

test("подсказка как у Keynote: под ячейкой, со значком, в одну строку", async () => {
  await mount(1);
  const sign = host!.querySelector<HTMLButtonElement>("[aria-label='Ошибка формулы']")!;
  flushSync(() => sign.click());
  const tip = host!.querySelector<HTMLElement>("[role='tooltip']")!;
  const r = tip.getBoundingClientRect();
  // Низ ячейки — y 90: плашка ниже, её середина — над серединой ячейки.
  expect(r.top).toBeGreaterThan(90);
  expect(Math.round(r.left + r.width / 2)).toBe(200);
  expect(r.height).toBeLessThan(40);
  expect(tip.querySelector("svg")).not.toBeNull();
});

test("у нижнего края слайда подсказка встаёт над ячейкой", async () => {
  await mount(1, 110);
  flushSync(() => host!.querySelector<HTMLButtonElement>("[aria-label='Ошибка формулы']")!.click());
  const r = host!.querySelector<HTMLElement>("[role='tooltip']")!.getBoundingClientRect();
  // Верх ячейки — y 50: плашка выше.
  expect(r.bottom).toBeLessThan(50);
});

test("двойной щелчок по значку достаётся ячейке под ним", async () => {
  await mount(1);
  const under = document.createElement("div");
  under.style.cssText = "position: absolute; left: 0; top: 0; width: 600px; height: 400px;";
  host!.prepend(under);
  let got: MouseEvent | null = null;
  under.addEventListener("dblclick", (e) => (got = e));
  const sign = host!.querySelector<HTMLButtonElement>("[aria-label='Ошибка формулы']")!;
  sign.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, clientX: 200, clientY: 70, detail: 2 }));
  expect(got).not.toBeNull();
  expect(got!.clientX).toBe(200);
});

test("у ячейки без ошибки значка нет", async () => {
  await mount(0);
  expect(host!.querySelector("[aria-label='Ошибка формулы']")).toBeNull();
});
