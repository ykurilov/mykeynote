// @vitest-environment happy-dom
// «Стили абзацев» и «Стили символов», как у Keynote: имя стиля на карточке («*» и «Обновить» после своих
// правок), в окне — все стили темы, галочка у текущего, «+» с полем имени, меню «>».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { TextContent } from "../../../../bindings/TextContent";
import type { Theme } from "../../../../bindings/Theme";

const calls: string[] = [];
type MenuItem = { label: string; disabled?: boolean; checked?: boolean; items?: MenuItem[]; onSelect?: () => void } | "separator";
const menus: MenuItem[][] = [];
vi.mock("../../Popover", async (actual) => ({
  ...(await actual<typeof import("../../Popover")>()),
  popupMenu: async (items: MenuItem[]) => void menus.push(items),
}));
vi.mock("../../../paragraphStyleActions", () => ({
  chooseParagraphStyle: (n: string) => void calls.push(`choose ${n}`),
  clearParagraphStyleOverride: () => void calls.push("clear"),
  deleteParagraphStyleReplacing: (n: string, r: string | null) => void calls.push(`delete ${n} ${r}`),
  newParagraphStyleFromSelection: (b: string) => (calls.push(`new ${b}`), added(`${b} 1`)),
  redefineParagraphStyleFromSelection: (n: string) => void calls.push(`redefine ${n}`),
  renameParagraphStyleTo: (f: string, t: string) => void calls.push(`rename ${f} ${t}`),
  chooseCharStyle: (n: string | null) => void calls.push(`char ${n}`),
  clearCharStyleOverride: () => void calls.push("char clear"),
  deleteCharStyleReplacing: (n: string, r: string | null) => void calls.push(`char delete ${n} ${r}`),
  newCharStyleFromSelection: (b: string) => (calls.push(`char new ${b}`), `${b} 1`),
  redefineCharStyleFromSelection: (n: string) => void calls.push(`char redefine ${n}`),
  renameCharStyleTo: (f: string, t: string) => void calls.push(`char rename ${f} ${t}`),
}));

import { plainText } from "../../../logic/objects";
import { testTheme } from "../../../logic/testTheme";
import { useDocument } from "../../../../core/store";
import { ParagraphStyleCard } from "./ParagraphStyleCard";
import { CharStylePicker } from "./CharStylePicker";
import { textEditing } from "../../textEditing";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

/** «+» добавляет стиль в тему, как ядро: в окне появляется строка с полем имени. */
function added(name: string): string {
  const t = useDocument.getState().presentation!.theme;
  useDocument.setState({ presentation: { theme: { ...t, paragraphStyles: [...(t.paragraphStyles ?? []), { name, style: { charStyle: {}, paragraphStyle: {} } }] }, slides: [] } as never });
  return name;
}

const theme: Theme = {
  ...testTheme,
  charStyles: [
    { name: "Жирный", style: { bold: true } },
    { name: "Красный", style: { color: "#ee2211" } },
  ],
  paragraphStyles: [
    { name: "Заголовок", style: testTheme.textStyles.title },
    { name: "Основной текст", style: testTheme.textStyles.textBox },
    { name: "Подпись", style: { charStyle: { fontSize: 24, color: "#5f5f5e" }, paragraphStyle: {} } },
    { name: "Факт", style: { charStyle: { fontSize: 250, fontWeight: 700 }, paragraphStyle: {} } },
  ],
};

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  calls.length = 0;
  menus.length = 0;
});

async function mount(el: ReturnType<typeof createElement>) {
  useDocument.setState({ presentation: { theme, slides: [] } as never, documentPresentation: null } as never);
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(el));
}
const card = (text: TextContent) => createElement(ParagraphStyleCard, { text, texts: [text] });
const pick = () => document.querySelector<HTMLButtonElement>(".para-card__pick")!;
const click = async (el: Element) => act(async () => void (el as HTMLElement).click());
const rowNames = () => Array.from(document.querySelectorAll(".named-styles__row")).map((r) => r.querySelector(".named-styles__label")?.textContent);
const checks = () => Array.from(document.querySelectorAll(".named-styles__check")).map((c) => c.textContent);

