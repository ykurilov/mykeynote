import { describe, expect, it } from "vitest";

import type { ChartKind } from "../../bindings/ChartKind";
import type { ChartObject } from "../../bindings/ChartObject";
import { addCategory, addSeries, CHART_KINDS, CHART_STYLES_PER_PAGE, chartColors, chartLook, chartSample, chartStyles, deleteCategory, deleteSeries, parseChartNumber, setChartCell, withChartLook, chartAxes, withChartAxes, withSeriesLabels, seriesLabels, autoValueRange, chartDataTable, setChartDataCell, setChartDataOrientation, referenceValue, withReferenceLines, referenceLineFraction, pieSegments, withPieSegments } from "./chart";
import chartColorSets from "./fixtures/chartColorSets.json";
import { newChartObject } from "./objects";

const two = (): ChartObject => ({
  kind: "column",
  categories: ["Зима", "Лето"],
  series: [
    { name: "А", values: [1, 2] },
    { name: "Б", values: [3, null] },
  ],
  colors: [],
  legend: false,
});

describe("диаграмма", () => {
  it("плоские виды с русскими названиями", () => {
    expect(CHART_KINDS.map((k) => k.id)).toEqual(["column", "bar", "line", "area", "pie", "donut", "stackedColumn", "stackedBar", "stackedArea", "scatter", "bubble", "mixed", "twoAxis"]);
    expect(CHART_KINDS.every((k) => k.label.length > 0)).toBe(true);
  });

  it("образец как у агента: 4 категории, 2 серии, легенды нет и у круговой, как у новой Keynote (s42)", () => {
    const c = chartSample("column");
    expect(c.categories).toHaveLength(4);
    expect(c.series.map((s) => s.values.length)).toEqual([4, 4]);
    expect(c.legend).toBe(false);
    expect(chartSample("pie").legend).toBe(false);
  });

  it("ячейка окна данных: строка 0 — имена серий, столбец 0 — категории, числа с запятой", () => {
    let c = setChartCell(two(), 0, 1, "Север");
    c = setChartCell(c, 1, 0, "Осень");
    c = setChartCell(c, 2, 2, "1 234,5");
    c = setChartCell(c, 1, 1, "");
    expect(c.series[0].name).toBe("Север");
    expect(c.categories[0]).toBe("Осень");
    expect(c.series[1].values[1]).toBe(1234.5);
    expect(c.series[0].values[0]).toBeNull();
    expect(setChartCell(two(), 1, 1, "abc").series[0].values[0]).toBe(1);
  });

  it("строки и столбцы данных добавляются и удаляются вместе со значениями", () => {
    let c = addCategory(two());
    expect(c.categories).toEqual(["Зима", "Лето", "Категория 3"]);
    expect(c.series.every((s) => s.values.length === 3)).toBe(true);
    c = addSeries(c);
    expect(c.series[2]).toEqual({ name: "Серия 3", values: [null, null, null] });
    c = deleteCategory(c, 0);
    expect(c.categories).toEqual(["Лето", "Категория 3"]);
    expect(c.series[0].values).toEqual([2, null]);
    c = deleteSeries(c, 0);
    expect(c.series.map((s) => s.name)).toEqual(["Б", "Серия 3"]);
    // Последнюю строку и последнюю серию не удалить.
    const one: ChartObject = { ...two(), categories: ["x"], series: [{ name: "s", values: [1] }] };
    expect(deleteCategory(one, 0)).toBe(one);
    expect(deleteSeries(one, 0)).toBe(one);
  });

  it("цвета: свои, иначе акценты темы по кругу; у круговой — по категориям", () => {
    const accents = ["#111111", "#222222"];
    expect(chartColors(two(), accents)).toEqual(["#111111", "#222222"]);
    expect(chartColors({ ...two(), colors: ["#ff0000"] }, accents)).toEqual(["#ff0000", "#222222"]);
    expect(chartColors({ ...two(), kind: "donut", categories: ["a", "b", "c"] }, accents)).toEqual(["#111111", "#222222", "#111111"]);
  });

  it("числа: запятая, пробелы, минус; пусто — null; мусор — undefined", () => {
    expect(parseChartNumber("−3,5")).toBe(-3.5);
    expect(parseChartNumber(" 1 000 ")).toBe(1000);
    expect(parseChartNumber("")).toBeNull();
    expect(parseChartNumber("x")).toBeUndefined();
  });

  it("новая диаграмма — месяцы Keynote и рамка как у Keynote на слайде 1920×1080", () => {
    expect(chartSample("column").categories).toEqual(["Апрель", "Май", "Июнь", "Июль"]);
    const o = newChartObject(chartSample("column"), { width: 1920, height: 1080 });
    expect(o.frame).toMatchObject({ x: 178, y: 352, width: 1647, height: 456 });
  });

  it("у линий, областей и полос рамка новой диаграммы своя, как у Keynote (замер s42)", () => {
    const frame = (kind: ChartKind) => newChartObject(chartSample(kind), { width: 1920, height: 1080 }).frame;
    for (const kind of ["line", "area", "stackedArea"] as const) expect(frame(kind)).toMatchObject({ x: 178, y: 352, width: 1606, height: 456 });
    for (const kind of ["bar", "stackedBar"] as const) expect(frame(kind)).toMatchObject({ x: 237, y: 352, width: 1563, height: 456 });
    expect(frame("column")).toMatchObject({ x: 178, width: 1647 });
  });

  it("новая круговая как у Keynote (замер s48): 6 месяцев, проценты в долях, квадрат посередине", () => {
    for (const kind of ["pie", "donut"] as const) {
      const c = chartSample(kind);
      expect(c.categories).toEqual(["Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь"]);
      expect(c.series.map((s) => s.values)).toEqual([[35, 29, 11, 10, 8, 7]]);
      expect(c.segments).toMatchObject({ names: false, values: true, format: "percent", labelDistance: 67, explode: 0, rotation: 0 });
      expect(newChartObject(c, { width: 1920, height: 1080 }).frame).toMatchObject({ x: 689, y: 324, width: 542, height: 542 });
      // На слайде 4:3 круг остаётся кругом посередине.
      const f = newChartObject(c, { width: 1024, height: 768 }).frame;
      expect(f.width).toBe(f.height);
      expect(Math.abs(f.x + f.width / 2 - 512)).toBeLessThanOrEqual(1);
    }
    expect(chartSample("column").segments).toBeUndefined();
  });

  it("«Сегменты» без своих — метки выключены; правка дописывает к ним", () => {
    const old = { ...chartSample("pie"), segments: undefined };
    expect(pieSegments(old)).toMatchObject({ values: false, names: false, labelDistance: 67 });
    expect(withPieSegments(old, { names: true }).segments).toMatchObject({ names: true, values: false, format: "percent" });
    // Старые файлы: расстояние вне 30–200 % Keynote — к ближайшему пределу.
    expect(pieSegments({ ...chartSample("pie"), segments: { ...pieSegments(chartSample("pie")), labelDistance: 0 } }).labelDistance).toBe(30);
    expect(pieSegments({ ...chartSample("pie"), segments: { ...pieSegments(chartSample("pie")), labelDistance: 400 } }).labelDistance).toBe(200);
  });

  it("12 стилей по 6 цветов на двух страницах; первый — акценты темы", () => {
    const accents = ["#111111", "#222222", "#333333", "#444444", "#555555", "#666666"];
    const styles = chartStyles(accents);
    expect(CHART_STYLES_PER_PAGE).toBe(6);
    expect(styles).toHaveLength(12);
    expect(styles.every((s) => s.length === 6 && s.every((c) => /^#[0-9a-f]{6}$/.test(c)))).toBe(true);
    expect(styles[0]).toEqual(accents);
    expect(new Set(styles.map((s) => s.join())).size).toBe(12);
  });

  it("второй стиль — синие от светлого к тёмному, как у Keynote (замер s47: от голубого до почти чёрно-синего)", () => {
    const keynote = ["#72baf6", "#489cf6", "#3072b4", "#1e4878", "#12305a", "#001230"];
    const rgb = (c: string) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
    const second = chartStyles(["#489cf6", "#6dc64a", "#8e8e93", "#f2b53d", "#e9442e", "#c7356e"])[1];
    second.forEach((c, i) => rgb(c).forEach((v, k) => expect(Math.abs(v - rgb(keynote[i])[k]), `${i}: ${c} против ${keynote[i]}`).toBeLessThanOrEqual(16)));
  });

  it("стили 3–6 — цвета долей Keynote (замер s47): лиловый с малиновым, зелёный с тёмно-бирюзовым, тёплый, серый", () => {
    const s = chartStyles(["#489cf6", "#81d653", "#8e8e93", "#f2b53d", "#e9442e", "#c7356e"]);
    expect(s[2].slice(0, 2)).toEqual(["#81d653", "#357975"]);
    expect(s[3].slice(0, 2)).toEqual(["#efbd40", "#f09837"]);
    expect(s[4].slice(0, 2)).toEqual(["#bb3979", "#7a448c"]);
    expect(s[5].slice(0, 4)).toEqual(["#53585e", "#7a8088", "#a8abaf", "#1d1d1e"]);
  });

  it("наборы 1–6 — по общей таблице с агентом (color_set в crates/agent/src/edit/chart.rs)", () => {
    for (const { accents, sets } of chartColorSets.cases) expect(chartStyles(accents).slice(0, 6)).toEqual(sets);
  });

  it("вид диаграммы: значения Keynote по умолчанию и правка одного поля", () => {
    expect(chartLook(two())).toMatchObject({ border: false, fontScale: 1, cornerRadius: 0, barGap: 0.1, setGap: 0.4 });
    const c = withChartLook(two(), { border: true });
    expect(c.look).toMatchObject({ border: true, barGap: 0.1 });
    expect(withChartLook(c, { border: false }).look).toBeUndefined();
  });
});


describe("оси и подписи значений", () => {
  it("оси по умолчанию как у Keynote, без записи в документ", () => {
    const c = two();
    expect(chartAxes(c).value).toMatchObject({ labels: true, gridlines: true, axisLine: false, thousands: false, prefix: "", suffix: "" });
    expect(chartAxes(c).category).toMatchObject({ labels: true, gridlines: false, axisLine: true, seriesNames: false });
    const on = withChartAxes(c, { value: { max: 100 } });
    expect(on.axes?.value.max).toBe(100);
    expect(withChartAxes(on, { value: { max: undefined } }).axes).toBeUndefined();
    expect(withChartAxes(c, { category: { title: "Месяц" } }).axes?.category.title).toBe("Месяц");
  });

  it("подписи значений ставятся одной серии или всем", () => {
    const c = two();
    const one = withSeriesLabels(c, [1], "outside");
    expect(one.series.map((s) => s.labels)).toEqual([undefined, "outside"]);
    const all = withSeriesLabels(one, "all", "center");
    expect(all.series.map((s) => s.labels)).toEqual(["center", "center"]);
    const off = withSeriesLabels(all, "all", undefined);
    expect(off.series.every((s) => !("labels" in s))).toBe(true);
    expect(seriesLabels(one, "all")).toBe("mixed");
    expect(seriesLabels(all, [0])).toBe("center");
  });

  it("автомасштаб оси значений — как у ядра: 0…100 шагом 25 для 96", () => {
    expect(autoValueRange(chartSample("column"))).toEqual({ min: 0, max: 100, steps: 4 });
  });

  it("с накоплением шкала идёт до наибольшей суммы по категории: 96 + 58 = 154 → 0…200", () => {
    expect(autoValueRange(chartSample("stackedColumn"))).toEqual({ min: 0, max: 200, steps: 4 });
    expect(CHART_KINDS.map((k) => k.id)).toEqual(expect.arrayContaining(["stackedColumn", "stackedBar", "stackedArea"]));
  });
});

describe("окно «Данные диаграммы» как у Keynote (замер s24)", () => {
  const c = chartSample("column");

  it("новая диаграмма — серии «Область 1» и «Область 2», как у Keynote", () => {
    expect(c.series.map((s) => s.name)).toEqual(["Область 1", "Область 2"]);
  });

  it("серии строками: строка 0 — категории, дальше серия на строку", () => {
    expect(chartDataTable(c, "rows")).toEqual([
      ["", "Апрель", "Май", "Июнь", "Июль"],
      ["Область 1", "17", "26", "53", "96"],
      ["Область 2", "55", "43", "70", "58"],
    ]);
  });

  it("серии столбцами: строка 0 — серии, дальше категория на строку", () => {
    expect(chartDataTable(c, "columns")).toEqual([
      ["", "Область 1", "Область 2"],
      ["Апрель", "17", "55"],
      ["Май", "26", "43"],
      ["Июнь", "53", "70"],
      ["Июль", "96", "58"],
    ]);
  });

  it("правка ячейки: серии строками — строка серии, столбец категории", () => {
    const next = setChartDataCell(c, "rows", 2, 1, "5,5");
    expect(next.series[1].values[0]).toBe(5.5);
    expect(setChartDataCell(c, "rows", 0, 2, "Июнь!").categories[1]).toBe("Июнь!");
    expect(setChartDataCell(c, "rows", 1, 0, "Север").series[0].name).toBe("Север");
  });

  it("правка ячейки: серии столбцами — строка категории, столбец серии", () => {
    expect(setChartDataCell(c, "columns", 1, 2, "9").series[1].values[0]).toBe(9);
  });

  it("ввод в первую пустую строку или столбец добавляет серию или категорию; пустой ввод ничего не меняет", () => {
    const row = setChartDataCell(c, "rows", 3, 1, "7");
    expect(row.series).toHaveLength(3);
    expect(row.series[2].values).toEqual([7, null, null, null]);
    const col = setChartDataCell(c, "rows", 1, 5, "8");
    expect(col.categories).toHaveLength(5);
    expect(col.series[0].values[4]).toBe(8);
    const colSeries = setChartDataCell(c, "columns", 2, 3, "4");
    expect(colSeries.series).toHaveLength(3);
    expect(colSeries.series[2].values[1]).toBe(4);
    expect(setChartDataCell(c, "rows", 3, 1, "")).toBe(c);
  });

  it("переключатель «строки/столбцы» меняет местами серии и категории и хранится в документе, таблица остаётся прежней", () => {
    const t = setChartDataOrientation(c, "columns");
    expect(t.dataOrientation).toBe("columns");
    expect(t.categories).toEqual(["Область 1", "Область 2"]);
    expect(t.series.map((s) => s.name)).toEqual(["Апрель", "Май", "Июнь", "Июль"]);
    expect(t.series[3].values).toEqual([96, 58]);
    expect(chartDataTable(t, "columns")).toEqual(chartDataTable(c, "rows"));
    expect(setChartDataOrientation(t, "columns")).toBe(t);
    const back = setChartDataOrientation(t, "rows");
    expect("dataOrientation" in back).toBe(false);
    expect(back).toEqual({ ...c, series: c.series.map((s) => ({ name: s.name, values: s.values })) });
  });
});

describe("базовые линии", () => {
  const c = chartSample("column");
  it("уровень по всем значениям, как у Keynote (среднее образца — 52,25)", () => {
    const at = (kind: "average" | "median" | "minimum" | "maximum") => referenceValue(c, { kind, name: "", showName: true, showValue: false, value: 0 });
    expect([at("average"), at("median"), at("minimum"), at("maximum")]).toEqual([52.25, 54, 17, 96]);
    expect(referenceValue(c, { kind: "custom", name: "", showName: true, showValue: false, value: 7 })).toBe(7);
    expect(referenceValue({ ...c, series: [] }, { kind: "median", name: "", showName: true, showValue: false, value: 0 })).toBeNull();
  });
  it("пустой список убирает поле и возвращает оси к умолчанию", () => {
    const one = withReferenceLines(c, [{ kind: "maximum", name: "Максимум", showName: true, showValue: false, value: 0 }]);
    expect(one.axes?.value.referenceLines).toHaveLength(1);
    expect(withReferenceLines(one, []).axes).toBeUndefined();
  });
});

describe("место базовой линии на оси", () => {
  const c = chartSample("column");
  const line = { kind: "average" as const, name: "Среднее", showName: true, showValue: false, value: 0 };
  it("доля оси значений, как у отрисовки: авто 0…100 — среднее 52,25 на 0,5225", () => {
    expect(referenceLineFraction(c, line)).toBeCloseTo(0.5225);
  });
  it("логарифмическая шкала — по степеням, вне шкалы — нет", () => {
    const log = withChartAxes(c, { value: { scale: "logarithmic" } });
    expect(referenceLineFraction(log, line)).toBeCloseTo(Math.log10(52.25) - 1);
    expect(referenceLineFraction(c, { ...line, kind: "custom", value: 500 })).toBeNull();
  });
});
