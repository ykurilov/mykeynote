// Разделитель между слайдами и заметками на экране докладчика «В окне», как у Keynote 14.5
// (замеры 06.12: окно 1600×1000, слайды 16:9, ширина правой части 1421, 1021 и 721 точка).
import { describe, expect, it } from "vitest";

import { clampNavWidth, DEFAULT_SLIDE_HEIGHT, dragNavWidth, dragSlideHeight, fitSlideHeight, maxSlideHeight, MIN_SLIDE_HEIGHT, NAV_DEFAULT_WIDTH, NAV_MAX_WIDTH, NAV_MIN_WIDTH, slidesAreaHeight } from "./presenterSplit";

const wide = { width: 1421, aspect: 16 / 9, count: 2 as const };

describe("размер слайдов на экране докладчика «В окне»", () => {
  it("по умолчанию слайд 236 точек в высоту, область слайдов с подписью — 279", () => {
    expect(DEFAULT_SLIDE_HEIGHT).toBe(236);
    expect(slidesAreaHeight(236)).toBe(279);
  });

  it("выше 357 точек слайд не растёт, даже если места по ширине больше", () => {
    expect(maxSlideHeight(wide)).toBe(357);
    expect(maxSlideHeight({ ...wide, count: 1 })).toBe(357);
    expect(dragSlideHeight(236, 600, wide)).toEqual({ height: 357, collapsed: false });
  });

  it("в узком окне предел задаёт ширина: два слайда и 48 точек свободного места", () => {
    expect(maxSlideHeight({ ...wide, width: 1021 })).toBe(273);
    expect(maxSlideHeight({ ...wide, width: 721 })).toBe(189);
    expect(fitSlideHeight(236, { ...wide, width: 721 })).toBe(189);
    expect(fitSlideHeight(150, { ...wide, width: 721 })).toBe(150);
  });

  it("меньше 84 точек слайд не становится", () => {
    expect(MIN_SLIDE_HEIGHT).toBe(84);
    expect(dragSlideHeight(236, -160, wide)).toEqual({ height: 84, collapsed: false });
    expect(fitSlideHeight(40, wide)).toBe(84);
  });

  it("тянешь выше середины между пределом и верхом — слайды прячутся, размер до перетаскивания остаётся", () => {
    // Keynote: разделитель на 156 (область 64) — ещё слайды 84, на 155 (область 63) — слайды спрятаны.
    expect(dragSlideHeight(236, 64 - 279, wide)).toEqual({ height: 84, collapsed: false });
    expect(dragSlideHeight(236, 63 - 279, wide)).toEqual({ height: 236, collapsed: true });
  });

  it("ширина ещё не известна — предел только 357", () => {
    expect(fitSlideHeight(300, { ...wide, width: 0 })).toBe(300);
    expect(maxSlideHeight({ ...wide, width: 0 })).toBe(357);
  });
});

// Линия навигатора у Keynote 14.5 (замеры 06.12): навигатор от 178 до 302 точек, левее 89 прячется,
// ширина при этом не теряется.
describe("ширина навигатора на экране докладчика «В окне»", () => {
  it("по умолчанию 178, шире 302 и уже 178 не становится", () => {
    expect([NAV_DEFAULT_WIDTH, NAV_MIN_WIDTH, NAV_MAX_WIDTH]).toEqual([178, 178, 302]);
    expect(dragNavWidth(178, 72)).toEqual({ width: 250, collapsed: false });
    expect(dragNavWidth(178, 400)).toEqual({ width: 302, collapsed: false });
    expect(dragNavWidth(250, -100)).toEqual({ width: 178, collapsed: false });
  });

  it("линия левее 89 точек прячет навигатор, ширина до перетаскивания остаётся", () => {
    expect(dragNavWidth(250, 89 - 250)).toEqual({ width: 178, collapsed: false });
    expect(dragNavWidth(250, 88 - 250)).toEqual({ width: 250, collapsed: true });
  });

  it("сохранённая ширина вне пределов приводится к ним", () => {
    expect(clampNavWidth(500)).toBe(302);
    expect(clampNavWidth(10)).toBe(178);
    expect(clampNavWidth(250.6)).toBe(251);
    expect(clampNavWidth(Number.NaN)).toBe(178);
  });
});
