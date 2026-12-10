import { describe, expect, it } from "vitest";

import type { Fill } from "../../bindings/Fill";
import { DYNAMIC_LIMITS, isSamePreset, withDynamicAngle, withDynamicColor, withDynamicScale, withDynamicSpeed, type DynamicFill } from "./dynamicBackground";

const rainbow: DynamicFill = {
  type: "dynamic",
  style: "blur",
  stops: [
    { offset: 0, color: "#6ff0fc" },
    { offset: 1, color: "#b42ef6" },
  ],
  angle: 33.7,
  scale: 1.42,
  speed: 41.57,
};

describe("динамический фон в инспекторе", () => {
  it("угол по кругу 0..360 с одним знаком после запятой, как поле Keynote", () => {
    expect(withDynamicAngle(rainbow, 370).angle).toBe(10);
    expect(withDynamicAngle(rainbow, -30).angle).toBe(330);
    expect(withDynamicAngle(rainbow, 12.345).angle).toBe(12.3);
  });

  it("масштаб и скорость не выходят за ползунки и округляются до сотых", () => {
    expect(withDynamicScale(rainbow, 99).scale).toBe(DYNAMIC_LIMITS.scale.max);
    expect(withDynamicScale(rainbow, 0).scale).toBe(DYNAMIC_LIMITS.scale.min);
    expect(withDynamicScale(rainbow, 2.345).scale).toBe(2.35);
    expect(withDynamicSpeed(rainbow, 150).speed).toBe(100);
    expect(withDynamicSpeed(rainbow, -1).speed).toBe(0);
    expect(withDynamicSpeed(rainbow, 41.567).speed).toBe(41.57);
  });

  it("цвет точки меняется только у неё, место точек прежнее", () => {
    const next = withDynamicColor(rainbow, 1, "#000000");
    expect(next.stops).toEqual([
      { offset: 0, color: "#6ff0fc" },
      { offset: 1, color: "#000000" },
    ]);
    expect(rainbow.stops[1].color).toBe("#b42ef6");
  });

  it("выбранный образец узнаётся по виду и цветам, а не по углу и скорости", () => {
    const tuned: Fill = withDynamicSpeed(withDynamicAngle(rainbow, 90), 10);
    expect(isSamePreset(tuned, rainbow)).toBe(true);
    expect(isSamePreset(withDynamicColor(rainbow, 0, "#000000"), rainbow)).toBe(false);
    expect(isSamePreset({ ...rainbow, style: "mountains" }, rainbow)).toBe(false);
    expect(isSamePreset({ type: "solid", color: "#ffffff" }, rainbow)).toBe(false);
    expect(isSamePreset(undefined, rainbow)).toBe(false);
  });
});
