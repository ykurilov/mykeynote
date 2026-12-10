import { describe, expect, it } from "vitest";

import { hiddenToolbarSlots, type ToolbarSlot } from "./toolbarFit";

const slots: ToolbarSlot[] = [
  { id: "view", width: 52 },
  { id: "zoom", width: 66, hideRank: 1 },
  { id: "table", width: 60, hideRank: 3 },
  { id: "comment", width: 90, hideRank: 2 },
  { id: "format", width: 66 },
];
const total = 52 + 66 + 60 + 90 + 66;

describe("ужатие панели инструментов", () => {
  it("всё помещается — ничего не прячется и » нет", () => {
    expect(hiddenToolbarSlots(slots, total, 20)).toEqual([]);
  });

  it("не хватает — прячет по очереди Keynote с учётом места под »", () => {
    // Не хватает 26 пт и ещё 20 под »: «Масштаба» (66) хватает.
    expect(hiddenToolbarSlots(slots, total - 46, 20)).toEqual(["zoom"]);
    // Не хватает 30 + 20 под » = 70 > 66 — прячется и «Комментарий».
    expect(hiddenToolbarSlots(slots, total - 50, 20)).toEqual(["zoom", "comment"]);
    expect(hiddenToolbarSlots(slots, total - 60 - 66 - 90, 0)).toEqual(["zoom", "comment", "table"]);
  });

  it("кнопки без очереди не прячутся даже в очень узком окне", () => {
    expect(hiddenToolbarSlots(slots, 10, 20)).toEqual(["zoom", "comment", "table"]);
  });
});
