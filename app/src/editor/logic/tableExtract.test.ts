// Строки (столбцы), вытянутые за таблицу, — новая таблица, как в Keynote (замер 01.12);
// так же — в модели (crates/model/tests/table_move.rs).
import { describe, expect, it } from "vitest";

import type { TableObject } from "../../bindings/TableObject";
import { cellPlainText, newTable, setCellText } from "./table";
import { cellPlaces } from "./tableLook";
import { mergeCells } from "./tableMerge";
import { dropIndex, extractLines, insertLinesInto, pulledOut } from "./tableExtract";

/** Таблица с текстом «r,c», высота строки r — 40 + r, ширина столбца c — 100 + c. */
function filled(rows: number, cols: number): TableObject {
  let t = newTable(rows, cols, { columnWidth: 100, rowHeight: 40 });
  t = { ...t, headerRows: 0, columns: t.columns.map((_, c) => 100 + c), rows: t.rows.map((r, i) => ({ ...r, height: 40 + i })) };
  for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) t = setCellText(t, r, c, `${r},${c}`);
  return t;
}

const grid = (t: TableObject) => {
  const g = t.rows.map(() => t.columns.map(() => ""));
  for (const p of cellPlaces(t)) for (let r = p.row; r < p.rowEnd; r++) for (let c = p.col; c < p.colEnd; c++) g[r][c] = cellPlainText(p.cell);
  return g;
};

describe("строки и столбцы, вытянутые за таблицу, — новая таблица, как в Keynote", () => {
  it("строки уходят из таблицы целиком, с высотой; новая таблица — с теми же столбцами и видом", () => {
    const t = { ...filled(5, 3), headerRows: 1, headerColumns: 1 };
    const { rest, piece } = extractLines(t, "rows", 2, 2)!;
    expect(grid(rest).map((r) => r[0])).toEqual(["0,0", "1,0", "4,0"]);
    expect(rest.rows.map((r) => r.height)).toEqual([40, 41, 44]);
    expect(grid(piece)).toEqual([
      ["2,0", "2,1", "2,2"],
      ["3,0", "3,1", "3,2"],
    ]);
    expect(piece.rows.map((r) => r.height)).toEqual([42, 43]);
    expect(piece.columns).toEqual(t.columns);
    // Строки тела — без заголовка; заголовок столбцов остаётся.
    expect([piece.headerRows, piece.footerRows, piece.headerColumns]).toEqual([0, 0, 1]);
    expect([rest.headerRows, rest.headerColumns]).toEqual([1, 1]);
    expect(piece.border).toEqual(t.border);
  });

  it("вытянутая строка заголовка остаётся заголовком в новой таблице", () => {
    const t = { ...filled(4, 2), headerRows: 2, footerRows: 1 };
    const out = extractLines(t, "rows", 1, 1)!;
    // Таблица из одной строки — строка тела: хотя бы одна строка тела всегда есть (замер Keynote 02.12).
    expect([out.piece.headerRows, out.rest.headerRows]).toEqual([0, 1]);
    const two = extractLines(t, "rows", 0, 2)!;
    expect([two.piece.headerRows, two.rest.headerRows]).toEqual([1, 0]);
    const foot = extractLines(t, "rows", 3, 1)!;
    expect([foot.piece.footerRows, foot.rest.footerRows]).toEqual([0, 0]);
  });

  it("вынос заголовка с телом и тела с итогами: число строк заголовка и итогов верно в обеих частях", () => {
    const t = { ...filled(6, 2), headerRows: 2, footerRows: 2 };
    const head = extractLines(t, "rows", 1, 2)!; // строка заголовка 1 и строка тела 2
    expect([head.piece.headerRows, head.piece.footerRows, head.rest.headerRows, head.rest.footerRows]).toEqual([1, 0, 1, 2]);
    const foot = extractLines(t, "rows", 3, 2)!; // строка тела 3 и строка итогов 4
    expect([foot.piece.headerRows, foot.piece.footerRows, foot.rest.headerRows, foot.rest.footerRows]).toEqual([0, 1, 2, 1]);
  });

  it("столбцы уходят целиком, с шириной; строки и их высоты — те же", () => {
    const t = { ...filled(2, 4), headerRows: 1 };
    const { rest, piece } = extractLines(t, "columns", 1, 2)!;
    expect(grid(rest)).toEqual([
      ["0,0", "0,3"],
      ["1,0", "1,3"],
    ]);
    expect(rest.columns).toEqual([100, 103]);
    expect(grid(piece)).toEqual([
      ["0,1", "0,2"],
      ["1,1", "1,2"],
    ]);
    expect(piece.columns).toEqual([101, 102]);
    expect(piece.rows.map((r) => r.height)).toEqual([40, 41]);
    expect(piece.headerRows).toBe(1);
  });

  it("формулы: ссылки внутри вынесенного едут за ним, на оставшееся и на вынесенное из таблицы — «#REF!»", () => {
    let t = filled(4, 2);
    t = setCellText(t, 2, 1, "=A3*2");
    t = setCellText(t, 3, 1, "=A1");
    t = setCellText(t, 0, 1, "=A3");
    const { rest, piece } = extractLines(t, "rows", 2, 2)!;
    expect(grid(piece).map((r) => r[1])).toEqual(["=A1*2", "=#REF!"]);
    expect(grid(rest)[0][1]).toBe("=#REF!");
  });

  it("нельзя: все строки, ни одной, мимо таблицы, разрез объединённой ячейки", () => {
    const t = filled(4, 2);
    expect(extractLines(t, "rows", 0, 4)).toBeNull();
    expect(extractLines(t, "rows", 1, 0)).toBeNull();
    expect(extractLines(t, "rows", 3, 2)).toBeNull();
    expect(extractLines(t, "columns", 0, 2)).toBeNull();
    const merged = mergeCells(t, { row: 1, col: 0, rowEnd: 2, colEnd: 0 });
    expect(extractLines(merged, "rows", 2, 1)).toBeNull();
    expect(extractLines(merged, "rows", 1, 2)).not.toBeNull();
  });

  it("строки вытянуты, когда указатель ушёл за сомкнутую без них таблицу дальше полосы линейки", () => {
    const t = filled(4, 3); // высоты 40…43, ширина 303; без строки 1 высота 125
    const frame = { x: 100, y: 50 };
    const out = (x: number, y: number) => pulledOut(t, frame, "rows", 1, 1, { x, y }, 30);
    expect(out(80, 60)).toBe(false); // на номерах строк слева
    expect(out(200, 50 + 125 + 29)).toBe(false);
    expect(out(200, 50 + 125 + 31)).toBe(true);
    expect(out(200, 50 - 31)).toBe(true);
    expect(out(100 + 303 + 31, 100)).toBe(true);
    expect(out(100 - 31, 100)).toBe(true);
    // Столбцы: таблица сомкнута по ширине.
    expect(pulledOut(t, frame, "columns", 0, 1, { x: 100 + 203 + 31, y: 60 }, 30)).toBe(true);
    expect(pulledOut(t, frame, "columns", 0, 1, { x: 100 + 203 + 29, y: 60 }, 30)).toBe(false);
  });
});

