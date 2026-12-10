import { describe, expect, it } from "vitest";

import type { ChartObject } from "../../bindings/ChartObject";
import { chartSample } from "./chart";
import { seriesAt, seriesHits } from "./chartSeriesHits";

const chart = (kind: ChartObject["kind"], patch: Partial<ChartObject> = {}): ChartObject => ({
  ...chartSample(kind),
  categories: ["А", "Б"],
  series: [
    { name: "Один", values: [100, 50] },
    { name: "Два", values: [25, null] },
  ],
  ...patch,
});

describe("места серий на диаграмме", () => {
  it("столбцы: у каждой серии своё место в наборе категории, высота — по значению", () => {
    const bars = seriesHits(chart("column")).filter((h) => h.shape === "bar");
    // Три столбца: пустая ячейка столбца не даёт.
    expect(bars.map((b) => b.series)).toEqual([0, 0, 1]);
    const [first, , second] = bars;
    // Шкала 0–100: столбец 100 — во всю высоту, 25 — в четверть.
    expect(first.y).toBeCloseTo(0);
    expect(first.h).toBeCloseTo(1);
    expect(second.h).toBeCloseTo(0.25);
    // Второй столбец набора правее первого, оба в левой половине (первая категория).
    expect(second.x).toBeGreaterThan(first.x + first.w);
    expect(second.x + second.w).toBeLessThan(0.5);
  });

  it("щелчок по столбцу и по точке линии выбирает серию, мимо — ничего", () => {
    const c = chart("column");
    expect(seriesAt(c, 0.12, 0.5, 800, 500)).toBe(0);
    expect(seriesAt(c, 0.12, 0.02, 800, 500)).toBe(0);
    const line = chart("line");
    // Точка серии «Два» (25) первой категории — у левого края, на ¾ высоты сверху: линия от края до края.
    expect(seriesAt(line, 0, 0.75, 800, 500)).toBe(1);
    expect(seriesAt(line, 0.25, 0.75, 800, 500)).toBeNull();
  });

  it("линейная и площадная — от края до края рамки, как у Keynote (замер s42)", () => {
    for (const kind of ["line", "area"] as const) {
      const points = seriesHits(chart(kind, { categories: ["Апрель", "Июль"] })).filter((h) => h.series === 0);
      expect(points[0].x).toBeCloseTo(0);
      expect(points[1].x).toBeCloseTo(1);
    }
  });

  it("щелчок попадает в верхний слой: у областей первая серия, у линий последняя", () => {
    const same = (kind: ChartObject["kind"]) => chart(kind, { series: [{ name: "Один", values: [50, 50] }, { name: "Два", values: [50, 50] }] });
    const at = (c: ChartObject) => {
      const p = seriesHits(c).find((h) => h.series === 0 && h.shape === "point")!;
      return seriesAt(c, p.x, p.y, 800, 500);
    };
    expect(at(same("area"))).toBe(0);
    expect(at(same("line"))).toBe(1);
    // Линия смешанной лежит поверх области.
    expect(at(chart("mixed", { series: [{ name: "Обл", values: [50, 50], kind: "area" }, { name: "Лин", values: [50, 50], kind: "line" }] }))).toBe(1);
  });

  it("полосы: значение вдоль ширины", () => {
    const [first] = seriesHits(chart("bar"));
    if (first.shape !== "bar") throw new Error("не столбец");
    expect(first.x).toBeCloseTo(0);
    expect(first.w).toBeCloseTo(1);
    expect(first.y + first.h).toBeLessThan(0.5);
  });

  it("с накоплением столбцы серий стоят друг на друге", () => {
    const bars = seriesHits(chart("stackedColumn", { series: [{ name: "Один", values: [40, 10] }, { name: "Два", values: [20, 10] }] })).filter((h) => h.shape === "bar");
    const [a, , b] = bars;
    expect(b.x).toBeCloseTo(a.x);
    expect(b.y + b.h).toBeCloseTo(a.y);
  });

  it("смешанная: первая серия — точки линии поверх, остальные — столбцы", () => {
    const hits = seriesHits(chart("mixed"));
    expect(hits.filter((h) => h.shape === "point").map((h) => h.series)).toEqual([0, 0]);
    expect(hits.filter((h) => h.shape === "bar").map((h) => h.series)).toEqual([1]);
    // Точки лежат первыми: по ним щелчок попадает раньше, чем по столбцам.
    expect(hits[0].shape).toBe("point");
  });

  it("двухосная: серия Y2 — по своей шкале", () => {
    const c = chart("twoAxis", { series: [{ name: "Один", values: [100, 50] }, { name: "Два", values: [10, 20] }] });
    const bars = seriesHits(c).filter((h) => h.shape === "bar");
    // Y2 по своей шкале 0–20: 20 — во всю высоту.
    expect(Math.max(...bars.map((b) => (b.shape === "bar" ? b.h : 0)))).toBeCloseTo(1);
  });

  it("двухосная: шкала Y2 от нуля в столько же делений, что у левой оси", () => {
    const c = chart("twoAxis", { series: [{ name: "Один", values: [100, 50] }, { name: "Два", values: [10, 30] }] });
    const bars = seriesHits(c).filter((h) => h.shape === "bar");
    // Левая ось 0–100 в 4 деления, правая 0–40: 30 — три четверти высоты.
    expect(Math.max(...bars.map((b) => (b.shape === "bar" ? b.h : 0)))).toBeCloseTo(0.75);
  });

  it("рассеивания и пузырьковая: точки по X и Y", () => {
    const c = chart("scatter", { series: [{ name: "Один", values: [50, 100], x: [5, 10] }] });
    const pts = seriesHits(c);
    expect(pts.map((p) => [p.x, p.y])).toEqual([
      [0.5, 0.5],
      [1, 0],
    ]);
    const bubble = chart("bubble", { series: [{ name: "Один", values: [50], x: [5], sizes: [4] }] });
    const [b] = seriesHits(bubble);
    if (b.shape !== "point") throw new Error("не точка");
    expect(b.r).toBeGreaterThan(0.05);
  });

  it("у круговой мест серий нет", () => {
    expect(seriesHits(chartSample("pie"))).toEqual([]);
  });
});
