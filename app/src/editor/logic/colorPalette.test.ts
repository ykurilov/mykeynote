import { describe, expect, it } from "vitest";
import { colorPanelPlace, PALETTE, paletteIndex, palettePlacement, PALETTE_SIZE } from "./colorPalette";

describe("табличка цветов колодца, как у Keynote", () => {
  it("4 ряда по 6 цветов и ряд из 5 серых", () => {
    expect(PALETTE.map((r) => r.length)).toEqual([6, 6, 6, 6, 5]);
    expect(PALETTE[0][0]).toBe("#73bff9");
    expect(PALETTE[4]).toEqual(["#ffffff", "#d5d5d5", "#929292", "#5e5e5e", "#000000"]);
  });

  it("размер по замеру Keynote: 249 × 126 пт", () => {
    expect(PALETTE_SIZE).toEqual({ width: 249, height: 126 });
  });

  it("текущий цвет отмечен, если он есть в табличке (регистр и непрозрачность не важны)", () => {
    expect(paletteIndex("#FFFFFF")).toEqual([4, 0]);
    expect(paletteIndex("#479ff8ff")).toEqual([1, 0]);
    expect(paletteIndex("#479ff880")).toBeNull();
    expect(paletteIndex("#123456")).toBeNull();
    expect(paletteIndex("mixed")).toBeNull();
  });

  it("окно по центру колодца, на 14 пт ниже его, в пределах окна", () => {
    const well = { left: 1148, right: 1211, top: 458, bottom: 479 };
    expect(palettePlacement(well, 1400)).toEqual({ left: 1055, top: 493, arrowX: 124.5 });
    // У правого края окна табличка сдвигается влево, стрелка остаётся над колодцем.
    const edge = { left: 1330, right: 1393, top: 458, bottom: 479 };
    expect(palettePlacement(edge, 1400)).toEqual({ left: 1143, top: 493, arrowX: 218.5 });
  });

  it("отдельным окном табличка выходит за край окна программы и держится края экрана", () => {
    // Колодец у правого края окна программы (1440), справа ещё 560 пт экрана — табличка не сдвигается.
    const edge = { left: 1330, right: 1393, top: 458, bottom: 479 };
    expect(palettePlacement(edge, 2000, -240)).toEqual({ left: 1237, top: 493, arrowX: 124.5 });
    // У левого края экрана (левее страницы на 240 пт) табличка сдвигается вправо.
    const left = { left: -230, right: -167, top: 458, bottom: 479 };
    expect(palettePlacement(left, 2000, -240)).toEqual({ left: -232, top: 493, arrowX: 33.5 });
  });

  it("панель «Цвета» впервые — у колодца, левее инспектора, как у Keynote", () => {
    expect(colorPanelPlace({ top: 456 }, 1130)).toEqual({ right: 1067, top: 661 });
  });
});
