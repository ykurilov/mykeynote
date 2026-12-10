// @vitest-environment happy-dom
// Кнопки шага у «Ширины», «Высоты», X и Y в «Расстановке»: шаг — в единицах линейки из настроек, как у Keynote 14.5
// (замер k90: 1 пт, 0,5 см, 0,25″ за щелчок; к значению прибавляется без округления до сетки: 7,41 см → 7,91 см).
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { SlideObject } from "../../../bindings/SlideObject";

const framesCommand = vi.fn((_slide: unknown, frames: { id: string; frame: SlideObject["frame"] }[]) => frames);
vi.mock("../../actions", () => ({
  alignSelection: vi.fn(), distributeSelection: vi.fn(), execute: vi.fn(() => Promise.resolve()),
  framesCommand: (slide: unknown, frames: { id: string; frame: SlideObject["frame"] }[]) => framesCommand(slide, frames),
  groupSelection: vi.fn(), layer: vi.fn(), seal: vi.fn(), ungroupSelection: vi.fn(), updateObjects: vi.fn(() => Promise.resolve()),
  slideSize: () => ({ width: 1920, height: 1080 }),
}));
let slideObjects: SlideObject[] = [];
vi.mock("./common", async (orig) => ({ ...(await orig<typeof import("./common")>()), useSelection: () => ({ slide: { id: "s", objects: slideObjects } }) }));
vi.mock("./ImageTab", () => ({ useMediaInfo: () => null }));
vi.mock("./LabelsSection", () => ({ LabelsSection: () => null }));

import { ArrangeTab } from "./ArrangeTab";
import { useAppSettings } from "../../../prefs/appSettings";
import type { RulerUnits } from "../../logic/rulerUnits";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const square = (): SlideObject =>
  ({
    id: "q", name: null, frame: { x: 860, y: 440, width: 210, height: 210, rotation: 0 }, locked: false, lockAspect: false, flipHorizontal: false, flipVertical: false,
    content: { type: "shape", geometry: { type: "rectangle" }, fill: { type: "none" } },
  }) as unknown as SlideObject;

let root: Root | null = null;
beforeEach(() => framesCommand.mockClear());
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  useAppSettings.setState({ rulerUnits: "points" });
});

async function stepUp(units: RulerUnits, label: string): Promise<SlideObject["frame"]> {
  useAppSettings.setState({ rulerUnits: units });
  slideObjects = [square()];
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(ArrangeTab, { objects: slideObjects })));
  const field = document.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)!;
  const up = field.closest(".num-field")!.querySelector<HTMLButtonElement>(".stepper button")!;
  await act(async () => up.click());
  return framesCommand.mock.calls.at(-1)![1][0].frame;
}

describe("шаг кнопок у размера и позиции — в единицах линейки", () => {
  it("пункты — 1 пт", async () => {
    expect((await stepUp("points", "Ширина")).width).toBeCloseTo(211, 2);
  });

  it("сантиметры — 0,5 см", async () => {
    expect((await stepUp("centimetres", "Ширина")).width).toBeCloseTo(210 + 36 / 2.54, 1);
    expect(document.querySelector<HTMLInputElement>('input[aria-label="Ширина"]')!.value).toBe("7,91 см");
  });

  it("дюймы — 0,25″, и у позиции тоже", async () => {
    expect((await stepUp("inches", "X")).x).toBeCloseTo(878, 2);
  });
});
