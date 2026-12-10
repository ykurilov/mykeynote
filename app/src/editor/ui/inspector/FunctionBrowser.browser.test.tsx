// Обзор функций в инспекторе, как у Keynote: пока правят формулу, справа — разделы,
// функции раздела, описание выбранной и кнопка «Вставить функцию».
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../../styles.css";
import "../../editor.css";
import { useFormulaInsert } from "../../formulaInsert";
import { FunctionBrowser } from "./FunctionBrowser";

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  useFormulaInsert.setState({ insert: null });
});

function mount() {
  const insert = vi.fn();
  useFormulaInsert.setState({ insert });
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 260px; height: 700px;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<FunctionBrowser />));
  return insert;
}

const q = <T extends Element = HTMLElement>(s: string) => host!.querySelector<T>(s)!;
const option = (list: string, name: string) =>
  [...host!.querySelectorAll<HTMLElement>(`[aria-label='${list}'] [role='option']`)].find((o) => o.textContent === name)!;
const names = (list: string) => [...host!.querySelectorAll(`[aria-label='${list}'] [role='option']`)].map((o) => o.textContent);

test("‹ › — одна капсула, «Вставить функцию» — скруглённый прямоугольник", () => {
  mount();
  const capsule = q(".fn-browser__history");
  expect(capsule.querySelectorAll("button").length).toBe(2);
  expect(parseFloat(getComputedStyle(capsule).borderTopLeftRadius)).toBeGreaterThan(3);
  expect(parseFloat(getComputedStyle(q("button.fn-browser__insert")).borderTopLeftRadius)).toBe(5);
});

