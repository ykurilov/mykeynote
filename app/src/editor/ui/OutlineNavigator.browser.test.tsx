// «Вид › Структура» Keynote 14.5: строки по 26 pt, номер в белой плашке, жирный заголовок,
// пункты с точкой и сдвигом по уровню; щелчок выбирает слайд, правка в строке пишет текст объекта.
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

const commitObjectText = vi.hoisted(() => vi.fn(async () => {}));
const goToSlide = vi.hoisted(() => vi.fn());
vi.mock("../actions", () => ({ commitObjectText, goToSlide }));

import "../../styles.css";
import "../editor.css";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { OutlineNavigator } from "./OutlineNavigator";

const para = (text: string, level = 0) => ({ runs: [{ text, style: {} }], style: {}, level });
const text = (id: string, placeholder: string, paragraphs: unknown[]) => ({
  id, placeholder, locked: false, content: { type: "text", text: { body: { paragraphs }, role: "body" } },
});
const deck = () => ({
  slides: [
    { id: "s0", layout: "title", objects: [text("t0", "title", [para("Отчёт")])] },
    { id: "s1", layout: "title-body", objects: [text("t1", "title", [para("Выручка")]), text("b1", "body", [para("Первый"), para("Подпункт", 1)])] },
  ],
});

let root: Root | null = null;
let host: HTMLElement | null = null;
const selectSlide = vi.fn((id: string) => useDocument.setState({ currentSlide: id } as never));
const execute = vi.fn(async (_command: unknown) => ({ createdSlides: [] as string[] }));

beforeEach(() => {
  commitObjectText.mockClear();
  selectSlide.mockClear();
  execute.mockClear();
  vi.spyOn(HTMLElement.prototype, "setPointerCapture").mockImplementation(() => {});
  useDocument.setState({ presentation: deck(), currentSlide: "s0", selectSlide, execute } as never);
  useEditor.setState({ focus: "canvas", selectedSlides: [] } as never);
  host = document.createElement("div");
  host.className = "editor";
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 900px; height: 600px; --nav-w: 271px;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<OutlineNavigator />));
});
afterEach(() => {
  root?.unmount();
  host?.remove();
  vi.restoreAllMocks();
});

const box = (sel: string, i = 0) => host!.querySelectorAll(sel)[i].getBoundingClientRect();

test("раскладка по замеру Keynote: строки 26 pt от кнопок окна, плашка номера, заголовок с 43,5, пункт с точкой и уровнем", () => {
  const rows = host!.querySelectorAll(".outline__row");
  expect(rows).toHaveLength(4);
  expect(box(".outline__row", 0).top).toBeCloseTo(28, 0);
  expect(box(".outline__row", 1).top - box(".outline__row", 0).top).toBeCloseTo(26, 0);
  const n = box(".outline__number");
  expect([n.left, n.width, n.height]).toEqual([12.5, 23.5, 18]);
  expect(box(".outline__text--title").left).toBeCloseTo(43.5, 0);
  expect(getComputedStyle(host!.querySelector(".outline__text--title")!).fontWeight).toBe("700");
  expect(box(".outline__bullet", 0).left + 2).toBeCloseTo(49.5, 0);
  expect(box(".outline__bullet", 0).width).toBe(4);
  expect(box(".outline__row--item .outline__text", 0).left).toBeCloseTo(57.5, 0);
  expect(box(".outline__row--item .outline__text", 1).left - box(".outline__row--item .outline__text", 0).left).toBeCloseTo(12, 0);
  const sel = box(".outline__slide--current");
  expect([sel.left, sel.right]).toEqual([9, 261]);
});

test("щелчок по строке выбирает слайд: синяя строка заголовка при фокусе на колонке", async () => {
  host!.querySelectorAll(".outline__row--item")[0].dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
  expect(selectSlide).toHaveBeenCalledWith("s1");
  await vi.waitFor(() => expect(host!.querySelector(".outline__slide--strong")).not.toBeNull());
  const title = host!.querySelector(".outline__slide--strong .outline__text--title")!;
  expect(getComputedStyle(title).color).toBe("rgb(255, 255, 255)");
});

