// Где на диаграмме лежит каждая серия — для щелчка, который выбирает серию, как у Keynote.
// Места — доли рамки (область построения — вся рамка, Y сверху вниз), разметка та же, что у отрисовки:
// столбцы по наборам категорий, точки линий и областей по серединам категорий (у линейной и площадной —
// от края до края рамки), точки рассеивания по X и Y.
import type { ChartObject } from "../../bindings/ChartObject";
import { autoValueRange, chartLook, isRoundChart, isStackedChart, secondaryTicks, seriesAxisOf, seriesKindOf, valueFraction, valueTicks } from "./chart";

/** Место серии: столбец (прямоугольник) или точка (у пузыря — со своим радиусом в долях меньшей стороны). */
export type SeriesHit =
  | { series: number; shape: "bar"; x: number; y: number; w: number; h: number }
  | { series: number; shape: "point"; x: number; y: number; r?: number };

/** Сколько вокруг точки ловит щелчок, в единицах слайда. */
const POINT_REACH = 10;

const clamp = (f: number) => Math.min(1, Math.max(0, f));
const BAR_KINDS = new Set<ChartObject["kind"]>(["column", "bar", "stackedColumn", "stackedBar"]);

/** Как `ChartObject::series_kind` ядра: вид, которым рисуется серия. */
function drawnAs(c: ChartObject, s: number): "bar" | "line" | "area" {
  if (c.kind === "mixed" || c.kind === "twoAxis") {
    const k = seriesKindOf(c, s);
    return k === "column" ? "bar" : k;
  }
  if (BAR_KINDS.has(c.kind)) return "bar";
  return c.kind === "area" || c.kind === "stackedArea" ? "area" : "line";
}

/**
 * Места всех серий сверху вниз по слоям: щелчок берёт первое попадание. Точки линий и областей лежат
 * поверх столбцов, линии — поверх областей.
 */
export function seriesHits(c: ChartObject): SeriesHit[] {
  if (isRoundChart(c.kind)) return [];
  const twoAxis = c.kind === "twoAxis";
  const secondary = (s: number) => twoAxis && seriesAxisOf(c, s) === "secondary";
  const top2 = Math.max(0, ...c.series.filter((_, s) => secondary(s)).flatMap((x) => x.values.filter((v): v is number => v !== null)));
  const [step2, ticks2] = secondaryTicks(top2, twoAxis ? autoValueRange(c).steps : 4);
  const frac = (s: number, v: number) => (secondary(s) ? v / (step2 * ticks2) : valueFraction(c, v));
  if (c.kind === "scatter" || c.kind === "bubble") return xyHits(c, frac);

  const horizontal = c.kind === "bar" || c.kind === "stackedBar";
  const stacked = isStackedChart(c.kind);
  const n = Math.max(1, c.categories.length, ...c.series.map((s) => s.values.length));
  const group = 1 / n;
  // Линейная и площадная — от края до края рамки, как в отрисовке.
  const edge = (c.kind === "line" || c.kind === "area" || c.kind === "stackedArea") && n > 1;
  const alongAt = (i: number) => (edge ? i / (n - 1) : group * (i + 0.5));
  const up = new Array<number>(n).fill(0);
  const down = new Array<number>(n).fill(0);
  const stack = (i: number, v: number): [number, number] => {
    if (!stacked) return [Math.min(0, v), Math.max(0, v)];
    const base = v >= 0 ? up : down;
    const from = base[i];
    base[i] += v;
    return [from, base[i]];
  };
  const bars: SeriesHit[] = [];
  const barSeries = c.series.map((_, s) => s).filter((s) => drawnAs(c, s) === "bar");
  if (barSeries.length) {
    const look = chartLook(c);
    const count = stacked ? 1 : barSeries.length;
    const barGap = Math.max(0, look.barGap);
    const setGap = Math.max(0, look.setGap);
    const bar = group / (count + (count - 1) * barGap + setGap);
    barSeries.forEach((s, slot) => {
      c.series[s].values.slice(0, n).forEach((v, i) => {
        if (v === null) return;
        const at = group * i + (setGap * bar) / 2 + (bar + barGap * bar) * (stacked ? 0 : slot);
        const [from, to] = stack(i, v);
        const a = clamp(frac(s, Math.min(from, to)));
        const b = clamp(frac(s, Math.max(from, to)));
        bars.push(horizontal ? { series: s, shape: "bar", x: a, y: at, w: b - a, h: bar } : { series: s, shape: "bar", x: at, y: 1 - b, w: bar, h: b - a });
      });
    });
  }
  // Порядок отрисовки (снизу вверх): области — без накопления первая серия последней, сверху; потом линии.
  // Щелчок ищет сверху вниз — порядок обратный.
  const isArea = (s: number) => drawnAs(c, s) === "area";
  const lined = c.series.map((_, s) => s).filter((s) => drawnAs(c, s) !== "bar");
  const rank = (s: number) => (isArea(s) ? (stacked ? s : -s) : c.series.length + s);
  lined.sort((a, b) => rank(b) - rank(a));
  const points: SeriesHit[] = [];
  for (const s of lined) {
    c.series[s].values.slice(0, n).forEach((v, i) => {
      if (v === null) return;
      const to = stacked ? stack(i, v)[1] : v;
      const along = alongAt(i);
      const f = clamp(frac(s, to));
      points.push(horizontal ? { series: s, shape: "point", x: f, y: along } : { series: s, shape: "point", x: along, y: 1 - f });
    });
  }
  return [...points, ...bars];
}

