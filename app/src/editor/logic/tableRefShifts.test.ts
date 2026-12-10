// Вставка, удаление и сортировка строк в таблице двигают ссылки «Имя::B2» на неё из
// других таблиц слайда: команда правки таблицы уходит в ядро вместе с командой сдвига.
import { describe, expect, it } from "vitest";
import type { Command } from "../../bindings/Command";
import type { TableObject } from "../../bindings/TableObject";
import { deleteRow, insertColumn, insertRow, newTable, setCellText, updateCell } from "./table";
import { addHeaderRowAbove } from "./tableHeaderRows";
import { sortRows } from "./tableSort";
import { withTableShifts as shifted } from "./tableRefShifts";

const withTableShifts = (c: Command) => shifted(c).command;

const table = (): TableObject => {
  let t = newTable(3, 2, { columnWidth: 100, rowHeight: 40 });
  for (const [r, text] of ["3", "1", "2"].entries()) t = setCellText(t, r, 0, text);
  return t;
};

const update = (t: TableObject, id = "t"): Command => ({
  type: "updateObjects",
  slide: "s",
  objects: [{ id, frame: { x: 0, y: 0, width: 200, height: 120, rotation: 0 }, content: { type: "table", ...t } } as never],
});

const shiftsOf = (c: Command) => (c.type === "batch" ? c.commands.filter((x) => x.type === "shiftTableReferences") : []);

describe("сдвиг ссылок из других таблиц слайда", () => {
  it("вставленная строка добавляет к правке таблицы команду сдвига", () => {
    const sent = withTableShifts(update(insertRow(table(), 1)));
    expect(sent.type).toBe("batch");
    if (sent.type !== "batch") return;
    expect(sent.commands[0].type).toBe("updateObjects");
    expect(sent.commands[1]).toEqual({ type: "shiftTableReferences", slide: "s", table: "t", shifts: [{ kind: "insertRow", at: 1 }] });
  });

  it("несколько правок подряд — все сдвиги по порядку, внутри пачки — сразу за правкой", () => {
    const t = deleteRow(insertColumn(insertRow(table(), 0), 1), 3);
    const sent = withTableShifts({ type: "batch", label: "Добавить строку", commands: [update(t)] });
    expect(sent.type === "batch" && sent.label).toBe("Добавить строку");
    expect(shiftsOf(sent)[0]).toMatchObject({ shifts: [{ kind: "insertRow", at: 0 }, { kind: "insertColumn", at: 1 }, { kind: "deleteRow", at: 3 }] });
  });

  it("сортировка и строка заголовков тоже двигают", () => {
    expect(shiftsOf(withTableShifts(update(sortRows(table(), 0, true))))[0]).toMatchObject({ shifts: [{ kind: "rows", moved: [0, 2, 1] }] });
    expect(shiftsOf(withTableShifts(update(addHeaderRowAbove(table(), 1))))[0]).toMatchObject({ shifts: [{ kind: "insertRow", at: 1 }] });
  });

  it("правка без вставки и удаления — команда как была", () => {
    const c = update(updateCell(table(), 0, 0, (cell) => ({ ...cell, noWrap: true })));
    expect(withTableShifts(c)).toBe(c);
  });

  it("одна правка сдвигает один раз: копию, принятую ядром, второй раз не двигаем", () => {
    const c = update(insertRow(table(), 1));
    const first = shifted(c);
    expect(shiftsOf(first.command)).toHaveLength(1);
    first.sent();
    expect(withTableShifts(c)).toBe(c);
    expect(withTableShifts(update(updateCell(insertRow(table(), 1), 0, 0, (x) => x)))).not.toBe(c);
  });

  it("правка, не дошедшая до ядра, при повторе двигает ссылки снова", () => {
    const c = update(insertRow(table(), 1));
    expect(shiftsOf(withTableShifts(c))).toHaveLength(1);
    expect(shiftsOf(withTableShifts(c))).toHaveLength(1);
  });

  it("правка без своей подписи отменяется по имени действия", () => {
    const label = (t: TableObject) => {
      const c = withTableShifts(update(t));
      return c.type === "batch" ? c.label : null;
    };
    expect(label(insertRow(table(), 1))).toBe("добавление строки");
    expect(label(deleteRow(table(), 1))).toBe("удаление строки");
    expect(label(insertColumn(table(), 1))).toBe("добавление столбца");
    expect(label(sortRows(table(), 0, true))).toBe("сортировку");
    expect(label(deleteRow(insertRow(table(), 0), 2))).toBe("изменение таблицы");
  });

  it("метка не уходит в ядро вместе с таблицей", () => {
    expect(JSON.parse(JSON.stringify(insertRow(table(), 1)))).toEqual(JSON.parse(JSON.stringify(insertRow(table(), 1))));
    expect(Object.keys(insertRow(table(), 1))).toEqual(Object.keys(table()));
  });
});