test("нажатие без указателя (специальные возможности) тоже выбирает слайд", () => {
  host!.querySelectorAll<HTMLElement>(".outline__row--title")[1].click();
  expect(selectSlide).toHaveBeenCalledWith("s1");
});

test("правка пункта в строке — новый текст абзаца в объект тела, ввод склеивается до конца правки", async () => {
  const item = host!.querySelectorAll<HTMLElement>(".outline__row--item .outline__text")[1];
  item.focus();
  expect(selectSlide).toHaveBeenCalledWith("s1");
  // Холст обводит правленый объект серой рамкой, как Keynote.
  expect(useEditor.getState().outlineEditing).toBe("b1");
  item.textContent = "Новый подпункт";
  item.dispatchEvent(new InputEvent("input", { bubbles: true }));
  const [id, next, final] = commitObjectText.mock.calls[0] as unknown as [string, { body: { paragraphs: { runs: { text: string }[]; level: number }[] } }, boolean];
  expect(id).toBe("b1");
  expect(final).toBe(false);
  expect(next.body.paragraphs[1]).toMatchObject({ runs: [{ text: "Новый подпункт" }], level: 1 });
  expect(next.body.paragraphs[0].runs[0].text).toBe("Первый");
  item.blur();
  expect(commitObjectText).toHaveBeenLastCalledWith("b1", expect.anything(), true);
  expect(useEditor.getState().outlineEditing).toBeNull();
});

const lineText = (i: number) => host!.querySelectorAll<HTMLElement>(".outline__text")[i];
const key = (el: HTMLElement, k: string, shiftKey = false) => el.dispatchEvent(new KeyboardEvent("keydown", { key: k, shiftKey, bubbles: true, cancelable: true }));
const caretAt = (el: HTMLElement, at: number) => {
  el.focus();
  const r = document.createRange();
  r.setStart(el.firstChild!, at);
  r.collapse(true);
  getSelection()!.removeAllRanges();
  getSelection()!.addRange(r);
};

test("Tab на заголовке делает слайд пунктом предыдущего; на первом слайде — ничего", async () => {
  // Строки: 0 «Отчёт», 1 «Выручка», 2 «Первый», 3 «Подпункт».
  key(lineText(0), "Tab");
  key(lineText(1), "Tab");
  await vi.waitFor(() => expect(execute).toHaveBeenCalledTimes(1));
  expect(execute).toHaveBeenCalledWith({ type: "demoteSlide", slide: "s1" });
});

test("Tab в пункте — глубже, если пункт над ним не мельче; ⇧Tab — выше или в новый слайд", async () => {
  // Пока действие строки идёт, её новые нажатия не принимаются — ждём конца каждого.
  const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
  key(lineText(2), "Tab");
  await settle();
  key(lineText(3), "Tab");
  await settle();
  key(lineText(2), "Tab", true);
  await vi.waitFor(() => expect(execute).toHaveBeenCalledTimes(1));
  expect(execute).toHaveBeenCalledWith({ type: "promoteItem", slide: "s1", paragraph: 0 });
});

test("Return в пункте режет его по курсору, на заголовке — новый слайд за этим, по макету «Добавить слайд»", async () => {
  caretAt(lineText(2), 3);
  key(lineText(2), "Enter");
  await vi.waitFor(() => expect(commitObjectText).toHaveBeenCalled());
  const [id, next] = commitObjectText.mock.calls[0] as unknown as [string, { body: { paragraphs: { runs: { text: string }[] }[] } }];
  expect(id).toBe("b1");
  expect(next.body.paragraphs.map((p) => p.runs.map((r) => r.text).join(""))).toEqual(["Пер", "вый", "Подпункт"]);
  key(lineText(0), "Enter");
  await vi.waitFor(() => expect(execute).toHaveBeenCalledWith({ type: "insertSlide", index: 1, layout: "title-body" }));
});

