import { describe, expect, it } from "vitest";

import { newTable, setCellText } from "./table";
import { selectInTable } from "./tableSelect";

// 4 строки × 5 столбцов; в строке 1 значения в столбцах 1 и 3, в столбце 2 — в строках 0 и 2.
let t = newTable(4, 5, { columnWidth: 100, rowHeight: 40 });
t = setCellText(t, 1, 1, "а");
t = setCellText(t, 1, 3, "б");
t = setCellText(t, 0, 2, "в");
t = setCellText(t, 2, 2, "г");
const at = (row: number, col: number) => ({ row, col, rowEnd: row, colEnd: col });

describe("«Формат › Таблица › Выбрать», как в Keynote", () => {
  it("строку и столбец выбранных ячеек целиком", () => {
    expect(selectInTable(t, { row: 1, col: 2, rowEnd: 2, colEnd: 2 }, "row")).toEqual({ row: 1, col: 0, rowEnd: 2, colEnd: 4 });
    expect(selectInTable(t, at(1, 2), "column")).toEqual({ row: 0, col: 2, rowEnd: 3, colEnd: 2 });
  });

  it("первое и последнее значение в строке и столбце", () => {
    expect(selectInTable(t, at(1, 4), "firstInRow")).toEqual(at(1, 1));
    expect(selectInTable(t, at(1, 0), "lastInRow")).toEqual(at(1, 3));
    expect(selectInTable(t, at(3, 2), "firstInColumn")).toEqual(at(0, 2));
    expect(selectInTable(t, at(0, 2), "lastInColumn")).toEqual(at(2, 2));
  });

  it("всю область до первого или последнего значения — от выбранной ячейки", () => {
    expect(selectInTable(t, at(1, 4), "toFirstInRow")).toEqual({ row: 1, col: 1, rowEnd: 1, colEnd: 4 });
    expect(selectInTable(t, at(1, 0), "toLastInRow")).toEqual({ row: 1, col: 0, rowEnd: 1, colEnd: 3 });
    expect(selectInTable(t, at(3, 2), "toFirstInColumn")).toEqual({ row: 0, col: 2, rowEnd: 3, colEnd: 2 });
    expect(selectInTable(t, at(0, 2), "toLastInColumn")).toEqual({ row: 0, col: 2, rowEnd: 2, colEnd: 2 });
  });

  it("в строке нет значений — выбор не меняется", () => {
    expect(selectInTable(t, at(3, 1), "firstInRow")).toBeNull();
    expect(selectInTable(t, at(3, 1), "toLastInRow")).toBeNull();
  });
});
