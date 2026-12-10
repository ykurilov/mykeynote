// Пункты «Формат › Таблица», как в Keynote: строки и столбцы рядом с выбором,
// число строк и столбцов заголовков и итогов, «Подогнать», «Выбрать».
import type { MenuId } from "../../core/menu";
import type { TableObject } from "../../bindings/TableObject";
import { setHeaderCount, type CellRange, type HeaderPart } from "./tableLook";
import { tableMenuLabel, type TableMenuCommand } from "./tableMenu";
import type { TableSelectKind } from "./tableSelect";

/** Пункт, команда и подпись без выбора (как в строке меню). */
export const LINE_ITEMS: [MenuId, TableMenuCommand, string][] = [
  ["table.addRowAbove", "addRowAbove", "Добавить строку выше"],
  ["table.addRowBelow", "addRowBelow", "Добавить строку ниже"],
  ["table.addColumnBefore", "addColumnBefore", "Добавить столбец слева"],
  ["table.addColumnAfter", "addColumnAfter", "Добавить столбец справа"],
  ["table.deleteRows", "deleteRows", "Удалить строку"],
  ["table.deleteColumns", "deleteColumns", "Удалить столбец"],
];

export const HEADER_PARTS: HeaderPart[] = ["headerRows", "headerColumns", "footerRows"];
export const HEADER_COUNTS = [0, 1, 2, 3, 4, 5] as const;
export const headerItem = (part: HeaderPart, n: number) => `table.${part}.${n}` as MenuId;

export const SELECT_ITEMS: [MenuId, TableSelectKind][] = [
  ["table.selectRow", "row"],
  ["table.selectColumn", "column"],
  ["table.selectFirstInRow", "firstInRow"],
  ["table.selectLastInRow", "lastInRow"],
  ["table.selectFirstInColumn", "firstInColumn"],
  ["table.selectLastInColumn", "lastInColumn"],
  ["table.selectToFirstInRow", "toFirstInRow"],
  ["table.selectToLastInRow", "toLastInRow"],
  ["table.selectToFirstInColumn", "toFirstInColumn"],
  ["table.selectToLastInColumn", "toLastInColumn"],
];

export interface TableMenuTarget {
  table: TableObject;
  range: CellRange;
  /** Выбраны ячейки, а не таблица целиком. */
  cells: boolean;
}

/** Доступность, подписи и флажки пунктов; `can` — можно ли выполнить команду таблицы сейчас. */
export function tableFormatMenu(t: TableMenuTarget | null, can: (cmd: TableMenuCommand) => boolean) {
  const enabled: Partial<Record<MenuId, boolean>> = {};
  const titles: Partial<Record<MenuId, string>> = {};
  const checked: Partial<Record<MenuId, boolean>> = {};
  for (const [id, cmd, plain] of LINE_ITEMS) {
    enabled[id] = !!t && can(cmd);
    titles[id] = t ? tableMenuLabel(cmd, t.table, t.range) : plain;
  }
  for (const part of HEADER_PARTS)
    for (const n of HEADER_COUNTS) {
      const id = headerItem(part, n);
      enabled[id] = !!t && setHeaderCount(t.table, part, n)[part] === n;
      checked[id] = !!t && t.table[part] === n;
    }
  enabled["table.fitRows"] = !!t;
  enabled["table.fitColumns"] = !!t;
  for (const [id] of SELECT_ITEMS) enabled[id] = !!t && t.cells;
  return { enabled, titles, checked };
}
