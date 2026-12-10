// @vitest-environment happy-dom
// «Расстановка» диаграммы, как у Keynote (замер s37): разделов «Поворот» нет — только размер, позиция и закрепление.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { SlideObject } from "../../../bindings/SlideObject";

vi.mock("../../actions", () => ({
  alignSelection: vi.fn(), distributeSelection: vi.fn(), execute: vi.fn(() => Promise.resolve()), framesCommand: vi.fn(),
  groupSelection: vi.fn(), layer: vi.fn(), seal: vi.fn(), ungroupSelection: vi.fn(), updateObjects: vi.fn(() => Promise.resolve()),
}));
let slideObjects: SlideObject[] = [];
vi.mock("./common", async (orig) => ({ ...(await orig<typeof import("./common")>()), useSelection: () => ({ slide: { id: "s", objects: slideObjects } }) }));
vi.mock("./ImageTab", () => ({ useMediaInfo: () => null }));
vi.mock("./LabelsSection", () => ({ LabelsSection: () => null }));

import { chartSample } from "../../logic/chart";
import { newChartObject } from "../../logic/objects";
import { ArrangeTab } from "./ArrangeTab";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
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

describe("«Расстановка» диаграммы", () => {
  it("у диаграммы нет раздела «Поворот»", async () => {
    await show([newChartObject(chartSample("column"), { width: 1920, height: 1080 })]);
    expect(document.querySelector(".insp-section--rotate")).toBeNull();
    expect(document.querySelector('input[aria-label="Поворот"]')).toBeNull();
    expect(document.querySelector('input[aria-label="X"]')).not.toBeNull();
  });
  it("у картинки «Поворот» на месте", async () => {
    const chart = newChartObject(chartSample("column"), { width: 1920, height: 1080 });
    await show([{ ...chart, content: { type: "image", media: "m" } } as unknown as SlideObject]);
    expect(document.querySelector(".insp-section--rotate")).not.toBeNull();
  });
});
