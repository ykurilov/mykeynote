// @vitest-environment happy-dom
// «Стили фигуры», как у Keynote: стили темы, затем свои стили документа и «+»;
// у каждой плитки меню «Применить стиль к фигуре», «Вновь определить стиль из выбранного», «Удалить стиль».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, it, vi } from "vitest";

import type { Command } from "../../../bindings/Command";
import type { ObjectStyle } from "../../../bindings/ObjectStyle";
import type { SlideObject } from "../../../bindings/SlideObject";

const executed: Command[] = [];
vi.mock("../../actions", () => ({ updateObjects: vi.fn(async () => {}), execute: vi.fn(async (c: Command) => void executed.push(c)) }));
const menus: { label: string; onSelect?: () => void }[][] = [];
vi.mock("../Popover", () => ({ popupMenu: vi.fn(async (items: { label: string; onSelect?: () => void }[]) => void menus.push(items)) }));
vi.mock("../../logic/docColor", async (orig) => ({ ...(await orig<typeof import("../../logic/docColor")>()), docColorCss: () => "rgb(1, 2, 3)" }));

import { useDocument } from "../../../core/store";
import { testTheme } from "../../logic/testTheme";
import { StyleGrid } from "./StyleGrid";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const box = (fill: string): ObjectStyle => ({ fill: { type: "solid", color: fill } });
const themeStyles = ["#111111", "#222222", "#333333", "#444444", "#555555", "#666666"].map(box);
const own = box("#c80000");
const shape = {
  id: "s",
  frame: { x: 0, y: 0, width: 100, height: 50, rotation: 0 },
  opacity: 1,
  locked: false,
  flipHorizontal: false,
  flipVertical: false,
  lockAspect: false,
  shadow: { color: "#00000080", offsetX: 0, offsetY: 2, blur: 4 },
  content: { type: "shape", geometry: { type: "rectangle" }, fill: { type: "solid", color: "#00ff00" }, stroke: { color: "#0000ff", width: 2, dash: "solid" } },
} as unknown as SlideObject;
const mine = { fill: { type: "solid", color: "#00ff00" }, stroke: { color: "#0000ff", width: 2, dash: "solid" }, shadow: shape.shadow };

let root: Root | null = null;
afterEach(() => {
  executed.length = 0;
  menus.length = 0;
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

async function mount(ownShapeStyles: ObjectStyle[]) {
  useDocument.setState({ doc: null, presentation: { slides: [], theme: { ...testTheme, shapeStyles: themeStyles, ownShapeStyles } } } as never);
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(StyleGrid, { objects: [shape] })));
}
const q = (label: string) => document.querySelector(`[aria-label="${label}"]`) as HTMLElement | null;
const menuOf = async (label: string) => act(async () => q(label)!.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })));

it("свои стили фигуры идут после шести стилей темы, «+» сохраняет вид фигуры", async () => {
  await mount([own]);
  expect(q("Новый набор параметров стиля")).toBeNull();
  act(() => q("Следующие стили")!.click());
  expect(q("Стиль 7")).not.toBeNull();
  await act(async () => q("Новый набор параметров стиля")!.click());
  expect(executed).toEqual([{ type: "setObjectStyles", grid: "shape", own: true, styles: [own, mine] }]);
});

it("стиль темы вновь определяется из выбранной фигуры и удаляется", async () => {
  await mount([]);
  await menuOf("Стиль 3");
  // Замер Keynote 30.11; «Создать стиль на основе изображения» у нас пока нет.
  expect(menus[0].map((m) => m.label)).toEqual(["Применить стиль к тексту и фигурам", "Применить стиль только к фигурам", "Вновь определить стиль из выбранного", "Удалить стиль"]);
  await act(async () => menus[0][2].onSelect?.());
  await act(async () => menus[0][3].onSelect?.());
  expect(executed).toEqual([
    { type: "setObjectStyles", grid: "shape", own: false, styles: [themeStyles[0], themeStyles[1], mine, ...themeStyles.slice(3)] },
    { type: "setObjectStyles", grid: "shape", own: false, styles: [...themeStyles.slice(0, 2), ...themeStyles.slice(3)] },
  ]);
});

it("свой стиль удаляется из своей части сетки", async () => {
  await mount([own]);
  act(() => q("Следующие стили")!.click());
  await menuOf("Стиль 7");
  await act(async () => menus[0][3].onSelect?.());
  expect(executed).toEqual([{ type: "setObjectStyles", grid: "shape", own: true, styles: [] }]);
});

it("«Применить стиль только к фигурам» не трогает цвет текста", async () => {
  const { updateObjects } = await import("../../actions");
  vi.mocked(updateObjects).mockClear();
  await mount([{ ...own, textColor: "#ffffff" }]);
  act(() => q("Следующие стили")!.click());
  await menuOf("Стиль 7");
  await act(async () => menus[0][1].onSelect?.());
  const change = vi.mocked(updateObjects).mock.calls[0][0] as (o: SlideObject) => SlideObject;
  const text = { ...shape, content: { ...shape.content, text: { charStyle: { color: "#123456" }, body: { paragraphs: [] } } } } as unknown as SlideObject;
  const out = change(text);
  expect(out.content.type === "shape" && out.content.text?.charStyle.color).toBe("#123456");
});
