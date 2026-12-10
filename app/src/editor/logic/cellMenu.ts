// Нижняя часть меню выбранных ячеек, как в Keynote: буфер обмена, «Переносить по словам», «Службы».
import type { MenuEntry } from "../ui/Popover";

export interface CellMenuState {
  /** В буфере есть что вставить. */
  canPaste: boolean;
  /** Все выбранные ячейки переносят слова. */
  wrap: boolean;
}

export interface CellMenuActions {
  cut(): void;
  copy(): void;
  paste(): void;
  pasteMatchStyle(): void;
  clearAll(): void;
  /** Включить (true) или выключить перенос по словам у выбранных ячеек. */
  toggleWrap(on: boolean): void;
}

export function cellClipboardMenu(s: CellMenuState, a: CellMenuActions): MenuEntry[] {
  return [
    { label: "Вырезать", onSelect: a.cut },
    { label: "Скопировать", onSelect: a.copy },
    { label: "Вставить", disabled: !s.canPaste, onSelect: a.paste },
    { label: "Вставить в текущем стиле", disabled: !s.canPaste, onSelect: a.pasteMatchStyle },
    { label: "Очистить все", onSelect: a.clearAll },
    "separator",
    { label: "Переносить по словам", checked: s.wrap, onSelect: () => a.toggleWrap(!s.wrap) },
    "separator",
    { label: "Службы", services: true },
  ];
}
