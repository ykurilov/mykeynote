// @vitest-environment happy-dom
// Вкладки «Оси» и «Серии»: переключатель осей, «авто» в масштабе, подписи значений одной серии.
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

import { chartSample } from "../../logic/chart";
import { newChartObject } from "../../logic/objects";
import { ChartAxesTab } from "./ChartAxesTab";
import { ChartSeriesTab } from "./ChartSeriesTab";
import { useEditor } from "../../editorState";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
const object = newChartObject(chartSample("column"), { width: 1920, height: 1080 });
async function mount(tab: typeof ChartAxesTab, shown: SlideObject = object) {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(tab, { object: shown })));
}
beforeEach(() => {
  updates.length = 0;
});
afterEach(() => {
  useEditor.setState({ selectedSeries: null });
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});
const chartAfter = () => {
  const o = updates.at(-1)!.f(object);
  if (o.content.type !== "chart") throw new Error("not a chart");
  return o.content;
};
const titles = () => [...document.querySelectorAll(".insp-section__title")].map((h) => h.textContent);

describe("вкладка «Оси»", () => {
  it("ось значений: разделы, авто-масштаб подсказкой, «Макс.» пишется", async () => {
    await mount(ChartAxesTab);
    expect([...document.querySelectorAll('[role="radio"]')].map((b) => b.textContent)).toEqual(["Значен. (Y)", "Категор. (X)"]);
    expect(titles()).toEqual(["Параметры оси", "Шкала оси", "Метки значений", "Базовые линии", "Основные линии сетки", "Неосновные линии сетки"]);
    // «Деления» оси значений — строкой без заголовка раздела, как у Keynote (s42).
    expect(document.querySelector('.chart-axis__ticks select[aria-label="Деления"]')).not.toBeNull();
    const max = document.querySelector('input[aria-label="Максимум оси"]') as HTMLInputElement;
    expect(max.value).toBe("");
    expect(max.placeholder).toBe("Авто");
    act(() => {
      max.value = "150";
      max.dispatchEvent(new Event("input", { bubbles: true }));
    });
    act(() => max.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })));
    expect(chartAfter().axes?.value.max).toBe(150);
  });

  it("«Метки значений: Нет» убирает подписи оси и прячет их формат, как у Keynote", async () => {
    await mount(ChartAxesTab);
    expect(document.querySelector('input[aria-label="Десятичные знаки"]')).not.toBeNull();
    const kind = document.querySelector('select[aria-label="Метки значений"]') as HTMLSelectElement;
    act(() => {
      kind.value = "none";
      kind.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(chartAfter().axes?.value.labels).toBe(false);
  });

  const box = (text: string) => [...document.querySelectorAll(".checkbox")].find((c) => c.textContent === text)!.querySelector("input") as HTMLInputElement;
  const type = (label: string, value: string) => {
    const input = document.querySelector(`input[aria-label="${label}"]`) as HTMLInputElement;
    act(() => {
      input.value = value;
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    act(() => input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })));
  };

  const pick = (selector: string, value: string) => {
    const el = document.querySelector(selector) as HTMLSelectElement;
    act(() => {
      el.value = value;
      el.dispatchEvent(new Event("change", { bubbles: true }));
    });
  };
  const optionsOf = (selector: string) => [...(document.querySelector(selector) as HTMLSelectElement).options].map((o) => (o.disabled ? `(${o.textContent})` : o.textContent));

  it("«Тип данных» меток значений и стиль отрицательных чисел, как у Keynote", async () => {
    await mount(ChartAxesTab);
    expect(optionsOf('select[aria-label="Метки значений"]')).toEqual(["Нет", "Число", "Валюта", "Процентная", "Дробь", "Научное", "(Создать пользовательский формат…)"]);
    pick('select[aria-label="Метки значений"]', "currency");
    expect(chartAfter().axes?.value).toMatchObject({ labels: true, numberFormat: "currency" });
    expect(optionsOf('select[aria-label="Стиль отрицательных чисел"]')).toEqual(["-100", "(100)"]);
    // Одной строкой, как у Keynote: подпись, «Авто» со стрелками и «-100».
    const row = document.querySelector(".chart-axis__decimals")!;
    expect(row.textContent).toContain("Десятичные знаки:");
    expect(row.querySelector('input[aria-label="Десятичные знаки"]')).not.toBeNull();
    expect(row.querySelector('select[aria-label="Стиль отрицательных чисел"]')).not.toBeNull();
    pick('select[aria-label="Стиль отрицательных чисел"]', "parens");
    expect(chartAfter().axes?.value.negativeParens).toBe(true);
  });

  it("«Угол метки» и «Деления» обеих осей", async () => {
    await mount(ChartAxesTab);
    expect(optionsOf('select[aria-label="Угол метки"]')).toEqual(["Слева по вертикали", "Слева по диагонали", "По горизонтали", "Справа по диагонали", "Справа по вертикали", "(Пользовательский)"]);
    pick('select[aria-label="Угол метки"]', "rightDiagonal");
    expect(chartAfter().axes?.value.labelAngle).toBe("rightDiagonal");
    expect(optionsOf('select[aria-label="Деления"]')).toEqual(["Нет", "Внутри", "По центру", "Снаружи"]);
    pick('select[aria-label="Деления"]', "outside");
    expect(chartAfter().axes?.value.ticks).toBe("outside");
    act(() => (document.querySelectorAll('[role="radio"]')[1] as HTMLButtonElement).click());
    pick('select[aria-label="Угол метки"]', "leftVertical");
    expect(chartAfter().axes?.category.labelAngle).toBe("leftVertical");
  });

  it("«Тип линии» сетки, толщина и тень, как у Keynote", async () => {
    await mount(ChartAxesTab);
    // Раскрыт сразу, как у Keynote (s42).
    expect(document.querySelector('button[aria-label="Развернуть «Основные линии сетки»"]')).toBeNull();
    const sel = '.chart-axis__major select[aria-label="Тип линии"]';
    expect(optionsOf(sel)).toEqual(["Нет", "Сплошная обводка", "Обводка из средних тире", "Обводка из закругленных тире"]);
    pick(sel, "dash");
    expect(chartAfter().axes?.value).toMatchObject({ gridlines: true, grid: { style: "dash" } });
    // Кнопка «Тип линии» — с образцом линии; «Тень» — отдельной строкой под чертой.
    expect(document.querySelector(".chart-axis__major .chart-axis__grid .popup__face svg")).not.toBeNull();
    expect(document.querySelector(".chart-axis__major .chart-axis__grid")?.textContent).not.toContain("Тень");
    expect(document.querySelector(".chart-axis__major .chart-axis__shadow")?.textContent).toBe("Тень");
    type("Толщина линий сетки", "3");
    expect(chartAfter().axes?.value.grid.width).toBe(3);
    act(() => box("Тень").click());
    expect(chartAfter().axes?.value.grid.shadow).toBe(true);
    pick(sel, "none");
    expect(chartAfter().axes?.value.gridlines).toBe(false);
  });

  it("«Базовые линии»: меню Keynote, название и значение", async () => {
    await mount(ChartAxesTab);
    expect(titles()).toContain("Базовые линии");
    const add = 'select[aria-label="Добавить базовую линию"]';
    expect(optionsOf(add)).toEqual(["Добавить базовую линию", "Среднее", "Медиана", "Минимум", "Максимум", "Пользовательский"]);
    pick(add, "average");
    expect(chartAfter().axes?.value.referenceLines).toEqual([{ kind: "average", name: "Среднее", showName: true, showValue: false, value: 0 }]);
    const withLine = { ...object, content: { ...object.content, axes: chartAfter().axes } } as SlideObject;
    act(() => root?.unmount());
    document.body.innerHTML = "";
    await mount(ChartAxesTab, withLine);
    expect(optionsOf(add)).toEqual(["Добавить базовую линию", "Медиана", "Минимум", "Максимум", "Пользовательский"]);
    expect(document.querySelector(".chart-ref__title")?.textContent).toBe("Среднее");
    const value = document.querySelector('input[aria-label="Значение базовой линии"]') as HTMLInputElement;
    expect([value.value, value.disabled]).toEqual(["52,25", true]);
    act(() => box("Показать значение:").click());
    expect(chartAfter().axes?.value.referenceLines?.[0].showValue).toBe(true);
    const name = document.querySelector('input[aria-label="Название базовой линии"]') as HTMLInputElement;
    expect(name.value).toBe("Среднее");
    act(() => {
      name.value = "План";
      name.dispatchEvent(new FocusEvent("focusout", { bubbles: true }));
    });
    expect(chartAfter().axes?.value.referenceLines?.[0].name).toBe("План");
    pick(add, "custom");
    expect(chartAfter().axes?.value.referenceLines?.[1]).toEqual({ kind: "custom", name: "Пользовательский", showName: true, showValue: false, value: 52.25 });
  });

  it("«Показывать минимальное значение» включено и выключается, как у Keynote", async () => {
    await mount(ChartAxesTab);
    expect(box("Показывать минимальное значение").checked).toBe(true);
    act(() => box("Показывать минимальное значение").click());
    expect(chartAfter().axes?.value.showMin).toBe(false);
  });

  it("«Макс.» и «Мин.» — поля без стрелок, как у Keynote (s37)", async () => {
    await mount(ChartAxesTab);
    for (const label of ["Максимум оси", "Минимум оси"]) {
      const field = document.querySelector(`input[aria-label="${label}"]`)!.closest(".num-field")!;
      expect(field.querySelector(".stepper")).toBeNull();
    }
  });

  it("«Второстепенные» деления серые без неосновных линий сетки, как у Keynote (s37)", async () => {
    await mount(ChartAxesTab);
    expect((document.querySelector('input[aria-label="Второстепенные деления"]') as HTMLInputElement).disabled).toBe(true);
    // Раскрыт сразу, как у Keynote (s42).
    expect(document.querySelector('button[aria-label="Развернуть «Неосновные линии сетки»"]')).toBeNull();
    pick(".chart-axis__minor select", "solid");
    expect(chartAfter().axes?.value.minorGridlines).toBe(true);
  });

  it("«Второстепенные» деления пишутся, когда неосновные линии сетки есть", async () => {
    const withMinor = { ...object, content: { ...object.content, axes: { value: { minorGridlines: true }, category: {} } } } as unknown as SlideObject;
    await mount(ChartAxesTab, withMinor);
    type("Второстепенные деления", "3");
    expect(chartAfter().axes?.value.minorSteps).toBe(3);
  });

  it("«Шкала оси»: «Линейная» и «Логарифмическая», как у Keynote", async () => {
    await mount(ChartAxesTab);
    const scale = document.querySelector('select[aria-label="Шкала оси"]') as HTMLSelectElement;
    expect([...scale.options].map((o) => o.textContent)).toEqual(["Линейная", "Логарифмическая"]);
    act(() => {
      scale.value = "logarithmic";
      scale.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(chartAfter().axes?.value.scale).toBe("logarithmic");
  });

  it("ось категорий: «Линия оси» включена, «Названия серий» включаются", async () => {
    await mount(ChartAxesTab);
    act(() => (document.querySelectorAll('[role="radio"]')[1] as HTMLButtonElement).click());
    expect(box("Линия оси").checked).toBe(true);
    act(() => box("Названия серий").click());
    expect(chartAfter().axes?.category.seriesNames).toBe(true);
  });

  it("ось категорий: «Метки категорий» по списку Keynote", async () => {
    await mount(ChartAxesTab);
    act(() => (document.querySelectorAll('[role="radio"]')[1] as HTMLButtonElement).click());
    expect(titles()).toEqual(["Параметры оси", "Метки категорий", "Линии сетки"]);
    // «Деления» у оси категорий — строкой без заголовка, как у Keynote.
    expect(document.querySelector('.chart-axis__ticks select[aria-label="Деления"]')).not.toBeNull();
    const sel = 'select[aria-label="Метки категорий"]';
    expect(optionsOf(sel)).toEqual(["Нет", "Автоподбор меток категорий", "Показать все метки категорий", "(Интервалы пользовательских категорий)", "Показать последнюю категорию"]);
    pick(sel, "all");
    expect(chartAfter().axes?.category).toMatchObject({ labels: true, labelMode: "all" });
    pick(sel, "none");
    expect(chartAfter().axes?.category.labels).toBe(false);
  });
});

describe("вкладка «Серии»", () => {
  const choose = (label: string, value: string) => {
    const el = document.querySelector(`select[aria-label="${label}"]`) as HTMLSelectElement;
    act(() => {
      el.value = value;
      el.dispatchEvent(new Event("change", { bubbles: true }));
    });
  };
  const box = (text: string) => [...document.querySelectorAll(".checkbox")].find((c) => c.textContent === text)!.querySelector("input") as HTMLInputElement;
  const optionsOf = (label: string) => [...(document.querySelector(`select[aria-label="${label}"]`) as HTMLSelectElement).options].map((o) => (o.disabled ? `(${o.textContent})` : o.textContent));

  it("как у Keynote только три раздела, без выбора серии и заливки; метки значений — всем сериям", async () => {
    await mount(ChartSeriesTab);
    expect(titles()).toEqual(["Метки значений", "Линии тренда", "Погрешности"]);
    expect(document.querySelector('select[aria-label="Серия"]')).toBeNull();
    expect(document.querySelectorAll(".color-well__swatch")).toHaveLength(0);
    expect(optionsOf("Метки значений")).toEqual(["Нет", "Число", "Валюта", "Процентная", "Дробь", "Научное", "(Создать пользовательский формат…)"]);
    choose("Метки значений", "currency");
    expect(chartAfter().series.map((s) => [s.labels, s.labelFormat])).toEqual([["inside", "currency"], ["inside", "currency"]]);
  });

  it("место меток, линии тренда и погрешности по спискам Keynote", async () => {
    if (object.content.type !== "chart") throw new Error("not a chart");
    const labelled = { ...object, content: { ...object.content, series: object.content.series.map((s) => ({ ...s, labels: "outside" as const })) } };
    await mount(ChartSeriesTab, labelled);
    expect(optionsOf("Место меток")).toEqual(["Снизу", "По середине", "Сверху", "Снаружи"]);
    choose("Место меток", "center");
    expect(chartAfter().series.map((s) => s.labels)).toEqual(["center", "center"]);
    expect(optionsOf("Тип тренда")).toEqual(["Нет", "Линейная", "Логарифмическая", "Полиномиальные", "Степенные", "Экспоненциальные", "Скользящие средние"]);
    choose("Тип тренда", "linear");
    expect(chartAfter().series.map((s) => s.trend)).toEqual(["linear", "linear"]);
    expect(optionsOf("Погрешности")).toEqual(["Нет", "Положительные и отрицательные", "Только положительные", "Только отрицательные"]);
    choose("Погрешности", "positive");
    expect(chartAfter().series.map((s) => s.errorBars)).toEqual(["positive", "positive"]);
    choose("Погрешности", "none");
    expect(chartAfter().series.map((s) => s.errorBars)).toEqual([undefined, undefined]);
  });

  it("«Число» меток как у Keynote (замер s43): знаки «Авто», «-100», разделитель тысяч, префикс, суффикс, автоподбор", async () => {
    if (object.content.type !== "chart") throw new Error("not a chart");
    const labelled = { ...object, content: { ...object.content, series: object.content.series.map((s) => ({ ...s, labels: "inside" as const })) } };
    await mount(ChartSeriesTab, labelled);
    expect((document.querySelector('select[aria-label="Место меток"]') as HTMLSelectElement).value).toBe("inside");
    expect(box("Разделитель тысяч").checked).toBe(true);
    expect(box("Автоподбор").checked).toBe(true);
    expect(optionsOf("Стиль отрицательных чисел меток")).toEqual(["-100", "(100)"]);
    choose("Стиль отрицательных чисел меток", "parens");
    expect(chartAfter().series.map((s) => s.labelNumber?.negativeParens)).toEqual([true, true]);
    await act(async () => box("Разделитель тысяч").click());
    expect(chartAfter().series.map((s) => s.labelNumber?.thousands)).toEqual([false, false]);
    await act(async () => box("Автоподбор").click());
    expect(chartAfter().series.map((s) => s.labelNumber?.autofit)).toEqual([false, false]);
    const prefix = document.querySelector('input[aria-label="Префикс меток"]') as HTMLInputElement;
    expect(prefix).not.toBeNull();
    expect(document.querySelector('input[aria-label="Суффикс меток"]')).not.toBeNull();
    expect(document.querySelector('input[aria-label="Десятичные знаки меток"]')).not.toBeNull();
  });

  it("под типом тренда — «Название», «Порядок» или «Период», уравнение и R², как у Keynote (замер s29)", async () => {
    if (object.content.type !== "chart") throw new Error("not a chart");
    const content = object.content;
    const withTrend = (trend: "polynomial" | "movingAverage") => ({ ...object, content: { ...content, series: content.series.map((s) => ({ ...s, trend })) } });
    await mount(ChartSeriesTab, withTrend("polynomial"));
    const box = (name: string) => [...document.querySelectorAll("label.checkbox")].find((l) => l.textContent?.startsWith(name))!.querySelector("input")!;
    expect(box("Название")).toBeTruthy();
    expect(document.querySelector('input[aria-label="Название линии тренда"]')).not.toBeNull();
    expect(document.querySelector('input[aria-label="Порядок"]')).not.toBeNull();
    expect(document.querySelector('input[aria-label="Период"]')).toBeNull();
    await act(async () => box("Показывать уравнение").click());
    expect(chartAfter().series.map((s) => s.trendOptions?.equation)).toEqual([true, true]);
    await act(async () => box("Показывать значение R²").click());
    expect(chartAfter().series[0].trendOptions?.rSquared).toBe(true);
    await act(async () => box("Название").click());
    expect(chartAfter().series[0].trendOptions?.name).toBe(content.series[0].name);
    act(() => root?.unmount());
    document.body.innerHTML = "";
    await mount(ChartSeriesTab, withTrend("movingAverage"));
    expect(document.querySelector('input[aria-label="Период"]')).not.toBeNull();
    expect(document.querySelector('input[aria-label="Порядок"]')).toBeNull();
  });

  it("у погрешностей — «Использовать», «Диапазон» 10 и «Автоподбор», как у Keynote (замер s29)", async () => {
    if (object.content.type !== "chart") throw new Error("not a chart");
    const content = object.content;
    await mount(ChartSeriesTab, { ...object, content: { ...content, series: content.series.map((s) => ({ ...s, errorBars: "both" as const })) } });
    expect(optionsOf("Использовать")).toEqual(["Общее значение", "Проценты", "Стандартное отклон.", "Стандартная ошибка"]);
    expect((document.querySelector('input[aria-label="Диапазон"]') as HTMLInputElement).value).toBe("10");
    // У Keynote «Диапазон» — поле без стрелок (замер s30), у «Порядка» и «Периода» стрелки есть.
    expect(document.querySelector('input[aria-label="Диапазон"]')!.parentElement!.querySelector(".stepper")).toBeNull();
    const autofit = [...document.querySelectorAll("label.checkbox")].find((l) => l.textContent === "Автоподбор")!.querySelector("input")!;
    expect(autofit.checked).toBe(true);
    choose("Использовать", "percent");
    expect(chartAfter().series.map((s) => s.errorOptions?.amountFrom)).toEqual(["percent", "percent"]);
    await act(async () => autofit.click());
    expect(chartAfter().series[1].errorOptions?.autofit).toBe(false);
  });

  it("у смешанной «Тип серии» — только у выбранной серии; по умолчанию первая линией, остальные столбцами", async () => {
    const mixed = newChartObject(chartSample("mixed"), { width: 1920, height: 1080 });
    await mount(ChartSeriesTab, mixed);
    expect(titles()).not.toContain("Тип серии");
    act(() => root?.unmount());
    useEditor.setState({ selectedSeries: { object: mixed.id, index: 1 } });
    await mount(ChartSeriesTab, mixed);
    expect(titles()).toContain("Тип серии");
    expect(optionsOf("Тип серии")).toEqual(["Столбец", "Линия", "Площадь"]);
    expect((document.querySelector('select[aria-label="Тип серии"]') as HTMLSelectElement).value).toBe("column");
    choose("Тип серии", "area");
    const after = updates.at(-1)!.f(mixed);
    if (after.content.type !== "chart") throw new Error("not a chart");
    expect(after.content.series.map((s) => s.kind)).toEqual([undefined, "area"]);
  });

  it("у двухосной у выбранной серии ещё ось: первая на Y1, остальные на Y2", async () => {
    const two = newChartObject(chartSample("twoAxis"), { width: 1920, height: 1080 });
    useEditor.setState({ selectedSeries: { object: two.id, index: 0 } });
    await mount(ChartSeriesTab, two);
    expect(optionsOf("Ось")).toEqual(["Y1", "Y2"]);
    expect((document.querySelector('select[aria-label="Ось"]') as HTMLSelectElement).value).toBe("primary");
    expect((document.querySelector('select[aria-label="Тип серии"]') as HTMLSelectElement).value).toBe("line");
    choose("Ось", "secondary");
    const after = updates.at(-1)!.f(two);
    if (after.content.type !== "chart") throw new Error("not a chart");
    expect(after.content.series.map((s) => s.axis)).toEqual(["secondary", undefined]);
  });

  it("у рассеивания — символы, соединительные линии и погрешности по X и Y, как у Keynote (замер s32)", async () => {
    const scatter = newChartObject(chartSample("scatter"), { width: 1920, height: 1080 });
    await mount(ChartSeriesTab, scatter);
    expect(titles()).toEqual(["Метки значений", "Символы данных", "Соедин. линии", "Линии тренда", "Погрешности оси X", "Погрешности оси Y"]);
    // «Метки значений» — два флажка, а не список «Нет».
    expect(document.querySelector('select[aria-label="Метки значений"]')).toBeNull();
    expect(box("Показать названия серий данных").checked).toBe(false);
    expect(box("Значения: Y").checked).toBe(false);
    expect(optionsOf("Тип символа")).toEqual(["Нет", "Кружок", "Треугольник", "Треугольник вниз", "Квадрат", "Ромб", "X", "Плюс"]);
    expect(optionsOf("Соедин. линии")).toEqual(["Нет", "Прямая", "Кривая"]);
    const size = document.querySelector('input[aria-label="Размер символа"]') as HTMLInputElement;
    expect(size.placeholder).toBe("Авто");
    const at = (o: SlideObject) => {
      if (o.content.type !== "chart") throw new Error("not a chart");
      return o.content.series;
    };
    choose("Тип символа", "diamond");
    expect(at(updates.at(-1)!.f(scatter)).map((s) => s.symbol)).toEqual(["diamond", "diamond"]);
    choose("Соедин. линии", "curved");
    expect(at(updates.at(-1)!.f(scatter)).map((s) => s.connect)).toEqual(["curved", "curved"]);
    choose("Погрешности оси X", "positive");
    expect(at(updates.at(-1)!.f(scatter)).map((s) => s.xErrorBars)).toEqual(["positive", "positive"]);
    // Выбранная серия — правка только ей.
    act(() => root?.unmount());
    useEditor.setState({ selectedSeries: { object: scatter.id, index: 1 } });
    await mount(ChartSeriesTab, scatter);
    choose("Тип символа", "square");
    expect(at(updates.at(-1)!.f(scatter)).map((s) => s.symbol)).toEqual([undefined, "square"]);
  });

  it("у линейной и площадной — «Символы данных» «Нет» с «Размером», у линейной ещё «Соединит. линии», как у Keynote (замер s42)", async () => {
    const at = (o: SlideObject) => {
      if (o.content.type !== "chart") throw new Error("not a chart");
      return o.content.series;
    };
    const line = newChartObject(chartSample("line"), { width: 1920, height: 1080 });
    await mount(ChartSeriesTab, line);
    expect(titles()).toEqual(["Метки значений", "Символы данных", "Линии тренда", "Погрешности"]);
    expect(document.querySelector(".chart-series__symbols .insp-disclosure")).toBeNull();
    expect((document.querySelector('select[aria-label="Тип символа"]') as HTMLSelectElement).value).toBe("none");
    expect(document.querySelector(".chart-series__symbols .popup__face")).toBeNull();
    // Замер s46: у линейной пять символов без «x» и «+».
    expect(optionsOf("Тип символа")).toEqual(["Нет", "Кружок", "Треугольник", "Треугольник вниз", "Квадрат", "Ромб"]);
    const size = () => document.querySelector('input[aria-label="Размер символа"]') as HTMLInputElement;
    expect([size().placeholder, size().disabled]).toEqual(["Авто", true]);
    expect(optionsOf("Соединит. линии")).toEqual(["Прямая", "Кривая"]);
    expect((document.querySelector('select[aria-label="Соединит. линии"]') as HTMLSelectElement).value).toBe("straight");
    choose("Тип символа", "square");
    expect(at(updates.at(-1)!.f(line)).map((s) => s.symbol)).toEqual(["square", "square"]);
    choose("Соединит. линии", "curved");
    expect(at(updates.at(-1)!.f(line)).map((s) => s.connect)).toEqual(["curved", "curved"]);
    act(() => root?.unmount());
    const sample = chartSample("area");
    const area = newChartObject({ ...sample, series: sample.series.map((s) => ({ ...s, symbol: "circle" as const })) }, { width: 1920, height: 1080 });
    await mount(ChartSeriesTab, area);
    expect(titles()).toEqual(["Метки значений", "Символы данных", "Линии тренда", "Погрешности"]);
    expect(document.querySelector('select[aria-label="Соединит. линии"]')).toBeNull();
    expect(size().disabled).toBe(false);
    // Пары s47: в кнопке значок символа, как у Keynote, а не название; у «Нет» — текст.
    expect(document.querySelector(".chart-series__symbols .popup__face circle")).not.toBeNull();
  });

  it("у рассеивания флажки меток пишут имена серий и значения Y", async () => {
    const scatter = newChartObject(chartSample("scatter"), { width: 1920, height: 1080 });
    await mount(ChartSeriesTab, scatter);
    const series = (o: SlideObject) => (o.content.type === "chart" ? o.content.series : []);
    act(() => box("Показать названия серий данных").click());
    expect(series(updates.at(-1)!.f(scatter)).map((s) => s.nameLabels)).toEqual([true, true]);
    act(() => box("Значения: Y").click());
    expect(series(updates.at(-1)!.f(scatter)).map((s) => s.labels)).toEqual(["outside", "outside"]);
  });

  it("у пузырьковой — «Метки пузырьков», «Данные пузырька», тренд и погрешности X и Y, как у Keynote", async () => {
    const bubble = newChartObject(chartSample("bubble"), { width: 1920, height: 1080 });
    await mount(ChartSeriesTab, bubble);
    expect(titles()).toEqual(["Метки пузырьков", "Данные пузырька", "Линии тренда", "Погрешности оси X", "Погрешности оси Y"]);
    expect(box("Значения: Размер").checked).toBe(false);
    expect(optionsOf("Представлять значения размеров")).toEqual(["Область пузырька", "Диаметр пузырька"]);
    const look = (o: SlideObject) => (o.content.type === "chart" ? o.content.look : undefined);
    choose("Представлять значения размеров", "diameter");
    expect(look(updates.at(-1)!.f(bubble))?.bubbleSize).toBe("diameter");
    act(() => box("Показывать отрицательные пузырьки").click());
    expect(look(updates.at(-1)!.f(bubble))?.negativeBubbles).toBe(true);
    act(() => box("Значения: Размер").click());
    const after = updates.at(-1)!.f(bubble);
    expect(after.content.type === "chart" && after.content.series.map((s) => s.labels)).toEqual(["center", "center"]);
  });

  it("у других видов «Типа серии» нет", async () => {
    await mount(ChartSeriesTab);
    expect(titles()).not.toContain("Тип серии");
    expect(document.querySelector('select[aria-label="Ось"]')).toBeNull();
  });
});
