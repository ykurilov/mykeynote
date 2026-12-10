import { describe, expect, test } from "vitest";

import { lightTableDropIndex, lightTableGrid, lightTableScaleAt, lightTableSliderPosition, withLightTable } from "./lightTable";

// «Вид › Световой стол» Keynote 14.5: вид в документе, сетка по замеру.
describe("световой стол в виде документа", () => {
  test("включение помнит прежний вид, исходные значения не пишутся", () => {
    const view = { navigatorWidth: 250, navigatorHidden: true };
    expect(withLightTable(view, { on: true })).toEqual({ ...view, lightTable: true });
    expect(withLightTable({ ...view, lightTable: true, lightTableScale: 1.5 }, { on: false })).toEqual({ ...view, lightTableScale: 1.5 });
    expect(withLightTable({ ...view, lightTable: true, lightTableScale: 1.5 }, { scale: 1 })).toEqual({ ...view, lightTable: true });
  });
  test("масштаб — в пределах ползунка 50–200 %", () => {
    expect(withLightTable({ navigatorHidden: false }, { scale: 3 }).lightTableScale).toBe(2);
    expect(withLightTable({ navigatorHidden: false }, { scale: 0.1 }).lightTableScale).toBe(0.5);
  });
  test("выход со стола в «Навигатор» снимает и «Только слайд»", () => {
    expect(withLightTable({ navigatorHidden: true, lightTable: true, skippedHidden: true }, { on: false, navigatorHidden: false })).toEqual({ navigatorHidden: false, skippedHidden: true });
    // Со структурой не вместе: стол её выключает, «Навигатор» уводит из неё, «Только слайд» сворачивает.
    expect(withLightTable({ navigatorHidden: false, outline: true }, { on: true })).toEqual({ navigatorHidden: false, lightTable: true });
    expect(withLightTable({ navigatorHidden: false, outline: true }, { on: false, navigatorHidden: false })).toEqual({ navigatorHidden: false });
    expect(withLightTable({ navigatorHidden: false, outline: true }, { on: false, navigatorHidden: true })).toEqual({ navigatorHidden: true, outline: true });
  });
});

describe("сетка светового стола", () => {
  test("миниатюра 180 × масштаб; столбцов сколько войдёт, свободное место поровну, как в Keynote", () => {
    const g = lightTableGrid(894, 1, 16 / 9);
    // В 894 pt — 4 миниатюры, (894 − 720) / 5 ≈ 35 на промежуток, поле слева (894 − 720 − 105) / 2.
    expect(g).toMatchObject({ thumbW: 180, thumbH: 101, cols: 4, gap: 35, stepX: 215, padLeft: 34.5 });
    // Окно 1970 пт, как на кадрах Keynote 14.5: при 50, 100 и 200 % — 16, 9 и 5 столбцов,
    // промежуток 31, 35 и 28 (у 200 % пятый столбец входит, потому что промежуток сжимается).
    for (const [scale, cols, gap] of [[0.5, 16, 31], [1, 9, 35], [2, 5, 28]]) expect(lightTableGrid(1970, scale, 16 / 9)).toMatchObject({ cols, gap });
    // Промежуток меньше 26 — столбец лишний: 10 миниатюр по 180 в 1970 дали бы 15,5.
    expect(lightTableGrid(1970 - 1, 1, 16 / 9).cols).toBe(9);
    // Шаг рядов по замеру Keynote при 50, 100 и 200 %: миниатюра + 46,5 — 97, 148, 249 пт.
    for (const [scale, step] of [[0.5, 97], [1, 148], [2, 249]]) expect(Math.abs(lightTableGrid(1000, scale, 16 / 9).stepY - step)).toBeLessThanOrEqual(0.5);
    expect(lightTableGrid(100, 2, 16 / 9).cols).toBe(1);
  });
  test("место броска — по половине клетки под мышью", () => {
    const g = lightTableGrid(894, 1, 16 / 9);
    const y = 60;
    expect(lightTableDropIndex(g, 10, y, 10)).toBe(0);
    expect(lightTableDropIndex(g, 35 + 80, y, 10)).toBe(0);
    expect(lightTableDropIndex(g, 35 + 100, y, 10)).toBe(1);
    expect(lightTableDropIndex(g, 35 + 215 + 100, y, 10)).toBe(2);
    expect(lightTableDropIndex(g, 990, y, 10)).toBe(4);
    expect(lightTableDropIndex(g, 35 + 80, y + g.stepY, 10)).toBe(4);
    expect(lightTableDropIndex(g, 900, y + 5 * g.stepY, 10)).toBe(10);
  });
});

describe("ползунок размера", () => {
  test("логарифмический, как в Keynote: 100 % посередине между 50 и 200", () => {
    expect(lightTableSliderPosition(0.5)).toBe(-100);
    expect(lightTableSliderPosition(1)).toBe(0);
    expect(lightTableSliderPosition(2)).toBe(100);
    expect(lightTableScaleAt(0)).toBe(1);
    expect(lightTableScaleAt(-100)).toBe(0.5);
    expect(lightTableScaleAt(100)).toBe(2);
    expect(lightTableScaleAt(lightTableSliderPosition(1.14))).toBe(1.14);
  });
});
