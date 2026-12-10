import { describe, expect, test } from "vitest";
import { nextInspectorTab, scrollToCentre, zoomToRect } from "./viewMenu";

describe("меню «Вид»", () => {
  test("вкладки инспектора идут по кругу; скрытый открывается на первой или последней", () => {
    expect(nextInspectorTab("format", 1)).toBe("animate");
    expect(nextInspectorTab("document", 1)).toBe("format");
    expect(nextInspectorTab("format", -1)).toBe("document");
    expect(nextInspectorTab(null, 1)).toBe("format");
    expect(nextInspectorTab(null, -1)).toBe("document");
  });

  test("масштаб до выбранного: объект целиком в окне, в пределах 10–400%", () => {
    expect(zoomToRect({ x: 0, y: 0, width: 400, height: 100 }, { width: 800, height: 600 })).toBe(2);
    expect(zoomToRect({ x: 0, y: 0, width: 10, height: 10 }, { width: 800, height: 600 })).toBe(4);
    expect(zoomToRect({ x: 0, y: 0, width: 100000, height: 10 }, { width: 800, height: 600 })).toBe(0.1);
  });

  test("прокрутка ставит середину выбранного посреди окна, не дальше краёв слайда", () => {
    expect(scrollToCentre({ x: 900, y: 500, width: 100, height: 100 }, 2, { width: 800, height: 600 }, { width: 1920, height: 1080 })).toEqual({ left: 1500, top: 800 });
    expect(scrollToCentre({ x: 0, y: 0, width: 10, height: 10 }, 2, { width: 800, height: 600 }, { width: 1920, height: 1080 })).toEqual({ left: 0, top: 0 });
  });
});
