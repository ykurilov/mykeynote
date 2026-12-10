// @vitest-environment happy-dom
// Окно «Данные диаграммы» как у Keynote (замер s24): серии строками с цветной меткой,
// переключатель «строки/столбцы» в заголовке, пустая сетка вместо кнопок «Добавить».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ChartObject } from "../../../bindings/ChartObject";
import { chartSample } from "../../logic/chart";
import { newChartObject } from "../../logic/objects";

const commits: { chart: Omit<ChartObject, "type">; label: string }[] = [];
const object = newChartObject(chartSample("column"), { width: 1920, height: 1080 });
let selected: typeof object | null = object;
vi.mock("./common", () => ({ useSelection: () => ({ objects: selected ? [selected] : [] }) }));
vi.mock("./ChartTab", () => ({
  commitChart: (_id: string, chart: Omit<ChartObject, "type">, label: string) => {
    commits.push({ chart, label });
    return Promise.resolve();
  },
}));
vi.mock("../../../core/store", () => ({
  useDocument: (sel: (s: unknown) => unknown) => sel({ presentation: { theme: { palette: { accents: ["#111111", "#222222"] } } } }),
}));

import { ChartDataWindow, toggleChartData } from "./ChartDataWindow";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
beforeEach(async () => {
  commits.length = 0;
  selected = object;
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  toggleChartData(true);
  await act(async () => root!.render(createElement(ChartDataWindow)));
});
afterEach(() => {
  act(() => toggleChartData(false));
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

const win = () => document.querySelector<HTMLElement>('[role="dialog"][aria-label="Данные диаграммы"]')!;
const cell = (r: number, c: number) => document.querySelector<HTMLInputElement>(`[aria-label="Ячейка ${r}:${c}"]`)!;

describe("окно «Данные диаграммы»", () => {
  it("как у Keynote: снял выделение с диаграммы — окно закрылось и при новом выделении само не открывается", async () => {
    expect(win()).not.toBeNull();
    selected = null;
    await act(async () => root!.render(createElement(ChartDataWindow)));
    selected = object;
    await act(async () => root!.render(createElement(ChartDataWindow)));
    expect(document.querySelector('[role="dialog"][aria-label="Данные диаграммы"]')).toBeNull();
  });

  it("размер окна как у Keynote, 480×270, без кнопок «Добавить строку» и «Добавить столбец»", () => {
    expect(win().style.width).toBe("480px");
    expect(win().style.height).toBe("270px");
    expect(win().textContent).not.toContain("Добавить строку");
    expect(win().textContent).not.toContain("Добавить столбец");
  });

  it("как у Keynote (пара s31): открыта с выбранной первой ячейкой значений, зелёная кнопка раскрывает окно, пустая сетка серая", async () => {
    expect(document.activeElement).toBe(cell(1, 1));
    const zoom = win().querySelector<HTMLButtonElement>('[aria-label="Увеличить окно"]')!;
    await act(async () => zoom.click());
    expect(win().style.width).toBe("800px");
    expect(win().querySelectorAll(".chart-data__spare").length).toBeGreaterThan(0);
  });

  it("серии строками: в первой строке категории, ниже «Область 1» и «Область 2» с цветом серии слева", () => {
    expect(cell(0, 1).value).toBe("Апрель");
    expect(cell(1, 0).value).toBe("Область 1");
    expect(cell(2, 4).value).toBe("58");
    const marks = [...document.querySelectorAll<HTMLElement>(".chart-data__mark")].map((m) => m.dataset.color);
    expect(marks).toEqual(["#111111", "#222222"]);
  });

  it("в заголовке переключатель «Серии в строках» / «Серии в столбцах»; столбцы — данные меняются местами", async () => {
    const rows = win().querySelector<HTMLButtonElement>('[aria-label="Серии в строках"]')!;
    const cols = win().querySelector<HTMLButtonElement>('[aria-label="Серии в столбцах"]')!;
    expect(rows.getAttribute("aria-pressed")).toBe("true");
    await act(async () => cols.click());
    expect(commits.at(-1)!.chart.series.map((s) => s.name)).toEqual(["Апрель", "Май", "Июнь", "Июль"]);
    expect(commits.at(-1)!.chart.dataOrientation).toBe("columns");
  });

  it("ориентация берётся из документа: диаграмма с сериями в столбцах открывается так же", async () => {
    selected = { ...object, content: { ...object.content, dataOrientation: "columns" } } as typeof object;
    await act(async () => root!.render(createElement(ChartDataWindow, { key: "cols" })));
    expect(win().querySelector('[aria-label="Серии в столбцах"]')!.getAttribute("aria-pressed")).toBe("true");
  });

  it("ввод в первую пустую строку добавляет серию", async () => {
    const empty = cell(3, 1);
    expect(empty).not.toBeNull();
    empty.value = "7";
    await act(async () => empty.dispatchEvent(new FocusEvent("focusout", { bubbles: true })));
    const next = commits.at(-1)!.chart;
    expect(next.series).toHaveLength(3);
    expect(next.series[2].values[0]).toBe(7);
  });
});
