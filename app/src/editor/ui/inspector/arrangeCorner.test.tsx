// @vitest-environment happy-dom
// «Радиус угла» закруглённого прямоугольника — во вкладке «Расстановка», под «Поворотом», как у Keynote 14 (замер k16).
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

const rounded = (cornerRadius: number): SlideObject =>
  ({
    id: "r", name: null, frame: { x: 910, y: 490, width: 100, height: 100, rotation: 0 }, locked: false, lockAspect: false, flipHorizontal: false, flipVertical: false,
    content: { type: "shape", geometry: { type: "roundedRectangle", cornerRadius }, fill: { type: "none" } },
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

describe("«Радиус угла» в «Расстановке»", () => {
  it("стоит под «Поворотом» и меняет радиус", async () => {
    await show([rounded(15)]);
    const field = input("Радиус угла")!;
    expect(field.value).toBe("15 пт");
    const titles = [...document.querySelectorAll(".insp-section__title, .insp-row__label")].map((e) => e.textContent);
    expect(titles.indexOf("Радиус угла")).toBeGreaterThan(titles.indexOf("Поворот"));
    await act(async () => void field.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true })));
    const out = updateObjects.mock.calls.at(-1)![0](rounded(15));
    expect(out.content.type === "shape" && out.content.geometry).toEqual({ type: "roundedRectangle", cornerRadius: 16 });
  });

  it("у прямоугольника без скругления строки нет", async () => {
    const plain = rounded(0);
    if (plain.content.type === "shape") plain.content.geometry = { type: "rectangle" } as never;
    await show([plain]);
    expect(input("Радиус угла")).toBeNull();
  });

  // Keynote 14 (k24, k25): у контура из сброшенного скруглённого прямоугольника строка остаётся
  // с 0 пт, а ввод контур не меняет; у других контуров (звезда после сброса, k27; кольцо, k24) её нет.
  it("у контура из скруглённого прямоугольника — «0 пт», ввод ничего не меняет", async () => {
    const path = (fromRoundedRectangle?: boolean) => ({ ...rounded(0), content: { type: "shape", geometry: { type: "path", d: "M0 0 L1 0 L1 1 Z", ...(fromRoundedRectangle ? { fromRoundedRectangle } : {}) }, fill: { type: "none" } } }) as unknown as SlideObject;
    await show([path(true)]);
    const field = input("Радиус угла")!;
    expect(field.value).toBe("0 пт");
    expect(field.disabled).toBe(false);
    await act(async () => void field.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true })));
    expect(updateObjects).not.toHaveBeenCalled();
    expect(input("Радиус угла")!.value).toBe("0 пт");
    act(() => root?.unmount());
    document.body.innerHTML = "";
    await show([path()]);
    expect(input("Радиус угла")).toBeNull();
  });
});
