// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";

import { snapImagesToDevicePixels, snapSpanToDevicePixels } from "./pixelSnap";

describe("края картинки на пикселях экрана, как в Keynote", () => {
  it("края, попавшие между пикселями, встают на ближайшие целые пиксели", () => {
    // Квадрат 200 пт на 358 пт при масштабе 0,5875, слайд с 140 CSS-px, Retina: края на 700,65 и 935,65 px.
    const [start, end] = snapSpanToDevicePixels(358, 558, 0.5875, 140, 2);
    expect((140 + start * 0.5875) * 2).toBeCloseTo(701, 9);
    expect((140 + end * 0.5875) * 2).toBeCloseTo(936, 9);
  });

  it("края уже на пикселях — не двигаются", () => {
    expect(snapSpanToDevicePixels(10, 30, 0.5, 0, 2)).toEqual([10, 30]);
  });

  it("масштаб 0 — ничего не трогает", () => {
    expect(snapSpanToDevicePixels(1.3, 7.7, 0, 0, 2)).toEqual([1.3, 7.7]);
  });
});

describe("картинки внутри слайда встают на пиксели экрана", () => {
  const slideWith = (images: string) => {
    const box = document.createElement("div");
    box.innerHTML = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080">${images}</svg>`;
    return box.querySelector("svg") as SVGSVGElement;
  };
  const screen = (image: Element, m: Partial<DOMMatrix>) => {
    (image as SVGGraphicsElement).getScreenCTM = () => ({ a: 0.5875, b: 0, c: 0, d: 0.5875, e: 140, f: 274, ...m }) as DOMMatrix;
  };

  it("края картинки на целых пикселях, повторный вызов ничего не сдвигает", () => {
    const svg = slideWith('<image href="a.png" x="358" y="462" width="200" height="200"/>');
    const image = svg.querySelector("image")!;
    screen(image, {});
    snapImagesToDevicePixels(svg, 2);
    snapImagesToDevicePixels(svg, 2);
    const at = (name: string) => Number(image.getAttribute(name));
    expect((140 + at("x") * 0.5875) * 2).toBeCloseTo(701, 6);
    expect((140 + (at("x") + at("width")) * 0.5875) * 2).toBeCloseTo(936, 6);
    expect((274 + at("y") * 0.5875) * 2).toBeCloseTo(Math.round((274 + 462 * 0.5875) * 2), 6);
    expect((274 + (at("y") + at("height")) * 0.5875) * 2).toBeCloseTo(Math.round((274 + 662 * 0.5875) * 2), 6);
  });

  it("повёрнутую картинку не трогает", () => {
    const svg = slideWith('<image href="a.png" x="358" y="462" width="200" height="200"/>');
    const image = svg.querySelector("image")!;
    screen(image, { b: 0.3, c: -0.3 });
    snapImagesToDevicePixels(svg, 2);
    expect(image.getAttribute("x")).toBe("358");
    expect(image.getAttribute("width")).toBe("200");
  });

  it("картинку плиточной заливки (внутри pattern) не трогает: ширина плитки и швы как были", () => {
    const svg = slideWith('<defs><pattern id="p" width="37" height="37" patternUnits="userSpaceOnUse"><image href="t.png" x="0" y="0" width="37" height="37"/></pattern></defs><rect width="400" height="300" fill="url(#p)"/>');
    const image = svg.querySelector("image")!;
    screen(image, {});
    snapImagesToDevicePixels(svg, 2);
    expect(image.getAttribute("width")).toBe("37");
    expect(image.getAttribute("x")).toBe("0");
  });

  it("крошечная картинка не схлопывается в ноль", () => {
    const svg = slideWith('<image href="a.png" x="10.1" y="10.1" width="0.5" height="0.5"/>');
    const image = svg.querySelector("image")!;
    screen(image, {});
    snapImagesToDevicePixels(svg, 2);
    expect(Number(image.getAttribute("width"))).toBeGreaterThan(0);
    expect(Number(image.getAttribute("height"))).toBeGreaterThan(0);
  });

  it("сначала читает положения всех картинок, потом меняет атрибуты", () => {
    const svg = slideWith('<image href="a.png" x="358" y="462" width="200" height="200"/><image href="b.png" x="858" y="462" width="200" height="200"/>');
    const [first, second] = [...svg.querySelectorAll("image")];
    screen(first, {});
    let firstXWhenSecondRead = "";
    (second as SVGGraphicsElement).getScreenCTM = () => {
      firstXWhenSecondRead = first.getAttribute("x") ?? "";
      return { a: 0.5875, b: 0, c: 0, d: 0.5875, e: 140, f: 274 } as DOMMatrix;
    };
    snapImagesToDevicePixels(svg, 2);
    expect(firstXWhenSecondRead).toBe("358");
  });
});
