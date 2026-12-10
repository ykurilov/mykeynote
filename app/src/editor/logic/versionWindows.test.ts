import { describe, expect, it } from "vitest";
import { versionWindows } from "./versionWindows";

describe("окна документов в окне версий", () => {
  it("как у Keynote: два окна на 82 % ширины экрана с промежутком 1,6 %", () => {
    const w = versionWindows({ width: 1600, height: 900 }, { width: 1440, height: 720 });
    expect(Math.round(w.width)).toBe(642);
    expect(Math.round(w.height)).toBe(321);
    expect(Math.round(w.gap)).toBe(26);
    expect(w.scale).toBeCloseTo(642 / 1440, 2);
  });

  it("высокое окно уменьшается по высоте экрана", () => {
    const w = versionWindows({ width: 1600, height: 900 }, { width: 900, height: 1000 });
    expect(Math.round(w.height)).toBe(558);
    expect(Math.round(w.width)).toBe(502);
  });
});