/** Рассеивания и пузырьковая: X — числовая ось с нуля, у пузырьковой с запасом ⁸⁄₇, как в отрисовке. */
function xyHits(c: ChartObject, frac: (s: number, v: number) => number): SeriesHit[] {
  const bubbles = c.kind === "bubble";
  const xAt = (x: (number | null)[] | undefined, i: number) => (x && x.length ? (x[i] ?? null) : i + 1);
  const sizeAt = (sizes: (number | null)[] | undefined, i: number) => (sizes && sizes.length ? (sizes[i] ?? null) : 1);
  const xs = c.series.flatMap((s) => s.values.map((v, i) => (v === null ? null : xAt(s.x, i)))).filter((x): x is number => x !== null);
  const negative = chartLook(c).negativeBubbles;
  const magnitude = (size: number) => (negative ? Math.abs(size) : size);
  const maxSize = Math.max(0, ...c.series.flatMap((s) => s.values.map((v, i) => (v === null ? 0 : magnitude(sizeAt(s.sizes, i) ?? 0)))));
  const byDiameter = chartLook(c).bubbleSize === "diameter";
  const [step, ticks] = valueTicks(Math.max(0, ...xs) * (bubbles ? 8 / 7 : 1));
  const hits: SeriesHit[] = [];
  c.series.forEach((s, k) =>
    s.values.forEach((v, i) => {
      const x = xAt(s.x, i);
      const size = sizeAt(s.sizes, i);
      if (v === null || x === null || size === null || (bubbles && (magnitude(size) <= 0 || maxSize <= 0))) return;
      const hit: SeriesHit = { series: k, shape: "point", x: clamp(x / (step * ticks)), y: 1 - clamp(frac(k, v)) };
      const share = magnitude(size) / maxSize;
      hits.push(bubbles ? { ...hit, r: (byDiameter ? share : Math.sqrt(share)) / 8 } : hit);
    }),
  );
  return hits;
}

/** Серия под точкой (`fx`, `fy` — доли рамки `w`×`h` в единицах слайда) или null. */
export function seriesAt(c: ChartObject, fx: number, fy: number, w: number, h: number): number | null {
  for (const hit of seriesHits(c)) {
    if (hit.shape === "bar") {
      if (fx >= hit.x && fx <= hit.x + hit.w && fy >= hit.y && fy <= hit.y + hit.h) return hit.series;
    } else {
      const reach = Math.max(POINT_REACH, (hit.r ?? 0) * Math.min(w, h));
      if (Math.hypot((fx - hit.x) * w, (fy - hit.y) * h) <= reach) return hit.series;
    }
  }
  return null;
}