describe("имя на карточке — цветом текста, как у Keynote 14.5 (замер 05.12)", () => {
  it("красный текст — имя красное без серой подложки; чёрный — чёрным на подложке", async () => {
    const red = plainText("title", "Раз");
    red.charStyle = { ...red.charStyle, color: "#da3b26" };
    await mount(card(red));
    const name = document.querySelector<HTMLElement>(".para-card__name")!;
    expect(name.style.color).toMatch(/da3b26|218, 59, 38/i);
    expect(name.classList.contains("para-card__name--colored")).toBe(true);
    act(() => root?.unmount());
    const black = plainText("title", "Раз");
    black.charStyle = { ...black.charStyle, color: "#000000" };
    await mount(card(black));
    const plain = document.querySelector<HTMLElement>(".para-card__name")!;
    expect(plain.style.color).toBe("");
    expect(plain.classList.contains("para-card__name--colored")).toBe(false);
  });
});

describe("«Стили абзацев»", () => {
  it("карточка показывает стиль текста, окно — стили темы своим начертанием и галочку у текущего", async () => {
    await mount(card(plainText("textBox", "Один")));
    expect(pick().getAttribute("aria-label")).toBe("Стиль абзаца: Основной текст");
    expect(document.querySelector(".para-card__update")).toBeNull();
    await click(pick());
    expect(document.querySelector(".named-styles .popover__title")?.textContent).toBe("Стили абзацев");
    expect(rowNames()).toEqual(["Заголовок", "Основной текст", "Подпись", "Факт"]);
    expect(checks()).toEqual(["", "✓", "", ""]);
    const labels = Array.from(document.querySelectorAll<HTMLElement>(".named-styles__label"));
    expect(parseFloat(labels[3].style.fontSize)).toBeGreaterThan(parseFloat(labels[0].style.fontSize));
    expect(parseFloat(labels[0].style.fontSize)).toBeGreaterThan(parseFloat(labels[2].style.fontSize));
    expect(labels[3].style.fontWeight).toBe("700");
    expect(labels[2].style.color).toMatch(/5f5f5e|95, 95, 94/i);
  });

  it("как у Keynote, прокрутка панели и смена размера окна окно не закрывают: оно держится у своей кнопки", async () => {
    await mount(card(plainText("textBox", "Один")));
    let top = 100;
    const a = document.querySelector<HTMLElement>(".para-card-anchor")!;
    a.getBoundingClientRect = () => ({ left: 1180, width: 250, top }) as DOMRect;
    await click(pick());
    const popover = () => document.querySelector<HTMLElement>(".named-styles");
    expect(popover()!.style.top).toBe("152px");
    top = 40;
    await act(async () => void document.body.firstElementChild!.dispatchEvent(new Event("scroll")));
    expect(popover()!.style.top).toBe("92px");
    top = 60;
    await act(async () => void window.dispatchEvent(new Event("resize")));
    expect(popover()!.style.top).toBe("112px");
  });

  it("закрытое окно и снятая карточка не слушают прокрутку и смену размера окна", async () => {
    const add = vi.spyOn(window, "addEventListener");
    const remove = vi.spyOn(window, "removeEventListener");
    await mount(card(plainText("textBox", "Один")));
    await click(pick());
    const followers = add.mock.calls.filter(([type]) => type === "scroll" || type === "resize");
    expect(followers.map(([type, , opt]) => [type, opt])).toEqual(expect.arrayContaining([["scroll", true], ["resize", undefined]]));
    act(() => root?.unmount());
    root = null;
    for (const [type, fn, opt] of followers) expect(remove.mock.calls.some(([t, f, o]) => t === type && f === fn && o === opt)).toBe(true);
    add.mockRestore();
    remove.mockRestore();
  });

  it("текст фигуры — «Надпись»: её нет в списке, галочки нет", async () => {
    await mount(card(plainText("label", "Фигура")));
    expect(pick().getAttribute("aria-label")).toBe("Стиль абзаца: Надпись");
    await click(pick());
    expect(checks()).toEqual(["", "", "", ""]);
  });

  it("свои правки: «*» и «Обновить» и у выбранного блока; в меню «>» текущего — «Заново определить» и «Очистить замену»", async () => {
    const text = plainText("textBox", "Один");
    text.body.paragraphs[0].runs[0].style = { fontSize: 70 };
    await mount(card(text));
    expect(pick().getAttribute("aria-label")).toBe("Стиль абзаца: Основной текст*");
    // Как у Keynote 14.5 (кадры 05.12: заголовок и надпись, выбранные блоком, и после повторного выбора) — «Обновить» есть.
    await click(document.querySelector(".para-card__update")!);
    expect(calls).toEqual(["redefine Основной текст"]);
    await click(pick());
    // В строке окна «Обновить» нет ни в каком режиме, у текущего — бледная галочка.
    expect(document.querySelector(".named-styles__update")).toBeNull();
    expect(document.querySelector(".named-styles__check--dim")?.textContent).toBe("✓");
    await click(document.querySelectorAll(".named-styles__more")[1]);
    const items = menus[0].filter((m): m is Exclude<MenuItem, "separator"> => m !== "separator");
    expect(items.map((m) => [m.label, !!m.disabled])).toEqual([
      ["Заново определить из выбранного", false],
      ["Очистить замену", false],
      ["Переименовать стиль", false],
      ["Удалить стиль…", false],
      ["Сочетание клавиш", false],
    ]);
    await act(async () => items[1].onSelect!());
    expect(calls).toContain("clear");
  });

  it("выбор стиля, «+» с полем имени и переименование из меню", async () => {
    await mount(card(plainText("textBox", "Один")));
    await click(pick());
    await click(document.querySelectorAll(".named-styles__name")[3]);
    expect(calls).toEqual(["choose Факт"]);
    await click(pick());
    await click(document.querySelector(".named-styles__add")!);
    expect(calls).toContain("new Основной текст");
    const input = document.querySelector<HTMLInputElement>(".named-styles__rename")!;
    expect(input.value).toBe("Основной текст 1");
    await click(document.querySelectorAll(".named-styles__more")[0]);
    const rename = menus.at(-1)!.find((m) => m !== "separator" && m.label === "Переименовать стиль") as Exclude<MenuItem, "separator">;
    await act(async () => rename.onSelect!());
    const field = document.querySelector<HTMLInputElement>(".named-styles__rename")!;
    expect(field.value).toBe("Заголовок");
    // Как у Keynote: поле шрифтом самого стиля, без галочки в строке.
    expect(field.style.fontSize).not.toBe("");
    expect(field.closest(".named-styles__row")!.querySelector(".named-styles__check")!.textContent).toBe("");
    await act(async () => {
      const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
      set.call(field, "Шапка");
      field.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await act(async () => void field.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })));
    expect(calls).toContain("rename Заголовок Шапка");
  });

  it("удаление стиля, которым никто не пользуется, — сразу; стиля роли — через лист с заменой", async () => {
    await mount(card(plainText("textBox", "Один")));
    await click(pick());
    await click(document.querySelectorAll(".named-styles__more")[3]);
    const del = (i: number) => menus[i].find((m) => m !== "separator" && m.label === "Удалить стиль…") as Exclude<MenuItem, "separator">;
    await act(async () => del(0).onSelect!());
    expect(calls).toEqual(["delete Факт null"]);
    await click(document.querySelectorAll(".named-styles__more")[0]);
    await act(async () => del(1).onSelect!());
    expect(document.querySelector(".list-style-delete")).not.toBeNull();
    expect(document.querySelector(".named-styles")).toBeNull();
  });
  it("в конце меню «>» — «Сочетание клавиш» как у Keynote: «Нет», F1–F8, галочка у клавиши стиля, клавиши других стилей серые", async () => {
    await mount(card(plainText("textBox", "Один")));
    const t = useDocument.getState().presentation!.theme;
    await act(async () =>
      useDocument.setState({ presentation: { theme: { ...t, styleShortcuts: [{ key: 2, kind: "paragraph", style: "Факт" }, { key: 4, kind: "character", style: "Жирный" }] }, slides: [] } as never }),
    );
    await click(pick());
    await click(document.querySelectorAll(".named-styles__more")[3]);
    expect(menus[0].at(-2)).toBe("separator");
    const sub = menus[0].at(-1) as Exclude<MenuItem, "separator">;
    expect(sub.label).toBe("Сочетание клавиш");
    expect(sub.items!.map((i) => (i === "separator" ? i : [i.label, !!i.checked, !!i.disabled]))).toEqual([
      ["Нет", false, false],
      "separator",
      ["F1", false, false],
      ["F2", true, false],
      ["F3", false, false],
      ["F4", false, true],
      ["F5", false, false],
      ["F6", false, false],
      ["F7", false, false],
      ["F8", false, false],
    ]);
  });
});

