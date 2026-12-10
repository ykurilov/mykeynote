import { describe, expect, it } from "vitest";

import { FOREIGN_THEME_NAME, styleCardNameLook, styleCardFontPx, styleRowFontPx, styleRowHeightPx, truncateMiddle } from "./styleCard";

describe("карточка стиля абзаца, как у Keynote", () => {
  // Замер Keynote 14.5: высота «О» в имени стиля при кегле текста 12…300 пт.
  it("имя крупнеет с кеглем текста: 10 + кегль/6 пикселей, не больше 28", () => {
    expect(styleCardFontPx(12)).toBeCloseTo(12, 1);
    expect(styleCardFontPx(24)).toBeCloseTo(14, 1);
    expect(styleCardFontPx(48)).toBeCloseTo(18, 1);
    expect(styleCardFontPx(96)).toBeCloseTo(26, 1);
    expect(styleCardFontPx(150)).toBe(28);
    expect(styleCardFontPx(300)).toBe(28);
  });

  // Замер Keynote 14.5 на чужом PPTX («Caption*» Arial при кегле 12…96): имя крупнее и плотнее, чем в родном
  // документе, — 16, 17, 17,6, 19,5 и 26 px; при 12 и 24 пт — жирное и сжатое, с 30 пт — обычное.
  it("в теме чужого PPTX имя мелкого текста крупнее, плотнее и жирнее, как у Keynote", () => {
    const pptx = (pt: number) => styleCardNameLook(pt, FOREIGN_THEME_NAME);
    expect([12, 24, 30, 48, 96].map((pt) => pptx(pt).fontPx)).toEqual([16, 17, 17.625, 19.5, 26]);
    expect([12, 24, 30, 48, 96].map((pt) => pptx(pt).letterSpacingPx)).toEqual([-1.5, -1.3, -0.375, 0, 0]);
    expect([12, 24, 30, 48, 96].map((pt) => pptx(pt).bold)).toEqual([true, true, false, false, false]);
    expect(pptx(36).fontPx).toBeCloseTo(18.25, 2);
    expect(pptx(8)).toEqual({ fontPx: 16, letterSpacingPx: -1.5, bold: true });
    expect(pptx(150)).toEqual({ fontPx: 28, letterSpacingPx: 0, bold: false });
  });

  // Замер Keynote 14.5 на родном документе (Файл › Новый, «Рубрика» 12, 24, 48 пт): имя 12, 14 и 18 px, буквы как обычно.
  it("в родной теме имя — по формуле, без сжатия", () => {
    expect(styleCardNameLook(12, "Основная белая")).toEqual({ fontPx: 12, letterSpacingPx: 0, bold: false });
    expect(styleCardNameLook(48, undefined)).toEqual({ fontPx: 18, letterSpacingPx: 0, bold: false });
  });

  // Каждая буква и многоточие — по 10 пикселей.
  const measure = (s: string) => s.length * 10;

  it("имя, которое влезает, не трогается", () => {
    expect(truncateMiddle("Основной текст*", 150, measure)).toBe("Основной текст*");
  });

  it("длинное имя сокращается в середине, конец со звёздочкой остаётся", () => {
    expect(truncateMiddle("Основной текст*", 100, measure)).toBe("Осно…екст*");
    expect(truncateMiddle("Основной текст*", 80, measure)).toBe("Осн…кст*");
  });

  // Ширина букв Helvetica Neue в долях кегля, «…» — в кегль. Места — как у
  // Keynote при кегле текста 72, 96 и 150 пт (имя 22, 26 и 28 пикселей).
  const em: Record<string, number> = { О: 0.78, с: 0.55, н: 0.57, о: 0.57, в: 0.55, й: 0.57, " ": 0.28, т: 0.5, е: 0.55, к: 0.53, "*": 0.39, "…": 1 };
  const helvetica = (s: string) => Array.from(s).reduce((w, ch) => w + em[ch], 0);
  it("как у Keynote: начало не шире половины места, конец — сколько осталось", () => {
    expect(truncateMiddle("Основной текст*", 6.7, helvetica)).toBe("Осно…текст*");
    expect(truncateMiddle("Основной текст*", 5.93, helvetica)).toBe("Осн…текст*");
    expect(truncateMiddle("Основной текст*", 5.2, helvetica)).toBe("Осн…кст*");
  });

  // Keynote: «Заголовок, мелкий» в окне стилей — «Заголо…мелкий», без запятой у многоточия.
  it("у многоточия нет знаков препинания", () => {
    expect(truncateMiddle("Заголовок, мелкий", 160, measure)).toBe("Заголов…мелкий");
  });

  it("у многоточия нет пробелов", () => {
    const s = truncateMiddle("Основной текст*", 140, measure);
    expect(s).not.toMatch(/ …|… /);
    expect(measure(s)).toBeLessThanOrEqual(140);
  });
});

