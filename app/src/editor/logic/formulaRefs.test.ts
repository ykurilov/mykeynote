// Ссылки формул едут за ячейками при вставке, удалении и сортировке строк,
// как в модели: общие случаи — fixtures/formulaShiftCases.json.
import { describe, expect, it } from "vitest";

import type { TableObject } from "../../bindings/TableObject";
import cases from "./fixtures/formulaShiftCases.json";
import { cellPlainText, deleteColumn, deleteRow, insertColumn, insertRow, newTable, setCellText } from "./table";
import { moveColumns, moveRows } from "./tableMove";
import { sortRows } from "./tableSort";

type Op = Record<string, number | [number, number, number]>;

/** Таблица после правки; перенос не прошёл — null. */
function run(t: TableObject, op: Op): TableObject | null {
  const [name, arg] = Object.entries(op)[0];
  // Перенос: [первая, сколько, место перед строкой (столбцом) до переноса].
  if (name === "moveRows") return moveRows(t, ...(arg as [number, number, number]));
  if (name === "moveColumns") return moveColumns(t, ...(arg as [number, number, number]));
  const at = arg as number;
  if (name === "insertRow") return insertRow(t, at);
  if (name === "deleteRow") return deleteRow(t, at);
  if (name === "insertColumn") return insertColumn(t, at);
  if (name === "deleteColumn") return deleteColumn(t, at);
  if (name === "sortRows") return sortRows(t, at, false);
  throw new Error(name);
}

describe("ссылки формул после правки таблицы совпадают с моделью", () => {
  it.each(cases.cases.map((c) => [c.name, c] as const))("%s", (_name, c) => {
    let t: TableObject = { ...newTable(c.rows.length, c.rows[0].length, { columnWidth: 100, rowHeight: 40 }), headerRows: c.header };
    c.rows.forEach((row, r) => row.forEach((s, col) => (t = setCellText(t, r, col, s))));
    const got = run(t, c.op as unknown as Op)?.rows.map((r) => r.cells.map(cellPlainText)) ?? null;
    expect(got).toEqual(c.expected);
  });
});
