import { describe, expect, it } from "vitest";
import { docColorCss, docColorFromCss } from "./docColor";

describe("цвета документа в P3, как у Keynote", () => {
  it("hex документа — те же числа в пространстве Display P3", () => {
    expect(docColorCss("#479ff8")).toBe("color(display-p3 0.2784 0.6235 0.9725)");
    expect(docColorCss("#00000080")).toBe("color(display-p3 0 0 0 / 0.502)");
  });
  it("не цвет документа — без изменений", () => {
    expect(docColorCss("transparent")).toBe("transparent");
    expect(docColorCss("none")).toBe("none");
  });
  it("обратно из CSS — те же числа, без пересчёта", () => {
    expect(docColorFromCss("color(display-p3 0.2784 0.6235 0.9725)")).toBe("#479ff8");
    expect(docColorFromCss(docColorCss("#12abef"))).toBe("#12abef");
    expect(docColorFromCss("color(display-p3 0 0 0 / 0.502)")).toBe("#00000080");
    expect(docColorFromCss("red")).toBeUndefined();
  });
});
