// @vitest-environment happy-dom
// «Стили списков», как у Keynote: имя стиля на кнопке («Нет*» после своих правок), в окне — стили темы,
// галочка у текущего, синяя «Обновить» у изменённого.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { NamedListStyle } from "../../../../bindings/NamedListStyle";
import type { ParagraphStyle } from "../../../../bindings/ParagraphStyle";
import type { TextContent } from "../../../../bindings/TextContent";
import type { Theme } from "../../../../bindings/Theme";

const calls: string[] = [];
const patches: ParagraphStyle[] = [];
vi.mock("../../../textFormat", () => ({ formatParagraph: (p: ParagraphStyle) => void patches.push(p) }));
vi.mock("../../../colorPanel", () => ({ attachColorPanel: () => () => {} }));
type MenuItem = { label: string; disabled?: boolean; onSelect?: () => void } | "separator";
const menus: MenuItem[][] = [];
vi.mock("../../Popover", async (actual) => ({
  ...(await actual<typeof import("../../Popover")>()),
  popupMenu: async (items: MenuItem[]) => void menus.push(items),
}));
vi.mock("../../../listStyleActions", () => ({
  chooseListStyle: (n: string) => void calls.push(`choose ${n}`),
  clearListStyleOverride: () => void calls.push("clear"),
  deleteListStyleReplacing: (n: string, r: string) => void calls.push(`delete ${n} ${r}`),
  newListStyleFromSelection: (b: string) => void calls.push(`new ${b}`),
  redefineListStyleFromSelection: (n: string) => void calls.push(`redefine ${n}`),
  renameListStyleTo: (f: string, t: string) => void calls.push(`rename ${f} ${t}`),
}));

import cases from "../../../logic/listStyles.cases.json";
import { plainText } from "../../../logic/objects";
import { testTheme } from "../../../logic/testTheme";
import { ListSection } from "./ListSection";
import { insideWindow, overWindow } from "./ListStylePicker";
import { galleryPlace } from "./BulletPicturePicker";
import { useDocument } from "../../../../core/store";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const theme: Theme = { ...testTheme, listStyles: cases.styles as NamedListStyle[] };
let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  calls.length = 0;
  patches.length = 0;
  menus.length = 0;
});

async function mount(paragraphStyle: ParagraphStyle) {
  const text: TextContent = { ...plainText("textBox", "Один"), paragraphStyle };
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(ListSection, { text, theme })));
}
const face = () => document.querySelector<HTMLButtonElement>(".list-style-face")!;
const click = async (el: Element) => act(async () => void (el as HTMLElement).click());

