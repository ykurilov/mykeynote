import { describe, expect, test } from "vitest";
import type { TableObject } from "../../bindings/TableObject";
import { applyQuickFormula, quickFormulaForWholeTable } from "./quickFormula";
import { cellAtGrid, cellPlainText, newTable, setCellText } from "./table";
import { mergeCells } from "./tableMerge";

/** Таблица 5×3 с заголовком: B2:B4 и C2:C4 — числа, строка 5 пустая. */
function numbers() {
  let t = newTable(5, 3, { columnWidth: 100, rowHeight: 30 });
  for (let r = 1; r <= 3; r++) for (let c = 1; c <= 2; c++) t = setCellText(t, r, c, String(r * 10 + c));
  return t;
}
const fill = (t: TableObject, cells: [number, number, string][]) => cells.reduce((acc, [r, c, s]) => setCellText(acc, r, c, s), t);
const text = (t: TableObject, row: number, col: number) => {
  const c = cellAtGrid(t, row, col);
  return c ? cellPlainText(c.cell) : null;
};
const one = (row: number, col: number) => ({ row, col, rowEnd: row, colEnd: col });

describe("«Вставить › Формула», как в Keynote", () => {
  test("одна пустая ячейка под числами — формула по столбцу над ней до заголовка", () => {
    const r = applyQuickFormula(numbers(), one(4, 1), "sum")!;
    expect(text(r.table, 4, 1)).toBe("=SUM(B2:B4)");
    expect(r.selection).toEqual(one(4, 1));
  });

  test("над ячейкой пусто — берёт значения слева", () => {
    const t = fill(newTable(3, 4, { columnWidth: 100, rowHeight: 30 }), [[1, 1, "1"], [1, 2, "2"]]);
    expect(text(applyQuickFormula(t, one(1, 3), "max")!.table, 1, 3)).toBe("=MAX(B2:C2)");
  });

  test("числами считаются те же значения, что и у ядра: деньги, проценты, типографский минус", () => {
    const t = fill(newTable(6, 2, { columnWidth: 100, rowHeight: 30 }), [[1, 1, "$5"], [2, 1, "−5"], [3, 1, "40%"], [4, 1, "1 200,5 ₽"]]);
    expect(text(applyQuickFormula(t, one(5, 1), "sum")!.table, 5, 1)).toBe("=SUM(B2:B5)");
    // «1.000,50» ядро числом не читает (в русском разделитель тысяч — пробел) — формула над ним не идёт.
    const european = fill(newTable(4, 2, { columnWidth: 100, rowHeight: 30 }), [[1, 1, "1.000,50"], [2, 1, "7"]]);
    expect(text(applyQuickFormula(european, one(3, 1), "sum")!.table, 3, 1)).toBe("=SUM(B3)");
  });

  test("ряд в столбце — формула в ячейке сразу под ним, она и выбрана", () => {
    const r = applyQuickFormula(numbers(), { row: 1, col: 1, rowEnd: 3, colEnd: 1 }, "average")!;
    expect(text(r.table, 4, 1)).toBe("=AVERAGE(B2:B4)");
    expect(r.selection).toEqual(one(4, 1));
  });

  test("прямоугольник — по формуле под каждым столбцом", () => {
    const r = applyQuickFormula(numbers(), { row: 1, col: 1, rowEnd: 3, colEnd: 2 }, "product")!;
    expect([text(r.table, 4, 1), text(r.table, 4, 2)]).toEqual(["=PRODUCT(B2:B4)", "=PRODUCT(C2:C4)"]);
    expect(r.selection).toEqual({ row: 4, col: 1, rowEnd: 4, colEnd: 2 });
  });

  test("данные, пустая дыра, ещё данные: под выбором занято — новая строка сразу под ним, чужие данные не перепрыгиваем", () => {
    // B2:B3 выбраны, B4 — данные, B5 — пусто. Формула не уходит в B5 через B4.
    const t = fill(newTable(5, 2, { columnWidth: 100, rowHeight: 30 }), [[1, 1, "1"], [2, 1, "2"], [3, 1, "9"]]);
    const r = applyQuickFormula(t, { row: 1, col: 1, rowEnd: 2, colEnd: 1 }, "sum")!;
    expect(r.table.rows).toHaveLength(6);
    expect([text(r.table, 3, 1), text(r.table, 4, 1), text(r.table, 5, 1)]).toEqual(["=SUM(B2:B3)", "9", ""]);
  });

  test("выбор у нижнего края — строка добавляется, формула в ней", () => {
    const t = numbers();
    const r = applyQuickFormula(t, { row: 1, col: 1, rowEnd: 4, colEnd: 1 }, "sum")!;
    expect(r.table.rows).toHaveLength(6);
    expect(text(r.table, 5, 1)).toBe("=SUM(B2:B5)");
  });

  test("ряд в строке — формула справа; справа нет места — добавляется столбец", () => {
    const t = fill(newTable(3, 4, { columnWidth: 100, rowHeight: 30 }), [[1, 1, "1"], [1, 2, "2"]]);
    expect(text(applyQuickFormula(t, { row: 1, col: 1, rowEnd: 1, colEnd: 2 }, "count")!.table, 1, 3)).toBe("=COUNT(B2:C2)");
    const full = applyQuickFormula(t, { row: 1, col: 1, rowEnd: 1, colEnd: 3 }, "count")!;
    expect(full.table.columns).toHaveLength(5);
    expect(text(full.table, 1, 4)).toBe("=COUNT(B2:D2)");
    expect(full.selection).toEqual(one(1, 4));
  });

  test("пустая ячейка без значений рядом — формулы нет", () => {
    expect(applyQuickFormula(newTable(3, 3, { columnWidth: 100, rowHeight: 30 }), one(1, 1), "sum")).toBeNull();
  });

  test("таблица целиком — новая строка внизу и формула по телу каждого столбца, выбрана новая строка (кадр Keynote 02.12)", () => {
    const r = quickFormulaForWholeTable(numbers(), "sum")!;
    expect(r.table.rows).toHaveLength(6);
    expect([0, 1, 2].map((c) => text(r.table, 5, c))).toEqual(["=SUM(A2:A5)", "=SUM(B2:B5)", "=SUM(C2:C5)"]);
    expect(r.selection).toEqual({ row: 5, col: 0, rowEnd: 5, colEnd: 2 });
  });

  test("таблица целиком: строка итогов остаётся последней, заголовочный столбец без формулы, объединённые ячейки целы", () => {
    let t = { ...numbers(), footerRows: 1, headerColumns: 1 };
    t = fill(t, [[1, 0, "100"], [4, 1, "итог"]]);
    t = mergeCells(t, { row: 1, col: 2, rowEnd: 2, colEnd: 2 });
    const r = quickFormulaForWholeTable(t, "sum")!;
    expect(r.table.rows).toHaveLength(6);
    expect(r.table.footerRows).toBe(1);
    expect(text(r.table, 4, 0)).toBe("");
    expect([text(r.table, 4, 1), text(r.table, 4, 2)]).toEqual(["=SUM(B2:B4)", "=SUM(C2:C4)"]);
    expect(text(r.table, 5, 1)).toBe("итог");
    expect(cellAtGrid(r.table, 1, 2)!.cell.rowSpan).toBe(2);
  });

  test("таблица целиком: объединённая ячейка тела, заходящая в итоги, закрывает клетку новой строки — её не трогаем", () => {
    let t = { ...numbers(), footerRows: 1 };
    t = mergeCells(t, { row: 3, col: 2, rowEnd: 4, colEnd: 2 });
    const r = quickFormulaForWholeTable(t, "sum")!;
    expect(cellAtGrid(r.table, 4, 2)).toBeNull();
    expect(cellAtGrid(r.table, 3, 2)!.cell.rowSpan).toBe(3);
    expect(text(r.table, 4, 1)).toBe("=SUM(B2:B4)");
  });

  test("таблица без тела — null", () => {
    expect(quickFormulaForWholeTable({ ...numbers(), headerRows: 3, footerRows: 2 }, "sum")).toBeNull();
  });
});
