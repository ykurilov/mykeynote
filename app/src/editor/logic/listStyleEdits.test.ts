import { describe, expect, it } from "vitest";

import type { NamedListStyle } from "../../bindings/NamedListStyle";
import type { ParagraphStyle } from "../../bindings/ParagraphStyle";
import type { TextContent } from "../../bindings/TextContent";
import type { Presentation } from "../../bindings/Presentation";
import type { Theme } from "../../bindings/Theme";
import cases from "./listStyles.cases.json";
import {
  addListStyle,
  clearListOverride,
  deleteListStyle,
  listFieldsOf,
  listStyleInUse,
  redefineListStyle,
  renameListStyle,
  shownListStyleOf,
  useListStyle,
} from "./listStyleEdits";
import { testTheme } from "./testTheme";

const theme: Theme = { ...testTheme, listStyles: cases.styles as NamedListStyle[] };
const names = (s: NamedListStyle[]) => s.map((x) => x.name);
const box = (paragraphStyle: ParagraphStyle = {}, paras: ParagraphStyle[] = [{}]): TextContent =>
  ({
    body: { paragraphs: paras.map((style) => ({ runs: [{ text: "Один", style: {} }], style, level: 0 })) },
    role: "textBox",
    charStyle: {},
    paragraphStyle,
    insets: { top: 4, right: 4, bottom: 4, left: 4 },
    columns: 1,
    columnGap: 18,
  }) as TextContent;

describe("правки стилей списков", () => {
  it("выбор стиля: имя у объекта, свои поля списка у объекта и абзацев снимаются, прочее остаётся", () => {
    const c = useListStyle(box({ textIndent: 5, align: "center" }, [{ bullet: { type: "none" }, listStyle: "Пункт", spaceBefore: 3 }]), "С числами");
    expect(c.paragraphStyle).toEqual({ align: "center", listStyle: "С числами" });
    expect(c.body.paragraphs[0].style).toEqual({ spaceBefore: 3 });
    expect(shownListStyleOf(theme, c)).toEqual({ name: "С числами", modified: false });
  });

  it("«Очистить замену» снимает свои поля списка, имя остаётся", () => {
    const c = clearListOverride(box({ listStyle: "Пункт", bulletSize: 2 }, [{ textIndent: 9, spaceAfter: 1 }]));
    expect(c.paragraphStyle).toEqual({ listStyle: "Пункт" });
    expect(c.body.paragraphs[0].style).toEqual({ spaceAfter: 1 });
  });

  it("свои поля поверх стиля дают «*»", () => {
    expect(shownListStyleOf(theme, box({ listStyle: "Пункт", bulletSize: 2 }))).toEqual({ name: "Пункт", modified: true });
  });

  it("поля списка текста — все поля списка первого абзаца", () => {
    const f = listFieldsOf(theme, box({ listStyle: "С числами", textIndent: 30 }));
    expect(f.bullet?.type).toBe("numbered");
    expect([f.textIndent, f.bulletIndent, f.indentPerLevel, f.bulletSize, f.bulletShift]).toEqual([30, 0, 70, 1, 0]);
    expect(f.listStyle).toBeUndefined();
  });

  it("новый стиль встаёт в конец; имя занято — ошибка", () => {
    const style = listFieldsOf(theme, box({ listStyle: "Пункт" }));
    expect(names(addListStyle(theme, "Свой", style))).toEqual(["Нет", "Пункт", "Изображение", "С буквами", "С числами", "Свой"]);
    expect(() => addListStyle(theme, "Пункт", style)).toThrow();
  });

  it("«+» ставит новый стиль сразу под стилем, из которого он сделан, как у Keynote", () => {
    const style = listFieldsOf(theme, box({ listStyle: "Нет" }));
    expect(names(addListStyle(theme, "Нет 1", style, "Нет"))).toEqual(["Нет", "Нет 1", "Пункт", "Изображение", "С буквами", "С числами"]);
  });

  it("«Нет» не переименовать и не удалить", () => {
    expect(() => renameListStyle(theme, "Нет", "Пусто")).toThrow();
    expect(() => deleteListStyle(theme, "Нет", "Пункт")).toThrow();
  });

  it("«Заново определить» меняет поля стиля на месте", () => {
    const styles = redefineListStyle(theme, "Пункт", { bullet: { type: "char", char: "→" } });
    expect(names(styles)).toEqual(names(theme.listStyles!));
    expect(styles[1].style.bullet).toEqual({ type: "char", char: "→" });
  });

  it("переименование переносит ссылки; занятое или пустое имя — ошибка", () => {
    expect(renameListStyle(theme, "Пункт", " Точка ")).toEqual({
      styles: expect.arrayContaining([expect.objectContaining({ name: "Точка" })]),
      renames: [{ from: "Пункт", to: "Точка" }],
    });
    expect(() => renameListStyle(theme, "Пункт", "Нет")).toThrow();
    expect(() => renameListStyle(theme, "Пункт", "  ")).toThrow();
  });

  it("удаление переводит абзацы на замену; последний стиль не удаляется", () => {
    const d = deleteListStyle(theme, "Пункт", "Нет");
    expect(names(d.styles)).toEqual(["Нет", "Изображение", "С буквами", "С числами"]);
    expect(d.renames).toEqual([{ from: "Пункт", to: "Нет" }]);
    const one: Theme = { ...theme, listStyles: [theme.listStyles![1]] };
    expect(() => deleteListStyle(one, "Пункт", "Пункт")).toThrow();
  });

  it("стилем пользуются: абзац, объект, ячейка таблицы, группа, заметки, стиль текста темы", () => {
    const deck = (patch: Partial<Presentation> & { theme?: Theme } = {}) => ({ theme, slides: [], ...patch }) as unknown as Presentation;
    const slide = (objects: unknown[], notesBody?: unknown) => ({ objects, notesBody });
    const text = (t: TextContent) => ({ content: { type: "text", text: t } });
    expect(listStyleInUse(deck(), "С числами")).toBe(false);
    expect(listStyleInUse(deck({ slides: [slide([text(box({}, [{ listStyle: "С числами" }]))])] as never }), "С числами")).toBe(true);
    expect(listStyleInUse(deck({ slides: [slide([text(box({ listStyle: "С числами" }))])] as never }), "С числами")).toBe(true);
    const table = { content: { type: "table", rows: [{ cells: [{ text: box({ listStyle: "С числами" }) }] }] } };
    expect(listStyleInUse(deck({ slides: [slide([{ content: { type: "group", objects: [table] } }])] as never }), "С числами")).toBe(true);
    expect(listStyleInUse(deck({ slides: [slide([], { paragraphs: [{ style: { listStyle: "С числами" } }] })] as never }), "С числами")).toBe(true);
    // Роль темы ссылается на стиль — стилем пользуются, хотя на слайдах его нет.
    const roles = { ...theme.textStyles, body: { ...theme.textStyles.body, paragraphStyle: { listStyle: "С числами" } } };
    expect(listStyleInUse(deck({ theme: { ...theme, textStyles: roles } }), "С числами")).toBe(true);
    // Слово в тексте — не ссылка на стиль.
    const words = box({}, [{}]);
    words.body.paragraphs[0].runs[0].text = '"listStyle":"С числами"';
    expect(listStyleInUse(deck({ slides: [slide([text(words)])] as never }), "С числами")).toBe(false);
  });
});
