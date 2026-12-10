// @vitest-environment happy-dom
// Вкладка «Диаграмма»: разделы в порядке Keynote, стиль меняет цвета, флажок «Граница»
// пишет вид диаграммы, «Тип диаграммы» — названия Keynote.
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
// Как у Helvetica Neue: первым идёт тонкое начертание — без жирного выбрано должно быть «Обычный».
vi.mock("../../../core/api", () => ({
  core: { fontFaces: async () => [{ name: "Thin", weight: 100, italic: false }, { name: "Обычный", weight: 400, italic: false }, { name: "Жирный", weight: 700, italic: false }] },
}));
const accents = ["#1f77b4", "#ff7f0e", "#2ca02c", "#d62728", "#9467bd", "#8c564b"];
vi.mock("../../../core/store", () => ({
  useDocument: (sel: (s: unknown) => unknown) => sel({ presentation: { theme: { palette: { accents }, textStyles: { body: { charStyle: { fontFamily: "Helvetica Neue" } } } } } }),
}));

import { chartSample } from "../../logic/chart";
import { docColorCss } from "../../logic/docColor";
import { newChartObject } from "../../logic/objects";
import { ChartThumb } from "./ChartPicker";
import { ChartTab } from "./ChartTab";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
const object = newChartObject(chartSample("column"), { width: 1920, height: 1080 });
beforeEach(async () => {
  updates.length = 0;
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(ChartTab, { object })));
});
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

const chartAfter = () => {
  const o = updates.at(-1)!.f(object);
  if (o.content.type !== "chart") throw new Error("not a chart");
  return o.content;
};

