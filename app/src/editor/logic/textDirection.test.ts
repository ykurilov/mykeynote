import { describe, expect, it } from "vitest";
import type { TextContent } from "../../bindings/TextContent";
import type { TextDirection } from "../../bindings/TextDirection";
import { firstParagraphDirection, reverseParagraphDirection } from "./textDirection";
import { testTheme } from "./testTheme";

// Направление абзаца без своего решает ядро; здесь — его ответы на тексты тестов.
const fromCore: Record<string, TextDirection> = { abc: "ltr", xyz: "ltr", "שלום": "rtl" };
const core = (text: string): TextDirection => fromCore[text];

describe("«Изменить направление текста»", () => {
  const content = (paras: { text: string; style?: Partial<TextContent["paragraphStyle"]> }[]): TextContent => ({
    body: { paragraphs: paras.map((p) => ({ runs: [{ text: p.text, style: {} }], style: p.style ?? {}, level: 0 })) },
    role: "body",
    charStyle: {},
    paragraphStyle: { align: "left" },
    insets: { top: 0, right: 0, bottom: 0, left: 0 },
    columns: 1,
    columnGap: 18,
    verticalAlign: "top",
    autofit: "none",
  });

  it("обратное направление и выравнивание на другой стороне", () => {
    const out = reverseParagraphDirection(content([{ text: "abc" }]), testTheme, null, core).body.paragraphs[0].style;
    expect(out).toEqual({ direction: "rtl", align: "right" });
    const back = reverseParagraphDirection(content([{ text: "abc", style: out }]), testTheme, null, core).body.paragraphs[0].style;
    expect(back).toEqual({ direction: "ltr", align: "left" });
  });

  it("по центру и по ширине остаются", () => {
    const out = reverseParagraphDirection(content([{ text: "abc", style: { align: "center" } }]), testTheme, null, core).body.paragraphs[0].style;
    expect(out).toEqual({ align: "center", direction: "rtl" });
  });

  it("разные абзацы приводятся к направлению, обратному первому; не выбранные не меняются", () => {
    const c = content([{ text: "abc" }, { text: "שלום" }, { text: "xyz" }]);
    const out = reverseParagraphDirection(c, testTheme, [0, 1], core).body.paragraphs.map((p) => p.style);
    expect(out[0]).toEqual({ direction: "rtl", align: "right" });
    // Иврит уже справа налево: направление стало своим, выравнивание не тронуто.
    expect(out[1]).toEqual({ direction: "rtl" });
    expect(out[2]).toEqual({});
  });

  it("⌃⌘← и ⌃⌘→ задают направление, а не меняют его на обратное", () => {
    const c = content([{ text: "abc" }, { text: "שלום" }]);
    const rtl = reverseParagraphDirection(c, testTheme, null, core, "rtl").body.paragraphs.map((p) => p.style);
    expect(rtl).toEqual([{ direction: "rtl", align: "right" }, { direction: "rtl" }]);
    const ltr = reverseParagraphDirection(c, testTheme, null, core, "ltr").body.paragraphs.map((p) => p.style);
    expect(ltr).toEqual([{ direction: "ltr" }, { direction: "ltr", align: "right" }]);
  });

  it("первый абзац: своё направление важнее текста, без своего — ответ ядра", () => {
    const he = content([{ text: "שלום" }, { text: "abc" }]);
    expect(firstParagraphDirection([he], testTheme, core)).toBe("rtl");
    expect(firstParagraphDirection([content([{ text: "שלום", style: { direction: "ltr" } }])], testTheme, core)).toBe("ltr");
    expect(firstParagraphDirection([content([{ text: "abc" }])], testTheme, core)).toBe("ltr");
    expect(firstParagraphDirection([], testTheme, core)).toBe("ltr");
  });
});
