import { describe, expect, it } from "vitest";

import type { NamedListStyle } from "../../bindings/NamedListStyle";
import type { ParagraphStyle } from "../../bindings/ParagraphStyle";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import cases from "./listStyles.cases.json";
import { listPart, listStyleShown, withoutListPart } from "./listStyles";
import { resolveParagraphStyle } from "./textStyle";
import { testTheme } from "./testTheme";

const styles = cases.styles as NamedListStyle[];
const theme: Theme = { ...testTheme, listStyles: styles };
const bare: Theme = {
  ...theme,
  textStyles: Object.fromEntries(Object.keys(testTheme.textStyles).map((k) => [k, { charStyle: {}, paragraphStyle: {} }])) as unknown as Theme["textStyles"],
};
const box = (paragraphStyle: ParagraphStyle = {}): TextContent => ({
  body: { paragraphs: [{ runs: [{ text: "Один", style: {} }], style: {}, level: 0 }] },
  role: "textBox",
  charStyle: {},
  paragraphStyle,
  insets: { top: 4, right: 4, bottom: 4, left: 4 },
  columns: 1,
  columnGap: 18,
} as TextContent);

describe("стили списков", () => {
  it.each(cases.shown)("$why", ({ para, expect: want }) => {
    const p = para as ParagraphStyle;
    const resolved = resolveParagraphStyle(bare, box(), p);
    expect(listStyleShown(bare, resolved.listStyle, resolved)).toEqual(want);
  });

  it("стиль по имени даёт поля списка, свои поля объекта и абзаца — поверх", () => {
    const c = box({ listStyle: "С числами" });
    const p = resolveParagraphStyle(theme, c, {});
    expect([p.bullet.type, p.bulletIndent, p.textIndent, p.indentPerLevel]).toEqual(["numbered", 0, 70, 70]);
    expect(resolveParagraphStyle(theme, c, { textIndent: 30 }).textIndent).toBe(30);
    const bullet = resolveParagraphStyle(theme, c, { listStyle: "Пункт" });
    expect([bullet.bullet, bullet.textIndent, bullet.bulletSize]).toEqual([{ type: "char", char: "•" }, 48, 1.23]);
  });

  it("поля списка отделяются от остальных", () => {
    const s: ParagraphStyle = { align: "center", bullet: { type: "none" }, textIndent: 18, listStyle: "Нет" };
    expect(listPart(s)).toEqual({ bullet: { type: "none" }, textIndent: 18 });
    expect(withoutListPart(s)).toEqual({ align: "center", listStyle: "Нет" });
  });
});
