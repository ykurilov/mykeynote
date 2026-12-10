import { describe, expect, it } from "vitest";

import type { CellFormat } from "../../bindings/CellFormat";
import type { TableObject } from "../../bindings/TableObject";
import { parseCellNumber, rangeControl, sliderValueAt, steppedValue, withCellNumber } from "./cellControls";
import { cellPlainText, newTable, setCellText } from "./table";
import { cellPlaces, updateCells } from "./tableLook";

const slider: CellFormat = { type: "slider", min: 0, max: 100, step: 5 };
const stepper: CellFormat = { type: "stepper", min: 1, max: 10, step: 0.5, decimals: 1 };

const tableWith = (format: CellFormat | undefined, text: string): TableObject => {
  const t = setCellText(newTable(2, 2, { columnWidth: 100, rowHeight: 40 }), 0, 0, text);
  return updateCells(t, { row: 0, col: 0, rowEnd: 0, colEnd: 0 }, (c) => ({ ...c, format }));
};
const cell = (t: TableObject, row = 0, col = 0) => cellPlaces(t).find((p) => p.row === row && p.col === col)!.cell;

describe("число из текста ячейки", () => {
  it("запятая, пробелы, минус", () => {
    expect(parseCellNumber("1 234,5")).toBe(1234.5);
    expect(parseCellNumber("−3")).toBe(-3);
    expect(parseCellNumber("40%")).toBe(40);
    expect(parseCellNumber("")).toBeNull();
    expect(parseCellNumber("abc")).toBeNull();
  });
});

describe("ползунок и степпер ячейки", () => {
  it("только у ячеек с этими форматами", () => {
    expect(rangeControl(cell(tableWith(undefined, "3")))).toBeNull();
    expect(rangeControl(cell(tableWith({ type: "checkbox" }, "1")))).toBeNull();
    expect(rangeControl(cell(tableWith(slider, "35")))).toMatchObject({ kind: "slider", min: 0, max: 100, step: 5, value: 35 });
  });

  it("пустая ячейка — минимум, значение за пределами — к ближнему краю", () => {
    expect(rangeControl(cell(tableWith(slider, "")))?.value).toBe(0);
    expect(rangeControl(cell(tableWith(slider, "250")))?.value).toBe(100);
  });

  it("стрелка степпера — шаг вверх или вниз, не дальше краёв", () => {
    const c = rangeControl(cell(tableWith(stepper, "2")))!;
    expect(steppedValue(c, 1)).toBe(2.5);
    expect(steppedValue(c, -1)).toBe(1.5);
    expect(steppedValue({ ...c, value: 10 }, 1)).toBe(10);
    expect(steppedValue({ ...c, value: 1 }, -1)).toBe(1);
  });

  it("значение не на шаге — стрелка ставит на ближний шаг в её сторону", () => {
    const c = rangeControl(cell(tableWith(stepper, "2,2")))!;
    expect(steppedValue(c, 1)).toBe(2.5);
    expect(steppedValue(c, -1)).toBe(2);
  });

  it("ползунок: доля пути — значение на шаге", () => {
    const c = rangeControl(cell(tableWith(slider, "0")))!;
    expect(sliderValueAt(c, 0.33)).toBe(35);
    expect(sliderValueAt(c, -1)).toBe(0);
    expect(sliderValueAt(c, 2)).toBe(100);
  });

  it("новое число пишется в ячейку, стиль текста остаётся", () => {
    const t = tableWith(stepper, "2");
    const next = withCellNumber(t, { row: 0, col: 0, rowEnd: 0, colEnd: 0 }, 0.1 + 0.2);
    expect(cellPlainText(cell(next))).toBe("0.3");
    expect(cell(next).text.body.paragraphs[0].runs[0].style).toEqual(cell(t).text.body.paragraphs[0].runs[0].style);
    expect(cell(next, 1, 1)).toEqual(cell(t, 1, 1));
  });
});
