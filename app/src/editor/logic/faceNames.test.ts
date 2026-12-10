import { describe, expect, it } from "vitest";

import { faceLabel } from "./faceNames";

describe("faceLabel", () => {
  it("стандартные начертания — по-русски, как у Keynote", () => {
    expect(faceLabel("Regular")).toBe("Обычный");
    expect(faceLabel("Bold")).toBe("Жирный");
    expect(faceLabel("Italic")).toBe("Курсивный");
    expect(faceLabel("Bold Italic")).toBe("Жирный курсивный");
    expect(faceLabel("UltraLight")).toBe("Сверхсветлый");
  });
  it("незнакомое имя остаётся как есть", () => {
    expect(faceLabel("Condensed Bold Extra")).toBe("Condensed Bold Extra");
  });
});
