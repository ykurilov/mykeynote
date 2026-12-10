import { describe, expect, it } from "vitest";

import type { TextContent } from "../../bindings/TextContent";
import type { LineBoxQuery } from "../../bindings/LineBoxQuery";
import { cachedLineBoxes, setLineBoxSource } from "./lineBoxes";
import { loadTextDirections, setTextDirectionSource } from "./textDirections";
import { testDirectionAnswer } from "./testTextDirections";
import { inlineRaise, paragraphShift } from "./fieldLines";
import { fieldLineQueries, paragraphBoxes } from "./paragraphLayout";
import { testTheme } from "./testTheme";

const list = (bulletColor?: string, extra: Partial<TextContent["paragraphStyle"]> = {}): TextContent => ({
  body: { paragraphs: [{ runs: [{ text: "пункт", style: { color: "#222222" } }], style: {}, level: 0 }] },
  role: "body",
  charStyle: {},
  paragraphStyle: { bullet: { type: "char", char: "•" }, ...(bulletColor ? { bulletColor } : {}), ...extra },
  insets: { top: 8, right: 8, bottom: 8, left: 8 },
  columns: 1,
  columnGap: 18,
  verticalAlign: "top",
  autofit: "none",
});

describe("маркер списка", () => {
  it("свой цвет маркера, без него — цвет текста", () => {
    expect(paragraphBoxes(list("#f5b83d"), testTheme, 1)[0].style["--marker-color"]).toBe("#f5b83d");
    expect(paragraphBoxes(list(), testTheme, 1)[0].style["--marker-color"]).toBe("#222222");
  });

  // Маркер шириной в четверть кегля, середина строки на трети кегля над базовой линией.
  const measure = (_text: string, sizePx: number) => ({ advance: sizePx / 4, middle: sizePx / 3 });
  // Отступ текста 18 пт, как у нового текстового блока Keynote.
  const box = (extra: Partial<TextContent["paragraphStyle"]>, scale = 2) => paragraphBoxes(list(undefined, { textIndent: 18, ...extra }), testTheme, scale, 1, measure)[0].style;

  it("без явного отступа текст на 1,1 кегля от маркера: промежуток после точки есть", () => {
    const s = paragraphBoxes(list(), testTheme, 2, 1, measure)[0].style;
    const size = parseFloat(s["--marker-size"]) / 2;
    expect(parseFloat(s["padding-left"])).toBeCloseTo(size * 1.1 * 2, 2);
    expect(parseFloat(s["--marker-back"]) - size * 2 / 4).toBeGreaterThan(10);
  });

  it("узкий маркер: текст на отступе 18 пт", () => {
    const s = box({ bulletSize: 1 });
    expect(s["--marker-w"]).toBe("36px");
    expect(s["--marker-back"]).toBe("36px");
    expect(s["padding-left"]).toBe("36px");
  });

  it("широкий маркер отодвигает только первую строку, как у Keynote", () => {
    const s = box({ bulletSize: 3 });
    const advance = parseFloat(s["--marker-size"]) / 4;
    expect(advance).toBeGreaterThan(36);
    expect(parseFloat(s["--marker-w"])).toBeCloseTo(advance, 2);
    expect(s["--marker-back"]).toBe("36px");
    expect(s["padding-left"]).toBe("36px");
  });

  it("маркер растёт вокруг середины, «Выровнять» поднимает его", () => {
    const size = paragraphBoxes(list(), testTheme, 2, 1, measure)[0].style["--marker-size"];
    const px = parseFloat(size);
    expect(box({ bulletSize: 1, bulletShift: 10 })["--marker-shift"]).toBe("20px");
    // 150 %: середина на трети нового кегля, опустить на (1 - 1/1,5) от неё.
    const drop = ((px * 1.5) / 3) * (1 - 1 / 1.5);
    expect(parseFloat(box({ bulletSize: 1.5 })["--marker-shift"])).toBeCloseTo(-drop, 2);
    expect(parseFloat(box({ bulletSize: 0.5 })["--marker-shift"])).toBeCloseTo(((px * 0.5) / 3) * 1, 2);
  });

  it("пункт‑картинка: квадрат «Размер» × высота строки шрифта, середина на середине шрифта, без символа", () => {
    const [b] = paragraphBoxes(list(undefined, { bullet: { type: "image", picture: { kind: "ring" } }, bulletSize: 0.8 }), testTheme, 1);
    expect(b.marker).toBe("");
    expect(b.picture).toEqual({ kind: "ring" });
    const font = parseFloat(paragraphBoxes(list(), testTheme, 1)[0].style["--marker-size"]);
    const side = parseFloat(b.style["--marker-box"]);
    expect(side).toBeCloseTo(0.8 * font * 1.16, 1);
    expect(parseFloat(b.style["--marker-shift"])).toBeCloseTo(font * 0.37 - side / 2, 1);
  });
});


