import { describe, expect, test } from "vitest";

import { pinchZoom, wheelPinchScale } from "./pinchZoom";

describe("pinchZoom: масштаб холста от щипка", () => {
  test("плавно, без ступеней списка: щипок в 1,1 раза от 100% — 110%", () => {
    expect(pinchZoom(1, 1.1)).toBeCloseTo(1.1, 6);
    expect(pinchZoom(0.5, 0.8)).toBeCloseTo(0.4, 6);
  });
  test("в пределах Keynote: 10%–400%", () => {
    expect(pinchZoom(3, 2)).toBe(4);
    expect(pinchZoom(0.2, 0.1)).toBe(0.1);
  });
  test("сломанное событие (scale 0 или не число) не трогает масштаб", () => {
    expect(pinchZoom(0.75, 0)).toBe(0.75);
    expect(pinchZoom(0.75, Number.NaN)).toBe(0.75);
  });
});

describe("wheelPinchScale: щипок, пришедший колёсиком с ⌃", () => {
  test("пальцы врозь (deltaY < 0) — крупнее, вместе — мельче, обратно — туда же", () => {
    expect(wheelPinchScale(-10)).toBeGreaterThan(1);
    expect(wheelPinchScale(10)).toBeLessThan(1);
    expect(wheelPinchScale(-10) * wheelPinchScale(10)).toBeCloseTo(1, 9);
  });
});
