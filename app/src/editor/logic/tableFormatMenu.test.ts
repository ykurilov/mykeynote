import { describe, expect, it } from "vitest";

import { newTable } from "./table";
import { tableFormatMenu } from "./tableFormatMenu";

const t = { ...newTable(4, 3, { columnWidth: 100, rowHeight: 40 }), headerRows: 1, footerRows: 0 };
const yes = () => true;

describe("меню «Формат › Таблица»", () => {
  it("без выбранной таблицы все пункты серые", () => {
    const m = tableFormatMenu(null, yes);
    expect(Object.values(m.enabled).every((v) => v === false)).toBe(true);
    expect(m.enabled["table.addRowAbove"]).toBe(false);
    expect(m.enabled["table.headerRows.1"]).toBe(false);
    // Подпись прошлого выбора не остаётся: как у Keynote, пункты в единственном числе.
    expect(m.titles["table.addRowAbove"]).toBe("Добавить строку выше");
    expect(m.titles["table.deleteColumns"]).toBe("Удалить столбец");
  });

  it("строки и столбцы — подписи по выбору, доступность по команде", () => {
    const m = tableFormatMenu({ table: t, range: { row: 1, col: 0, rowEnd: 2, colEnd: 0 }, cells: true }, (c) => c !== "deleteColumns");
    expect(m.titles["table.addRowAbove"]).toBe("Добавить строки выше");
    expect(m.titles["table.addColumnAfter"]).toBe("Добавить столбец справа");
    expect(m.titles["table.deleteRows"]).toBe("Удалить строки");
    expect([m.enabled["table.addRowBelow"], m.enabled["table.deleteRows"], m.enabled["table.deleteColumns"]]).toEqual([true, true, false]);
  });

  it("число строк и столбцов заголовков и итогов — флажок у текущего, лишние числа серые", () => {
    const m = tableFormatMenu({ table: t, range: { row: 0, col: 0, rowEnd: 0, colEnd: 0 }, cells: true }, yes);
    expect(m.checked["table.headerRows.1"]).toBe(true);
    expect(m.checked["table.headerRows.0"]).toBe(false);
    expect(m.checked["table.footerRows.0"]).toBe(true);
    expect(m.checked["table.headerColumns.0"]).toBe(true);
    // 4 строки, 1 заголовок: итогов не больше 2 — строка тела остаётся (замер Keynote 02.12);
    // из 3 столбцов заголовками — не больше 2 (замер Keynote).
    expect([m.enabled["table.footerRows.2"], m.enabled["table.footerRows.3"]]).toEqual([true, false]);
    expect([m.enabled["table.headerColumns.2"], m.enabled["table.headerColumns.3"]]).toEqual([true, false]);
    // Замер Keynote 02.12: без итогов одна строка остаётся телом (из 4 строк заголовками — не больше 3).
    expect([m.enabled["table.headerRows.3"], m.enabled["table.headerRows.4"]]).toEqual([true, false]);
  });

  it("подогнать и «Выбрать» — при выбранных ячейках", () => {
    const cells = tableFormatMenu({ table: t, range: { row: 1, col: 1, rowEnd: 1, colEnd: 1 }, cells: true }, yes);
    expect([cells.enabled["table.fitRows"], cells.enabled["table.fitColumns"], cells.enabled["table.selectRow"], cells.enabled["table.selectColumn"]]).toEqual([true, true, true, true]);
    const whole = tableFormatMenu({ table: t, range: { row: 0, col: 0, rowEnd: 3, colEnd: 2 }, cells: false }, yes);
    expect(whole.enabled["table.selectRow"]).toBe(false);
  });
});
