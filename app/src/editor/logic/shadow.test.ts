import { describe, expect, it } from "vitest";
import { keynoteShadow, shadowAngle, shadowDistance, shadowKindOf, shadowOpacity, withPolar, withShadowColor, withShadowOpacity } from "./shadow";

describe("тень как у Keynote", () => {
  it("каждый вид начинается с чисел Keynote", () => {
    expect(keynoteShadow("drop")).toEqual({ color: "#00000080", offsetX: 0, offsetY: 2, blur: 5 });
    expect(keynoteShadow("contact")).toEqual({ color: "#000000bf", offsetX: 0, offsetY: 0, blur: 28, kind: { type: "contact", perspective: 10 } });
    expect(keynoteShadow("curved")).toEqual({ color: "#000000ff", offsetX: 0, offsetY: 1, blur: 0, kind: { type: "curved", curve: -0.12 } });
    expect(shadowKindOf(undefined)).toBe("none");
    expect(shadowKindOf(keynoteShadow("curved"))).toBe("curved");
  });

  it("угол и сдвиг — как у Keynote: 270° вниз, 0° вправо", () => {
    const s = keynoteShadow("drop");
    expect([shadowAngle(s), shadowDistance(s)]).toEqual([270, 2]);
    expect(withPolar(s, 0, 8)).toMatchObject({ offsetX: 8, offsetY: 0 });
    expect(withPolar(s, 90, 3)).toMatchObject({ offsetX: 0, offsetY: -3 });
    const diag = withPolar(s, 315, 10);
    expect(shadowAngle(diag)).toBe(315);
    expect(shadowDistance(diag)).toBe(10);
    expect(shadowAngle({ ...s, offsetY: 0 })).toBe(270);
  });

  it("непрозрачность — прозрачность цвета; новый цвет её не сбрасывает", () => {
    const s = keynoteShadow("drop");
    expect(shadowOpacity(s)).toBe(50);
    expect(withShadowOpacity(s, 25).color).toBe("#00000040");
    expect(withShadowColor(withShadowOpacity(s, 25), "#ff0000").color).toBe("#ff000040");
    expect(shadowOpacity({ ...s, color: "#123456" })).toBe(100);
  });
});
