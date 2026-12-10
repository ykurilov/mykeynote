// Линейки выбранной таблицы: стрелка меню у буквы столбца и номера строки, как в Keynote.
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";
import { useEditor } from "../editorState";
import { newTable } from "../logic/table";
import { TableGrip } from "./SlideCanvas";

const table = newTable(2, 3, { columnWidth: 100, rowHeight: 40 });
const object = { id: "t", frame: { x: 60, y: 60, width: 300, height: 80, rotation: 0 }, content: { type: "table", ...table } } as unknown as SlideObject;

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
});

function mount(onRulerMenu: (e: React.PointerEvent, axis: string, index: number) => void, lift: { axis: "rows" | "columns"; from: number; count: number; to: number | null; shift?: { x: number; y: number } } | null = null) {
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 600px; height: 400px;";
  document.body.append(host);
  root = createRoot(host);
  useEditor.setState({ selectedObjects: ["t"], activeCell: null, editing: null });
  const none = () => {};
  flushSync(() =>
    root!.render(
      <svg width={600} height={400}>
        <TableGrip object={object} frame={object.frame} scale={1} onPointerDown={none} onGrow={none} onDivider={none} onDividerFit={none} onRulerPick={none} onRulerMenu={onRulerMenu} lift={lift} />
      </svg>,
    ),
  );
}

test("у каждой буквы и номера — стрелка меню, видна при наведении", () => {
  const menu = vi.fn();
  mount(menu);
  const labels = [...host!.querySelectorAll(".table-ruler__cell text")].map((t) => t.textContent);
  expect(labels).toEqual(["A", "B", "C", "1", "2"]);
  const arrows = [...host!.querySelectorAll<SVGGElement>(".table-ruler__arrow")].map((a) => a.getAttribute("aria-label"));
  expect(arrows).toEqual(["Меню столбца A", "Меню столбца B", "Меню столбца C", "Меню строки 1", "Меню строки 2"]);
  // Стрелка столбца — у правого края буквы, в полосе букв над таблицей.
  const c = host!.querySelector<SVGGElement>("[aria-label='Меню столбца C']")!;
  const r = c.getBoundingClientRect();
  expect(r.right).toBeLessThanOrEqual(360);
  expect(r.right).toBeGreaterThan(340);
  expect(r.bottom).toBeLessThan(60);
  // Без наведения стрелка не видна.
  expect(getComputedStyle(c).opacity).toBe("0");
  c.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }));
  expect(menu).toHaveBeenCalledWith(expect.anything(), "columns", 2);
  host!.querySelector("[aria-label='Меню строки 2']")!.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 }));
  expect(menu).toHaveBeenLastCalledWith(expect.anything(), "rows", 1);
});

test("протяжка строк и столбцов, как в Keynote: их нет на линейке, синяя линия на месте вставки — по таблице, без линейки", () => {
  mount(() => {}, { axis: "rows", from: 0, count: 1, to: 2, shift: { x: 0, y: 30 } });
  const labels = [...host!.querySelectorAll(".table-ruler__cell text")].map((t) => t.textContent);
  expect(labels).toEqual(["A", "B", "C", "2"]);
  const row = host!.querySelector<SVGLineElement>("[data-testid='table-move-line']")!.getBoundingClientRect();
  expect(Math.round(row.top + row.height / 2)).toBe(100);
  expect(Math.round(row.left)).toBe(60);
  expect(Math.round(row.right)).toBe(360);
  expect(row.height).toBeGreaterThanOrEqual(4);
  expect(getComputedStyle(host!.querySelector("[data-testid='table-move-line']")!).fill).toBe("rgb(0, 121, 255)");
  // Сплошной ярлычок призрака на полосе номеров идёт за мышью; стрелок меню у номеров на время протяжки нет.
  const tab = host!.querySelector("[data-testid='table-move-ghost-tab']")!.getBoundingClientRect();
  expect(Math.round(tab.top)).toBe(90);
  expect(tab.right).toBeLessThan(60);
  expect(getComputedStyle(host!.querySelector(".table-ruler__arrow")!).display).toBe("none");
  root!.unmount();
  host!.remove();
  mount(() => {}, { axis: "columns", from: 0, count: 1, to: 3 });
  const col = host!.querySelector<SVGLineElement>("[data-testid='table-move-line']")!.getBoundingClientRect();
  expect(Math.round(col.left + col.width / 2)).toBe(260);
  expect(Math.round(col.top)).toBe(60);
  expect(Math.round(col.bottom)).toBe(140);
  root!.unmount();
  host!.remove();
  mount(() => {}, { axis: "rows", from: 0, count: 1, to: null });
  expect(host!.querySelector("[data-testid='table-move-line']")).toBeNull();
});