describe("строки окна «Стили абзацев», как у Keynote", () => {
  // Замер Keynote по линиям между строками (тема с заголовком 96 пт): «Подпись» 24 пт — 24, «Авторство» 36 — 26,
  // «Основной текст» 48 — 29…30, «Повестка дня» 55 — 30, «Цитата» 70 — 36, «Раздел» 96 — 41…42,5, «Факт» 207 — 59,5.
  it("высота строки растёт с кеглем стиля", () => {
    expect([24, 36, 48, 55, 70, 96, 207].map((pt) => styleRowHeightPx(pt))).toEqual([24, 26, 29.5, 30, 36, 41.5, 59.5]);
  });

  // Ширина букв Helvetica Neue в долях кегля: жирный (заголовки) и средний («Информационное сообщение»).
  const bold: Record<string, number> = { " ": 0.278, "(": 0.296, ")": 0.296, ",": 0.278, З: 0.647, П: 0.732, а: 0.574, в: 0.581, г: 0.453, д: 0.624, е: 0.574, з: 0.542, и: 0.6, й: 0.6, к: 0.574, л: 0.599, м: 0.738, н: 0.593, о: 0.611, р: 0.611, т: 0.502, "…": 1 };
  const medium: Record<string, number> = { " ": 0.278, И: 0.722, а: 0.556, б: 0.593, е: 0.556, и: 0.611, м: 0.689, н: 0.611, о: 0.593, р: 0.611, с: 0.556, ф: 0.981, ц: 0.65, щ: 0.93, "…": 1 };
  const width = (em: Record<string, number>, px: number) => (s: string) => Array.from(s).reduce((w, ch) => w + em[ch] * px, 0);
  // Keynote: места под имя 187 px, начало режется так, будто «…» в 18 px при любом размере имени.
  it("длинные имена сокращаются, как у Keynote", () => {
    expect(truncateMiddle("Заголовок, мелкий", 187, width(bold, 22.6), 18)).toBe("Заголо…мелкий");
    expect(truncateMiddle("Подзаголовок (вариант)", 187, width(bold, 18), 18)).toBe("Подзаго…(вариант)");
    expect(truncateMiddle("Информационное сообщение", 187, width(medium, 27.95), 18)).toBe("Инфо…ение");
  });

  // Замер Keynote по высоте и ширине букв в окне: 36 пт — 16 px, 48 — 18, 55 — 19,2, 85 — 26, 116 — 31,5, 250 — 46.
  it("размер имени в строке по кеглю стиля", () => {
    const want: [number, number][] = [[24, 14], [36, 16], [48, 18], [55, 19.2], [85, 26], [116, 31.5], [250, 46]];
    for (const [pt, px] of want) expect(styleRowFontPx(pt)).toBeCloseTo(px, 1);
    expect(styleRowFontPx(10)).toBe(13);
    expect(styleRowFontPx(500)).toBe(48);
  });
});
