// @vitest-environment happy-dom
// «Расстановка» линии, как у Keynote (замер k40, L2): «Начало» и «Конец» вместо размера и позиции;
// у соединительной они серые, ниже — «Соединение: Прямая / Кривая / Углом» и «Сдвиг».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { SlideObject } from "../../../bindings/SlideObject";

const updateObjects = vi.fn((_edit: (o: SlideObject) => SlideObject, _opts?: unknown) => Promise.resolve());
vi.mock("../../actions", () => ({
  alignSelection: vi.fn(), distributeSelection: vi.fn(), execute: vi.fn(() => Promise.resolve()), framesCommand: vi.fn(),
  groupSelection: vi.fn(), layer: vi.fn(), seal: vi.fn(), ungroupSelection: vi.fn(),
  updateObjects: (edit: (o: SlideObject) => SlideObject, opts?: unknown) => updateObjects(edit, opts),
  slideSize: () => ({ width: 1920, height: 1080 }),
}));
let slideObjects: SlideObject[] = [];
vi.mock("./common", async (orig) => ({ ...(await orig<typeof import("./common")>()), useSelection: () => ({ slide: { id: "s", objects: slideObjects } }) }));
vi.mock("./ImageTab", () => ({ useMediaInfo: () => null }));
vi.mock("./LabelsSection", () => ({ LabelsSection: () => null }));

import { ArrangeTab } from "./ArrangeTab";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const line = (connected: boolean, connector = false): SlideObject =>
  ({
    id: "l", name: null, frame: { x: 100, y: 100, width: 200, height: 40, rotation: 0 }, locked: false, lockAspect: false, flipHorizontal: false, flipVertical: false,
    content: {
      type: "shape",
      geometry: { type: "line", arrowStart: false, arrowEnd: false, ...(connector ? { connector: true } : {}) },
      fill: { type: "none" },
      ...(connected ? { connection: { start: "a", end: "b" } } : {}),
    },
  }) as unknown as SlideObject;

let root: Root | null = null;
beforeEach(() => updateObjects.mockClear());
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});
const show = async (objects: SlideObject[]) => {
  slideObjects = objects;
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(ArrangeTab, { objects })));
};
const input = (label: string) => document.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`);
const radio = (label: string) => document.querySelector<HTMLButtonElement>(`[role="radio"][title="${label}"]`)!;
const edited = (o: SlideObject) => updateObjects.mock.calls.at(-1)![0](o);
const stepUp = async (label: string) => act(async () => void input(label)!.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true })));

describe("«Расстановка» линии", () => {
  it("«Выровнять» серая у соединительной линии и доступна у свободной, как у Keynote", async () => {
    const align = () => [...document.querySelectorAll("button")].find((b) => b.textContent === "Выровнять")!;
    await show([line(true)]);
    expect(align().disabled).toBe(true);
    act(() => root?.unmount());
    await show([line(false)]);
    expect(align().disabled).toBe(false);
  });

  // Замер Keynote 14.5 (k74): доступная «Выровнять» — белая кнопка с синим квадратиком и белой стрелкой,
  // как у списков; недоступная («Распределить» у одного объекта) — серая, стрелка серая, без синего.
  it("доступная «Выровнять» со синей стрелкой, недоступная «Распределить» — серая без синего", async () => {
    const button = (label: string) => [...document.querySelectorAll("button")].find((b) => b.textContent === label)!;
    await show([line(false)]);
    expect(button("Выровнять").classList.contains("popup--plain")).toBe(false);
    expect(button("Выровнять").classList.contains("popup--off")).toBe(false);
    expect(button("Распределить").classList.contains("popup--off")).toBe(true);
  });

  it("у соединительной: «Начало» и «Конец» серые, размера нет, «Соединение» — прямая", async () => {
    await show([line(true)]);
    expect(input("Ширина")).toBeNull();
    expect(input("Начало X")?.value).toBe("100 пт");
    expect(input("Конец Y")?.value).toBe("120 пт");
    expect(input("Начало X")?.disabled).toBe(true);
    expect(radio("Прямая").getAttribute("aria-checked")).toBe("true");
    expect(input("Сдвиг начала")?.value).toBe("0 пт");
    expect(input("Сдвиг конца")?.value).toBe("0 пт");
  });

  it("«Углом» делает угловую в обход через точку у центра слайда, «Кривая» — кривую", async () => {
    const o = line(true);
    await show([o]);
    await act(async () => radio("Углом").click());
    expect(edited(o).content).toMatchObject({ geometry: { type: "line", elbow: { via: [860, 640], middle: 0.5 } }, connection: { start: "a", end: "b" } });
    await act(async () => radio("Кривая").click());
    const curve = edited(o).content;
    expect(curve).toMatchObject({ geometry: { type: "line", bend: 60 } });
    expect(curve.type === "shape" && curve.geometry.type === "line" && curve.geometry.elbow).toBeFalsy();
  });

  it("«Сдвиг» пишется в соединение", async () => {
    const o = line(true);
    await show([o]);
    await stepUp("Сдвиг начала");
    expect(edited(o).content).toMatchObject({ connection: { start: "a", end: "b", startOffset: 1 } });
  });

  it("у свободной соединительной, как у Keynote (k23): «Соединение» есть, «Начало» и «Зеркально» доступны, «Угол» пустой", async () => {
    const o = line(false, true);
    await show([o]);
    expect(radio("Прямая").getAttribute("aria-checked")).toBe("true");
    expect(input("Начало X")?.disabled).toBe(false);
    expect(input("Поворот")?.disabled).toBe(true);
    expect(input("Поворот")?.value).toBe("");
    expect(document.querySelector<HTMLButtonElement>('[aria-label="Зеркально по горизонтали"]')?.disabled).toBe(false);
    await act(async () => radio("Кривая").click());
    expect(edited(o).content).toMatchObject({ geometry: { type: "line", bend: 60, connector: true } });
  });

  it("у свободной соединительной «Сдвиг» включён и хранится в самой линии, как у Keynote (k25)", async () => {
    const o = line(false, true);
    if (o.content.type === "shape" && o.content.geometry.type === "line") o.content.geometry.offsets = [5, 7];
    await show([o]);
    expect(input("Сдвиг начала")?.disabled).toBe(false);
    expect(input("Сдвиг начала")?.value).toBe("5 пт");
    expect(input("Сдвиг конца")?.value).toBe("7 пт");
    await stepUp("Сдвиг начала");
    expect(edited(o).content).toMatchObject({ geometry: { type: "line", connector: true, offsets: [6, 7] } });
    expect(edited(o).content).not.toHaveProperty("connection");
  });

  it("у простой линии «Соединения» нет, а «Начало» двигает начало", async () => {
    const o = line(false);
    await show([o]);
    expect(document.querySelector('[aria-label="Соединение"]')).toBeNull();
    expect(input("Начало X")?.disabled).toBe(false);
    await stepUp("Начало X");
    expect(edited(o).frame).toMatchObject({ x: 101, width: 199, rotation: 0 });
  });
});
