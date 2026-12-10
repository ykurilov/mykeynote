import { describe, expect, it } from "vitest";

import { newTable } from "./table";
import { columnLabel, liftedPiece, tableRulers } from "./tableRulers";

const t = newTable(5, 4, { columnWidth: 216, rowHeight: 130 });
const frame = { x: 100, y: 50, width: 864, height: 650, rotation: 0 };

describe("линейки выбранной таблицы, как в Keynote", () => {
  it("буквы столбцов: A…Z, затем AA", () => {
    expect([0, 1, 25, 26, 27].map(columnLabel)).toEqual(["A", "B", "Z", "AA", "AB"]);
  });

  it("полоса букв над таблицей, полоса номеров слева, кружок на их пересечении — в точках экрана при любом масштабе", () => {
    const r = tableRulers(t, frame, 0.5, null)!;
    expect(r.columns.map((c) => [c.label, c.x, c.width])).toEqual([
      ["A", 50, 108],
      ["B", 158, 108],
      ["C", 266, 108],
      ["D", 374, 108],
    ]);
    expect(r.rows.map((c) => [c.label, c.y, c.height])).toEqual([
      ["1", 25, 65],
      ["2", 90, 65],
      ["3", 155, 65],
      ["4", 220, 65],
      ["5", 285, 65],
    ]);
    expect(r.columnBar).toEqual({ x: 50, y: 25 - 26.5, width: 432, height: 17 });
    expect(r.rowBar).toEqual({ x: 50 - 28.5, y: 25, width: 17, height: 325 });
    expect(r.grip).toEqual({ x: 50 - 20, y: 25 - 18 });
    // Кружки «‖» и «=»: за концом полосы букв и под полосой номеров, по их середине (замер Keynote).
    expect(r.addColumn).toEqual({ x: 50 + 432 + 19, y: 25 - 26.5 + 8.5 });
    expect(r.addRow).toEqual({ x: 50 - 28.5 + 8.5, y: 25 + 325 + 19 });
    expect(r.columns.some((c) => c.on) || r.rows.some((c) => c.on)).toBe(false);
  });

  it("выбранные ячейки подсвечивают свои столбцы и строки", () => {
    const r = tableRulers(t, frame, 1, { object: "t", row: 3, col: 1, toRow: 4, toCol: 2 })!;
    expect(r.columns.map((c) => c.on)).toEqual([false, true, true, false]);
    expect(r.rows.map((c) => c.on)).toEqual([false, false, false, true, true]);
    expect([...r.columns, ...r.rows].some((c) => c.whole)).toBe(false);
  });

  it("выбранная целая строка (столбец), как в Keynote: её номер залит целиком, буквы столбцов не подсвечены", () => {
    const rows = tableRulers(t, frame, 1, { object: "t", row: 2, col: 0, toRow: 2, toCol: 3 })!;
    expect(rows.rows.map((c) => c.whole)).toEqual([false, false, true, false, false]);
    expect(rows.columns.map((c) => c.on || c.whole)).toEqual([false, false, false, false]);
    const cols = tableRulers(t, frame, 1, { object: "t", row: 0, col: 1, toRow: 4, toCol: 2 })!;
    expect(cols.columns.map((c) => c.whole)).toEqual([false, true, true, false]);
    expect(cols.rows.every((c) => !c.on && !c.whole)).toBe(true);
  });

  it("пока строки тянут, их на линейке нет: номера остальных прежние, полоса и «=» смыкаются, подсветки нет", () => {
    const sel = { object: "t", row: 1, col: 0, toRow: 2, toCol: 3 };
    const r = tableRulers(t, frame, 0.5, sel, { axis: "rows", from: 1, count: 2 })!;
    expect(r.rows.filter((c) => !c.lifted).map((c) => [c.label, c.y, c.height])).toEqual([
      ["1", 25, 65],
      ["4", 90, 65],
      ["5", 155, 65],
    ]);
    expect(r.rows.map((c) => c.lifted)).toEqual([false, true, true, false, false]);
    // Место вставки — верх строки по старому номеру: перед «4» и в конце.
    expect([r.rows[3].y, r.rows[1].y]).toEqual([90, 90]);
    expect(r.rowBar.height).toBe(195);
    expect(r.addRow.y).toBe(25 + 195 + 19);
    expect(r.rowDividers.map((d) => d.index)).toEqual([0, 3, 4]);
    expect([...r.rows, ...r.columns].some((c) => c.on)).toBe(false);
    const c = tableRulers(t, frame, 0.5, null, { axis: "columns", from: 0, count: 1 })!;
    expect(c.columns.filter((x) => !x.lifted).map((x) => [x.label, x.x])).toEqual([
      ["B", 50],
      ["C", 158],
      ["D", 266],
    ]);
    expect(c.columnBar.width).toBe(324);
  });

  it("у повёрнутой таблицы линеек нет", () => {
    expect(tableRulers(t, { ...frame, rotation: 10 }, 1, null)).toBeNull();
  });

  it("призрак протяжки — кусок таблицы до подъёма и его ярлычок на линейке; у повёрнутой таблицы (Keynote её не поворачивает) нет ни того, ни другого", () => {
    expect(liftedPiece(t, frame, 0.5, { axis: "rows", from: 1, count: 2 })).toEqual({
      piece: { x: 50, y: 90, width: 432, height: 130 },
      tab: { x: 21.5, y: 90, width: 17, height: 130 },
    });
    expect(liftedPiece(t, frame, 0.5, { axis: "columns", from: 0, count: 1 })).toEqual({
      piece: { x: 50, y: 25, width: 108, height: 325 },
      tab: { x: 50, y: -1.5, width: 108, height: 17 },
    });
    expect(liftedPiece(t, { ...frame, rotation: 10 }, 0.5, { axis: "rows", from: 1, count: 1 })).toBeNull();
  });
});
