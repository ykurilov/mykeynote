import { describe, expect, it } from "vitest";

import type { TableObject } from "../../bindings/TableObject";
import { cellPlainText, newTable, setCellText } from "./table";
import { addHeaderRowAbove, addHeaderRowBelow, keepTableHeight, canAddHeaderRowAbove, canAddHeaderRowBelow, canConvertToHeaderRow, convertToHeaderRow } from "./tableHeaderRows";
import { mergeCells } from "./tableMerge";

function filled(rows: number, header = 1): TableObject {
  let t: TableObject = { ...newTable(rows, 2, { columnWidth: 100, rowHeight: 40 }), headerRows: header };
  for (let r = 0; r < rows; r++) t = setCellText(t, r, 0, `r${r}`);
  return t;
}
const firstColumn = (t: TableObject) => t.rows.map((r) => cellPlainText(r.cells[0]));

describe("строки заголовков из меню номера строки, как в Keynote", () => {
  it("пункты про заголовки есть только у первой строки тела, «ниже» — только у строк заголовков", () => {
    const t = filled(5);
    expect([0, 1, 2].map((r) => canAddHeaderRowAbove(t, r))).toEqual([false, true, false]);
    expect([0, 1, 2].map((r) => canConvertToHeaderRow(t, r))).toEqual([false, true, false]);
    expect([0, 1, 2].map((r) => canAddHeaderRowBelow(t, r))).toEqual([true, false, false]);
    const none = filled(3, 0);
    expect([canAddHeaderRowAbove(none, 0), canConvertToHeaderRow(none, 0), canAddHeaderRowBelow(none, 0)]).toEqual([true, true, false]);
  });

  it("последнюю строку тела в заголовок не превратить — тело не пустеет", () => {
    const t = filled(3, 2);
    expect(canConvertToHeaderRow(t, 2)).toBe(false);
    expect(convertToHeaderRow(t, 2)).toBe(t);
    expect(canAddHeaderRowAbove(t, 2)).toBe(true);
  });

  it("«Добавить строку заголовков выше» — пустая строка встаёт последней строкой заголовков", () => {
    const t = addHeaderRowAbove(filled(4), 1);
    expect(t.headerRows).toBe(2);
    expect(firstColumn(t)).toEqual(["r0", "", "r1", "r2", "r3"]);
  });

  it("«Добавить строку заголовков ниже» — пустая строка заголовка прямо под строкой", () => {
    const t = addHeaderRowBelow(filled(4, 2), 0);
    expect(t.headerRows).toBe(3);
    expect(firstColumn(t)).toEqual(["r0", "", "r1", "r2", "r3"]);
  });

  it("«Преобразовать в строку заголовков» — строка остаётся на месте и становится заголовком", () => {
    const t = convertToHeaderRow(filled(4), 1);
    expect(t.headerRows).toBe(2);
    expect(firstColumn(t)).toEqual(["r0", "r1", "r2", "r3"]);
  });

  it("строку итогов не преобразуют; больше пяти заголовков нельзя", () => {
    expect(canConvertToHeaderRow({ ...filled(2), footerRows: 1 }, 1)).toBe(false);
    expect(canAddHeaderRowAbove(filled(7, 5), 5)).toBe(false);
    expect(canConvertToHeaderRow(filled(7, 5), 5)).toBe(false);
    expect(canAddHeaderRowBelow(filled(7, 5), 4)).toBe(false);
    expect(canAddHeaderRowAbove(filled(7, 4), 4)).toBe(true);
  });

  it("строку из объединённой по вертикали ячейки не преобразуют", () => {
    const t = mergeCells(filled(4), { row: 1, col: 0, rowEnd: 2, colEnd: 0 });
    expect(canConvertToHeaderRow(t, 1)).toBe(false);
    expect(convertToHeaderRow(t, 1)).toBe(t);
  });

  it("как в Keynote, общая высота таблицы не меняется: все строки, и новая тоже, ужимаются в одной пропорции, без нижнего предела по тексту", () => {
    const five = { ...filled(5), rows: filled(5).rows.map((r) => ({ ...r, height: 130 })) };
    const t = keepTableHeight(addHeaderRowAbove(five, 1), 1, 46, 650);
    const h = t.rows.map((r) => r.height);
    expect(h[1]).toBeCloseTo(46 * 650 / 696, 6);
    [0, 2, 3, 4, 5].forEach((i) => expect(h[i]).toBeCloseTo(130 * 650 / 696, 6));
    expect(h.reduce((a, b) => a + b, 0)).toBeCloseTo(650, 6);
    const tight = keepTableHeight(addHeaderRowBelow(filled(2), 0), 1, 40, 80).rows.map((r) => r.height);
    expect(tight.reduce((a, b) => a + b, 0)).toBeCloseTo(80, 6);
    expect(tight[1]).toBeCloseTo(tight[0], 6);
  });
});
