import { describe, expect, it } from "vitest";

import type { TextContent } from "../../bindings/TextContent";
import {
  applyCharStyle,
  applyCharStyleName,
  applyParagraphStyle,
  commonCharStyleName,
  commonBulletColor,
  commonCharValue,
  resolveCharStyle,
  canShiftLevels,
  shiftParagraphLevels,
} from "./textStyle";
import { numberedBullet } from "./listNumbering";
import { newTextBox } from "./objects";
import { testTheme } from "./testTheme";

const content = (): TextContent => ({
  body: {
    paragraphs: [
      {
        runs: [
          { text: "Раз ", style: { bold: true } },
          { text: "два", style: { color: "#ff0000" } },
        ],
        style: { align: "center" },
        level: 0,
      },
      { runs: [{ text: "три", style: {} }], style: {}, level: 0 },
    ],
  },
  role: "title",
  charStyle: {},
  paragraphStyle: {},
  insets: { top: 8, right: 8, bottom: 8, left: 8 },
  columns: 1,
  columnGap: 18,
  verticalAlign: "top",
  autofit: "none",
});

describe("каскад стиля текста", () => {
  it("тема → роль → объект → кусок", () => {
    const c = content();
    c.charStyle.italic = true;
    const s = resolveCharStyle(
      testTheme,
      c,
      c.body.paragraphs[0].runs[1].style,
    );
    expect(s.fontSize).toBe(96); // роль «заголовок»
    expect(s.italic).toBe(true); // объект
    expect(s.color).toBe("#ff0000"); // кусок
    expect(s.fontFamily).toBe("Inter"); // тема
  });
});

describe("форматирование выделенного объекта целиком", () => {
  it("ставит стиль объекту и убирает его из кусков", () => {
    const c = applyCharStyle(content(), { bold: false, fontSize: 50 });
    expect(c.charStyle).toMatchObject({ bold: false, fontSize: 50 });
    expect(c.body.paragraphs[0].runs[0].style.bold).toBeUndefined();
    expect(c.body.paragraphs[0].runs[1].style.color).toBe("#ff0000");
  });

  it("выравнивание и список — для всех абзацев", () => {
    const c = applyParagraphStyle(content(), {
      align: "right",
      bullet: numberedBullet(),
    });
    expect(c.paragraphStyle.align).toBe("right");
    expect(c.body.paragraphs[0].style.align).toBeUndefined();
    expect(c.paragraphStyle.bullet).toEqual(numberedBullet());
  });

  it("общее значение или «разное»", () => {
    // Роль «заголовок» в теме жирная — жирный весь текст; цвет у одного куска свой.
    expect(commonCharValue(testTheme, content(), "bold")).toBe(true);
    expect(commonCharValue(testTheme, content(), "color")).toBe("mixed");
    expect(commonCharValue(testTheme, content(), "fontSize")).toBe(96);
  });

  it("у нескольких объектов значение общее, только если оно у всех одно", () => {
    const small = applyCharStyle(content(), { fontSize: 50 });
    expect(commonCharValue(testTheme, [content(), content()], "fontSize")).toBe(96);
    expect(commonCharValue(testTheme, [content(), small], "fontSize")).toBe("mixed");
    expect(commonCharValue(testTheme, [content(), small], "bold")).toBe(true);
  });
});

const themeWithStyles = {
  ...testTheme,
  charStyles: [
    { name: "Жирный", style: { bold: true } },
    { name: "Акцент", style: { color: "#0a84ff" } },
  ],
};

describe("стили символов темы", () => {
  it("имя ставится на все куски и снимает поля, которые стиль задаёт сам", () => {
    const c = applyCharStyleName(content(), "Жирный", themeWithStyles);
    expect(c.body.paragraphs[0].runs[0]).toEqual({
      text: "Раз ",
      style: {},
      charStyleName: "Жирный",
    });
    // Цвет стиль не задаёт — остаётся.
    expect(c.body.paragraphs[0].runs[1].style.color).toBe("#ff0000");
    expect(commonCharStyleName(c)).toBe("Жирный");
  });

  it("«Нет» убирает имя", () => {
    const named = applyCharStyleName(content(), "Акцент", themeWithStyles);
    const none = applyCharStyleName(named, null, themeWithStyles);
    expect(none.body.paragraphs[0].runs[0].charStyleName).toBeUndefined();
    expect(commonCharStyleName(none)).toBe("");
  });

  it("у кусков с разными именами — mixed", () => {
    const c = content();
    c.body.paragraphs[0].runs[0].charStyleName = "Жирный";
    expect(commonCharStyleName(c)).toBe("mixed");
  });
});

describe("shiftParagraphLevels", () => {
  it("Tab без поля ввода сдвигает все абзацы, ⇧Tab не уходит ниже нуля", () => {
    const deeper = shiftParagraphLevels(content(), 1);
    expect(deeper.body.paragraphs.map((p) => p.level)).toEqual([1, 1]);
    expect(shiftParagraphLevels(content(), -1).body.paragraphs.map((p) => p.level)).toEqual([0, 0]);
    expect(shiftParagraphLevels(shiftParagraphLevels(deeper, 9), 0).body.paragraphs.map((p) => p.level)).toEqual([8, 8]);
  });
  it("как в Keynote: у ровного текста «Уменьшить» серая, «Увеличить» доступна", () => {
    expect(canShiftLevels(content(), -1)).toBe(false);
    expect(canShiftLevels(content(), 1)).toBe(true);
    expect(canShiftLevels([content(), shiftParagraphLevels(content(), 1)], -1)).toBe(true);
  });
  it("как в Keynote: у нового пустого блока «Увеличить» серая (knQ14-box), у текста «Без пунктов» доступна (knS4, knS6)", () => {
    const box = newTextBox({ width: 1920, height: 1080 }).content;
    if (box.type !== "text") throw new Error("не текст");
    expect(canShiftLevels(box.text, 1, testTheme)).toBe(false);
    const typed = (text: string) => ({ ...box.text, body: { paragraphs: [{ ...box.text.body.paragraphs[0], runs: [{ text, style: {} }] }] } });
    expect(canShiftLevels(typed("First plain paragraph"), 1, testTheme)).toBe(true);
    expect(canShiftLevels(typed(" "), 1, testTheme)).toBe(true);
    expect(canShiftLevels([box.text, typed("abc")], 1, testTheme)).toBe(true);
  });
});

describe("commonBulletColor", () => {
  it("без своего цвета маркер берёт цвет первого куска абзаца", () => {
    const c = content();
    const textColor = resolveCharStyle(testTheme, c, {}).color;
    expect(commonBulletColor(testTheme, c)).toBe(textColor);
  });

  it("свой цвет маркера — у всех абзацев", () => {
    const c = applyParagraphStyle(content(), { bulletColor: "#00ff00" });
    expect(commonBulletColor(testTheme, c)).toBe("#00ff00");
  });

  it("у абзацев разные цвета текста — смешанный", () => {
    const c = content();
    c.body.paragraphs[0].runs.reverse();
    expect(commonBulletColor(testTheme, c)).toBe("mixed");
  });
});
