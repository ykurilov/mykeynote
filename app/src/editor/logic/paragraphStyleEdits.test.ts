import { describe, expect, it } from "vitest";

import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import {
  addParagraphStyle,
  clearParagraphOverride,
  deleteCharStyle,
  deleteParagraphStyle,
  freeParagraphStyleName,
  paragraphLookOf,
  paragraphModified,
  paragraphStyleInUse,
  placeholderTextBase,
  renameParagraphStyle,
  shownCharStyle,
  shownParagraphStyle,
  useParagraphStyle,
} from "./paragraphStyleEdits";
import { paragraphStyleNameOf, resolveCharStyle, resolveParagraphStyle } from "./textStyle";
import { testTheme } from "./testTheme";

const theme: Theme = {
  ...testTheme,
  charStyles: [{ name: "Жирный", style: { bold: true } }],
  paragraphStyles: [
    { name: "Заголовок", style: testTheme.textStyles.title },
    { name: "Основной текст", style: testTheme.textStyles.textBox },
    { name: "Цитата", style: { charStyle: { fontSize: 85, fontWeight: 500 }, paragraphStyle: { spaceBefore: 0 } } },
    { name: "Подпись", style: testTheme.textStyles.caption },
  ],
};

const text = (): TextContent => ({
  body: {
    paragraphs: [
      { runs: [{ text: "Раз", style: {} }], style: {}, level: 0 },
      { runs: [{ text: "два", style: {} }], style: {}, level: 0 },
    ],
  },
  role: "textBox",
  charStyle: {},
  paragraphStyle: {},
  insets: { top: 8, right: 8, bottom: 8, left: 8 },
  columns: 1,
  columnGap: 18,
  verticalAlign: "top",
  autofit: "none",
});

const placeholder = (id: string, kind: string, fontSize: number) => ({
  id,
  placeholder: kind,
  content: { type: "text", text: { ...text(), charStyle: { fontSize }, paragraphStyle: {} } },
});

describe("каскад стиля абзаца", () => {
  it("без имени — стиль роли под именем Keynote, у фигуры — «Надпись»", () => {
    expect(paragraphStyleNameOf(theme, text())).toBe("Основной текст");
    expect(paragraphStyleNameOf(theme, { ...text(), role: "label" })).toBe("Надпись");
    expect(paragraphStyleNameOf({ ...theme, roleStyleNames: [{ role: "textBox", name: "Текст" }] }, text())).toBe("Текст");
  });

  it("имя у абзаца главнее имени объекта: шрифт и абзац берутся из стиля", () => {
    const c = useParagraphStyle(text(), "Цитата", [1]);
    expect(resolveCharStyle(theme, c, {}, c.body.paragraphs[0].style).fontSize).toBe(48);
    expect(resolveCharStyle(theme, c, {}, c.body.paragraphs[1].style)).toMatchObject({ fontSize: 85, fontWeight: 500 });
    expect(resolveParagraphStyle(theme, c, c.body.paragraphs[1].style).spaceBefore).toBe(0);
    expect(shownParagraphStyle(theme, [c])).toBe("mixed");
    expect(shownParagraphStyle(theme, [c], [1])).toEqual({ name: "Цитата", modified: false });
  });
});

describe("«*» у имени стиля абзаца", () => {
  it("свой шрифт куска или абзаца ставит «*», «Очистить замену» его снимает", () => {
    const c = text();
    c.body.paragraphs[0].runs[0].style = { fontSize: 70 };
    expect(paragraphModified(theme, c, c.body.paragraphs[0])).toBe(true);
    const back = clearParagraphOverride(c);
    expect(paragraphModified(theme, back, back.body.paragraphs[0])).toBe(false);
    expect(back.body.paragraphs[0].runs[0].text).toBe("Раз");
  });

  it("поля списка и стиль символов «*» не ставят, как у Keynote", () => {
    const c = text();
    c.paragraphStyle = { bullet: { type: "char", char: "•" }, bulletColor: "#ff0000", textIndent: 18, listStyle: "Маркер" };
    c.body.paragraphs[0].runs[0].charStyleName = "Жирный";
    expect(shownParagraphStyle(theme, [c])).toEqual({ name: "Основной текст", modified: false });
    c.body.paragraphs[0].style = { spaceBefore: 3 };
    expect(shownParagraphStyle(theme, [c])).toEqual({ name: "Основной текст", modified: true });
  });

  it("заполнитель: вид образца макета «*» не ставит, своя правка поверх него — ставит (Keynote 14.5, титул «Простой белой», 05.12)", () => {
    const c = { ...text(), role: "title" as const, charStyle: { fontSize: 116, bold: true, letterSpacing: -2.32 }, paragraphStyle: { lineSpacing: 0.8 } };
    const base = { charStyle: { ...c.charStyle }, paragraphStyle: { ...c.paragraphStyle } };
    expect(paragraphModified(theme, c, c.body.paragraphs[0])).toBe(true);
    expect(paragraphModified(theme, c, c.body.paragraphs[0], base)).toBe(false);
    expect(shownParagraphStyle(theme, [c], undefined, [base])).toEqual({ name: "Заголовок", modified: false });
    const red = { ...c, charStyle: { ...c.charStyle, color: "#da3b26" } };
    expect(shownParagraphStyle(theme, [red], undefined, [base])).toEqual({ name: "Заголовок", modified: true });
  });

  it("образец заполнителя на слайде — заполнитель того же вида и номера в макете слайда", () => {
    const layout = { id: "l", name: "l", objects: [placeholder("o1", "title", 116), placeholder("o2", "body", 30), placeholder("o3", "body", 20)] };
    const slide = { id: "s", layout: "l", objects: [placeholder("a", "body", 30), placeholder("b", "body", 30), placeholder("c", "title", 90), { ...placeholder("d", "title", 90), placeholder: undefined }] };
    const th = { ...theme, layouts: [layout] } as unknown as Theme;
    const base = (id: string) => placeholderTextBase(th, slide as never, id)?.charStyle.fontSize;
    expect([base("a"), base("b"), base("c"), base("d")]).toEqual([30, 20, 116, undefined]);
  });

  it("поле, равное значению стиля, «*» не ставит", () => {
    const c = text();
    c.body.paragraphs[0].style = { spaceBefore: 45 };
    expect(paragraphModified(theme, c, c.body.paragraphs[0])).toBe(false);
  });
});

