// «Сочетание клавиш» стилей: пункт подменю меняет клавишу командой setStyleShortcut,
// а F1–F8 в редакторе выбирают стиль тем же путём, что щелчок по нему в окне стилей.
import type { StyleKind } from "../bindings/StyleKind";
import type { Theme } from "../bindings/Theme";
import { useDocument } from "../core/store";
import { execute, objectText, selectedObjects } from "./actions";
import { chooseListStyle } from "./listStyleActions";
import { styleShortcutMenu, styleShortcutOf } from "./logic/styleShortcuts";
import { chooseCharStyle, chooseParagraphStyle } from "./paragraphStyleActions";
import type { MenuEntry } from "./ui/Popover";
import { textEditing } from "./ui/textEditing";

export function setStyleShortcut(kind: StyleKind, style: string, key: number | null) {
  void execute({ type: "setStyleShortcut", kind, style, ...(key === null ? {} : { key }) });
}

/** Конец меню «>» стиля: разделитель и «Сочетание клавиш» по теме окна стилей. */
export function styleShortcutMenuFor(theme: Theme, kind: StyleKind, style: string): MenuEntry[] {
  return styleShortcutMenu(theme, kind, style, (key) => setStyleShortcut(kind, style, key));
}

/** F1–F8: стиль клавиши ложится на текст в поле ввода или на выбранные блоки с текстом. false — ничего не сделано. */
export function applyStyleShortcut(key: number): boolean {
  const theme = useDocument.getState().presentation?.theme;
  const shortcut = theme && styleShortcutOf(theme, key);
  if (!shortcut) return false;
  if (!textEditing.active() && !selectedObjects().some((o) => objectText(o))) return false;
  if (shortcut.kind === "paragraph") chooseParagraphStyle(shortcut.style);
  else if (shortcut.kind === "character") chooseCharStyle(shortcut.style);
  else chooseListStyle(shortcut.style);
  return true;
}
