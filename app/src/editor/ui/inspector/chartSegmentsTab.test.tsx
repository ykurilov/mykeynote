// @vitest-environment happy-dom
// Вкладка «Сегменты» круговой (замер s48): метки, формат значений, место меток, позиция сегмента; у круговой вместо «Оси» и «Серии».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { SlideObject } from "../../../bindings/SlideObject";

const updates: { f: (o: SlideObject) => SlideObject; label: string }[] = [];
vi.mock("../../actions", () => ({
  updateObjects: (f: (o: SlideObject) => SlideObject, o: { label: string }) => {
    updates.push({ f, label: o.label });
    return Promise.resolve();
  },
  seal: () => undefined,
}));
vi.mock("../../../core/store", () => ({
  useDocument: (sel: (s: unknown) => unknown) => sel({ presentation: { theme: { palette: { accents: ["#111111", "#222222"] } } } }),
}));

import { chartFormatTabs, chartSample } from "../../logic/chart";
import { newChartObject } from "../../logic/objects";
import { ChartSegmentsTab } from "./ChartSegmentsTab";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
const pie = newChartObject(chartSample("pie"), { width: 1920, height: 1080 });
async function mount(shown: SlideObject = pie) {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(ChartSegmentsTab, { object: shown })));
}
beforeEach(() => {
  updates.length = 0;
});
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});
const chartAfter = (from: SlideObject = pie) => {
  const o = updates.at(-1)!.f(from);
  if (o.content.type !== "chart") throw new Error("not a chart");
  return o.content;
};
const titles = () => [...document.querySelectorAll(".insp-section__title")].map((h) => h.textContent);
const checkbox = (text: string) => [...document.querySelectorAll("label")].find((l) => l.textContent === text)!.querySelector("input") as HTMLInputElement;

describe("вкладка «Сегменты»", () => {
  it("у круговой и кольцевой вкладки «Диаграмма | Сегменты | Расстановка», у остальных — «Оси» и «Серии»", () => {
    expect(chartFormatTabs("pie").map((t) => t[1])).toEqual(["Диаграмма", "Сегменты", "Расстановка"]);
    expect(chartFormatTabs("donut").map((t) => t[1])).toEqual(["Диаграмма", "Сегменты", "Расстановка"]);
    expect(chartFormatTabs("column").map((t) => t[1])).toEqual(["Диаграмма", "Оси", "Серии", "Расстановка"]);
  });

  it("разделы Keynote и умолчания новой круговой: «Значения» процентами, метки на 67 %", async () => {
    await mount();
    // Цвета долей у Keynote — в «Цветах диаграммы», не здесь.
    expect(titles()).toEqual(["Метки", "Формат данных значений", "Параметры меток", "Позиция сегмента"]);
    expect(checkbox("Названия точек данных").checked).toBe(false);
    expect(checkbox("Значения").checked).toBe(true);
    expect((document.querySelector('select[aria-label="Формат данных значений"]') as HTMLSelectElement).value).toBe("percent");
    expect((document.querySelector('input[type="range"][aria-label="Расстояние меток от центра"]') as HTMLInputElement).value).toBe("67");
  });

  it("флажки, формат и места пишутся в «Сегменты»", async () => {
    await mount();
    await act(async () => checkbox("Названия точек данных").click());
    expect(chartAfter().segments).toMatchObject({ names: true, values: true });
    const format = document.querySelector('select[aria-label="Формат данных значений"]') as HTMLSelectElement;
    await act(async () => {
      format.value = "number";
      format.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(chartAfter().segments?.format).toBe("number");
    const slider = document.querySelector('input[type="range"][aria-label="Расстояние сегментов от центра"]') as HTMLInputElement;
    await act(async () => {
      slider.value = "20";
      slider.dispatchEvent(new Event("pointerup", { bubbles: true }));
    });
    expect(chartAfter().segments?.explode).toBe(20);
  });

  it("у старой круговой без «Сегментов» метки выключены; «Значения» включают их как у Keynote", async () => {
    const old = { ...pie, content: { ...pie.content, segments: undefined } } as SlideObject;
    await mount(old);
    expect(checkbox("Значения").checked).toBe(false);
    await act(async () => checkbox("Значения").click());
    expect(chartAfter(old).segments).toMatchObject({ values: true, format: "percent", labelDistance: 67 });
  });

  it("«Линии выноски» под расстоянием меток: галочка, вид, обводка и концы, как у Keynote", async () => {
    await mount();
    expect(checkbox("Линии выноски").checked).toBe(true);
    const kind = document.querySelector('select[aria-label="Вид линий выноски"]') as HTMLSelectElement;
    expect(kind.value).toBe("straight");
    // Блок стоит между расстоянием меток и «Позицией сегмента».
    const distance = document.querySelector('input[type="range"][aria-label="Расстояние меток от центра"]')!;
    const explode = document.querySelector('input[type="range"][aria-label="Расстояние сегментов от центра"]')!;
    expect(distance.compareDocumentPosition(kind) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(kind.compareDocumentPosition(explode) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    await act(async () => {
      kind.value = "angled";
      kind.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(chartAfter().segments?.leader).toMatchObject({ show: true, kind: "angled", stroke: { width: 0.5 } });
    for (const name of ["Вид линии выноски", "Цвет линии выноски", "Толщина линии выноски", "Начало линии выноски", "Конец линии выноски"]) {
      expect(document.querySelector(`[aria-label="${name}"]`), name).not.toBeNull();
    }
    await act(async () => checkbox("Линии выноски").click());
    expect(chartAfter().segments?.leader.show).toBe(false);
  });

  it("ручка «Угла поворота» как у Keynote: 20 пт, при 0° точка справа", async () => {
    await mount();
    const knob = document.querySelector('[role="slider"][aria-label="Угол поворота"]') as HTMLElement;
    expect(knob.getAttribute("aria-valuenow")).toBe("0");
    expect(knob.style.width).toBe("");
    const dot = knob.querySelector(".angle-knob__dot") as HTMLElement;
    expect(parseFloat(dot.style.left)).toBeGreaterThan(parseFloat(dot.style.top));
  });
});
