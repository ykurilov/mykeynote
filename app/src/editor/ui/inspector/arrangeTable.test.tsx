// @vitest-environment happy-dom
// «Расстановка» таблицы, как у Keynote (замер 01.12): «Угол» серый и пустой;
// позиция и размер — целыми пунктами («95 пт», «1730 пт»), чтобы число влезало в поле.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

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

import { newTable } from "../../logic/table";
import { ArrangeTab } from "./ArrangeTab";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
const table = (): SlideObject =>
  ({
    id: "t", name: null, frame: { x: 1654.23, y: 100.5, width: 300.4, height: 120, rotation: 0 }, locked: false, lockAspect: false, flipHorizontal: false, flipVertical: false,
    content: { type: "table", ...newTable(3, 3, { columnWidth: 100, rowHeight: 40 }) },
  }) as unknown as SlideObject;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

describe("«Расстановка» таблицы", () => {
  it("«Угол» серый и пустой, как у Keynote", async () => {
    const objects = [table()];
    slideObjects = objects;
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(ArrangeTab, { objects })));
    const angle = document.querySelector<HTMLInputElement>('input[aria-label="Поворот"]')!;
    expect(angle.disabled).toBe(true);
    expect(angle.value).toBe("");
    // Точка недоступной ручки — сверху, как у Keynote.
    expect(document.querySelector('[aria-label="Ручка поворота"]')!.getAttribute("aria-valuenow")).toBe("92");
  });

  it("позиция и размер — целыми, как у Keynote: «1654,23» не обрезается", async () => {
    const objects = [table()];
    slideObjects = objects;
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(ArrangeTab, { objects })));
    const field = (label: string) => document.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)!.value;
    expect([field("X"), field("Y"), field("Ширина"), field("Высота")]).toEqual(["1654 пт", "101 пт", "300 пт", "120 пт"]);
  });
});
