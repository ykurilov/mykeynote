// «Сочетание клавиш» стилей, как у Keynote: подменю «Нет», F1–F8 в меню «>» стиля и клавиши F1–F8 в редакторе.
// Клавиша принадлежит одному стилю любого вида: у Keynote клавиша другого стиля в подменю серая.
import type { StyleKind } from "../../bindings/StyleKind";
import type { StyleShortcut } from "../../bindings/StyleShortcut";
import type { Theme } from "../../bindings/Theme";
import type { MenuEntry } from "../ui/Popover";

export const STYLE_SHORTCUT_KEYS = [1, 2, 3, 4, 5, 6, 7, 8] as const;

export function styleShortcutOf(theme: Theme, key: number): StyleShortcut | undefined {
  return theme.styleShortcuts?.find((s) => s.key === key);
}

/** Разделитель и подменю «Сочетание клавиш» в конце меню стиля («Нет», разделитель, F1–F8, как у Keynote); `set` получает клавишу 1–8 или null («Нет»). */
export function styleShortcutMenu(theme: Theme, kind: StyleKind, style: string, set: (key: number | null) => void): MenuEntry[] {
  const own = theme.styleShortcuts?.find((s) => s.kind === kind && s.style === style)?.key ?? null;
  const taken = (key: number) => {
    const s = styleShortcutOf(theme, key);
    return !!s && !(s.kind === kind && s.style === style);
  };
  return [
    "separator",
    {
      label: "Сочетание клавиш",
      items: [
        { label: "Нет", checked: own === null, onSelect: () => set(null) },
        "separator",
        ...STYLE_SHORTCUT_KEYS.map((key) => ({ label: `F${key}`, checked: own === key, disabled: taken(key), onSelect: () => set(key) })),
      ],
    },
  ];
}

/** То же подменю серым — у строки «Нет» стилей символов: это не стиль, клавишу ему не дать. */
export function disabledStyleShortcutMenu(): MenuEntry[] {
  return ["separator", { label: "Сочетание клавиш", disabled: true, items: [{ label: "Нет", disabled: true }] }];
}

/** Номер клавиши F1–F8 без модификаторов, иначе null. */
export function shortcutKeyOf(e: Pick<KeyboardEvent, "key" | "metaKey" | "ctrlKey" | "altKey" | "shiftKey">): number | null {
  if (e.metaKey || e.ctrlKey || e.altKey || e.shiftKey) return null;
  const m = /^F([1-8])$/.exec(e.key);
  return m ? Number(m[1]) : null;
}
