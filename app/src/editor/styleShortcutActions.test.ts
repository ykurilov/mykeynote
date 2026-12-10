// F1–F8 в редакторе и пункты «Сочетание клавиш»: команда setStyleShortcut и выбор стиля тем же путём, что в окнах стилей.
import { afterEach, describe, expect, it, vi } from "vitest";

const calls: string[] = [];
let selected: { text?: boolean }[] = [];
let editing = false;
vi.mock("./actions", () => ({
  execute: async (c: unknown) => void calls.push(`execute ${JSON.stringify(c)}`),
  selectedObjects: () => selected,
  objectText: (o: { text?: boolean }) => (o.text ? {} : undefined),
}));
vi.mock("./paragraphStyleActions", () => ({
  chooseParagraphStyle: (n: string) => void calls.push(`paragraph ${n}`),
  chooseCharStyle: (n: string | null) => void calls.push(`char ${n}`),
}));
vi.mock("./listStyleActions", () => ({ chooseListStyle: (n: string) => void calls.push(`list ${n}`) }));
vi.mock("./ui/textEditing", () => ({ textEditing: { active: () => editing } }));

import type { Theme } from "../bindings/Theme";
import { useDocument } from "../core/store";
import { testTheme } from "./logic/testTheme";
import { applyStyleShortcut, setStyleShortcut, styleShortcutMenuFor } from "./styleShortcutActions";

const theme: Theme = {
  ...testTheme,
  styleShortcuts: [
    { key: 1, kind: "paragraph", style: "Заголовок" },
    { key: 2, kind: "character", style: "Жирный" },
    { key: 3, kind: "list", style: "Пункт" },
  ],
};
useDocument.setState({ presentation: { theme, slides: [] } as never });

afterEach(() => {
  calls.length = 0;
  selected = [];
  editing = false;
});

describe("клавиша стиля применяет стиль своего вида", () => {
  it("к выбранному блоку с текстом", () => {
    selected = [{ text: true }];
    expect([1, 2, 3].map(applyStyleShortcut)).toEqual([true, true, true]);
    expect(calls).toEqual(["paragraph Заголовок", "char Жирный", "list Пункт"]);
  });

  it("к тексту в поле ввода", () => {
    editing = true;
    expect(applyStyleShortcut(2)).toBe(true);
    expect(calls).toEqual(["char Жирный"]);
  });

  it("свободная клавиша или выбранное не текст — ничего", () => {
    selected = [{ text: true }];
    expect(applyStyleShortcut(5)).toBe(false);
    selected = [{}];
    expect(applyStyleShortcut(1)).toBe(false);
    selected = [];
    expect(applyStyleShortcut(1)).toBe(false);
    expect(calls).toEqual([]);
  });
});

describe("«Сочетание клавиш» меняет клавишу командой setStyleShortcut", () => {
  it("клавиша и «Нет»", () => {
    setStyleShortcut("list", "Пункт", 4);
    setStyleShortcut("list", "Пункт", null);
    expect(calls).toEqual([
      `execute ${JSON.stringify({ type: "setStyleShortcut", kind: "list", style: "Пункт", key: 4 })}`,
      `execute ${JSON.stringify({ type: "setStyleShortcut", kind: "list", style: "Пункт" })}`,
    ]);
  });

  it("пункт подменю по теме окна", () => {
    const last = styleShortcutMenuFor(theme, "paragraph", "Основной текст").at(-1) as { items: { label: string; disabled?: boolean; onSelect: () => void }[] };
    expect(last.items[1]).toBe("separator");
    expect(last.items[2].disabled).toBe(true);
    last.items[9].onSelect();
    expect(calls).toEqual([`execute ${JSON.stringify({ type: "setStyleShortcut", kind: "paragraph", style: "Основной текст", key: 8 })}`]);
  });
});
