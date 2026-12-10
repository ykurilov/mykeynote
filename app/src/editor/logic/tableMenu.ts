// Подписи меню выбранных ячеек, как в Keynote: число строк и столбцов в выборе
// решает «строку/строки», сортировка называет столбец по заголовку или букве.
import type { TableObject } from "../../bindings/TableObject";
import { cellPlainText, toGrid } from "./table";
import type { CellRange } from "./tableLook";
import { columnLabel } from "./tableRulers";

export type TableMenuCommand =
  | "addRowAbove"
  | "addRowBelow"
  | "addColumnBefore"
  | "addColumnAfter"
  | "deleteRows"
  | "deleteColumns"
  | "merge"
  | "unmerge"
  | "distributeRows"
  | "distributeColumns"
  | "sortAscending"
  | "sortDescending"
  | "toText";

const FIXED: Partial<Record<TableMenuCommand, string>> = {
  merge: "Объединить ячейки",
  unmerge: "Разъединить ячейки",
  distributeRows: "Выровнять высоту строк",
  distributeColumns: "Выровнять ширину столбцов",
  toText: "Преобразовать в текст",
};

/** Имя столбца для сортировки: текст его ячейки в строке заголовка, иначе буква. */
function columnName(t: TableObject, col: number): string {
  const slot = t.headerRows > 0 ? toGrid(t)[0]?.[col] : undefined;
  const head = slot && "cell" in slot ? cellPlainText(slot.cell).trim() : "";
  return head || columnLabel(col);
}

/** `sortCol` — столбец ячейки под мышкой: Keynote сортирует по нему, а не по первому столбцу выбора. */
export function tableMenuLabel(cmd: TableMenuCommand, t: TableObject, r: CellRange, sortCol = r.col): string {
  const rows = r.rowEnd > r.row;
  const cols = r.colEnd > r.col;
  switch (cmd) {
    case "addRowAbove":
      return rows ? "Добавить строки выше" : "Добавить строку выше";
    case "addRowBelow":
      return rows ? "Добавить строки ниже" : "Добавить строку ниже";
    case "addColumnBefore":
      return cols ? "Добавить столбцы слева" : "Добавить столбец слева";
    case "addColumnAfter":
      return cols ? "Добавить столбцы справа" : "Добавить столбец справа";
    case "deleteRows":
      return rows ? "Удалить строки" : "Удалить строку";
    case "deleteColumns":
      return cols ? "Удалить столбцы" : "Удалить столбец";
    case "sortAscending":
      return `Сортировать по возрастанию по «${columnName(t, sortCol)}»`;
    case "sortDescending":
      return `Сортировать по убыванию по «${columnName(t, sortCol)}»`;
    default:
      return FIXED[cmd] ?? cmd;
  }
}
