import { describe, expect, it } from "vitest";
import type { TextContent } from "../../bindings/TextContent";
import { selectionFace } from "./fontFace";
import { testTheme } from "./testTheme";

const text = (...styles: object[]): TextContent => ({
  body: { paragraphs: [{ runs: styles.map((style, i) => ({ text: `кусок ${i}`, style })), style: {}, level: 0 }] },
  role: "body",
  charStyle: {},
  paragraphStyle: {},
  insets: { top: 8, right: 8, bottom: 8, left: 8 },
  columns: 1,
  columnGap: 18,
  verticalAlign: "top",
  autofit: "none",
});

describe("шрифт выделения для панели шрифтов", () => {
  it("общий шрифт — все поля; жирный без насыщенности — 700", () => {
    expect(selectionFace(testTheme, text({ fontFamily: "Georgia", fontSize: 30, bold: true, italic: true }))).toEqual({
      fontFamily: "Georgia",
      fontSize: 30,
      fontWeight: 700,
      italic: true,
    });
    expect(selectionFace(testTheme, text({ fontWeight: 300 })).fontWeight).toBe(300);
  });

  it("разное в выделении — пустое поле", () => {
    const face = selectionFace(testTheme, text({ fontFamily: "Georgia", fontSize: 30 }, { fontFamily: "Arial", fontSize: 30 }));
    expect(face.fontFamily).toBeUndefined();
    expect(face.fontSize).toBe(30);
  });
});
