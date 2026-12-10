import { describe, expect, it } from "vitest";

import type { TextContent } from "../../bindings/TextContent";
import { newTable, setCellText } from "./table";
import { growRowsToText } from "./tableFit";
import { mergeCells } from "./tableMerge";

/** Мерка: каждый абзац — 30 пт, ширина не важна. */
const measure = async (t: TextContent) => t.body.paragraphs.length * 30;

describe("строки дорастают под текст ячеек, как в Keynote", () => {
  it("строка растёт до самой высокой ячейки и не сжимается ниже заданной высоты", async () => {
    let t = newTable(2, 2, { columnWidth: 100, rowHeight: 40 });
    t = setCellText(t, 0, 1, "a\nb\nc");
    const ins = t.rows[0].cells[1].text.insets;
    const out = await growRowsToText(t, measure);
    expect(out.rows[0].height).toBe(Math.ceil(90 + ins.top + ins.bottom));
    expect(out.rows[1].height).toBe(40);
  });

  it("объединённая по высоте ячейка: недостающее добавляется последней строке, которую она закрывает", async () => {
    let t = newTable(3, 2, { columnWidth: 100, rowHeight: 40 });
    t = setCellText(t, 0, 0, "1\n2\n3\n4");
    t = mergeCells(t, { row: 0, col: 0, rowEnd: 1, colEnd: 0 });
    const ins = t.rows[0].cells[0].text.insets;
    const out = await growRowsToText(t, measure);
    expect(out.rows[0].height).toBe(40);
    expect(out.rows[1].height).toBe(Math.ceil(120 + ins.top + ins.bottom) - 40);
    expect(out.rows[2].height).toBe(40);
  });

  it("всё помещается — та же таблица", async () => {
    const t = newTable(2, 2, { columnWidth: 100, rowHeight: 40 });
    expect(await growRowsToText(t, async () => 5)).toBe(t);
  });

  it("при вводе мерится только редактируемая ячейка", async () => {
    let t = newTable(2, 2, { columnWidth: 100, rowHeight: 40 });
    t = setCellText(setCellText(t, 0, 0, "a\nb\nc"), 1, 1, "x\ny\nz");
    let calls = 0;
    const out = await growRowsToText(t, async (c) => (calls++, measure(c)), { row: 1, col: 1 });
    expect(calls).toBe(1);
    expect(out.rows[0].height).toBe(40);
    expect(out.rows[1].height).toBeGreaterThan(40);
  });
});
