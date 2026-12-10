import { describe, expect, it } from "vitest";

import type { TableObject } from "../../bindings/TableObject";
import {
  cellAt,
  cellText,
  cellRect,
  deleteColumn,
  deleteRow,
  insertColumn,
  insertRow,
  newTable,
  scaleTable,
  setCellText,
  tableSize,
} from "./table";

const t3x2 = (): TableObject =>
  newTable(3, 2, { columnWidth: 100, rowHeight: 40 });

describe("таблица", () => {
  it("новая таблица: строки, колонки, первая строка — заголовок", () => {
    const t = t3x2();
    expect(t.rows).toHaveLength(3);
    expect(t.columns).toEqual([100, 100]);
    expect(t.headerRows).toBe(1);
    expect(tableSize(t)).toEqual({ width: 200, height: 120 });
  });

  it("текст новой ячейки — по центру и посередине, как в новой таблице Keynote", () => {
    for (const t of [t3x2(), insertRow(t3x2(), 1), insertColumn(t3x2(), 1)])
      for (const row of t.rows)
        for (const c of row.cells) {
          expect(c.text.paragraphStyle.align).toBe("center");
          expect(c.text.verticalAlign).toBe("middle");
        }
  });

  it("добавить и удалить строку и колонку", () => {
    let t = insertRow(t3x2(), 1);
    expect(t.rows).toHaveLength(4);
    expect(t.rows[1].cells).toHaveLength(2);
    t = insertColumn(t, 2);
    expect(t.columns).toHaveLength(3);
    expect(t.rows.every((r) => r.cells.length === 3)).toBe(true);
    t = deleteColumn(t, 0);
    expect(t.columns).toHaveLength(2);
    t = deleteRow(t, 0);
    expect(t.rows).toHaveLength(3);
  });

  it("последнюю строку и колонку не удаляет", () => {
    const one = newTable(1, 1, { columnWidth: 100, rowHeight: 40 });
    expect(deleteRow(one, 0)).toBe(one);
    expect(deleteColumn(one, 0)).toBe(one);
  });

  it("удалили последнюю строку тела — заголовков меньше, тело остаётся, как у Keynote", () => {
    const t = { ...newTable(2, 1, { columnWidth: 100, rowHeight: 40 }), headerRows: 1 };
    const one = deleteRow(t, 1);
    expect([one.rows.length, one.headerRows]).toEqual([1, 0]);
    const both = { ...newTable(4, 1, { columnWidth: 100, rowHeight: 40 }), headerRows: 2, footerRows: 1 };
    const next = deleteRow(both, 2);
    expect([next.rows.length, next.headerRows, next.footerRows]).toEqual([3, 1, 1]);
    const footOnly = { ...newTable(2, 1, { columnWidth: 100, rowHeight: 40 }), headerRows: 0, footerRows: 1 };
    expect(deleteRow(footOnly, 0).footerRows).toBe(0);
  });

  it("новая строка копирует высоту и заливку соседней", () => {
    const t = t3x2();
    t.rows[2].height = 70;
    t.rows[2].cells[0].fill = { type: "solid", color: "#ff0000" };
    const t2 = insertRow(t, 3);
    expect(t2.rows[3].height).toBe(70);
    expect(t2.rows[3].cells[0].fill).toEqual({
      type: "solid",
      color: "#ff0000",
    });
    expect(t2.rows[3].cells[0].text.body.paragraphs[0].runs[0].text).toBe("");
  });

  it("ячейка под точкой и прямоугольник ячейки", () => {
    const t = t3x2();
    expect(cellAt(t, { x: 150, y: 50 })).toEqual({ row: 1, col: 1 });
    expect(cellAt(t, { x: 500, y: 50 })).toBeNull();
    expect(cellRect(t, 2, 1)).toEqual({
      x: 100,
      y: 80,
      width: 100,
      height: 40,
    });
  });

  it("растянуть таблицу под новую рамку", () => {
    const t = scaleTable(t3x2(), 400, 60);
    expect(t.columns).toEqual([200, 200]);
    expect(t.rows.map((r) => r.height)).toEqual([20, 20, 20]);
  });

  it("правка текста ячейки не трогает другие", () => {
    const t = setCellText(t3x2(), 0, 1, "Цена");
    expect(t.rows[0].cells[1].text.body.paragraphs[0].runs[0].text).toBe(
      "Цена",
    );
    expect(t.rows[0].cells[0].text.body.paragraphs[0].runs[0].text).toBe("");
  });
});

describe("абзацы в ячейке", () => {
  it("идут вплотную, как в Keynote: без отступов до и после абзаца", () => {
    for (const c of [cellText("a"), newTable(1, 1, { columnWidth: 100, rowHeight: 40 }).rows[0].cells[0].text])
      expect([c.paragraphStyle.spaceBefore, c.paragraphStyle.spaceAfter]).toEqual([0, 0]);
  });
});

describe("поля текста ячейки, как в Keynote", () => {
  it("у новой таблицы 4 пт, а строка в старой таблице берёт поля соседней ячейки", () => {
    expect(t3x2().rows[0].cells[0].text.insets).toEqual({ top: 4, right: 4, bottom: 4, left: 4 });
    const old = t3x2();
    const wide = { top: 8, right: 12, bottom: 8, left: 12 };
    old.rows.forEach((r) => r.cells.forEach((c) => (c.text.insets = wide)));
    expect(insertRow(old, 1).rows[1].cells[0].text.insets).toEqual(wide);
  });
});
