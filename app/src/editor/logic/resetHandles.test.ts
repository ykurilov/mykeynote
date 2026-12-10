import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { SlideObject } from "../../bindings/SlideObject";
import { canResetHandles, withHandlesReset } from "./resetHandles";

const frame = { x: 100, y: 50, width: 200, height: 100, rotation: 0 };
const shape = (geometry: object, extra: object = {}): SlideObject =>
  ({ id: "s", frame, opacity: 1, locked: false, flipHorizontal: false, flipVertical: false, lockAspect: false, content: { type: "shape", geometry, fill: { type: "none" } }, ...extra }) as unknown as SlideObject;

// Замер Keynote 14 (k11, k12, 30.11): «Сбросить манипуляторы текста и объекта» есть у фигур, не у линий;
// фигура с ручками (скруглённый прямоугольник, облачко) остаётся того же вида, но становится
// простой «Фигурой» без зелёных ручек — как после «Разрешить изменения».
describe("Сбросить манипуляторы текста и объекта", () => {
  it("фигура с ручками становится контуром той же рамки", () => {
    const o = withHandlesReset(shape({ type: "roundedRectangle", cornerRadius: 20 }));
    expect(o.content.type === "shape" && o.content.geometry.type).toBe("path");
    for (const k of ["x", "y", "width", "height"] as const) expect(o.frame[k]).toBeCloseTo(frame[k], 3);
    const d = o.content.type === "shape" && o.content.geometry.type === "path" ? o.content.geometry.d : "";
    expect(d).toMatch(/C/);
    expect(d).toMatch(/[Zz]/);
    // Как у Keynote (k24): у такого контура в «Расстановке» остаётся «Радиус угла 0 пт».
    expect(o.content.type === "shape" && o.content.geometry).toMatchObject({ fromRoundedRectangle: true });
  });

  it("у звезды после сброса строки «Радиус угла» нет, как у Keynote (k27)", () => {
    const o = withHandlesReset(shape({ type: "star", points: 5, innerRatio: 0.38 }));
    expect(o.content.type === "shape" && o.content.geometry.type).toBe("path");
    expect(o.content.type === "shape" && o.content.geometry).not.toHaveProperty("fromRoundedRectangle");
  });

  it("контур остаётся как был", () => {
    const path = shape({ type: "path", d: "M0 0 L1 0 L1 1 Z" });
    expect(withHandlesReset(path)).toBe(path);
  });

  it("у фигур без замка; у линий и закреплённых — серый", () => {
    expect(canResetHandles([shape({ type: "star", points: 5, innerRatio: 0.5 })])).toBe(true);
    expect(canResetHandles([shape({ type: "path", d: "M0 0 L1 0 L1 1 Z" })])).toBe(true);
    expect(canResetHandles([shape({ type: "line", arrowStart: false, arrowEnd: false })])).toBe(false);
    expect(canResetHandles([shape({ type: "rectangle" }, { locked: true })])).toBe(false);
    expect(canResetHandles([])).toBe(false);
  });

  // Текст фигуры раскладывается по её рамке: рамка та же — текст не сдвигается.
  it("текст внутри фигуры остаётся на месте: рамка та же, текст тот же", () => {
    const text = { paragraphs: [{ runs: [{ text: "Текст" }] }] };
    const kinds = [
      { type: "rectangle" }, { type: "roundedRectangle", cornerRadius: 20 }, { type: "ellipse" }, { type: "triangle" },
      { type: "diamond" }, { type: "polygon", sides: 6 }, { type: "star", points: 5, innerRatio: 0.5 }, { type: "arrow" },
      { type: "rightTriangle" }, { type: "doubleArrow" }, { type: "quoteBubble" }, { type: "callout" },
    ];
    for (const g of kinds) {
      const before = shape(g);
      if (before.content.type === "shape") before.content = { ...before.content, text } as unknown as typeof before.content;
      const after = withHandlesReset(before);
      for (const k of ["x", "y", "width", "height"] as const) expect(after.frame[k], `${g.type} ${k}`).toBeCloseTo(frame[k], 3);
      expect(after.content.type === "shape" && after.content.text, g.type).toBe(text);
    }
  });
});

// Одно поведение с агентом (crates/render/tests/handles_reset.rs): те же фигуры, та же рамка,
// тот же контур, каждая часть замкнута (эллипс тоже).
type ResetCase = { name: string; geometry: object; width: number; height: number; bounds: [number, number, number, number]; subpaths: number };
const resetCases: ResetCase[] = JSON.parse(readFileSync(new URL("../../../../crates/render/tests/fixtures/handles_reset.json", import.meta.url), "utf8"));

/** Точки на контуре (доли рамки): концы отрезков и кривые через каждую четверть. */
function outlineSamples(d: string): [number, number][] {
  const out: [number, number][] = [];
  let cur: [number, number] = [0, 0];
  for (const [, c, args] of d.matchAll(/([MLQCZ])([^MLQCZ]*)/g)) {
    const n = args.trim().split(/[\s,]+/).filter(Boolean).map(Number);
    const p: [number, number][] = [];
    for (let i = 0; i + 1 < n.length; i += 2) p.push([n[i], n[i + 1]]);
    if (c === "M" || c === "L") { cur = p[0]; out.push(cur); }
    else if (c === "Q" || c === "C") {
      const pts = [cur, ...p];
      for (const t of [0.25, 0.5, 0.75, 1]) {
        let level = pts;
        while (level.length > 1) level = level.slice(1).map((q, i) => [level[i][0] + (q[0] - level[i][0]) * t, level[i][1] + (q[1] - level[i][1]) * t] as [number, number]);
        out.push(level[0]);
      }
      cur = p[p.length - 1];
    }
  }
  return out;
}

describe("сброс манипуляторов: то же, что у агента", () => {
  for (const c of resetCases) {
    it(c.name, () => {
      const f = { x: 300, y: 200, width: c.width, height: c.height, rotation: 0 };
      const o = withHandlesReset({ ...shape(c.geometry), frame: f });
      expect(o.frame).toEqual(f);
      const d = o.content.type === "shape" && o.content.geometry.type === "path" ? o.content.geometry.d : "";
      expect(d.match(/M/g)?.length).toBe(c.subpaths);
      expect(d.match(/Z/g)?.length).toBe(c.subpaths);
      const s = outlineSamples(d);
      const b = [Math.min(...s.map((p) => p[0])), Math.min(...s.map((p) => p[1])), Math.max(...s.map((p) => p[0])), Math.max(...s.map((p) => p[1]))];
      b.forEach((v, i) => expect(v).toBeCloseTo(c.bounds[i], 2));
    });
  }
});
