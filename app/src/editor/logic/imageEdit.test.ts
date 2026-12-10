import { describe, expect, it } from "vitest";

import type { SlideObject } from "../../bindings/SlideObject";
import {
  adjustmentsOf,
  alphaCutAt,
  coverCrop,
  cropForImageRect,
  fileLabel,
  formatFileSize,
  imageScaleInMask,
  maskImageRect,
  replacedImage,
  scaleImageInMask,
  toleranceForDrag,
  withAdjustments,
  withAlphaCut,
  withBackgroundRemoved,
  withBackgroundRestored,
  withFileName,
  withoutAlpha,
} from "./imageEdit";

const picture = (extra: Record<string, unknown> = {}): SlideObject =>
  ({
    id: "o1",
    frame: { x: 100, y: 50, width: 200, height: 100, rotation: 0 },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: false,
    content: { type: "image", media: "m1", description: "", ...extra },
  }) as SlideObject;

const img = (o: SlideObject) => {
  if (o.content.type !== "image") throw new Error("не картинка");
  return o.content;
};

describe("регулировки", () => {
  it("без регулировок — нейтральные, белая точка 1", () => {
    const a = adjustmentsOf(img(picture()));
    expect(a.exposure).toBe(0);
    expect(a.whiteLevel).toBe(1);
  });
  it("правка сливается с прежними, нейтральные убираются из объекта", () => {
    const o = withAdjustments(picture(), { exposure: 0.2 });
    const o2 = withAdjustments(o, { saturation: -1 });
    expect(img(o2).adjustments).toMatchObject({ exposure: 0.2, saturation: -1 });
    const back = withAdjustments(withAdjustments(o2, { exposure: 0 }), { saturation: 0 });
    expect(img(back).adjustments).toBeUndefined();
  });
  it("не картинку не трогает", () => {
    const shape = { ...picture(), content: { type: "group", objects: [] } } as SlideObject;
    expect(withAdjustments(shape, { exposure: 1 })).toBe(shape);
  });
});

describe("строка «Файл»", () => {
  it("размер — как в Finder: КБ и МБ с запятой", () => {
    expect(formatFileSize(900)).toBe("900 байт");
    expect(formatFileSize(34_500)).toBe("35 КБ");
    expect(formatFileSize(2_450_000)).toBe("2,5 МБ");
  });
  it("имя файла, а без него — по типу", () => {
    expect(fileLabel(img(picture({ fileName: "Фото.jpeg" })), "image/jpeg")).toBe("Фото.jpeg");
    expect(fileLabel(img(picture()), "image/png")).toBe("Изображение.png");
  });
  it("имя берётся из пути", () => {
    expect(img(withFileName(picture(), "/Users/me/Отпуск/IMG 1.HEIC.png")).fileName).toBe("IMG 1.HEIC.png");
  });
});

const expectRect = (r: { x: number; y: number; width: number; height: number }, e: typeof r) =>
  (["x", "y", "width", "height"] as const).forEach((k) => expect(r[k]).toBeCloseTo(e[k], 3));

