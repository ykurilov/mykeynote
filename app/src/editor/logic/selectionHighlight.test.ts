import { describe, expect, it } from "vitest";
import { paragraphLineSlots, pieceOnSlot, selectionLines } from "./selectionHighlight";

describe("заливка неактивного выделения", () => {
  it("куски одной строки — одна полоса, между строками без просвета", () => {
    const lines = selectionLines([
      { x: 10, y: 0, width: 50, height: 20 },
      { x: 60, y: 2, width: 30, height: 16 },
      { x: 10, y: 40, width: 40, height: 20 },
    ]);
    expect(lines).toEqual([
      { x: 10, y: 0, width: 80, height: 20 },
      { x: 10, y: 20, width: 40, height: 40 },
    ]);
  });

  it("пустые прямоугольники не в счёт", () => {
    expect(selectionLines([{ x: 0, y: 0, width: 0, height: 0 }])).toEqual([]);
  });
});

describe("полоса выделения на всю высоту строки, как у Keynote", () => {
  // Абзац: верх строк 100, три строки по 40 (буквы 108…136), «После абзаца» 12 — низ 232.
  const lines = [0, 1, 2].map((k) => ({ x: 10, y: 108 + 40 * k, width: 200, height: 28 }));
  const slots = paragraphLineSlots(100, 232, lines);

  it("строка — от своего верха до верха следующей, последняя — вместе с «После абзаца»", () => {
    expect(slots).toEqual([
      { top: 100, bottom: 140 },
      { top: 140, bottom: 180 },
      { top: 180, bottom: 232 },
    ]);
  });

  it("слово посреди строки — полоса на весь шаг строки", () => {
    expect(pieceOnSlot({ x: 50, y: 110, width: 30, height: 24 }, lines, slots)).toEqual({ x: 50, y: 100, width: 30, height: 40 });
    expect(pieceOnSlot({ x: 50, y: 190, width: 30, height: 24 }, lines, slots)).toEqual({ x: 50, y: 180, width: 30, height: 52 });
  });

  it("строка в следующей колонке (выше) — низ по своим буквам", () => {
    const cols = [{ x: 10, y: 108, width: 100, height: 28 }, { x: 300, y: 8, width: 100, height: 28 }];
    expect(paragraphLineSlots(100, 140, cols)[0]).toEqual({ top: 100, bottom: 144 });
  });
});