describe("«Стили списков»", () => {
  it("кнопка показывает стиль, окно — стили темы с галочкой у текущего", async () => {
    await mount({ listStyle: "С числами" });
    expect(face().textContent).toBe("С числами");
    await click(face());
    const rows = Array.from(document.querySelectorAll(".list-styles__row"));
    expect(rows.map((r) => r.querySelector(".list-styles__name")!.textContent)).toEqual(["Нет", "Пункт", "Изображение", "С буквами", "С числами"]);
    expect(rows.map((r) => r.querySelector(".list-styles__check")!.textContent)).toEqual(["", "", "", "", "✓"]);
    expect(rows.map((r) => r.querySelector(".list-styles__marker")!.textContent)).toEqual(["", "•", "", "A.", "1."]);
    expect(rows[2].querySelector(".list-styles__marker img")?.getAttribute("src")).toMatch(/^data:image\/svg\+xml,/);
    expect(document.querySelector(".list-styles__update")).toBeNull();
  });

  it("выбор стиля в окне", async () => {
    await mount({ listStyle: "Нет" });
    await click(face());
    await click(document.querySelectorAll(".list-styles__name")[1]);
    expect(calls).toEqual(["choose Пункт"]);
  });

  it("свои поля поверх стиля: «*» и синяя «Обновить» переопределяет стиль", async () => {
    await mount({ listStyle: "Пункт", bulletSize: 2 });
    expect(face().textContent).toBe("Пункт*");
    await click(face());
    await click(document.querySelector(".list-styles__update")!);
    expect(calls).toEqual(["redefine Пункт"]);
  });

  it("правка списка у текста без своего стиля пишет показанное имя: «Нет» → «Цифры» даёт «Нет*»", async () => {
    await mount({});
    expect(face().textContent).toBe("Нет");
    const type = document.querySelector<HTMLSelectElement>('[aria-label="Вид пунктов"]')!;
    await act(async () => {
      type.value = "numbered";
      type.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(patches[0].listStyle).toBe("Нет");
    expect(patches[0].bullet?.type).toBe("numbered");
  });

  it("«+» создаёт стиль из выбранного", async () => {
    await mount({ listStyle: "Пункт" });
    await click(face());
    await click(document.querySelector('[aria-label="Новый стиль списка"]')!);
    expect(calls).toEqual(["new Пункт"]);
  });

  it("меню «>» как у Keynote: «Заново определить» серый у текущего без «*», «Очистить замену» у текущего с «*», «Нет» не переименовать и не удалить", async () => {
    await mount({ listStyle: "Нет", textIndent: 30 });
    await click(face());
    const more = document.querySelectorAll(".list-styles__more");
    await click(more[0]);
    await click(more[3]);
    const off = (m: MenuItem[]) => m.filter((i) => i !== "separator").map((i) => (i as { label: string; disabled?: boolean }).disabled ?? false);
    expect(off(menus[0])).toEqual([false, false, true, true, false]);
    expect(off(menus[1])).toEqual([false, true, false, false, false]);
    act(() => root?.unmount());
    menus.length = 0;
    await mount({ listStyle: "Пункт" });
    await click(face());
    await click(document.querySelectorAll(".list-styles__more")[1]);
    expect(off(menus[0])).toEqual([true, true, false, false, false]);
    // В конце — «Сочетание клавиш», как у стилей абзацев и символов.
    expect((menus[0].at(-1) as { label: string }).label).toBe("Сочетание клавиш");
  });

  it("«Удалить стиль…»: стилем пользуются — лист с пустой заменой и серой «OK»; не пользуются — удаляется сразу", async () => {
    const pick = (label: string) => (menus.at(-1)!.find((i) => i !== "separator" && i.label === label) as { onSelect: () => void }).onSelect;
    const used: TextContent = { ...plainText("textBox", "Один"), paragraphStyle: { listStyle: "С числами" } };
    useDocument.setState({ presentation: { theme, slides: [{ objects: [{ content: { type: "text", text: used } }] }] } as never, documentPresentation: null });
    await mount({ listStyle: "Пункт" });
    await click(face());
    await click(document.querySelectorAll(".list-styles__more")[4]);
    await act(async () => pick("Удалить стиль…")());
    const sheet = document.querySelector('[role="dialog"][aria-label="Удалить стиль"]')!;
    const ok = Array.from(sheet.querySelectorAll("button")).find((b) => b.textContent === "OK")!;
    expect(ok.disabled).toBe(true);
    const choice = sheet.querySelector<HTMLSelectElement>("select")!;
    await act(async () => {
      choice.value = "Пункт";
      choice.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(ok.disabled).toBe(false);
    await click(ok);
    expect(calls).toEqual(["delete С числами Пункт"]);
    expect(document.querySelector('[aria-label="Удалить стиль"]')).toBeNull();

    calls.length = 0;
    await click(document.querySelectorAll(".list-styles__more")[3]);
    await act(async () => pick("Удалить стиль…")());
    expect(calls).toEqual(["delete С буквами Нет"]);
    useDocument.setState({ presentation: null });
  });

  it("«Пункты‑картинки», как у Keynote: первая картинка галереи и «Размер» 80 %, окно галереи 4 в ряд и «Пользовательская картинка…»", async () => {
    await mount({});
    const type = document.querySelector<HTMLSelectElement>('[aria-label="Вид пунктов"]')!;
    await act(async () => {
      type.value = "image";
      type.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(patches[0].bullet).toEqual({ type: "image", picture: { kind: "square" } });
    expect(patches[0].bulletSize).toBe(0.8);

    act(() => root?.unmount());
    patches.length = 0;
    await mount({ bullet: { type: "image", picture: { kind: "ring" } }, bulletSize: 0.8 });
    expect(document.body.textContent).toContain("Текущее изображение:");
    expect(document.querySelector<HTMLInputElement>('[aria-label="Размер пункта"]')).not.toBeNull();
    await click(document.querySelector('[aria-label="Тип пункта"]')!);
    const items = Array.from(document.querySelectorAll(".bullet-pictures__item"));
    expect(items.map((i) => i.getAttribute("aria-pressed"))).toEqual(["false", "false", "false", "true", "false", "false"]);
    expect(document.querySelector(".bullet-pictures__custom")!.textContent).toBe("Пользовательская картинка…");
    await click(items[5]);
    expect(patches[0].bullet).toEqual({ type: "image", picture: { kind: "diamond" } });
    expect(document.querySelector(".bullet-pictures")).toBeNull();
  });

  it("римские цифры: «Число» по умолчанию 36 пт, как у Keynote; своё значение остаётся", async () => {
    const roman = async (style: ParagraphStyle) => {
      act(() => root?.unmount());
      patches.length = 0;
      await mount(style);
      const select = document.querySelector<HTMLSelectElement>('[aria-label="Тип пункта"]')!;
      await act(async () => {
        select.value = "upperRoman-dot";
        select.dispatchEvent(new Event("change", { bubbles: true }));
      });
      return patches[0];
    };
    const numbered = { type: "numbered", start: 1, format: { kind: "decimal", wrap: "dot" }, tiered: false, restart: false } as const;
    expect((await roman({ bullet: numbered })).bulletIndent).toBe(36);
    expect((await roman({ bullet: numbered, bulletIndent: 10 })).bulletIndent).toBeUndefined();
  });

  it("окно «Пункты-картинки» под кнопкой, а без места снизу в окне программы — над ней", () => {
    const well = { getBoundingClientRect: () => ({ left: 600, width: 68, top: 700, bottom: 732 }) } as HTMLElement;
    expect(galleryPlace(well, 1440, 1100)).toEqual({ style: { position: "fixed", left: 634, top: 742, "--arrow-x": "100px" }, above: false });
    expect(galleryPlace(well, 1440, 900)).toEqual({ style: { position: "fixed", left: 634, top: 690, transform: "translate(-50%, -100%)", "--arrow-x": "100px" }, above: true });
    // У правого края: центр кнопки 1404, окно 200 — середина окна 1332, стрелка на 172 от его левого края.
    const edge = { getBoundingClientRect: () => ({ left: 1370, width: 68, top: 700, bottom: 732 }) } as HTMLElement;
    expect(galleryPlace(edge, 1440, 1100)?.style).toMatchObject({ left: 1332, "--arrow-x": "172px" });
  });

  it("у правого края окна программы окно сдвигается внутрь, стрелка остаётся над кнопкой", () => {
    const button = (left: number) => ({ getBoundingClientRect: () => ({ left, width: 110 }) }) as HTMLElement;
    window.innerWidth = 1440;
    expect(insideWindow(button(600))).toBeUndefined();
    // Кнопка у края: центр 1385, окно 246 — правый край 1508 > 1432, сдвиг −76.
    expect(insideWindow(button(1330))).toEqual({ transform: "translateX(calc(-50% + -76px))", "--arrow-x": "199px" });
  });

  it("стрелка над своей частью кнопки: окно встаёт по центру под ней, у края — сдвигается внутрь", () => {
    const box = (left: number, width: number) => ({ getBoundingClientRect: () => ({ left, width }) }) as HTMLElement;
    window.innerWidth = 1440;
    // «Стили абзацев» при «Обновить»: карточка 1180…1430 (центр 1305), кнопка имени 1180…1340 (центр 1260) — окно на 45 левее.
    expect(insideWindow(box(1180, 250), 248, box(1180, 160))).toEqual({ transform: "translateX(calc(-50% + -45px))", "--arrow-x": "124px" });
  });

  it("окно стилей поверх окна программы: не обрезается краем панели, стрелка над кнопкой", () => {
    const box = (left: number, width: number, top = 0) => ({ getBoundingClientRect: () => ({ left, width, top }) }) as HTMLElement;
    window.innerWidth = 1440;
    // «Стили абзацев» при «Обновить»: окно 248 по центру под кнопкой имени (центр 1260), на 52 ниже верха карточки.
    expect(overWindow(box(1180, 250, 100), 248, 52, box(1180, 160))).toEqual({ position: "fixed", left: 1136, top: 152, transform: "none", "--arrow-x": "124px" });
    // «Стили символов» у края окна программы: середина кнопки 1375, окно 245 прижато к краю (1187), стрелка над серединой кнопки.
    expect(overWindow(box(1320, 110, 300), 245, 26)).toEqual({ position: "fixed", left: 1187, top: 326, transform: "none", "--arrow-x": "188px" });
    // Кнопка ушла под шапку: окно не выше `minTop`.
    expect(overWindow(box(1320, 110, 40), 245, 26, null, 188.5)?.top).toBe(188.5);
  });
});