test("раздел, функция, описание и вставка в формулу", () => {
  const insert = mount();
  flushSync(() => option("Разделы", "Статистика").click());
  expect(names("Функции")).toContain("СРЗНАЧ");
  expect(names("Функции")).not.toContain("ЕСЛИ");
  flushSync(() => option("Функции", "СРЗНАЧ").click());
  expect(q(".fn-browser__about").textContent).toContain("СРЗНАЧ");
  expect(q(".fn-browser__syntax").textContent).toMatch(/^СРЗНАЧ\(/);
  flushSync(() => q<HTMLButtonElement>("button.fn-browser__insert").click());
  expect(insert).toHaveBeenCalledWith("СРЗНАЧ");
});

test("поиск по имени, двойной щелчок по функции вставляет её", () => {
  const insert = mount();
  const search = q<HTMLInputElement>("[aria-label='Поиск функции']");
  search.focus();
  document.execCommand("insertText", false, "счёт");
  expect(names("Функции")).toEqual(["СЧЕТ", "СЧЕТЕСЛИ", "СЧЕТЕСЛИМН", "СЧЕТЗ", "СЧЕТСООТВ"]);
  flushSync(() => option("Функции", "СЧЕТЗ").dispatchEvent(new MouseEvent("dblclick", { bubbles: true })));
  expect(insert).toHaveBeenCalledWith("СЧЕТЗ");
});

test("до выбора нет подсветки; синтаксис и аргументы — как у Keynote; ‹ › ходят по просмотренным", () => {
  const insert = mount();
  expect(host!.querySelectorAll("[aria-label='Функции'] .fn-browser__item--on").length).toBe(0);
  // Как у Keynote: до выбора описана первая функция списка, и «Вставить функцию» вставляет её.
  const first = names("Функции")[0];
  expect(q(".fn-browser__syntax b").textContent).toBe(first);
  flushSync(() => q<HTMLButtonElement>("button.fn-browser__insert").click());
  expect(insert).toHaveBeenCalledWith(first);
  flushSync(() => option("Функции", "ОКРУГЛ").click());
  expect(q("[aria-label='Функции'] .fn-browser__item--on").textContent).toBe("ОКРУГЛ");
  expect(q(".fn-browser__syntax b").textContent).toBe("ОКРУГЛ");
  expect([...host!.querySelectorAll(".fn-browser__syntax i")].map((i) => i.textContent)).toEqual(["число", "[знаков]"]);
  expect(getComputedStyle(q(".fn-browser__syntax")).fontFamily).not.toMatch(/mono|Menlo/i);
  expect([...host!.querySelectorAll(".fn-browser__args li i")].map((i) => i.textContent)).toEqual(["число:", "знаков:"]);
  // Кнопка — сразу под списками, описание — ниже.
  const lists = q(".fn-browser__lists").getBoundingClientRect();
  const button = q("button.fn-browser__insert").getBoundingClientRect();
  expect(button.top - lists.bottom).toBeLessThan(16);
  expect(q(".fn-browser__about").getBoundingClientRect().top).toBeGreaterThan(button.bottom);

  const back = q<HTMLButtonElement>("[aria-label='Назад']");
  const forward = q<HTMLButtonElement>("[aria-label='Вперёд']");
  flushSync(() => option("Функции", "СУММ").click());
  flushSync(() => back.click());
  expect(q(".fn-browser__title").textContent).toContain("ОКРУГЛ");
  expect(back.disabled).toBe(true);
  flushSync(() => forward.click());
  expect(q(".fn-browser__title").textContent).toContain("СУММ");
  expect(forward.disabled).toBe(true);
});

test("«Недавние» второй строкой, под ними пустой разделитель; лупа в поиске; вставленная функция — в «Недавних»", () => {
  mount();
  expect(names("Разделы").slice(0, 2)).toEqual(["Все", "Недавние"]);
  const rows = [...host!.querySelectorAll("[aria-label='Разделы'] li")];
  expect(rows[2].getAttribute("role"), "третья строка — разделитель, не раздел").toBe("separator");
  expect(rows[2].textContent).toBe("");
  const icon = q(".fn-browser__search-icon").getBoundingClientRect();
  const search = q("input.fn-browser__search").getBoundingClientRect();
  expect(icon.left - search.left).toBeLessThan(14);
  expect(parseFloat(getComputedStyle(q("input.fn-browser__search")).paddingLeft)).toBeGreaterThan(icon.right - search.left);
  flushSync(() => option("Функции", "ОКРУГЛ").dispatchEvent(new MouseEvent("dblclick", { bubbles: true })));
  flushSync(() => option("Разделы", "Недавние").click());
  expect(names("Функции")[0]).toBe("ОКРУГЛ");
});

test("все разделы видны без прокрутки, как у Keynote", () => {
  mount();
  const sections = q("[aria-label='Разделы']");
  expect(names("Разделы").at(-1)).toBe("Числовые");
  expect(sections.scrollHeight).toBeLessThanOrEqual(sections.clientHeight);
});

test("длинное имя раздела — многоточие внутри своей колонки", () => {
  mount();
  const row = option("Разделы", "Тригонометрические");
  const name = row.querySelector<HTMLElement>(".fn-browser__name")!;
  expect(getComputedStyle(name).textOverflow).toBe("ellipsis");
  expect(name.getBoundingClientRect().right).toBeLessThanOrEqual(row.getBoundingClientRect().right);
  expect(name.scrollWidth).toBeGreaterThan(name.clientWidth);
});

test("выделение как у Keynote: у «Все» раздел серый; выбрана функция — раздел серый, функция синяя", () => {
  mount();
  const blue = (el: HTMLElement) => el.classList.contains("fn-browser__item--on");
  const gray = (el: HTMLElement) => el.classList.contains("fn-browser__item--dim");
  expect(gray(option("Разделы", "Все")) && !blue(option("Разделы", "Все"))).toBe(true);
  flushSync(() => option("Разделы", "Статистика").click());
  expect(blue(option("Разделы", "Статистика"))).toBe(true);
  flushSync(() => option("Функции", "ДИСП").click());
  expect(gray(option("Разделы", "Статистика")) && !blue(option("Разделы", "Статистика"))).toBe(true);
  expect(blue(option("Функции", "ДИСП"))).toBe(true);
  expect(getComputedStyle(option("Разделы", "Статистика")).backgroundColor).not.toBe(getComputedStyle(option("Функции", "ДИСП")).backgroundColor);
});

test("под аргументами — «Примечания» и «Примеры» из справки функции", () => {
  mount();
  flushSync(() => option("Функции", "ABS").click());
  const about = q(".fn-browser__about");
  const heads = [...about.querySelectorAll("h4")].map((h) => h.textContent);
  expect(heads).toEqual(["Примечания", "Примеры"]);
  expect(about.querySelectorAll(".fn-browser__notes li").length).toBeGreaterThan(0);
  const example = about.querySelector(".fn-browser__examples li")!;
  expect(example.querySelector("code")!.textContent).toMatch(/^=ABS\(/);
  expect(example.textContent).toContain("возвращает");
});
