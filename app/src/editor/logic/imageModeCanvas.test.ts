import { describe, expect, it } from "vitest";

import type { Frame } from "../../bindings/Frame";
import { maskImageRect } from "./imageEdit";
import { maskResized, movedImageRect, pointInObject, resizedImageRect, unflipPoint } from "./imageModeCanvas";

const frame: Frame = { x: 100, y: 100, width: 200, height: 100, rotation: 0 };
// Картинка 400×200 в маске 200×100: видна её левая верхняя четверть.
const crop = { left: 0, top: 0, right: 0.5, bottom: 0.5 };

describe("точка в объекте", () => {
  it("от левого верхнего угла рамки", () => {
    expect(pointInObject(frame, { x: 150, y: 120 })).toEqual({ x: 50, y: 20 });
  });

  it("поворот рамки отменяется", () => {
    const turned = { ...frame, rotation: 180 };
    const p = pointInObject(turned, { x: 250, y: 180 });
    expect(p.x).toBeCloseTo(50);
    expect(p.y).toBeCloseTo(20);
  });
});

describe("картинку двигают внутри маски", () => {
  it("сдвиг указателя — сдвиг картинки", () => {
    const r = movedImageRect(frame, crop, { x: 200, y: 150 }, { x: 150, y: 130 });
    expect(r).toEqual({ x: 50, y: 80, width: 400, height: 200 });
  });

  it("у повёрнутой рамки сдвиг считается вдоль её сторон", () => {
    const turned = { ...frame, rotation: 180 };
    const r = movedImageRect(turned, crop, { x: 200, y: 150 }, { x: 250, y: 170 });
    expect(r.x).toBeCloseTo(50);
    expect(r.y).toBeCloseTo(80);
  });
});

describe("угол картинки тянут", () => {
  it("противоположный угол на месте, пропорции сохраняются", () => {
    // Тянем правый нижний угол (500, 300) к (700, 320): берётся большее увеличение.
    const r = resizedImageRect(frame, crop, "se", { x: 700, y: 320 });
    expect(r).toEqual({ x: 100, y: 100, width: 600, height: 300 });
  });

  it("левый верхний угол: на месте остаётся правый нижний", () => {
    const r = resizedImageRect(frame, undefined, "nw", { x: 0, y: 0 });
    // Картинка = рамка 200×100; угол (300, 200) на месте, увеличение в 2 раза по x.
    expect(r).toEqual({ x: -100, y: 0, width: 400, height: 200 });
  });

  it("меньше маски картинку не сжать", () => {
    const r = resizedImageRect(frame, crop, "se", { x: 110, y: 110 });
    expect(r.width).toBeCloseTo(200);
    expect(r.height).toBeCloseTo(100);
  });
});

describe("рамку маски тянут", () => {
  it("картинка остаётся на месте, меняется видимая часть", () => {
    const { frame: f, crop: c } = maskResized(frame, crop, "e", { x: 400, y: 150 });
    expect(f).toEqual({ x: 100, y: 100, width: 300, height: 100, rotation: 0 });
    expect(maskImageRect(f, c)).toEqual(maskImageRect(frame, crop));
  });

  it("маска не выходит за картинку", () => {
    const { frame: f } = maskResized(frame, crop, "e", { x: 900, y: 150 });
    expect(f.x + f.width).toBe(500);
    const { frame: g } = maskResized(frame, crop, "nw", { x: 0, y: 0 });
    expect([g.x, g.y]).toEqual([100, 100]);
  });
});

describe("отражённая картинка", () => {
  it("точка зеркалится в рамке", () => {
    expect(unflipPoint(frame, true, false, { x: 120, y: 110 })).toEqual({ x: 280, y: 110 });
    expect(unflipPoint(frame, false, true, { x: 120, y: 110 })).toEqual({ x: 120, y: 190 });
    expect(unflipPoint(frame, false, false, { x: 120, y: 110 })).toEqual({ x: 120, y: 110 });
  });
});