describe("строки и столбцы, отпущенные на другую таблицу, встают в неё, как в Keynote", () => {
  it("строка встаёт на место вставки со своим видом и высотой; узкая цель растёт по ширине", () => {
    const target = filled(2, 2); // столбцы 100, 101
    const piece = extractLines(filled(4, 3), "rows", 1, 1)!.piece; // «1,0 1,1 1,2», высота 41
    const out = insertLinesInto(target, piece, "rows", 1)!;
    expect(grid(out)).toEqual([
      ["0,0", "0,1", ""],
      ["1,0", "1,1", "1,2"],
      ["1,0", "1,1", ""],
    ]);
    expect(out.rows.map((r) => r.height)).toEqual([40, 41, 41]);
    expect(out.columns).toEqual([100, 101, 102]);
  });

  it("узкая строка в широкую таблицу — справа пустые ячейки", () => {
    const piece = extractLines(filled(3, 2), "rows", 2, 1)!.piece;
    const out = insertLinesInto(filled(1, 3), piece, "rows", 1)!;
    expect(grid(out)).toEqual([
      ["0,0", "0,1", "0,2"],
      ["2,0", "2,1", ""],
    ]);
    expect(out.columns).toEqual([100, 101, 102]);
  });

  it("столбец встаёт со своей шириной; цель с меньшим числом строк растёт вниз", () => {
    const piece = extractLines(filled(3, 2), "columns", 1, 1)!.piece; // ширина 101
    const out = insertLinesInto(filled(2, 2), piece, "columns", 0)!;
    expect(grid(out)).toEqual([
      ["0,1", "0,0", "0,1"],
      ["1,1", "1,0", "1,1"],
      ["2,1", "", ""],
    ]);
    expect(out.columns).toEqual([101, 100, 101]);
    expect(out.rows.map((r) => r.height)).toEqual([40, 41, 42]);
  });

  it("формулы: ссылки внутри вставленного едут с ним, ссылки цели сдвигаются", () => {
    let src = filled(3, 2);
    src = setCellText(src, 1, 1, "=A2*2");
    const piece = extractLines(src, "rows", 1, 1)!.piece; // «=A1*2»
    let target = filled(3, 2);
    target = setCellText(target, 0, 1, "=A3");
    const out = insertLinesInto(target, piece, "rows", 2)!;
    expect(grid(out)[2][1]).toBe("=A3*2");
    expect(grid(out)[0][1]).toBe("=A4");
  });

  it("место вставки, разрезающее объединённую ячейку, или мимо таблицы — нельзя", () => {
    const piece = extractLines(filled(3, 2), "rows", 1, 1)!.piece;
    const merged = mergeCells(filled(3, 2), { row: 0, col: 0, rowEnd: 1, colEnd: 0 });
    expect(insertLinesInto(merged, piece, "rows", 1)).toBeNull();
    expect(insertLinesInto(merged, piece, "rows", 2)).not.toBeNull();
    expect(insertLinesInto(merged, piece, "rows", 4)).toBeNull();
  });

  it("место вставки — ближайшая к указателю граница строк (столбцов) над таблицей; мимо таблицы — нет", () => {
    const t = filled(3, 2); // высоты 40, 41, 42; ширины 100, 101
    const frame = { x: 100, y: 50 };
    expect(dropIndex(t, frame, "rows", { x: 150, y: 50 + 15 })).toBe(0);
    expect(dropIndex(t, frame, "rows", { x: 150, y: 50 + 25 })).toBe(1);
    expect(dropIndex(t, frame, "rows", { x: 150, y: 50 + 120 })).toBe(3);
    expect(dropIndex(t, frame, "columns", { x: 100 + 160, y: 60 })).toBe(2);
    expect(dropIndex(t, frame, "rows", { x: 90, y: 60 })).toBeNull();
    expect(dropIndex(t, frame, "rows", { x: 150, y: 50 + 124 })).toBeNull();
    // Граница внутри объединённой ячейки не годится — ближайшая годная.
    const merged = mergeCells(t, { row: 0, col: 0, rowEnd: 1, colEnd: 0 });
    expect(dropIndex(merged, frame, "rows", { x: 150, y: 50 + 45 })).toBe(2);
  });
});
