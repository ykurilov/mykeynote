import { describe, expect, it } from "vitest";
import { groupShortcuts, filterShortcuts } from "./shortcuts";

const list = [
  { menu: "Файл", item: "Сохранить…", keys: "⌘S" },
  { menu: "Формат", item: "Жирный", keys: "⌘B" },
  { menu: "Файл", item: "Открыть…", keys: "⌘O" },
];

describe("Сочетания клавиш", () => {
  it("группирует по меню в порядке первого появления", () => {
    expect(groupShortcuts(list).map((g) => [g.menu, g.rows.map((r) => r.item)])).toEqual([
      ["Файл", ["Сохранить…", "Открыть…"]],
      ["Формат", ["Жирный"]],
    ]);
  });
  it("ищет по названию команды и меню без учёта регистра", () => {
    expect(filterShortcuts(list, "жир").map((s) => s.item)).toEqual(["Жирный"]);
    expect(filterShortcuts(list, "ФАЙЛ").length).toBe(2);
    expect(filterShortcuts(list, "  ").length).toBe(3);
  });
});