describe("вкладка «Диаграмма»", () => {
  it("начертание без жирного — «Обычный», значок «Цвета диаграммы» — шесть цветов набора", async () => {
    await act(async () => new Promise((r) => setTimeout(r, 0)));
    expect((document.querySelector('select[aria-label="Начертание шрифта диаграммы"]') as HTMLSelectElement).value).toBe("Обычный");
    expect(document.querySelectorAll(".chart-colors__button .chart-colors__grid > span")).toHaveLength(6);
  });

  it("миниатюры стилей красят цвета документа как Display P3, как столбцы на слайде", () => {
    const first = document.querySelector('[aria-label="Стиль диаграммы 1"] rect')!;
    expect(first.getAttribute("fill")).toBe("color(display-p3 0.1216 0.4667 0.7059)");
  });

  it("плитки окна «Диаграмма» тоже красят цвета документа как Display P3", async () => {
    await act(async () => root!.render(createElement(ChartThumb, { art: "column", colors: ["#ff0000"] })));
    expect(document.querySelector("rect")!.getAttribute("fill")).toBe("color(display-p3 1 0 0)");
  });

  it("разделы идут как у Keynote", () => {
    const titles = [...document.querySelectorAll(".insp-section__title")].map((h) => h.textContent);
    expect(titles).toEqual(["Параметры", "Шрифт диаграммы", "Закругленные углы", "Зазоры", "Стиль фона и границ", "Тень", "Тип диаграммы"]);
    expect(document.querySelectorAll(".style-grid--chart .style-grid__cell")).toHaveLength(6);
    expect(document.querySelector(".style-grid__caption")?.textContent).toBe("Стили диаграммы");
    expect([...document.querySelectorAll(".chart-options .checkbox")].map((c) => c.textContent)).toEqual(["Заголовок", "Подпись", "Граница", "Легенда"]);
    expect(document.querySelector('[aria-label="Цвета диаграммы"]')).not.toBeNull();
    const type = document.querySelector('select[aria-label="Тип диаграммы"]') as HTMLSelectElement;
    expect(type.selectedOptions[0].textContent).toBe("2D‑столбчатая");
    // Кнопки данных во вкладке нет: она под диаграммой на холсте.
    expect(document.body.textContent).not.toContain("Править данные");
  });

  it("состав по типу, как у Keynote (s42): линии, области, круговая", async () => {
    const titles = () => [...document.querySelectorAll(".insp-section__title")].map((h) => h.textContent);
    const checks = () => [...document.querySelectorAll(".chart-options .checkbox")].map((c) => c.textContent);
    const show = async (kind: Parameters<typeof chartSample>[0]) =>
      act(async () => root!.render(createElement(ChartTab, { object: newChartObject(chartSample(kind), { width: 1920, height: 1080 }) })));
    await show("line");
    expect(titles()).toEqual(["Параметры", "Шрифт диаграммы", "Стиль фона и границ", "Тень", "Тип диаграммы"]);
    expect(document.querySelector('[aria-label="Цвета диаграммы"]')).toBeNull();
    await show("area");
    expect(titles()).toEqual(["Параметры", "Шрифт диаграммы", "Стиль фона и границ", "Тень", "Тип диаграммы"]);
    expect(document.querySelector('[aria-label="Цвета диаграммы"]')).not.toBeNull();
    await show("bar");
    expect(titles()).toContain("Зазоры");
    await show("pie");
    expect(titles()).toEqual(["Параметры", "Шрифт диаграммы", "Фон", "Тень", "Тип диаграммы"]);
    expect(checks()).toEqual(["Заголовок", "Подпись", "Легенда"]);
    expect((document.querySelectorAll(".chart-options input")[2] as HTMLInputElement).checked).toBe(false);
  });

  it("миниатюры стилей рисуют вид диаграммы, как плитки Keynote (s42)", async () => {
    const show = async (kind: Parameters<typeof chartSample>[0]) =>
      act(async () => root!.render(createElement(ChartTab, { object: newChartObject(chartSample(kind), { width: 1920, height: 1080 }) })));
    const thumb = () => document.querySelector('[aria-label="Стиль диаграммы 1"] svg')!;
    const [first, second] = [docColorCss(accents[0]), docColorCss(accents[1])];
    await show("line");
    expect(thumb().querySelectorAll("rect")).toHaveLength(0);
    expect([...thumb().querySelectorAll("path")].map((p) => p.getAttribute("stroke"))).toEqual(expect.arrayContaining([first, second]));
    await show("pie");
    expect([...thumb().querySelectorAll("path")].map((p) => p.getAttribute("fill"))).toHaveLength(6);
    await show("bar");
    const bars = [...thumb().querySelectorAll("rect")];
    expect(bars).toHaveLength(4);
    expect(+bars[0].getAttribute("width")! < +bars[3].getAttribute("width")!).toBe(true);
    await show("scatter");
    expect(thumb().querySelectorAll("path").length).toBeGreaterThan(10);
    await show("bubble");
    expect(thumb().querySelectorAll("circle").length).toBeGreaterThan(5);
    await show("mixed");
    expect(thumb().querySelector("rect")!.getAttribute("fill")).toBe(second);
    await show("column");
    expect(thumb().querySelectorAll("rect")).toHaveLength(4);
  });

  it("первый стиль отмечен, вторая страница листается, стиль меняет цвета", () => {
    expect(document.querySelector('[aria-label="Стиль диаграммы 1"]')?.getAttribute("aria-pressed")).toBe("true");
    act(() => (document.querySelector('[aria-label="Следующие стили"]') as HTMLButtonElement).click());
    const seventh = document.querySelector('[aria-label="Стиль диаграммы 7"]') as HTMLButtonElement;
    expect(seventh).not.toBeNull();
    act(() => seventh.click());
    expect(updates.at(-1)!.label).toBe("Стиль диаграммы");
    expect(chartAfter().colors).toHaveLength(2);
    expect(chartAfter().colors?.[0]).not.toBe(accents[0]);
  });

  it("«Граница» пишет вид диаграммы", () => {
    const border = [...document.querySelectorAll(".chart-options .checkbox input")][2] as HTMLInputElement;
    act(() => border.click());
    expect(chartAfter().look?.border).toBe(true);
  });
});
