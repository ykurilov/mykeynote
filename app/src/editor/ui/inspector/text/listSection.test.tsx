// @vitest-environment happy-dom
// «Пункты и списки › Цифры», как у Keynote: «Отступ» Число/Текст, «Номер:» размер и цвет,
// меню вида номера из 15 пунктов, «Многоуровневая нумерация», «Продолжать с предыдущей» / «Начать с:».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { Bullet } from "../../../../bindings/Bullet";
import type { ParagraphStyle } from "../../../../bindings/ParagraphStyle";
import type { TextContent } from "../../../../bindings/TextContent";

const patches: ParagraphStyle[] = [];
vi.mock("../../../textFormat", () => ({ formatParagraph: (p: ParagraphStyle) => void patches.push(p) }));
vi.mock("../../../colorPanel", () => ({ attachColorPanel: () => () => {} }));

import { numberedBullet } from "../../../logic/listNumbering";
import { plainText } from "../../../logic/objects";
import { testTheme } from "../../../logic/testTheme";
import { ListSection } from "./ListSection";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  patches.length = 0;
});

async function mount(bullet: Bullet) {
  const text: TextContent = { ...plainText("textBox", "Один\nДва"), paragraphStyle: { bullet } };
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(ListSection, { text, theme: testTheme })));
}
const q = <T extends HTMLElement>(label: string) => document.querySelector(`[aria-label="${label}"]`) as T | null;
const radios = () => Array.from(document.querySelectorAll<HTMLInputElement>('input[type="radio"]'));

describe("«Цифры» в «Пунктах и списках»", () => {
  it("тип списка подписан как у Keynote, у чисел — «Число» и «Номер:», без «Выровнять»", async () => {
    await mount(numberedBullet());
    const type = q<HTMLSelectElement>("Вид пунктов")!;
    expect(Array.from(type.options).map((o) => o.text)).toEqual(["Без пунктов", "Текстовые пункты", "Пункты‑картинки", "Цифры"]);
    expect(type.value).toBe("numbered");
    expect(document.body.textContent).toContain("Число");
    expect(document.body.textContent).toContain("Номер:");
    expect(q("Размер номера")).not.toBeNull();
    expect(q("Цвет номера")).not.toBeNull();
    expect(q("Выровнять пункт")).toBeNull();
  });

  it("меню вида номера — 15 пунктов в порядке Keynote, выбор меняет только вид", async () => {
    await mount({ ...numberedBullet(), start: 4, tiered: true });
    const format = q<HTMLSelectElement>("Тип пункта")!;
    const labels = Array.from(format.options).map((o) => o.text);
    expect(labels).toHaveLength(15);
    expect(labels.slice(0, 4)).toEqual(["1. 2. 3. 4.", "(1) (2) (3) (4)", "1) 2) 3) 4)", "I. II. III. IV."]);
    expect(labels[14]).toBe("a) b) c) d)");
    expect(format.selectedOptions[0].text).toBe("1. 2. 3. 4.");
    await act(async () => {
      format.value = format.options[13].value;
      format.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(patches.at(-1)?.bullet).toEqual({ type: "numbered", start: 4, format: { kind: "lowerAlpha", wrap: "parens" }, tiered: true, restart: false });
  });

  it("«Многоуровневая нумерация» и «Начать с:» ставят свои поля", async () => {
    await mount(numberedBullet());
    const tiered = Array.from(document.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')).find((i) => i.parentElement?.textContent?.includes("Многоуровневая нумерация"))!;
    await act(async () => tiered.click());
    expect(patches.at(-1)?.bullet).toMatchObject({ tiered: true });

    const [cont, restart] = radios();
    expect(cont.checked).toBe(true);
    expect(cont.parentElement?.textContent).toBe("Продолжать с предыдущей");
    expect(restart.parentElement?.textContent).toBe("Начать с:");
    expect(q<HTMLInputElement>("Начальный номер")!.disabled).toBe(true);
    await act(async () => restart.click());
    expect(patches.at(-1)?.bullet).toMatchObject({ type: "numbered", restart: true, start: 1 });
  });

  it("при «Начать с:» поле начала доступно", async () => {
    await mount({ ...numberedBullet(), restart: true, start: 7 });
    expect(radios()[1].checked).toBe(true);
    const start = q<HTMLInputElement>("Начальный номер")!;
    expect(start.disabled).toBe(false);
    expect(start.value).toBe("7");
  });

  it("у римских «Начать с:» пишет «III», ввод «V» даёт 5", async () => {
    await mount({ ...numberedBullet(), format: { kind: "upperRoman", wrap: "dot" }, restart: true, start: 3 });
    const start = q<HTMLInputElement>("Начальный номер")!;
    expect(start.value).toBe("III");
    await act(async () => {
      start.value = "V";
      start.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    });
    expect(patches.at(-1)?.bullet).toMatchObject({ type: "numbered", start: 5 });
  });
});
