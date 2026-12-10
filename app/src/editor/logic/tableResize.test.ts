import { describe, expect, it } from "vitest";

import { newTable } from "./table";
import { distributeColumns, distributeRows, resizedColumn, resizedRow, MIN_CELL_SIZE } from "./tableResize";
import { tableRulers } from "./tableRulers";

const t = newTable(3, 3, { columnWidth: 100, rowHeight: 40 });
const frame = { x: 100, y: 50, width: 300, height: 120, rotation: 0 };

describe("размер столбцов и строк мышью, как в Keynote", () => {
  it("на линейках есть границы справа от каждой буквы и под каждым номером — в точках экрана", () => {
    const r = tableRulers(t, frame, 0.5, null)!;
    expect(r.columnDividers).toEqual([
      { index: 0, x: 100 },
      { index: 1, x: 150 },
      { index: 2, x: 200 },
    ]);
    expect(r.rowDividers).toEqual([
      { index: 0, y: 45 },
      { index: 1, y: 65 },
      { index: 2, y: 85 },
    ]);
  });

  it("протяжка границы меняет только свой столбец или строку", () => {
    const wide = resizedColumn(t, 1, 100, 35);
    expect(wide.columns).toEqual([100, 135, 100]);
    const tall = resizedRow(t, 2, 40, -10);
    expect(tall.rows.map((r) => r.height)).toEqual([40, 40, 30]);
  });

  it("столбец и строку не сжать до нуля", () => {
    expect(resizedColumn(t, 0, 100, -500).columns[0]).toBe(MIN_CELL_SIZE);
    expect(resizedRow(t, 0, 40, -500).rows[0].height).toBe(MIN_CELL_SIZE);
  });
});

describe("«Выровнять высоту строк» и «Выровнять ширину столбцов»", () => {
  const uneven = { ...t, columns: [50, 100, 150], rows: t.rows.map((r, i) => ({ ...r, height: [20, 40, 90][i] })) };

  it("выбранные строки и столбцы делят свой общий размер поровну, остальные не меняются", () => {
    expect(distributeRows(uneven, [1, 2]).rows.map((r) => r.height)).toEqual([20, 65, 65]);
    expect(distributeColumns(uneven, [0, 1]).columns).toEqual([75, 75, 150]);
  });

  it("вся таблица: размер таблицы не меняется", () => {
    expect(distributeRows(uneven, [0, 1, 2]).rows.map((r) => r.height)).toEqual([50, 50, 50]);
    expect(distributeColumns(uneven, [0, 1, 2]).columns).toEqual([100, 100, 100]);
  });
});