describe("строки абзацев — по ядру", () => {
  const text = (lineSpacing: number, lineSpacingRule: "multiple" | "exactly" = "multiple"): TextContent => ({
    ...list(),
    body: { paragraphs: [{ runs: [{ text: "раз", style: { fontSize: 48 } }, { text: " два", style: { fontSize: 24, script: "superscript" } }], style: {}, level: 0 }] },
    paragraphStyle: { bullet: { type: "none" }, lineSpacing, lineSpacingRule, spaceBefore: 0, spaceAfter: 0 },
  });
  // Ответ ядра (числа условные): одинарная строка 59 с базой 47,9; при ×0,8 строка 47,2, убавка сверху.
  const single = { height: 59, baseline: 47.9 };
  const tight = { columnTop: single, next: { height: 47.2, baseline: 36.1 }, natural: 59, multiple: 0.8 };

  it("абзац спрашивает у ядра строки своего правила, кегль — с автоподбором", () => {
    const [box] = paragraphBoxes(text(40, "exactly"), testTheme, 2, 0.5);
    expect(box.lines).toEqual(expect.objectContaining({ rule: "exactly", value: 20, style: expect.objectContaining({ fontSize: 24 }) }));
  });

  it("вход в поле спрашивает строки каждого куска: индекс — уменьшенным кеглем", () => {
    const sizes = fieldLineQueries(text(1), testTheme).map((q) => q.style.fontSize);
    expect(sizes).toContain(48);
    expect(sizes.some((s) => s !== undefined && s < 24)).toBe(true);
  });

  it("сдвиг абзаца: база ядра минус база браузера (половина строки + середина шрифта)", () => {
    expect(paragraphShift({ columnTop: single, next: single, natural: 59, multiple: 1 }, 2, 10)).toBeCloseTo(47.9 * 2 - 59 - 10, 6);
  });

  it("подъём рамки куска: у куска со шрифтом абзаца — ноль, у крупного — разница баз", () => {
    const shift = paragraphShift(tight, 1, 10.54);
    expect(inlineRaise(tight, 1, 10.54, shift)).toBeCloseTo(0, 6);
    const big = { columnTop: { height: 118, baseline: 95.8 }, next: { height: 118, baseline: 95.8 }, natural: 118, multiple: 1 };
    expect(inlineRaise(big, 1, 21.08, shift)).toBeCloseTo(95.8 - shift - 59 - 21.08, 6);
  });

  it("строк нет в памяти — запрос уходит ядру одной пачкой, повтор берётся из памяти", async () => {
    const asked: LineBoxQuery[][] = [];
    setLineBoxSource(async (q) => (asked.push(q), q.map(() => tight)));
    const q = paragraphBoxes(text(0.8), testTheme, 1)[0].lines;
    expect(cachedLineBoxes(q)).toBeNull();
    expect(cachedLineBoxes(q)).toBeNull();
    await new Promise((r) => setTimeout(r, 0));
    expect(asked).toEqual([[q]]);
    expect(cachedLineBoxes(q)).toEqual(tight);
  });
});

describe("направление абзаца в поле, как в mk-render", () => {
  const measure = (_text: string, sizePx: number) => ({ advance: sizePx / 4, middle: sizePx / 3 });
  const with_ = (text: string, extra: Partial<TextContent["paragraphStyle"]>) => {
    const c = list(undefined, { textIndent: 18, leftIndent: 10, rightIndent: 4, ...extra });
    c.body.paragraphs[0].runs[0].text = text;
    return paragraphBoxes(c, testTheme, 2, 1, measure)[0].style;
  };

  it("справа налево: отступы и место маркера от правого края", () => {
    const s = with_("abc", { direction: "rtl" });
    expect(s.direction).toBe("rtl");
    expect(s["margin-right"]).toBe("20px");
    expect(s["margin-left"]).toBe("8px");
    expect(s["padding-right"]).toBe("36px");
    expect(s["padding-left"]).toBe("0px");
    expect(s["--marker-side"]).toBe("right");
  });

  it("без своего направления — ответ ядра; своё важнее текста", async () => {
    setTextDirectionSource(async (texts) => texts.map(testDirectionAnswer));
    // Ответа ещё нет — слева направо, вопрос ушёл ядру; ответ пришёл — справа налево.
    expect(with_("שלום", {}).direction).toBe("ltr");
    await loadTextDirections(["שלום"]);
    expect(with_("שלום", {}).direction).toBe("rtl");
    const ltr = with_("שלום", { direction: "ltr" });
    expect(ltr.direction).toBe("ltr");
    expect(ltr["margin-left"]).toBe("20px");
    expect(ltr["padding-left"]).toBe("36px");
  });
});
