// Первый текст в фигуре без текста получает стиль абзаца «Надпись», как у Keynote 14.5.
import { describe, expect, it } from "vitest";

import type { TextContent } from "../bindings/TextContent";
import type { Theme } from "../bindings/Theme";
import { newShapeObject } from "./logic/objects";
import { paragraphModified } from "./logic/paragraphStyleEdits";
import { resolveCharStyle, resolveParagraphStyle } from "./logic/textStyle";
import { testTheme } from "./logic/testTheme";
import { mapObjectTexts } from "./textFormat";

function shapeText(theme: Theme): TextContent {
  const shape = newShapeObject("roundedRectangle", { width: 1920, height: 1080 }, theme);
  let seen: TextContent | null = null;
  mapObjectTexts(shape, (t) => ((seen = t), t));
  return seen!;
}

describe("текст новой фигуры", () => {
  it("стиль «Надпись», по центру, посередине, без пунктов", () => {
    expect(shapeText(testTheme)).toMatchObject({ role: "label", verticalAlign: "middle", paragraphStyle: { styleName: "Надпись", align: "center", bullet: { type: "none" } } });
  });

  it("«Надпись» берёт стиль текста фигуры темы, хотя в списке стилей её нет, и без «*»", () => {
    const theme: Theme = {
      ...testTheme,
      textStyles: {
        ...testTheme.textStyles,
        shape: { charStyle: { fontSize: 22, fontWeight: 600 }, paragraphStyle: { align: "center", lineSpacing: 1, spaceBefore: 0, spaceAfter: 0, bullet: { type: "none" } } },
      },
    };
    const text = { ...shapeText(theme), body: { paragraphs: [{ runs: [{ text: "Абв", style: {} }], style: {}, level: 0 }] } } as TextContent;
    const para = text.body.paragraphs[0];
    expect(resolveCharStyle(theme, text, {}, para.style)).toMatchObject({ fontSize: 22, fontWeight: 600 });
    expect(resolveParagraphStyle(theme, text, para.style)).toMatchObject({ lineSpacing: 1, spaceAfter: 0 });
    expect(paragraphModified(theme, text, para)).toBe(false);
  });
});