test("перетаскивание слайда за строку: синяя черта на границе слайдов, бросок — одна команда moveSlides", async () => {
  const title = host!.querySelectorAll<HTMLElement>(".outline__number")[1];
  const r = title.getBoundingClientRect();
  const at = (y: number) => ({ clientX: r.left + 5, clientY: y, pointerId: 1, button: 0, buttons: 1, bubbles: true });
  title.dispatchEvent(new PointerEvent("pointerdown", at(r.top + 5)));
  const nav = host!.querySelector<HTMLElement>(".outline")!;
  for (const y of [r.top, r.top - 10, 30]) {
    nav.dispatchEvent(new PointerEvent("pointermove", at(y)));
    await new Promise((resolve) => setTimeout(resolve, 0));
  }
  await vi.waitFor(() => expect(host!.querySelector<HTMLElement>(".outline__drop")!.getBoundingClientRect().top + 1).toBeCloseTo(28, 0));
  const b = host!.querySelector<HTMLElement>(".outline__drop")!.getBoundingClientRect();
  expect([b.left, b.width, b.height]).toEqual([0, 270, 2]);
  // За указателем — строка заголовка в полупрозрачном синем, на старом месте — пустая светлая плашка.
  const ghost = host!.querySelector<HTMLElement>(".outline__ghost")!.getBoundingClientRect();
  expect([ghost.left, ghost.width, ghost.height]).toEqual([9, 252, 26]);
  expect(ghost.top).toBeCloseTo(box(".outline__slide", 1).top + 30 - (r.top + 5), 0);
  expect(host!.querySelector(".outline__ghost")!.textContent).toBe("2Выручка");
  const left = host!.querySelector(".outline__slide--dragged")!;
  expect(getComputedStyle(left).backgroundColor).toBe("rgb(194, 206, 232)");
  expect(getComputedStyle(left.firstElementChild!).visibility).toBe("hidden");
  nav.dispatchEvent(new PointerEvent("pointerup", { ...at(30), buttons: 0 }));
  await vi.waitFor(() => expect(execute).toHaveBeenCalledWith({ type: "moveSlides", slides: ["s1"], toIndex: 0 }));
  expect(host!.querySelector(".outline__drop")).toBeNull();
  expect(host!.querySelector(".outline__ghost")).toBeNull();
});

test("черта встаёт и между пунктами, как в Keynote; бросок туда — слайд за слайдом этих пунктов", async () => {
  const title = host!.querySelectorAll<HTMLElement>(".outline__number")[0];
  const r = title.getBoundingClientRect();
  const at = (y: number) => ({ clientX: r.left + 5, clientY: y, pointerId: 1, button: 0, buttons: 1, bubbles: true });
  title.dispatchEvent(new PointerEvent("pointerdown", at(r.top + 5)));
  const nav = host!.querySelector<HTMLElement>(".outline")!;
  // Строки: 28 «Отчёт», 54 «Выручка», 80 «Первый», 106 «Подпункт» — мышь у границы двух пунктов.
  for (const y of [r.top + 20, 60, 104]) {
    nav.dispatchEvent(new PointerEvent("pointermove", at(y)));
    await new Promise((resolve) => setTimeout(resolve, 0));
  }
  await vi.waitFor(() => expect(host!.querySelector<HTMLElement>(".outline__drop")!.getBoundingClientRect().top + 1).toBeCloseTo(106, 0));
  nav.dispatchEvent(new PointerEvent("pointerup", { ...at(104), buttons: 0 }));
  await vi.waitFor(() => expect(execute).toHaveBeenCalledWith({ type: "moveSlides", slides: ["s0"], toIndex: 1 }));
});

