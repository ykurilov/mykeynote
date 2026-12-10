// Окно «Сочетания клавиш»: строки приходят из меню (`editor_shortcuts`),
// здесь — поиск и группы по меню.
export type Shortcut = { menu: string; item: string; keys: string };
export type ShortcutGroup = { menu: string; rows: Shortcut[] };

export function filterShortcuts(list: Shortcut[], query: string): Shortcut[] {
  const q = query.trim().toLowerCase();
  if (!q) return list;
  return list.filter((s) => s.item.toLowerCase().includes(q) || s.menu.toLowerCase().includes(q));
}

export function groupShortcuts(list: Shortcut[]): ShortcutGroup[] {
  const groups = new Map<string, Shortcut[]>();
  for (const s of list) groups.set(s.menu, [...(groups.get(s.menu) ?? []), s]);
  return [...groups].map(([menu, rows]) => ({ menu, rows }));
}
