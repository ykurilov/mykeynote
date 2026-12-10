import { describe, expect, it } from "vitest";

import { NAVIGATOR_WIDTH, clampNavigatorWidth, dragNavigator, navigatorThumb, navigatorView, navigatorWidthOf } from "./navigatorWidth";

describe("ширина ленты слайдов", () => {
  it("держится в пределах Keynote и округляется", () => {
    expect(clampNavigatorWidth(10)).toBe(NAVIGATOR_WIDTH.min);
    expect(clampNavigatorWidth(5000)).toBe(NAVIGATOR_WIDTH.max);
    expect(clampNavigatorWidth(200.6)).toBe(201);
  });

  it("берётся из документа, без записи — исходная наименьшая", () => {
    expect(navigatorWidthOf(undefined)).toBe(140);
    expect(navigatorWidthOf({ navigatorHidden: false })).toBe(140);
    expect(navigatorWidthOf({ navigatorWidth: 250, navigatorHidden: false })).toBe(250);
    expect(navigatorWidthOf({ navigatorWidth: 999, navigatorHidden: false })).toBe(NAVIGATOR_WIDTH.max);
  });

  it("утянутая далеко влево лента прячется и помнит ширину", () => {
    expect(dragNavigator(200, -100)).toEqual({ width: 140, hidden: false });
    expect(dragNavigator(200, -160)).toEqual({ width: 200, hidden: true });
    expect(dragNavigator(140, 60)).toEqual({ width: 200, hidden: false });
  });

  it("исходную ширину в документ не пишет", () => {
    expect(navigatorView(140, false)).toEqual({ navigatorHidden: false });
    expect(navigatorView(250, true)).toEqual({ navigatorWidth: 250, navigatorHidden: true });
  });

  it("миниатюра уже ленты на 50 точек, высота по сторонам слайда", () => {
    expect(navigatorThumb(140, 16 / 9)).toEqual({ width: 90, height: 51 });
    expect(navigatorThumb(140, 4 / 3).height).toBe(68);
  });

  it("миниатюра в целых точках при любой ширине ленты — ровно по пикселям экрана при масштабе 1 и 2", () => {
    for (const aspect of [16 / 9, 4 / 3, 1920 / 1200])
      for (let w = NAVIGATOR_WIDTH.min; w <= NAVIGATOR_WIDTH.max; w++) {
        const t = navigatorThumb(w, aspect);
        for (const dpr of [1, 2]) {
          expect(Number.isInteger(t.width * dpr)).toBe(true);
          expect(Number.isInteger(t.height * dpr)).toBe(true);
        }
        expect(Math.abs(t.height - t.width / aspect)).toBeLessThanOrEqual(0.5);
      }
  });
});
