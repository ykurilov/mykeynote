import { describe, expect, it } from "vitest";

import { newTable, setCellText } from "./table";
import { tableMenuLabel } from "./tableMenu";

const t = setCellText({ ...newTable(4, 3, { columnWidth: 100, rowHeight: 40 }), headerRows: 1 }, 0, 1, "Цена");
const one = { row: 1, col: 1, rowEnd: 1, colEnd: 1 };
const many = { row: 1, col: 0, rowEnd: 2, colEnd: 1 };

describe("подписи меню выбранных ячеек, как в Keynote", () => {
  it("одна ячейка — строка и столбец в единственном числе", () => {
    expect(["addRowAbove", "addRowBelow", "addColumnBefore", "addColumnAfter", "deleteRows", "deleteColumns"].map((c) => tableMenuLabel(c as never, t, one))).toEqual([
      "Добавить строку выше",
      "Добавить строку ниже",
      "Добавить столбец слева",
      "Добавить столбец справа",
      "Удалить строку",
      "Удалить столбец",
    ]);
  });

  it("несколько строк и столбцов — во множественном числе", () => {
    expect(["addRowAbove", "addRowBelow", "addColumnBefore", "addColumnAfter", "deleteRows", "deleteColumns"].map((c) => tableMenuLabel(c as never, t, many))).toEqual([
      "Добавить строки выше",
      "Добавить строки ниже",
      "Добавить столбцы слева",
      "Добавить столбцы справа",
      "Удалить строки",
      "Удалить столбцы",
    ]);
  });

  it("сортировка — по имени столбца из заголовка, без заголовка — по букве", () => {
    expect(tableMenuLabel("sortAscending", t, one)).toBe("Сортировать по возрастанию по «Цена»");
    expect(tableMenuLabel("sortDescending", t, { ...one, col: 2, colEnd: 2 })).toBe("Сортировать по убыванию по «C»");
    expect(tableMenuLabel("sortAscending", { ...t, headerRows: 0 }, one)).toBe("Сортировать по возрастанию по «B»");
  });

  it("выбрано несколько столбцов — сортировка по столбцу ячейки под мышкой", () => {
    expect(tableMenuLabel("sortAscending", t, many)).toBe("Сортировать по возрастанию по «A»");
    expect(tableMenuLabel("sortAscending", t, many, 1)).toBe("Сортировать по возрастанию по «Цена»");
  });

  it("остальные — постоянные подписи", () => {
    expect(tableMenuLabel("merge", t, many)).toBe("Объединить ячейки");
  });
});
