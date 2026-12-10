// @vitest-environment happy-dom
// Панель линии во вкладке «Стиль», как у Keynote: без «Заливки», раздел «Обводка»,
// вид обводки и «Концы» — списками с рисунками.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { SlideObject } from "../../../bindings/SlideObject";

const updates: ((o: SlideObject) => SlideObject)[] = [];
vi.mock("../../actions", () => ({
  updateObjects: vi.fn(async (f: (o: SlideObject) => SlideObject) => void updates.push(f)),
  insertObjects: vi.fn(async () => {}),
  selectedObjects: () => [],
  seal: vi.fn(async () => {}),
  execute: vi.fn(async () => {}),
  objectText: vi.fn(),
}));
vi.mock("./StyleGrid", () => ({ StyleGrid: () => null }));
vi.mock("../../colorPanel", () => ({ attachColorPanel: () => () => {} }));

import { useDocument } from "../../../core/store";
import { testTheme } from "../../logic/testTheme";
import { startPenDrawing, usePenMode } from "../../penActions";
import { PenStylePanel } from "./PenStylePanel";
import { StyleTab } from "./StyleTab";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  updates.length = 0;
});

async function mount(objects: SlideObject[]) {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(StyleTab, { objects })));
}
const q = (label: string) => document.querySelector(`[aria-label="${label}"]`) as HTMLElement | null;

const base = { frame: { x: 0, y: 0, width: 300, height: 20, rotation: 0 }, opacity: 1, locked: false, flipHorizontal: false, flipVertical: false, lockAspect: false };
const line: SlideObject = {
  ...base,
  id: "l",
  content: { type: "shape", geometry: { type: "line", arrowStart: false, arrowEnd: true }, fill: { type: "none" }, stroke: { color: "#000000", width: 2, dash: "solid" } },
} as unknown as SlideObject;
const rect: SlideObject = {
  ...base,
  id: "r",
  content: { type: "shape", geometry: { type: "rectangle" }, fill: { type: "solid", color: "#ff0000" }, stroke: { color: "#000000", width: 2, dash: "solid" } },
} as unknown as SlideObject;

describe("панель линии", () => {
  it("у линии нет «Заливки», раздел зовётся «Обводка»; у фигуры — «Заливка» и «Обрамление»", async () => {
    await mount([line]);
    const text = document.body.textContent ?? "";
    expect(text).toContain("Обводка");
    expect(text).not.toContain("Заливка");
    expect(text).not.toContain("Обрамление");
    expect(text).toContain("Концы:");
    act(() => root?.unmount());
    await mount([rect]);
    const shapeText = document.body.textContent ?? "";
    expect(shapeText).toContain("Заливка");
    expect(shapeText).toContain("Обрамление");
    expect(shapeText).not.toContain("Концы:");
  });

  it("конец выбирается из списка с рисунками; вид ложится в линию по правилам ядра", async () => {
    await mount([line]);
    const end = q("Конец линии")!;
    expect(end.querySelector("svg"), "в кнопке — рисунок стрелки").not.toBeNull();
    act(() => end.click());
    const items = [...document.querySelectorAll('[role="listbox"][aria-label="Конец линии"] [role="option"]')];
    expect(items).toHaveLength(11);
    expect(items[1].getAttribute("aria-selected")).toBe("true");
    act(() => (items.find((i) => i.getAttribute("aria-label") === "Пустой круг") as HTMLElement).click());
    expect(document.querySelector('[role="listbox"]')).toBeNull();
    expect(updates).toHaveLength(1);
    const next = updates[0](line);
    expect(next.content.type === "shape" && next.content.geometry).toEqual({ type: "line", arrowStart: false, arrowEnd: true, endHead: "openCircle" });
  });

  it("вид обводки — тоже рисунками; Esc закрывает список без правки", async () => {
    await mount([line]);
    act(() => q("Вид линии")!.click());
    const items = [...document.querySelectorAll('[role="listbox"][aria-label="Вид линии"] [role="option"]')];
    expect(items.map((i) => i.getAttribute("aria-label"))).toEqual(["Сплошная", "Точки", "Штрих", "Длинный штрих", "Круглые точки", "Мел", "Перьевая кисть", "Каллиграфия", "Сухая кисть", "Перо"]);
    expect(items.every((i) => i.querySelector("svg"))).toBe(true);
    act(() => void window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" })));
    expect(document.querySelector('[role="listbox"]')).toBeNull();
    expect(updates).toHaveLength(0);
  });
  it("у открытого пути пера тоже есть «Концы», у замкнутого — нет", async () => {
    const path = (d: string) => ({ ...line, id: "p", content: { ...line.content, geometry: { type: "path", d } } }) as unknown as SlideObject;
    await mount([path("M 0 1 L 1 0")]);
    expect(document.body.textContent).toContain("Концы:");
    act(() => q("Конец линии")!.click());
    act(() => (document.querySelector('[role="option"][aria-label="Стрелка"]') as HTMLElement).click());
    const next = updates[0](path("M 0 1 L 1 0"));
    expect(next.content.type === "shape" && next.content.geometry).toEqual({ type: "path", d: "M 0 1 L 1 0", endHead: "arrow" });
    act(() => root?.unmount());
    await mount([path("M 0 0 L 1 0 L 0 1 Z")]);
    expect(document.body.textContent).not.toContain("Концы:");
  });
});

describe("инспектор во время рисования пером", () => {
  it("как у Keynote: заголовок «Стиль» без вкладок и панель линии; правка идёт в будущую линию, не в слайд", async () => {
    useDocument.setState({ presentation: { theme: testTheme } } as never);
    startPenDrawing();
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(PenStylePanel, { objects: [] })));
    const text = document.body.textContent ?? "";
    expect(text).toContain("Стиль");
    expect(text).toContain("Обводка");
    expect(text).not.toContain("Заливка");
    expect(text).not.toContain("Расстановка");
    act(() => q("Вид линии")!.click());
    act(() => (document.querySelector('[role="option"][aria-label="Штрих"]') as HTMLElement).click());
    expect(updates).toHaveLength(0);
    const m = usePenMode.getState().mode;
    expect(m?.kind === "draw" && m.draft?.content.type === "shape" && m.draft.content.stroke?.dash).toBe("dash");
    usePenMode.setState({ mode: null });
  });

  it("правка точек — тот же заголовок «Стиль» без вкладок; правка идёт в саму фигуру", async () => {
    usePenMode.setState({ mode: { kind: "edit", object: "l", origin: line.frame, paths: [], selected: null } });
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(PenStylePanel, { objects: [line] })));
    const text = document.body.textContent ?? "";
    expect(text).toContain("Стиль");
    expect(text).toContain("Обводка");
    expect(text).not.toContain("Расстановка");
    act(() => q("Вид линии")!.click());
    act(() => (document.querySelector('[role="option"][aria-label="Штрих"]') as HTMLElement).click());
    expect(updates).toHaveLength(1);
    usePenMode.setState({ mode: null });
  });
});
