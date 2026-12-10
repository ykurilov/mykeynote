import { describe, expect, test } from "vitest";
import type { SlideObject } from "../../bindings/SlideObject";
import { mapSelectedTableTexts, selectionTexts } from "./selectionTexts";

const text = (s: string) => ({ body: { paragraphs: [{ runs: [{ text: s }] }] } });
const cell = (s: string) => ({ text: text(s), colSpan: 1, rowSpan: 1 });
const table = {
  id: "t",
  content: { type: "table", columns: [10, 10], rows: [{ cells: [cell("a"), cell("b")] }, { cells: [cell("c"), cell("d")] }] },
} as unknown as SlideObject;
const words = (ts: ReturnType<typeof selectionTexts>) => ts.map((t) => t.body.paragraphs[0].runs[0].text);

describe("тексты выделения для меню", () => {
  test("таблица без выбранных ячеек — все ячейки", () => {
    expect(words(selectionTexts([table], null))).toEqual(["a", "b", "c", "d"]);
  });
  test("выбранные ячейки — только они", () => {
    expect(words(selectionTexts([table], { object: "t", row: 0, col: 1, toRow: 1, toCol: 1 }))).toEqual(["b", "d"]);
  });

  test("правка выбранных ячеек — только их, без выбора — всех", () => {
    const up = (t: { body: { paragraphs: { runs: { text: string }[] }[] } }) => text(t.body.paragraphs[0].runs[0].text.toUpperCase());
    const after = (sel: Parameters<typeof mapSelectedTableTexts>[1]) => {
      const o = mapSelectedTableTexts(table, sel, up as never);
      return words(selectionTexts([o], null));
    };
    expect(after({ object: "t", row: 0, col: 1, toRow: 1, toCol: 1 })).toEqual(["a", "B", "c", "D"]);
    expect(after(null)).toEqual(["A", "B", "C", "D"]);
    expect(after({ object: "другая", row: 0, col: 0 })).toEqual(["A", "B", "C", "D"]);
  });
});
