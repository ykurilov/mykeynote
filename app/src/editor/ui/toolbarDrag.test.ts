import { describe, expect, it } from "vitest";

import { DEFAULT_TOOLBAR, type ToolbarItemId } from "../logic/toolbarSet";
import { baseItems, droppedItems, insertionIndex, type ToolbarDrag } from "./toolbarDrag";

const items: ToolbarItemId[] = ["view", "zoom", "flexSpace", "play"];
const drag = (d: Partial<ToolbarDrag>): ToolbarDrag => ({ source: { kind: "palette", id: "group" }, id: "group", x: 0, y: 0, at: null, grab: { dx: 0, dy: 0, width: 0 }, ...d });

describe("перетаскивание в панель, как у Keynote", () => {
  it("место вставки — по центрам кнопок ряда", () => {
    expect(insertionIndex(5, [10, 30, 50])).toBe(0);
    expect(insertionIndex(35, [10, 30, 50])).toBe(2);
    expect(insertionIndex(99, [10, 30, 50])).toBe(3);
  });

  it("объект из окна встаёт на место; отпущенный мимо панели — ничего не меняет", () => {
    expect(droppedItems(items, drag({ at: 1 }), DEFAULT_TOOLBAR.items)).toEqual(["view", "group", "zoom", "flexSpace", "play"]);
    expect(droppedItems(items, drag({ at: null }), DEFAULT_TOOLBAR.items)).toEqual(items);
  });

  it("кнопка из панели переносится, а вынесенная за панель — убирается", () => {
    const fromRow = drag({ source: { kind: "toolbar", index: 0 }, id: "view" });
    expect(baseItems(items, fromRow)).toEqual(["zoom", "flexSpace", "play"]);
    expect(droppedItems(items, { ...fromRow, at: 3 }, DEFAULT_TOOLBAR.items)).toEqual(["zoom", "flexSpace", "play", "view"]);
    expect(droppedItems(items, fromRow, DEFAULT_TOOLBAR.items)).toEqual(["zoom", "flexSpace", "play"]);
  });

  it("набор по умолчанию заменяет весь ряд", () => {
    expect(droppedItems(items, drag({ source: { kind: "default" }, id: "default", at: 2 }), DEFAULT_TOOLBAR.items)).toEqual(DEFAULT_TOOLBAR.items);
  });
});
