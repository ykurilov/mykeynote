// Ручки выделения и значок «текст не влез» — размеры как у Keynote (замер Q40, экран 2×).
import { afterEach, describe, expect, it, vi } from "vitest";

import { clippedTextObjects, handleBox, overflowMark } from "./selectionMarks";

afterEach(() => vi.unstubAllGlobals());

describe("ручка выделения", () => {
  it("на экране 2×: снаружи 6 точек, кайма в один пиксель ложится ровно на пиксель", () => {
    vi.stubGlobal("devicePixelRatio", 2);
    const r = handleBox({ x: 10, y: 20 });
    expect(r.width).toBe(5.5);
    // Кайма 0,5 точки по центру края: внешний край 7..13 — целые точки.
    expect(r.x - 0.25).toBe(7);
    expect(r.x + r.width + 0.25).toBe(13);
    expect(r.y - 0.25).toBe(17);
  });

  it("на экране 1×: кайма в одну точку, снаружи те же 6", () => {
    vi.stubGlobal("devicePixelRatio", 1);
    const r = handleBox({ x: 10, y: 20 });
    expect(r.width).toBe(5);
    expect(r.x - 0.5).toBe(7);
  });
});

describe("значок «текст не влез»", () => {
  it("квадрат 11 точек с центром на середине нижнего края рамки, плюс 7 точек", () => {
    vi.stubGlobal("devicePixelRatio", 2);
    const m = overflowMark({ x: 100, y: 50, width: 200, height: 80, rotation: 0 }, 1);
    expect(m.center).toEqual({ x: 200, y: 130 });
    expect(m.box.width + 1).toBe(11);
    expect(m.box.x + m.box.width / 2).toBe(200);
    expect(m.plus).toBe(7);
  });

  it("с поворотом рамки середина нижнего края поворачивается вместе с ней", () => {
    const m = overflowMark({ x: 0, y: 0, width: 100, height: 40, rotation: 90 }, 2);
    // Центр (50, 20); низ — 20 точек вниз от центра, после поворота на 90° — влево.
    expect(m.center.x).toBeCloseTo(60);
    expect(m.center.y).toBeCloseTo(40);
    expect(m.rotation).toBe(90);
  });
});

describe("какие объекты с невлезшим текстом", () => {
  it("берёт пометку ядра из SVG слайда", () => {
    const svg = `<svg><g data-object-id="a" data-text-clipped=""><text/></g><g data-object-id="b"></g><g data-object-id="c&amp;d" data-text-clipped=""></g></svg>`;
    expect([...clippedTextObjects(svg)]).toEqual(["a", "c&d"]);
    expect(clippedTextObjects(undefined).size).toBe(0);
  });
});
