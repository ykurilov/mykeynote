import { describe, expect, it } from "vitest";

import { addStop, colorAt, gradientCssStops, moveMidpoint, moveStop, removeStop, reverseStops } from "./gradientStops";

const stops = [
  { offset: 0, color: "#000000" },
  { offset: 1, color: "#ffffff" },
];

describe("точки сложного градиента", () => {
  it("новая точка берёт цвет градиента в своём месте и встаёт по порядку", () => {
    const next = addStop(stops, 0.5);
    expect(next.map((s) => s.offset)).toEqual([0, 0.5, 1]);
    expect(next[1].color).toBe("#808080");
    expect(colorAt(stops, 0.25)).toBe("#404040");
  });

  it("прозрачность тоже смешивается", () => {
    expect(colorAt([{ offset: 0, color: "#ff000000" }, { offset: 1, color: "#ff0000ff" }], 0.5)).toBe("#ff000080");
  });

  it("меньше двух точек не бывает", () => {
    expect(removeStop(stops, 0)).toEqual(stops);
    expect(removeStop(addStop(stops, 0.5), 1)).toEqual(stops);
  });

  it("перемещённая точка остаётся в 0..1 и список снова по порядку", () => {
    const three = addStop(stops, 0.5);
    expect(moveStop(three, 1, 1.5).map((s) => s.offset)).toEqual([0, 1, 1]);
    expect(moveStop(three, 2, 0.2).map((s) => s.offset)).toEqual([0, 0.2, 0.5]);
  });

  it("маркер середины: половина цвета в месте маркера", () => {
    const shifted = [{ offset: 0, color: "#000000", midpoint: 0.25 }, { offset: 1, color: "#ffffff" }];
    expect(colorAt(shifted, 0.25)).toBe("#808080");
    expect(colorAt(shifted, 0)).toBe("#000000");
    expect(colorAt(shifted, 1)).toBe("#ffffff");
  });

  it("маркер двигается только внутри своего отрезка", () => {
    const shifted = [{ offset: 0, color: "#000000", midpoint: 0.5 }, { offset: 1, color: "#ffffff" }];
    expect(moveMidpoint(shifted, 0, 0.3)[0].midpoint).toBe(0.3);
    expect(moveMidpoint(shifted, 0, 1.5)[0].midpoint).toBe(0.99);
    expect(moveMidpoint(shifted, 0, -1)[0].midpoint).toBe(0.01);
  });

  it("новая точка на отрезке со смещённой серединой сбрасывает её", () => {
    const shifted = [{ offset: 0, color: "#000000", midpoint: 0.25 }, { offset: 1, color: "#ffffff" }];
    const next = addStop(shifted, 0.25);
    expect(next.map((s) => s.offset)).toEqual([0, 0.25, 1]);
    expect(next[1].color).toBe("#808080");
    expect(next[0].midpoint).toBe(0.5);
  });

  it("обращение зеркалит и маркеры середины", () => {
    const three = [{ offset: 0, color: "#000000", midpoint: 0.3 }, { offset: 0.4, color: "#808080" }, { offset: 1, color: "#ffffff" }];
    expect(reverseStops(three)).toEqual([
      { offset: 0, color: "#ffffff" },
      { offset: 0.6, color: "#808080", midpoint: 0.7 },
      { offset: 1, color: "#000000" },
    ]);
  });

  it("в CSS середина идёт подсказкой цвета между точками", () => {
    const shifted = [{ offset: 0.2, color: "#000000", midpoint: 0.25 }, { offset: 0.6, color: "#ffffff" }];
    const css = gradientCssStops(shifted);
    expect(css.split(", ")).toHaveLength(3);
    expect(css.split(", ")[1]).toBe("30%");
    expect(gradientCssStops([{ offset: 0, color: "#000000", midpoint: 0.5 }, { offset: 1, color: "#ffffff" }]).split(", ")).toHaveLength(2);
  });
});