describe("выбор стиля абзаца", () => {
  it("весь текст: имя у объекта, свои поля снимаются, поля списка остаются", () => {
    const c = { ...text(), charStyle: { color: "#ff0000" }, paragraphStyle: { align: "center" as const, bullet: { type: "char" as const, char: "•" } } };
    c.body.paragraphs[0].runs[0].style = { italic: true };
    const next = useParagraphStyle(c, "Цитата");
    expect(next.paragraphStyle).toEqual({ bullet: { type: "char", char: "•" }, styleName: "Цитата" });
    expect(next.charStyle).toEqual({});
    expect(next.body.paragraphs[0].runs[0].style).toEqual({});
  });

  it("выделенные абзацы: имя только у них", () => {
    const next = useParagraphStyle(text(), "Цитата", [0]);
    expect(next.paragraphStyle.styleName).toBeUndefined();
    expect(next.body.paragraphs.map((p) => p.style.styleName)).toEqual(["Цитата", undefined]);
  });
});

describe("правки списка стилей абзаца", () => {
  it("«+»: «<стиль> 1» сразу под стилем, из которого сделан; вид — шрифт и абзац выделенного", () => {
    const name = freeParagraphStyleName(theme, "Основной текст");
    expect(name).toBe("Основной текст 1");
    const c = text();
    c.body.paragraphs[0].runs[0].style = { fontSize: 60 };
    const look = paragraphLookOf(theme, c);
    expect(look.charStyle.fontSize).toBe(60);
    expect(look.paragraphStyle).toMatchObject({ spaceBefore: 45, lineSpacing: 0.9 });
    expect(look.paragraphStyle).not.toHaveProperty("bullet");
    expect(look.paragraphStyle).not.toHaveProperty("textIndent");
    const styles = addParagraphStyle(theme, name, look, "Основной текст");
    expect(styles.map((s) => s.name)).toEqual(["Заголовок", "Основной текст", "Основной текст 1", "Цитата", "Подпись"]);
    expect(() => addParagraphStyle(theme, "Цитата", look)).toThrow();
  });

  it("переименование и удаление с заменой отдают ядру `renames`", () => {
    expect(renameParagraphStyle(theme, "Цитата", " Мысль ")).toEqual({
      styles: expect.arrayContaining([expect.objectContaining({ name: "Мысль" })]),
      renames: [{ from: "Цитата", to: "Мысль" }],
    });
    expect(() => renameParagraphStyle(theme, "Цитата", "Подпись")).toThrow();
    expect(() => renameParagraphStyle(theme, "Цитата", "  ")).toThrow();
    const del = deleteParagraphStyle(theme, "Цитата", "Подпись");
    expect(del.styles.map((s) => s.name)).not.toContain("Цитата");
    expect(del.renames).toEqual([{ from: "Цитата", to: "Подпись" }]);
    expect(deleteParagraphStyle(theme, "Цитата", null).renames).toEqual([]);
  });

  it("стиль в документе: ссылка текста или имя роли — удаление спрашивает замену", () => {
    const pres = (t: TextContent) =>
      ({ theme, slides: [{ objects: [{ content: { type: "text", text: t } }] }] }) as never;
    expect(paragraphStyleInUse(pres(text()), "Основной текст")).toBe(true);
    expect(paragraphStyleInUse(pres(text()), "Цитата")).toBe(false);
    expect(paragraphStyleInUse(pres(useParagraphStyle(text(), "Цитата")), "Цитата")).toBe(true);
    expect(paragraphStyleInUse(pres(text()), "Заголовок")).toBe(true);
  });
});

describe("стили символов", () => {
  it("имя кусков, «*» при своих полях поверх стиля", () => {
    const c = text();
    expect(shownCharStyle([c])).toEqual({ name: "", modified: false });
    c.body.paragraphs.forEach((p) => (p.runs[0].charStyleName = "Жирный"));
    expect(shownCharStyle([c])).toEqual({ name: "Жирный", modified: false });
    c.body.paragraphs[1].runs[0].style = { color: "#ff0000" };
    expect(shownCharStyle([c])).toEqual({ name: "Жирный", modified: true });
    expect(shownCharStyle([c], [0])).toEqual({ name: "Жирный", modified: false });
  });

  it("удаление без замены («Нет») — без `renames`, с заменой — перенос", () => {
    expect(deleteCharStyle(theme, "Жирный", null)).toEqual({ styles: [], renames: [] });
    expect(() => deleteCharStyle(theme, "Жирный", "Курсив")).toThrow();
  });
});