describe("маска", () => {
  it("без обрезки картинка совпадает с маской", () => {
    expect(maskImageRect(picture().frame, undefined)).toEqual({ x: 100, y: 50, width: 200, height: 100 });
  });
  it("обрезка ↔ прямоугольник картинки — туда и обратно", () => {
    const crop = { left: 0.25, top: 0, right: 0.25, bottom: 0.5 };
    const r = maskImageRect(picture().frame, crop);
    expect(r).toEqual({ x: 0, y: 50, width: 400, height: 200 });
    expect(cropForImageRect(picture().frame, r)).toEqual(crop);
  });
  it("картинка не уходит внутрь маски: прямоугольник прижимается к краям", () => {
    const c = cropForImageRect(picture().frame, { x: 150, y: 50, width: 400, height: 200 });
    expect(c.left).toBe(0);
    expect(c.right).toBeCloseTo(0.5);
  });
  it("масштаб картинки в маске — от центра маски, не меньше маски", () => {
    const c = scaleImageInMask(picture().frame, undefined, 2);
    expect(c).toEqual({ left: 0.25, top: 0.25, right: 0.25, bottom: 0.25 });
    expect(scaleImageInMask(picture().frame, c, 0.1)).toEqual({ left: 0, top: 0, right: 0, bottom: 0 });
  });
  // Замер Keynote (k41): ползунок маски идёт от «картинка вписана в маску» до втрое большей, шкала прямая.
  it("ползунок как у Keynote: 1 — картинка вписана в маску и может быть меньше её", () => {
    const square = { x: 0, y: 0, width: 100, height: 100, rotation: 0 };
    const cover = { left: 0.125, top: 0, right: 0.125, bottom: 0 }; // картинка 4:3 закрывает квадрат: 133×100
    expect(imageScaleInMask(square, cover)).toBeCloseTo(4 / 3);
    const fit = scaleImageInMask(square, cover, 1);
    expectRect(maskImageRect(square, fit), { x: 0, y: 12.5, width: 100, height: 75 });
    expect(imageScaleInMask(square, fit)).toBeCloseTo(1);
    expectRect(maskImageRect(square, scaleImageInMask(square, cover, 0.2)), { x: 0, y: 12.5, width: 100, height: 75 });
    expectRect(maskImageRect(square, scaleImageInMask(square, cover, 3)), { x: -100, y: -62.5, width: 300, height: 225 });
  });
  it("картинка меньше маски остаётся внутри неё и не меньше вписанной", () => {
    const square = { x: 0, y: 0, width: 100, height: 100, rotation: 0 };
    expectRect(maskImageRect(square, cropForImageRect(square, { x: 0, y: 60, width: 100, height: 75 })), { x: 0, y: 25, width: 100, height: 75 });
    expectRect(maskImageRect(square, cropForImageRect(square, { x: 10, y: 10, width: 40, height: 30 })), { x: 0, y: 10, width: 100, height: 75 });
  });
  it("«Заменить» вписывает новую картинку в ту же маску с обрезкой по центру", () => {
    expect(coverCrop(200, 100, [100, 100])).toEqual({ left: 0, top: 0.25, right: 0, bottom: 0.25 });
    expect(coverCrop(200, 100, [400, 200])).toBeUndefined();
  });
  it("«Заменить» сохраняет рамку, обводку и регулировки, сбрасывает альфу", () => {
    const o = picture({ stroke: { color: "#ff0000", width: 2, dash: "solid" }, adjustments: { exposure: 0.3 }, alphaCuts: [{ x: 0, y: 0, tolerance: 0.1, everywhere: false }] });
    const r = replacedImage(o, { id: "m2", mime: "image/png", pixelSize: [100, 100], byteLen: 10 }, "/a/b.png");
    expect(r.frame).toEqual(o.frame);
    expect(img(r)).toMatchObject({ media: "m2", fileName: "b.png", stroke: { width: 2 }, adjustments: { exposure: 0.3 }, crop: { top: 0.25 } });
    expect(img(r).alphaCuts).toBeUndefined();
  });
});

describe("Мгновенная альфа", () => {
  it("точка рамки → доли исходной картинки с учётом обрезки и отражения", () => {
    const crop = { left: 0.5, top: 0, right: 0, bottom: 0 };
    expect(alphaCutAt(picture({ crop }), { x: 0, y: 50 })).toEqual({ x: 0.5, y: 0.5 });
    const flipped = { ...picture(), flipHorizontal: true };
    expect(alphaCutAt(flipped, { x: 50, y: 0 })).toEqual({ x: 0.75, y: 0 });
  });
  it("протяжка мышью расширяет допуск", () => {
    expect(toleranceForDrag(0)).toBeCloseTo(0.1);
    expect(toleranceForDrag(100)).toBeGreaterThan(toleranceForDrag(20));
    expect(toleranceForDrag(10_000)).toBe(1);
  });
  it("щелчки копятся, «Сбросить» убирает все", () => {
    const o = withAlphaCut(withAlphaCut(picture(), { x: 0.1, y: 0.1, tolerance: 0.2, everywhere: false }), { x: 0.9, y: 0.9, tolerance: 0.2, everywhere: true });
    expect(img(o).alphaCuts).toHaveLength(2);
    expect(img(withoutAlpha(o)).alphaCuts).toBeUndefined();
  });
});

describe("«Удалить фон»", () => {
  it("вырез — новый файл, исходный помнится; повторное удаление помнит самый первый", () => {
    const once = withBackgroundRemoved(picture({ alphaCuts: [{ x: 0.1, y: 0.1, tolerance: 0.2, everywhere: false }] }), "cut1");
    expect(img(once).media).toBe("cut1");
    expect(img(once).originalMedia).toBe("m1");
    expect(img(once).alphaCuts).toHaveLength(1);
    expect(img(withBackgroundRemoved(once, "cut2")).originalMedia).toBe("m1");
  });

  it("«Сбросить фон» возвращает исходный файл; без удалённого фона ничего не меняет", () => {
    const back = withBackgroundRestored(withBackgroundRemoved(picture(), "cut1"));
    expect(img(back).media).toBe("m1");
    expect(img(back).originalMedia).toBeUndefined();
    const plain = picture();
    expect(withBackgroundRestored(plain)).toBe(plain);
  });

  it("«Заменить» забывает исходный файл", () => {
    const replaced = replacedImage(withBackgroundRemoved(picture(), "cut1"), { id: "m9", mime: "image/png", pixelSize: [10, 10], byteLen: 1 } as never);
    expect(img(replaced).originalMedia).toBeUndefined();
  });
});
