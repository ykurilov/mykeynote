import { describe, expect, it } from "vitest";

import type { TableObject } from "../../bindings/TableObject";
import { cellPlainText, newTable, setCellText } from "./table";
import { mergeCells } from "./tableMerge";
import sortCases from "./fixtures/tableSortCases.json";
import { canSortRows, sortRows } from "./tableSort";

/** Два столбца: в первом тексты, во втором — номер строки; первая — заголовок, последняя — итог. */
function column(texts: string[]): TableObject {
  let t: TableObject = { ...newTable(texts.length, 2, { columnWidth: 100, rowHeight: 40 }), headerRows: 1, footerRows: 1 };
  texts.forEach((s, i) => {
    t = setCellText(setCellText(t, i, 0, s), i, 1, String(i));
    t = { ...t, rows: t.rows.map((r, j) => (j === i ? { ...r, height: 40 + i } : r)) };
  });
  return t;
}
const texts = (t: TableObject) => t.rows.map((r) => cellPlainText(r.cells[0]));

describe("сортировка строк по столбцу, как в Keynote", () => {
  it("числа, потом текст, пустые в конце; заголовок и итог на месте; строка едет целиком", () => {
    const t = sortRows(column(["Имя", "яблоко", "10", "", "2", "Банан", "Итого"]), 0, false);
    expect(texts(t)).toEqual(["Имя", "2", "10", "Банан", "яблоко", "", "Итого"]);
    expect(cellPlainText(t.rows[1].cells[1])).toBe("4");
    expect(t.rows[1].height).toBe(44);
    expect(texts(sortRows(t, 0, true))).toEqual(["Имя", "яблоко", "Банан", "10", "2", "", "Итого"]);
  });
  it("текст — по правилам языка документа: по-шведски «ö» после «z», по-немецки рядом с «o»", () => {
    const t = column(["Имя", "ö", "z", "o", "Итого"]);
    expect(texts(sortRows(t, 0, false, null, "sv")).slice(1, 4)).toEqual(["o", "z", "ö"]);
    expect(texts(sortRows(t, 0, false, null, "de")).slice(1, 4)).toEqual(["o", "ö", "z"]);
  });
  it("строки, объединённые по вертикали в теле, не сортируются", () => {
    const t = mergeCells(column(["Имя", "b", "a", "c", "Итого"]), { row: 1, col: 1, rowEnd: 2, colEnd: 1 });
    expect(canSortRows(t)).toBe(false);
    expect(canSortRows(column(["Имя", "b", "a", "Итого"]))).toBe(true);
  });
});

describe("столбец формул сортируется по их результатам, как в Keynote", () => {
  it("значения из ядра, а не текст «=…»; ссылки едут за строками", () => {
    let t: TableObject = { ...newTable(4, 2, { columnWidth: 100, rowHeight: 40 }), headerRows: 1, footerRows: 0 };
    [["Имя", "Итог"], ["а", "=5"], ["б", "=30"], ["в", "=B2+2"]].forEach((row, r) => row.forEach((s, c) => (t = setCellText(t, r, c, s))));
    const values = [["Имя", "Итог"], ["а", "5"], ["б", "30"], ["в", "7"]];
    const sorted = sortRows(t, 1, false, values);
    expect(texts(sorted)).toEqual(["Имя", "а", "в", "б"]);
    expect(cellPlainText(sorted.rows[2].cells[1])).toBe("=B2+2");
    expect(texts(sortRows(t, 1, true, values))).toEqual(["Имя", "б", "в", "а"]);
  });
});

describe("сортировка совпадает с моделью (crates/model) на общих случаях", () => {
  it.each(sortCases.cases.map((c) => [c.name, c] as const))("%s", (_name, c) => {
    let t: TableObject = { ...newTable(c.rows.length, c.rows[0].length, { columnWidth: 100, rowHeight: 40 }), headerRows: c.header, footerRows: c.footer };
    c.rows.forEach((row, r) => row.forEach((s, col) => (t = setCellText(t, r, col, s))));
    const got = sortRows(t, c.col, c.descending).rows.map((r) => r.cells.map(cellPlainText));
    expect(got).toEqual(c.expected);
  });
});
