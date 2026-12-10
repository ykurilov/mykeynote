// @vitest-environment happy-dom
// Новый текстовый блок встаёт в середину видимой части слайда, как у Keynote при крупном масштабе.
import { describe, expect, it } from "vitest";
import { visibleSlideCentre } from "./visibleSlideCentre";

const rect = (left: number, top: number, width: number, height: number) =>
  ({ left, top, width, height, right: left + width, bottom: top + height, x: left, y: top, toJSON() {} }) as DOMRect;

function mount(view: DOMRect, stage: DOMRect) {
  document.body.innerHTML = '<main class="canvas"><div class="stage"></div></main>';
  document.querySelector<HTMLElement>("main.canvas")!.getBoundingClientRect = () => view;
  document.querySelector<HTMLElement>(".stage")!.getBoundingClientRect = () => stage;
}

describe("середина видимой части слайда", () => {
  it("слайд виден целиком — его середина", () => {
    mount(rect(0, 0, 1200, 800), rect(100, 100, 960, 540));
    expect(visibleSlideCentre({ width: 1920, height: 1080 })).toEqual({ x: 960, y: 540 });
  });

  it("слайд крупнее окна и прокручен — середина окна в точках слайда", () => {
    // Масштаб 100 %: слайд 1920×1080, окно 500×400, слайд сдвинут влево и вверх.
    mount(rect(0, 0, 500, 400), rect(-200, -100, 1920, 1080));
    expect(visibleSlideCentre({ width: 1920, height: 1080 })).toEqual({ x: 450, y: 300 });
  });

  it("холста нет — нет и точки", () => {
    document.body.innerHTML = "";
    expect(visibleSlideCentre({ width: 1920, height: 1080 })).toBeUndefined();
  });
});
