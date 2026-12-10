// @vitest-environment happy-dom
// Базовая линия на холсте, как у Keynote: щелчок по линии выделяет её, Delete удаляет.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { SlideObject } from "../../bindings/SlideObject";

const updates: { f: (o: SlideObject) => SlideObject; label: string }[] = [];
vi.mock("../actions", () => ({
  updateObjects: (f: (o: SlideObject) => SlideObject, o: { label: string }) => {
    updates.push({ f, label: o.label });
    return Promise.resolve();
  },
  seal: () => undefined,
}));

import { useEditor } from "../editorState";
import { chartSample, withReferenceLines } from "../logic/chart";
import { newChartObject } from "../logic/objects";
import { ChartReferenceLines, deleteSelectedReferenceLine } from "./ChartReferenceLines";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const base = newChartObject(chartSample("column"), { width: 1920, height: 1080 });
const lines = [
  { kind: "average" as const, name: "Среднее", showName: true, showValue: false, value: 0 },
  { kind: "maximum" as const, name: "Максимум", showName: true, showValue: false, value: 0 },
];
const { type: _t, ...chart } = base.content as Extract<SlideObject["content"], { type: "chart" }>;
const object: SlideObject = { ...base, content: { type: "chart", ...withReferenceLines(chart, lines) } };

let root: Root | null = null;
beforeEach(async () => {
  updates.length = 0;
  useEditor.setState({ selectedObjects: [object.id], selectedReferenceLine: null });
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(ChartReferenceLines, { object, scale: 0.5 })));
});
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

const strips = () => [...document.querySelectorAll<HTMLElement>(".chart-ref-hit")];

describe("базовые линии на холсте", () => {
  it("полоса для щелчка лежит на линии: среднее 52,25 из 0…100", () => {
    const f = object.frame;
    expect(strips()).toHaveLength(2);
    const top = parseFloat(strips()[0].style.top) + parseFloat(strips()[0].style.height) / 2;
    expect(top).toBeCloseTo((f.y + f.height * (1 - 0.5225)) * 0.5, 1);
  });

  it("щелчок выделяет линию, Delete удаляет только её", async () => {
    act(() => strips()[1].dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })));
    expect(useEditor.getState().selectedReferenceLine).toEqual({ object: object.id, index: 1 });
    expect(strips()[1].classList.contains("chart-ref-hit--selected")).toBe(true);
    expect(await deleteSelectedReferenceLine()).toBe(true);
    const after = updates.at(-1)!;
    expect(after.label).toBe("удаление базовой линии");
    const o = after.f(object);
    expect(o.content.type === "chart" && o.content.axes?.value.referenceLines?.map((l) => l.kind)).toEqual(["average"]);
    expect(useEditor.getState().selectedReferenceLine).toBeNull();
  });

  it("нажатие через универсальный доступ (click) тоже выделяет", () => {
    act(() => strips()[0].click());
    expect(useEditor.getState().selectedReferenceLine).toEqual({ object: object.id, index: 0 });
    expect(strips()[0].getAttribute("aria-pressed")).toBe("true");
  });

  it("щелчок мимо линии снимает выделение, а щелчок в инспекторе и меню сохраняет его", () => {
    act(() => strips()[0].dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })));
    expect(useEditor.getState().selectedReferenceLine).not.toBeNull();
    expect(strips()[0].querySelectorAll(".chart-ref-hit__handle")).toHaveLength(2);
    const insp = document.createElement("aside");
    insp.className = "inspector";
    const btn = document.createElement("button");
    insp.appendChild(btn);
    document.body.appendChild(insp);
    act(() => btn.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })));
    expect(useEditor.getState().selectedReferenceLine).toEqual({ object: object.id, index: 0 });
    const menu = document.createElement("div");
    menu.className = "picture-menu";
    document.body.appendChild(menu);
    act(() => menu.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })));
    expect(useEditor.getState().selectedReferenceLine).toEqual({ object: object.id, index: 0 });
    act(() => document.body.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })));
    expect(useEditor.getState().selectedReferenceLine).toBeNull();
  });

  it("без выделенной линии Delete не трогает диаграмму", async () => {
    expect(await deleteSelectedReferenceLine()).toBe(false);
    expect(updates).toHaveLength(0);
  });
});
