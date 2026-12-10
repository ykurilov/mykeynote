import { describe, expect, it } from "vitest";

import type { TableCell } from "../../bindings/TableCell";
import { cellStyleOf, clearedCell, withCellStyle } from "./cellStyle";
import { newTable } from "./table";

const cell = (): TableCell => structuredClone(newTable(1, 1, { columnWidth: 100, rowHeight: 40 }).rows[0].cells[0]);

describe("стиль ячейки для «Скопировать/Вставить стиль»", () => {
  it("берёт заливку, начертание первого текста и выравнивание", () => {
    const c = cell();
    c.fill = { type: "solid", color: "#ff0000" };
    c.text.body.paragraphs = [{ runs: [{ text: "Apple", style: { bold: true, italic: true } }], style: { align: "right" }, level: 0 }];
    const s = cellStyleOf(c);
    expect(s.charStyle).toMatchObject({ bold: true, italic: true });
    expect(s.paragraphStyle.align).toBe("right");
    expect(s.fill).toEqual(c.fill);
  });

  it("вставка меняет вид, а текст ячейки оставляет", () => {
    const from = cell();
    from.text.body.paragraphs = [{ runs: [{ text: "Apple", style: { bold: true } }], style: { align: "right" }, level: 0 }];
    const to = cell();
    to.text.body.paragraphs = [{ runs: [{ text: "12", style: { underline: true } }], style: { align: "left" }, level: 0 }];
    const out = withCellStyle(to, cellStyleOf(from));
    const p = out.text.body.paragraphs[0];
    expect(p.runs.map((r) => r.text).join("")).toBe("12");
    expect({ ...out.text.charStyle, ...p.runs[0].style }).toMatchObject({ bold: true });
    expect({ ...out.text.charStyle, ...p.runs[0].style }.underline).not.toBe(true);
    expect({ ...out.text.paragraphStyle, ...p.style }.align).toBe("right");
  });
});

describe("«Правка › Очистить все» у ячейки", () => {
  it("убирает текст, заливку, формат и правила, объединение оставляет", () => {
    const c = cell();
    c.fill = { type: "solid", color: "#ff0000" };
    c.colSpan = 2;
    c.format = { type: "number" } as TableCell["format"];
    c.highlights = [];
    c.text.body.paragraphs = [{ runs: [{ text: "Apple", style: { bold: true } }], style: { align: "right" }, level: 0 }];
    const out = clearedCell(c);
    expect(out.text.body.paragraphs.flatMap((p) => p.runs.map((r) => r.text)).join("")).toBe("");
    expect(out.fill).toEqual({ type: "none" });
    expect(out.format).toBeUndefined();
    expect(out.highlights).toBeUndefined();
    expect(out.colSpan).toBe(2);
    expect(out).toEqual({ ...cell(), colSpan: 2 });
  });
});
