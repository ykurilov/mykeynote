import { describe, expect, it } from "vitest";

import type { CellFormat } from "../../bindings/CellFormat";
import type { Presentation } from "../../bindings/Presentation";
import { addToken, appendLiteral, CUSTOM_DEFAULT_NAME, documentCustomFormats, marksOf, newCustomFormat, removeToken, tokenLabel, tokenPalette } from "./customFormat";

describe("пользовательский формат ячейки", () => {
  it("новый формат: имя и первая плашка по типу, как у Keynote", () => {
    expect(newCustomFormat("number")).toEqual({ type: "custom", name: CUSTOM_DEFAULT_NAME, kind: "number", tokens: [{ type: "integer", thousands: true, digits: 1 }] });
    expect(newCustomFormat("text").tokens).toEqual([{ type: "cellText" }]);
  });

  it("подписи плашек", () => {
    expect(tokenLabel({ type: "integer", thousands: true, digits: 1 })).toBe("# ###");
    expect(tokenLabel({ type: "integer", thousands: false, digits: 3 })).toBe("000");
    expect(tokenLabel({ type: "decimals", places: 2, zeros: false })).toBe(",##");
    expect(tokenLabel({ type: "decimals", places: 3, zeros: true })).toBe(",000");
    expect(tokenLabel({ type: "scale", unit: "millions" })).toBe("M");
    expect(tokenLabel({ type: "cellText" })).toBe("Текст");
    expect(tokenLabel({ type: "space" })).toBe("–");
    // По региону документа, как у Keynote в Индонезии: «#.###» и «,##».
    const id = marksOf("1.234,0");
    expect([tokenLabel({ type: "integer", thousands: true, digits: 1 }, id), tokenLabel({ type: "decimals", places: 2, zeros: false }, id)]).toEqual(["#.###", ",##"]);
    expect(tokenLabel({ type: "decimals", places: 1, zeros: true }, marksOf("1,234.0"))).toBe(".0");
    expect(marksOf("непонятно").decimal).toBe(",");
  });

  it("набор плашек: у числа — целое, десятичные, разряд, валюта, пробел; у текста — текст и пробел", () => {
    expect(tokenPalette("number", "₽").map((p) => p.label)).toEqual(["Целое", "Десятичные знаки", "Разряд", "Валюта", "Пробел"]);
    expect(tokenPalette("number", "₽")[3].token).toEqual({ type: "currency", symbol: "₽" });
    expect(tokenPalette("text", "₽").map((p) => p.label)).toEqual(["Текст", "Пробел"]);
  });

  it("целое, десятичные и разряд — по одной плашке; десятичные встают после целого", () => {
    const int = { type: "integer", thousands: true, digits: 1 } as const;
    let t = addToken([{ type: "literal", text: "≈" }, int], { type: "integer", thousands: false, digits: 1 });
    expect(t).toHaveLength(2);
    t = addToken([int, { type: "space" }], { type: "decimals", places: 2, zeros: false });
    expect(t.map((x) => x.type)).toEqual(["integer", "decimals", "space"]);
    t = addToken(t, { type: "currency", symbol: "$" });
    expect(t.at(-1)).toEqual({ type: "currency", symbol: "$" });
    expect(removeToken(t, 1).map((x) => x.type)).toEqual(["integer", "space", "currency"]);
  });

  it("свой текст дописывается к последней текстовой плашке", () => {
    const t = appendLiteral(appendLiteral([{ type: "cellText" }], " шт"), ".");
    expect(t).toEqual([{ type: "cellText" }, { type: "literal", text: " шт." }]);
    expect(appendLiteral([], "")).toEqual([]);
  });

  it("форматы документа — по имени, без повторов", () => {
    const f = (name: string): CellFormat => ({ type: "custom", name, kind: "number", tokens: [] });
    const cell = (format?: CellFormat) => ({ format });
    const table = (cells: ReturnType<typeof cell>[]) => ({ content: { type: "table", rows: [{ cells }] } });
    const p = { slides: [{ objects: [table([cell(f("Б")), cell(f("А")), cell()])] }, { objects: [table([cell(f("Б"))]), { content: { type: "shape" } }] }] } as unknown as Presentation;
    expect(documentCustomFormats(p).map((x) => x.name)).toEqual(["Б", "А"]);
  });
});