test("пункт тащится за точку вместе с подпунктами, как в K (k-6): черта с меткой от точки, блок бледнеет и едет за указателем, бросок — одна moveItems", async () => {
  // Строки: 28 «Отчёт», 54 «Выручка», 80 «Первый», 106 «Подпункт» (уровень 1).
  const bullet = host!.querySelectorAll<HTMLElement>(".outline__bullet")[0];
  const r = bullet.getBoundingClientRect();
  const at = (y: number) => ({ clientX: r.left + 2, clientY: y, pointerId: 1, button: 0, buttons: 1, bubbles: true });
  bullet.dispatchEvent(new PointerEvent("pointerdown", at(r.top + 2)));
  // Нажатый за точку пункт выбран: синяя строка, заголовок его слайда — не синий.
  await vi.waitFor(() => expect(Array.from(host!.querySelectorAll(".outline__row--picked"), (el) => el.textContent)).toEqual(["Первый"]));
  expect(host!.querySelector(".outline__slide--strong")).toBeNull();
  const nav = host!.querySelector<HTMLElement>(".outline")!;
  for (const y of [r.top - 10, 60, 56]) {
    nav.dispatchEvent(new PointerEvent("pointermove", at(y)));
    await new Promise((resolve) => setTimeout(resolve, 0));
  }
  // Над заголовком «Выручки» — в пункты слайда «Отчёт», верхний уровень: черта от точки пункта.
  await vi.waitFor(() => expect(host!.querySelector<HTMLElement>(".outline__drop")!.getBoundingClientRect().top + 1).toBeCloseTo(54, 0));
  const line = host!.querySelector<HTMLElement>(".outline__drop")!.getBoundingClientRect();
  expect([line.left, line.right]).toEqual([46, 270]);
  const mark = getComputedStyle(host!.querySelector(".outline__drop")!, "::before");
  expect([mark.width, mark.height, mark.top]).toEqual(["3.5px", "9px", "-3.5px"]);
  const ghostRows = host!.querySelectorAll(".outline__ghost .outline__row");
  expect(Array.from(ghostRows, (el) => el.textContent)).toEqual(["Первый", "Подпункт"]);
  const faded = host!.querySelectorAll<HTMLElement>(".outline__row--dragged");
  expect(Array.from(faded, (el) => [el.textContent, getComputedStyle(el).opacity, getComputedStyle(el).visibility])).toEqual([
    ["Первый", "0.3", "visible"],
    ["Подпункт", "0.3", "visible"],
  ]);
  nav.dispatchEvent(new PointerEvent("pointerup", { ...at(56), buttons: 0 }));
  await vi.waitFor(() => expect(execute).toHaveBeenCalledWith({ type: "moveItems", slide: "s1", paragraph: 0, toSlide: "s0", before: 0, level: 0 }));
  expect(host!.querySelector(".outline__drop")).toBeNull();
});

test("пункт, брошенный левее точек, становится слайдом, как в K (kd, ke): черта во всю ширину без метки", async () => {
  execute.mockResolvedValueOnce({ createdSlides: ["s9"] });
  const bullet = host!.querySelectorAll<HTMLElement>(".outline__bullet")[0];
  const r = bullet.getBoundingClientRect();
  const at = (x: number, y: number) => ({ clientX: x, clientY: y, pointerId: 1, button: 0, buttons: 1, bubbles: true });
  bullet.dispatchEvent(new PointerEvent("pointerdown", at(r.left + 2, r.top + 2)));
  const nav = host!.querySelector<HTMLElement>(".outline")!;
  // На 8 pt левее — уже меньше верхнего уровня (в K хватило 8 pt).
  for (const y of [r.top - 10, 60, 56]) {
    nav.dispatchEvent(new PointerEvent("pointermove", at(r.left - 6, y)));
    await new Promise((resolve) => setTimeout(resolve, 0));
  }
  await vi.waitFor(() => expect(host!.querySelector<HTMLElement>(".outline__drop")!.getBoundingClientRect().top + 1).toBeCloseTo(54, 0));
  const line = host!.querySelector<HTMLElement>(".outline__drop")!;
  expect([line.getBoundingClientRect().left, line.getBoundingClientRect().right]).toEqual([0, 270]);
  expect(line.classList.contains("outline__drop--item")).toBe(false);
  nav.dispatchEvent(new PointerEvent("pointerup", { ...at(r.left - 6, 56), buttons: 0 }));
  await vi.waitFor(() =>
    expect(execute).toHaveBeenCalledWith({ type: "moveItems", slide: "s1", paragraph: 0, toSlide: "s0", before: 0, level: 0, asSlide: true }),
  );
  await vi.waitFor(() => expect(goToSlide).toHaveBeenCalledWith("s9"));
});

test("колонку убрали во время правки строки — серой рамки правки на слайде не остаётся", () => {
  host!.querySelectorAll<HTMLElement>(".outline__row--item .outline__text")[0].focus();
  expect(useEditor.getState().outlineEditing).toBe("b1");
  flushSync(() => root!.render(<div />));
  expect(useEditor.getState().outlineEditing).toBeNull();
});
