// @vitest-environment happy-dom
// Вкладка «Базовая линия» при выделении базовой линии на диаграмме, 1:1 по замеру Keynote 14.5:
// верхние вкладки «Диаграмма» / «Базовая линия», «Показать название:» / «Показать значение:»,
// «Обводка» (тип линии, цвет, толщина — по умолчанию чёрная 1,75 пт) и флажок «Тень».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ChartObject } from "../../../bindings/ChartObject";
import type { SlideObject } from "../../../bindings/SlideObject";
import { useDocument } from "../../../core/store";
import { useEditor } from "../../editorState";
import { chartSample, withReferenceLines } from "../../logic/chart";
import { newChartObject } from "../../logic/objects";
import { Inspector } from "../Inspector";
import { ChartRefLineTab } from "./ChartRefLineTab";

const updates: { f: (o: SlideObject) => SlideObject; label: string; coalesceKey?: string }[] = [];
vi.mock("../../actions", () => ({
  updateObjects: (f: (o: SlideObject) => SlideObject, o: { label: string; coalesceKey?: string }) => {
    updates.push({ f, label: o.label, coalesceKey: o.coalesceKey });
    return Promise.resolve();
  },
  seal: () => undefined,
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function makeChartObject(): SlideObject {
  const base = newChartObject(chartSample("column"), { width: 1920, height: 1080 });
  const { type: _t, ...chart } = base.content as Extract<SlideObject["content"], { type: "chart" }>;
  const lines = [
    { kind: "maximum" as const, name: "Максимум", showName: true, showValue: false, value: 0 },
    { kind: "custom" as const, name: "План", showName: true, showValue: true, value: 50 },
  ];
  return { ...base, content: { type: "chart", ...withReferenceLines(chart, lines) } };
}

let root: Root | null = null;
let object: SlideObject;

function chartAfter(src: SlideObject = object): ChartObject {
  const after = updates.at(-1)!.f(src);
  if (after.content.type !== "chart") throw new Error("expected chart");
  const { type: _t, ...c } = after.content;
  return c;
}

beforeEach(() => {
  updates.length = 0;
  object = makeChartObject();
  useEditor.setState({ selectedObjects: [object.id], selectedReferenceLine: null, inspector: "format" });
});

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

async function mountNode(node: ReturnType<typeof createElement>) {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(node));
}

describe("вкладка «Базовая линия»", () => {
  it("показывает разделы как у Keynote 14.5 и меняет тип линии, цвет, толщину и тень", async () => {
    await mountNode(createElement(ChartRefLineTab, { object, index: 0 }));

    const headings = [...document.querySelectorAll(".insp-section__title")].map((h) => h.textContent);
    expect(headings).toEqual(["Максимум", "Обводка"]);

    const valInput = document.querySelector('input[aria-label="Значение базовой линии"]') as HTMLInputElement;
    expect([valInput.value, valInput.disabled]).toEqual(["96", true]);

    const widthInput = document.querySelector('input[aria-label="Толщина базовой линии"]') as HTMLInputElement;
    expect(widthInput.value).toBe("1,75 пт");

    // Тип линии (PictureSelect): 3 варианта линий диаграммы Keynote.
    const typeBtn = document.querySelector('button[aria-label="Тип линии"]') as HTMLButtonElement;
    act(() => typeBtn.click());
    const opts = [...document.querySelectorAll<HTMLElement>('.picture-menu [role="option"]')];
    expect(opts.map((o) => o.getAttribute("aria-label"))).toEqual(["Сплошная", "Штрих", "Круглые точки"]);
    act(() => opts[1].click());
    expect(chartAfter().axes?.value.referenceLines?.[0].stroke).toEqual({ color: "#000000", width: 1.75, dash: "dash" });

    // Толщина: меняет width, сохраняя дефолтный чёрный цвет и стиль.
    act(() => {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
      setter.call(widthInput, "3,5");
      widthInput.dispatchEvent(new Event("input", { bubbles: true }));
      widthInput.dispatchEvent(new Event("change", { bubbles: true }));
      widthInput.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    });
    expect(chartAfter().axes?.value.referenceLines?.[0].stroke).toEqual({ color: "#000000", width: 3.5, dash: "solid" });

    // Цвет: выбор из палитры ColorWell задаёт цвет с сохранением 1,75 пт.
    const swatchBtn = document.querySelector('button[aria-label="Цвет базовой линии"]') as HTMLButtonElement;
    act(() => swatchBtn.click());
    const firstCell = document.querySelector('.color-palette__cell') as HTMLButtonElement;
    const pickedColor = firstCell.getAttribute("aria-label")!;
    act(() => firstCell.click());
    expect(chartAfter().axes?.value.referenceLines?.[0].stroke).toEqual({ color: pickedColor, width: 1.75, dash: "solid" });

    // Флажок «Тень» включает shadow: true.
    const shadowBox = [...document.querySelectorAll(".checkbox")].find((c) => c.textContent === "Тень")!.querySelector("input") as HTMLInputElement;
    expect(shadowBox.checked).toBe(false);
    act(() => shadowBox.click());
    expect(chartAfter().axes?.value.referenceLines?.[0].shadow).toBe(true);
  });

  it("у пользовательской базовой линии значение редактируемо", async () => {
    await mountNode(createElement(ChartRefLineTab, { object, index: 1 }));
    const headings = [...document.querySelectorAll(".insp-section__title")].map((h) => h.textContent);
    expect(headings).toEqual(["Пользовательский", "Обводка"]);
    const valInput = document.querySelector('input[aria-label="Значение базовой линии"]') as HTMLInputElement;
    expect(valInput.disabled).toBe(false);
    expect(valInput.value).toBe("50");
  });

  it("Inspector переключает вкладки на [Диаграмма | Базовая линия] при выделении базовой линии", async () => {
    useDocument.setState({
      presentation: {
        theme: {
          name: "White",
          palette: { background: "#ffffff", text: "#000000", accents: ["#007aff"] },
          textStyles: { body: { charStyle: { fontFamily: "Helvetica Neue" } } },
        },
        size: { width: 1920, height: 1080 },
        slides: [{ id: "s1", objects: [object], notes: "", hidden: false }],
        layouts: [],
      } as never,
      currentSlide: "s1",
      layoutMode: false,
    });
    useEditor.setState({ selectedObjects: [object.id], selectedReferenceLine: null, inspector: "format" });

    await mountNode(createElement(Inspector));
    const tabLabels = () => [...document.querySelectorAll('[role="tab"]')].map((t) => t.textContent);
    expect(tabLabels()).toEqual(["Диаграмма", "Оси", "Серии", "Расстановка"]);

    // Выделяем линию «Максимум» на холсте → остаются [Диаграмма | Базовая линия], активна «Базовая линия».
    await act(async () => {
      useEditor.setState({ selectedReferenceLine: { object: object.id, index: 0 } });
    });
    expect(tabLabels()).toEqual(["Диаграмма", "Базовая линия"]);
    const active = document.querySelector('[role="tab"][aria-selected="true"]');
    expect(active?.textContent).toBe("Базовая линия");
    expect(document.querySelector(".chart-ref-tab__stroke")).not.toBeNull();

    // Можно переключиться на «Диаграмма» и обратно на «Базовая линия».
    const chartTab = document.querySelectorAll<HTMLButtonElement>('[role="tab"]')[0];
    act(() => chartTab.click());
    expect(document.querySelector('[role="tab"][aria-selected="true"]')?.textContent).toBe("Диаграмма");

    // Снимаем выделение линии → возвращаются все 4 вкладки диаграммы.
    await act(async () => {
      useEditor.setState({ selectedReferenceLine: null });
    });
    expect(tabLabels()).toEqual(["Диаграмма", "Оси", "Серии", "Расстановка"]);
  });
});
