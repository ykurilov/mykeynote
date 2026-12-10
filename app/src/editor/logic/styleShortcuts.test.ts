import { describe, expect, it } from "vitest";

import type { Theme } from "../../bindings/Theme";
import { shortcutKeyOf, styleShortcutMenu, styleShortcutOf } from "./styleShortcuts";
import { testTheme } from "./testTheme";

const theme: Theme = {
  ...testTheme,
  styleShortcuts: [
    { key: 1, kind: "paragraph", style: "Заголовок" },
    { key: 3, kind: "list", style: "Пункт" },
  ],
};

type Item = { label: string; checked?: boolean; disabled?: boolean; onSelect?: () => void };
const sub = (entries: ReturnType<typeof styleShortcutMenu>) => {
  expect(entries[0]).toBe("separator");
  const last = entries.at(-1) as { label: string; items: (Item | "separator")[] };
  expect(last.label).toBe("Сочетание клавиш");
  // Как у Keynote: после «Нет» — разделитель, затем F1–F8.
  expect(last.items[1]).toBe("separator");
  return last.items.filter((i): i is Item => i !== "separator");
};

describe("подменю «Сочетание клавиш», как у Keynote", () => {
  it("«Нет», F1–F8; галочка у клавиши стиля, клавиши других стилей любого вида серые", () => {
    const items = sub(styleShortcutMenu(theme, "paragraph", "Заголовок", () => {}));
    expect(items.map((i) => i.label)).toEqual(["Нет", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8"]);
    expect(items.map((i) => i.checked)).toEqual([false, true, false, false, false, false, false, false, false]);
    expect(items.map((i) => !!i.disabled)).toEqual([false, false, false, true, false, false, false, false, false]);
  });

  it("у стиля без клавиши галочка у «Нет»; та же клавиша у стиля другого вида с тем же именем — чужая", () => {
    const items = sub(styleShortcutMenu(theme, "character", "Заголовок", () => {}));
    expect(items[0].checked).toBe(true);
    expect(items[1].disabled).toBe(true);
  });

  it("пункт передаёт клавишу, «Нет» — снятие", () => {
    const got: (number | null)[] = [];
    const items = sub(styleShortcutMenu(theme, "list", "Пункт", (k) => got.push(k)));
    items[5].onSelect?.();
    items[0].onSelect?.();
    expect(got).toEqual([5, null]);
  });
});

describe("клавиши F1–F8", () => {
  const key = (k: string, mods: Partial<KeyboardEvent> = {}) => ({ key: k, metaKey: false, ctrlKey: false, altKey: false, shiftKey: false, ...mods }) as KeyboardEvent;
  it("F1–F8 без модификаторов — номер, остальное — нет", () => {
    expect(shortcutKeyOf(key("F1"))).toBe(1);
    expect(shortcutKeyOf(key("F8"))).toBe(8);
    expect(shortcutKeyOf(key("F9"))).toBeNull();
    expect(shortcutKeyOf(key("F"))).toBeNull();
    expect(shortcutKeyOf(key("F2", { metaKey: true }))).toBeNull();
    expect(shortcutKeyOf(key("F2", { shiftKey: true }))).toBeNull();
  });
  it("стиль клавиши из темы", () => {
    expect(styleShortcutOf(theme, 3)).toEqual({ key: 3, kind: "list", style: "Пункт" });
    expect(styleShortcutOf(theme, 2)).toBeUndefined();
    expect(styleShortcutOf({ ...theme, styleShortcuts: undefined } as unknown as Theme, 1)).toBeUndefined();
  });
});
