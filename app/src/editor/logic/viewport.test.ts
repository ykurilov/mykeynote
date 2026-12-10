import { describe, expect, test } from "vitest";

import { fitScaleOnDevicePixels, keepCentre, pixelSnapShift, slideScale, stageSize, ZOOM_STEPS, zoomStep } from "./viewport";

describe("keepCentre", () => {
  test("из «по размеру» в 100% — середина слайда посреди окна, как в Keynote", () => {
    // Окно 1000, слайд 1920: при 0,5 он меньше окна, при 1 — больше.
    expect(keepCentre(0, 1000, 1920, 0.5, 1)).toBe(460);
  });
  test("точка в середине окна остаётся на месте", () => {
    // При 1 в середине окна точка 700; при 2 она должна быть там же.
    expect(keepCentre(200, 1000, 1920, 1, 2)).toBe(900);
  });
  test("не уходит за края прокрутки", () => {
    expect(keepCentre(920, 1000, 1920, 1, 0.5)).toBe(0);
    expect(keepCentre(920, 1000, 1920, 1, 1.01)).toBeLessThanOrEqual(1920 * 1.01 - 1000);
  });
});

describe("масштаб в точках, как в Keynote", () => {
  test("100% — точка слайда на точку окна: слайд 1920 шире окна", () => {
    expect(1920 * slideScale(1)).toBe(1920);
    expect(slideScale(0.5)).toBe(0.5);
  });
  test("список меню «Масштаб» — как у Keynote", () => {
    expect(ZOOM_STEPS).toEqual([0.25, 0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4]);
  });
  test("⌘> — следующий шаг списка крупнее текущего, ⌘< — мельче", () => {
    expect(zoomStep(1, 1)).toBe(1.25);
    expect(zoomStep(1, -1)).toBe(0.75);
    // «По размеру окна» дал 54% — шаги от него.
    expect(zoomStep(0.54, 1)).toBe(0.75);
    expect(zoomStep(0.54, -1)).toBe(0.5);
  });
  test("на краях списка масштаб не меняется", () => {
    expect(zoomStep(4, 1)).toBe(4);
    expect(zoomStep(0.25, -1)).toBe(0.25);
    expect(zoomStep(0.1, -1)).toBe(0.1);
    expect(zoomStep(5, 1)).toBe(5);
  });
});

describe("слайд ровно по пикселям экрана", () => {
  const slide = { width: 1920, height: 1080 };
  const whole = (v: number) => Math.abs(v - Math.round(v)) < 1e-9;
  // «По размеру окна»: холст 1131×700 точек — масштаб дробный.
  const fit = Math.min(1131 / 1920, 700 / 1080);

  for (const dpr of [1, 2]) {
    for (const [name, scale] of [["50 %", 0.5], ["66 %", 0.66], ["75 %", 0.75], ["125 %", 1.25], ["по размеру окна", fit]] as const) {
      test(`${name}, плотность ${dpr}: края слайда на целых пикселях экрана`, () => {
        const box = stageSize(slide, scale, dpr);
        expect(whole(box.width * dpr)).toBe(true);
        expect(whole(box.height * dpr)).toBe(true);
        expect(Math.abs(box.width - slide.width * scale)).toBeLessThanOrEqual(0.5 / dpr);
        expect(Math.abs(box.height - slide.height * scale)).toBeLessThanOrEqual(0.5 / dpr);
      });
    }
  }

  test("66 % на экране Retina: 1267,2×712,8 точки становятся 1267×713", () => {
    expect(stageSize(slide, 0.66, 2)).toEqual({ width: 1267, height: 713 });
  });

  test("сдвиг ставит дробный край на ближайший пиксель экрана", () => {
    expect(102.3 + pixelSnapShift(102.3, 2)).toBeCloseTo(102.5);
    expect(102.2 + pixelSnapShift(102.2, 2)).toBeCloseTo(102);
    expect(54.6 + pixelSnapShift(54.6, 1)).toBeCloseTo(55);
    expect(pixelSnapShift(80, 2)).toBe(0);
  });
});

describe("«По размеру окна»: высота слайда — целое число пикселей экрана", () => {
  // Картинку ядра растягивают на округлённую коробку слайда, а поле ввода ставят по масштабу:
  // при дробной высоте (1080 × 0,5397 × 2 = 1165,8) строки поля стояли выше букв слайда.
  test("высота при этом масштабе ровно в пиксели экрана, и он не больше окна", () => {
    for (const [fit, dpr] of [[0.5397, 2], [0.61234, 1], [0.54, 2], [1.3333, 2]]) {
      const s = fitScaleOnDevicePixels(fit, 1080, dpr);
      expect(s).toBeLessThanOrEqual(fit);
      expect(fit - s).toBeLessThan(1 / (1080 * dpr) + 1e-12);
      const rows = 1080 * s * dpr;
      expect(Math.abs(rows - Math.round(rows))).toBeLessThan(1e-9);
      expect(stageSize({ width: 1920, height: 1080 }, s, dpr).height).toBeCloseTo(1080 * s, 9);
    }
  });
});
