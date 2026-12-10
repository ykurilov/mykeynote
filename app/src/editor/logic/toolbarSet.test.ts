import { describe, expect, it, test } from "vitest";
import { DEFAULT_TOOLBAR, TOOLBAR_CATALOG, insertToolbarItem, isInToolbar, moveToolbarItem, normalizeToolbar, playStartSlide, removeToolbarItem, toolbarHint } from "./toolbarSet";

describe("набор панели инструментов, как у Keynote", () => {
  test("каталог — 48 объектов окна настройки Keynote в его порядке, набор по умолчанию — из каталога", () => {
    expect(TOOLBAR_CATALOG).toHaveLength(48);
    expect(TOOLBAR_CATALOG.slice(0, 3).map((i) => i.label)).toEqual(["Вид", "Масштаб", "Добавить слайд"]);
    expect(TOOLBAR_CATALOG.slice(-2).map((i) => i.label)).toEqual(["Пробел", "Адаптивный пробел"]);
    const ids = new Set(TOOLBAR_CATALOG.map((i) => i.id));
    expect(DEFAULT_TOOLBAR.items.every((id) => ids.has(id))).toBe(true);
    expect(DEFAULT_TOOLBAR.display).toBe("iconAndText");
  });

  test("обычная кнопка в панели одна: вставка уже стоящей переносит её", () => {
    const items = insertToolbarItem(["view", "zoom", "play"], "view", 3);
    expect(items).toEqual(["zoom", "play", "view"]);
    expect(insertToolbarItem(["view", "zoom"], "group", 1)).toEqual(["view", "group", "zoom"]);
  });

  test("пробелы можно ставить сколько угодно", () => {
    expect(insertToolbarItem(["flexSpace", "view"], "flexSpace", 2)).toEqual(["flexSpace", "view", "flexSpace"]);
    expect(isInToolbar(["flexSpace"], "flexSpace")).toBe(false);
    expect(isInToolbar(["view"], "view")).toBe(true);
  });

  test("перенос и удаление по месту", () => {
    expect(moveToolbarItem(["a", "b", "c"] as never, 0, 3)).toEqual(["b", "c", "a"]);
    expect(moveToolbarItem(["a", "b", "c"] as never, 2, 0)).toEqual(["c", "a", "b"]);
    expect(removeToolbarItem(["view", "zoom"], 0)).toEqual(["zoom"]);
  });

  test("набор из файла или от агента: неизвестное выброшено, повторы обычных кнопок убраны", () => {
    expect(normalizeToolbar({ items: ["view", "nope", "view", "space", "space"], display: "icon" })).toEqual({ items: ["view", "space", "space"], display: "icon" });
    expect(normalizeToolbar({ items: "x", display: "big" })).toEqual(DEFAULT_TOOLBAR);
    expect(normalizeToolbar(null)).toEqual(DEFAULT_TOOLBAR);
  });
});

describe("подсказки кнопок панели — подписи как у Keynote", () => {
  it("у «Фигуры» подсказка про перо, у вкладок инспектора — свои", () => {
    expect(toolbarHint("shape")).toBe("Добавить фигуру, линию или нарисовать «Пером»");
    expect(toolbarHint("text")).toBe("Добавить текстовый блок");
    expect(toolbarHint("format")).toBe("Формат и стиль");
  });
  it("у пробелов и масштаба подсказки нет", () => {
    expect(toolbarHint("space")).toBeUndefined();
    expect(toolbarHint("zoom")).toBeUndefined();
  });
});

describe("«Пуск» в панели, как у Keynote 14.5", () => {
  it("щелчок — с выбранного слайда, ⌥-щелчок — с первого", () => {
    expect(playStartSlide(false, "s2", "s1")).toBe("s2");
    expect(playStartSlide(true, "s2", "s1")).toBe("s1");
    expect(playStartSlide(false, null, "s1")).toBeUndefined();
    expect(playStartSlide(true, "s2", undefined)).toBe("s2");
  });
  it("подсказка — как у кнопки Keynote", () => {
    expect(toolbarHint("play")).toBe("Воспроизвести слайд‑шоу, начиная с выбранного слайда.");
  });
});
