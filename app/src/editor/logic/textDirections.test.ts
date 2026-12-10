import { afterEach, describe, expect, test, vi } from "vitest";
import type { TextContent } from "../../bindings/TextContent";
import { cachedTextDirection, onTextDirections, setTextDirectionSource, textsWithoutDirection } from "./textDirections";
import { testDirectionAnswer } from "./testTextDirections";
import { testTheme } from "./testTheme";

const core = async (texts: string[]) => texts.map(testDirectionAnswer);

afterEach(() => setTextDirectionSource(core));

describe("направление абзаца в поле — у ядра", () => {
  test("вопросы уходят ядру одной пачкой, по ответу поле раскладывается заново", async () => {
    const asked: string[][] = [];
    setTextDirectionSource(async (texts) => (asked.push(texts), core(texts)));
    const relayout = vi.fn();
    const off = onTextDirections(relayout);
    expect(cachedTextDirection("שלום")).toBeNull();
    expect(cachedTextDirection("abc")).toBeNull();
    expect(cachedTextDirection("שלום")).toBeNull();
    await vi.waitFor(() => expect(relayout).toHaveBeenCalledTimes(1));
    off();
    expect(asked).toEqual([["שלום", "abc"]]);
    expect(cachedTextDirection("שלום")).toBe("rtl");
    expect(cachedTextDirection("abc")).toBe("ltr");
  });

  test("набор дальше первой буквы с направлением не спрашивает ядро заново", async () => {
    const asked: string[] = [];
    setTextDirectionSource(async (texts) => (asked.push(...texts), core(texts)));
    const typed = async (text: string) => {
      const hit = cachedTextDirection(text);
      if (hit) return hit;
      await vi.waitFor(() => expect(cachedTextDirection(text)).not.toBeNull());
      return cachedTextDirection(text);
    };
    // «12 ש» решило направление на ש: дальше в абзаце — из памяти.
    expect(await typed("12 ש")).toBe("rtl");
    for (const t of ["12 של", "12 שלום", "12 שלום abc 2026"]) expect(await typed(t)).toBe("rtl");
    expect(asked).toEqual(["12 ש"]);
    // Сменилась буква, решившая направление, — новый вопрос.
    expect(await typed("12 a")).toBe("ltr");
    expect(asked).toEqual(["12 ש", "12 a"]);
    // Пока буквы с направлением нет, каждый текст — свой вопрос: решит следующая буква.
    await typed("7");
    await typed("78");
    expect(asked.slice(2)).toEqual(["7", "78"]);
  });

  test("ядро спрашивают только про абзацы без своего направления", () => {
    const c = {
      body: {
        paragraphs: [
          { runs: [{ text: "שלום", style: {} }], style: {}, level: 0 },
          { runs: [{ text: "abc", style: {} }], style: { direction: "rtl" }, level: 0 },
          { runs: [], style: {}, level: 0 },
        ],
      },
      role: "body",
      charStyle: {},
      paragraphStyle: {},
      insets: { top: 0, right: 0, bottom: 0, left: 0 },
      columns: 1,
      columnGap: 18,
      verticalAlign: "top",
      autofit: "none",
    } as TextContent;
    expect(textsWithoutDirection(c, testTheme)).toEqual(["שלום", ""]);
  });
});
