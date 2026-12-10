import { describe, expect, it } from "vitest";
import { slideFrameStyle, slideFrameWidth } from "./slideFit";

describe("«Изменять масштаб слайдов по размеру экрана»", () => {
  it("включено — слайд вписан в экран", () => {
    expect(slideFrameWidth({ scaleSlidesToFit: true, windowed: false, slideWidth: 960 })).toBe("min(100vw, calc(100vh * var(--slide-aspect)))");
  });

  it("выключено — на полном экране слайд в своём размере, но не больше экрана (замер K: 960 pt — 960 pt, 3000 pt — вписан)", () => {
    expect(slideFrameWidth({ scaleSlidesToFit: false, windowed: false, slideWidth: 960 })).toBe("min(960px, 100vw, calc(100vh * var(--slide-aspect)))");
  });

  it("в окне слайд всегда вписан в окно", () => {
    expect(slideFrameWidth({ scaleSlidesToFit: false, windowed: true, slideWidth: 960 })).toBe("min(100vw, calc(100vh * var(--slide-aspect)))");
  });

  it("пока настройки показа не пришли, кадр скрыт: при снятом флажке первый кадр не мелькает вписанным", () => {
    expect(slideFrameStyle({ scaleSlidesToFit: null, windowed: false, slideWidth: 960 }).visibility).toBe("hidden");
    expect(slideFrameStyle({ scaleSlidesToFit: false, windowed: false, slideWidth: 960 })).toEqual({ width: "min(960px, 100vw, calc(100vh * var(--slide-aspect)))" });
  });
});
