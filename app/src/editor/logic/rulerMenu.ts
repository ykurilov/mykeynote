// Меню стрелки у буквы столбца и номера строки на линейках таблицы, как в Keynote:
// порядок, подписи и разделители — те же; у строки вместо сортировки — строки заголовков
// (только у первой строки тела и у строк заголовков, как в Keynote).
import type { MenuEntry } from "../ui/Popover";

export type RulerAxis = "columns" | "rows";

export interface RulerMenuState {
  /** Выбрано несколько столбцов (строк) — подписи во множественном числе. */
  many: boolean;
  /** Есть что сортировать (столбец). */
  canSort: boolean;
  /** Останется хотя бы один столбец (строка). */
  canRemove: boolean;
  /** Первая строка тела: «Добавить строку заголовков выше», «Преобразовать в строку заголовков». */
  canAddHeaderRowAbove: boolean;
  canConvertToHeaderRow: boolean;
  /** Строка заголовков: «Добавить строку заголовков ниже» вместо «Добавить строку ниже». */
  canAddHeaderRowBelow: boolean;
  /** Верхняя строка таблицы без заголовка: первым пунктом «Показать заголовок таблицы». */
  canShowTitle: boolean;
  /** В буфере есть что вставить. */
  canPaste: boolean;
  /** В выбранных ячейках есть содержимое («Очистить все»). */
  hasContent: boolean;
  /** Все выбранные ячейки переносят слова. */
  wrap: boolean;
}

export interface RulerMenuActions {
  sortAscending(): void;
  sortDescending(): void;
  addBefore(): void;
  addAfter(): void;
  addHeaderRowAbove(): void;
  addHeaderRowBelow(): void;
  convertToHeaderRow(): void;
  remove(): void;
  fit(): void;
  cut(): void;
  copy(): void;
  paste(): void;
  pasteMatchStyle(): void;
  clearAll(): void;
  /** Включить (true) или выключить перенос по словам. */
  toggleWrap(on: boolean): void;
  /** Включить заголовок таблицы, как флажок «Заголовок» в инспекторе. */
  showTitle(): void;
}

export function rulerMenu(axis: RulerAxis, s: RulerMenuState, a: RulerMenuActions): MenuEntry[] {
  const tail: MenuEntry[] = [
    "separator",
    { label: "Вырезать", onSelect: a.cut },
    { label: "Скопировать", onSelect: a.copy },
    { label: "Вставить", disabled: !s.canPaste, onSelect: a.paste },
    { label: "Вставить в текущем стиле", disabled: !s.canPaste, onSelect: a.pasteMatchStyle },
    { label: "Очистить все", disabled: !s.hasContent, onSelect: a.clearAll },
    "separator",
    { label: "Переносить по словам", checked: s.wrap, onSelect: () => a.toggleWrap(!s.wrap) },
  ];
  if (axis === "columns")
    return [
      { label: "По возрастанию", disabled: !s.canSort, onSelect: a.sortAscending },
      { label: "По убыванию", disabled: !s.canSort, onSelect: a.sortDescending },
      "separator",
      { label: s.many ? "Добавить столбцы слева" : "Добавить столбец слева", onSelect: a.addBefore },
      { label: s.many ? "Добавить столбцы справа" : "Добавить столбец справа", onSelect: a.addAfter },
      "separator",
      { label: s.many ? "Удалить столбцы" : "Удалить столбец", disabled: !s.canRemove, onSelect: a.remove },
      "separator",
      { label: "Подогнать ширину под размер содержимого", onSelect: a.fit },
      ...tail,
    ];
  return [
    ...(s.canShowTitle ? [{ label: "Показать заголовок таблицы", onSelect: a.showTitle }, "separator" as const] : []),
    { label: s.many ? "Добавить строки выше" : "Добавить строку выше", onSelect: a.addBefore },
    s.canAddHeaderRowBelow
      ? { label: "Добавить строку заголовков ниже", onSelect: a.addHeaderRowBelow }
      : { label: s.many ? "Добавить строки ниже" : "Добавить строку ниже", onSelect: a.addAfter },
    ...(s.canAddHeaderRowAbove ? [{ label: "Добавить строку заголовков выше", onSelect: a.addHeaderRowAbove }] : []),
    ...(s.canConvertToHeaderRow ? [{ label: "Преобразовать в строку заголовков", onSelect: a.convertToHeaderRow }] : []),
    "separator",
    { label: s.many ? "Удалить строки" : "Удалить строку", disabled: !s.canRemove, onSelect: a.remove },
    "separator",
    { label: "Подогнать высоту под размер содержимого", onSelect: a.fit },
    ...tail,
  ];
}
