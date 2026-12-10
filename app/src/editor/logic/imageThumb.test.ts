// Плитки «Стилей изображений», как у Keynote 14.5 (замер kis5 06.12): рамка плитки 57×45,5 пт;
// широкая и квадратная картинка вписана целиком, вертикальная заполняет рамку с обрезкой по центру.
// В плитке — часть картинки по рамке маски (без контура фигуры маски).
import { describe, expect, it } from "vitest";
import { maskedPicture, pictureThumbBox } from "./imageThumb";

const img = (extra: object = {}) => ({ media: "m", description: "", ...extra }) as never;

describe("размер плитки стиля картинки", () => {
  it.each([
    ["квадрат", 1, 45.5, 45.5],
    ["3:2", 3 / 2, 57, 38],
    ["4:3", 4 / 3, 57, 42.8],
    ["2:1", 2, 57, 28.5],
    ["8:3", 8 / 3, 57, 21.4],
    ["5:4", 5 / 4, 56.9, 45.5],
    ["4:5", 4 / 5, 57, 45.5],
    ["3:4", 3 / 4, 57, 45.5],
    ["1:2", 1 / 2, 57, 45.5],
  ])("%s → как у Keynote", (_, ratio, width, height) => {
    expect(pictureThumbBox(ratio)).toEqual({ width, height });
  });
});

describe("плитка стиля картинки", () => {
  it("рамка по пропорциям картинки — картинка целиком на всю плитку", () => {
    expect(maskedPicture(img(), "u", { width: 57, height: 38 }, 1.5)).toEqual({ background: '0px 0px / 57px 38px no-repeat url("u")' });
  });

  it("вертикальная картинка заполняет плитку по ширине и обрезана по центру", () => {
    // 1:2 в плитке 57×45,5 → картинка 57×114, сверху и снизу отрезано по 34,25.
    expect(maskedPicture(img(), "u", { width: 57, height: 45.5 }, 0.5).background).toBe('0px -34.25px / 57px 114px no-repeat url("u")');
  });

  it("видна только часть под рамкой маски; фигура маски плитку не обрезает", () => {
    const crop = { left: 0.25, right: 0.25, top: 0, bottom: 0.5 };
    const p = maskedPicture(img({ crop, maskShape: { type: "ellipse" } }), "u", { width: 45.5, height: 45.5 }, 1);
    // Видимая часть — половина картинки по ширине и высоте → картинка 91×91, сдвиг на четверть.
    expect(p).toEqual({ background: '-22.75px 0px / 91px 91px no-repeat url("u")' });
  });
});