describe("«Стили символов»", () => {
  it("«Нет» и стили темы своим начертанием, галочка у стиля текста", async () => {
    const text = plainText("textBox", "Один");
    text.body.paragraphs[0].runs[0].charStyleName = "Красный";
    await mount(createElement(CharStylePicker, { theme, texts: [text], disabled: false }));
    const face = document.querySelector<HTMLButtonElement>(".char-style-face")!;
    expect(face.getAttribute("aria-label")).toBe("Стиль символов: Красный");
    await click(face);
    expect(rowNames()).toEqual(["Нет", "Жирный", "Красный"]);
    expect(checks()).toEqual(["", "", "✓"]);
    // Блок выбран целиком, текст не правится: как у Keynote, окно открыто, а «+» серый.
    expect(document.querySelector<HTMLButtonElement>(".named-styles__add")!.disabled).toBe(true);
    const labels = Array.from(document.querySelectorAll<HTMLElement>(".named-styles__label"));
    expect(labels[1].style.fontWeight).toBe("700");
    expect(labels[2].style.color).toMatch(/ee2211|238, 34, 17/i);
    await click(document.querySelectorAll(".named-styles__name")[0]);
    expect(calls).toEqual(["char null"]);
  });

  it("как у Keynote, окно символов при прокрутке едет за кнопкой, но не заходит на закреплённую шапку", async () => {
    const content = document.createElement("div");
    content.className = "inspector__content";
    const head = document.createElement("div");
    head.className = "text-tab-head";
    head.getBoundingClientRect = () => ({ bottom: 160 }) as DOMRect;
    const host = document.createElement("div");
    content.append(head, host);
    document.body.appendChild(content);
    root = createRoot(host);
    await act(async () => root!.render(createElement(CharStylePicker, { theme, texts: [plainText("textBox", "Один")], disabled: false })));
    let top = 300;
    const a = document.querySelector<HTMLElement>(".char-style-face")!.closest<HTMLElement>(".list-style-anchor")!;
    a.getBoundingClientRect = () => ({ left: 1200, width: 130, top }) as DOMRect;
    await click(document.querySelector(".char-style-face")!);
    const popover = () => document.querySelector<HTMLElement>(".named-styles")!;
    expect(popover().style.top).toBe("333px");
    top = 200;
    await act(async () => void window.dispatchEvent(new Event("scroll")));
    expect(popover().style.top).toBe("233px");
    top = 40;
    await act(async () => void window.dispatchEvent(new Event("scroll")));
    expect(popover().style.top).toBe("188.5px");
    content.remove();
  });

  it("у «Нет» не переименовать и не удалить", async () => {
    await mount(createElement(CharStylePicker, { theme, texts: [plainText("textBox", "Один")], disabled: false }));
    await click(document.querySelector(".char-style-face")!);
    await click(document.querySelectorAll(".named-styles__more")[0]);
    const items = menus[0].filter((m): m is Exclude<MenuItem, "separator"> => m !== "separator");
    expect(items.find((m) => m.label === "Переименовать стиль")?.disabled).toBe(true);
    expect(items.find((m) => m.label === "Удалить стиль…")?.disabled).toBe(true);
  });
  it("как у Keynote, у выделенного текста без стиля символов «Заново определить из выбранного» серая; со стилем — у других стилей доступна", async () => {
    const editing = vi.spyOn(textEditing, "active").mockReturnValue(true);
    const redefine = (menu: MenuItem[]) => (menu.find((m) => m !== "separator" && m.label === "Заново определить из выбранного") as Exclude<MenuItem, "separator">).disabled;
    await mount(createElement(CharStylePicker, { theme, texts: [plainText("textBox", "Один")], disabled: false }));
    await click(document.querySelector(".char-style-face")!);
    await click(document.querySelectorAll(".named-styles__more")[1]);
    expect(redefine(menus[0])).toBe(true);
    act(() => root?.unmount());
    const text = plainText("textBox", "Один");
    text.body.paragraphs[0].runs[0].charStyleName = "Красный";
    await mount(createElement(CharStylePicker, { theme, texts: [text], disabled: false }));
    await click(document.querySelector(".char-style-face")!);
    await click(document.querySelectorAll(".named-styles__more")[1]);
    expect(redefine(menus[1])).toBe(false);
    editing.mockRestore();
  });

  it("в меню стиля символов тоже «Сочетание клавиш»; у «Нет» оно серое", async () => {
    await mount(createElement(CharStylePicker, { theme: { ...theme, styleShortcuts: [{ key: 7, kind: "character", style: "Красный" }] }, texts: [plainText("textBox", "Один")], disabled: false }));
    await click(document.querySelector(".char-style-face")!);
    await click(document.querySelectorAll(".named-styles__more")[2]);
    const sub = menus[0].at(-1) as Exclude<MenuItem, "separator">;
    expect(sub.label).toBe("Сочетание клавиш");
    expect((sub.items![8] as Exclude<MenuItem, "separator">).label).toBe("F7");
    expect((sub.items![8] as Exclude<MenuItem, "separator">).checked).toBe(true);
    await click(document.querySelectorAll(".named-styles__more")[0]);
    expect((menus[1].at(-1) as Exclude<MenuItem, "separator">).disabled).toBe(true);
  });
});
