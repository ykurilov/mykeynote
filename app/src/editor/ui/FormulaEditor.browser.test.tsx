// Редактор формулы ячейки, как в Keynote (кадр 3b): плашка на верхнем крае ячейки,
// ссылки таблетками, × вместо *, ✕ и ✓; ячейка в синей рамке, ячейки из ссылок подсвечены.
import { StrictMode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

vi.mock("../actions", () => ({ commitCellText: vi.fn(async () => undefined) }));
vi.mock("../cellActions", () => ({ cellEditingDone: vi.fn() }));

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";
import * as actions from "../actions";
import * as cellActions from "../cellActions";
import { newTable, setCellText } from "../logic/table";
import { useFormulaInsert } from "../formulaInsert";
import type { NamedTable } from "../logic/slideTables";
import { FormulaEditor } from "./FormulaEditor";

// Ячейки по 100×40, таблица с (50, 50): B1 — x 150…250, y 50…90.
const table = setCellText(setCellText(newTable(2, 2, { columnWidth: 100, rowHeight: 40 }), 0, 0, "5"), 0, 1, "=A1*2");
const object = { id: "t", frame: { x: 50, y: 50, width: 200, height: 80, rotation: 0 }, content: { type: "table", ...table } } as unknown as SlideObject;

let root: Root | null = null;
let host: HTMLElement | null = null;
beforeEach(() => vi.clearAllMocks());
afterEach(() => {
  root?.unmount();
  host?.remove();
});

function mount(fresh = false, strict = false, target: SlideObject = object, tables?: NamedTable[], background?: string, scale = 1) {
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 600px; height: 400px;";
  document.body.append(host);
  root = createRoot(host);
  const editor = <FormulaEditor object={target} row={0} col={1} scale={scale} fresh={fresh} tables={tables} background={background} />;
  flushSync(() => root!.render(strict ? <StrictMode>{editor}</StrictMode> : editor));
}

const q = <T extends Element = HTMLElement>(s: string) => host!.querySelector<T>(s)!;
const box = (s: string) => q(s).getBoundingClientRect();
/** Видимый текст поля: невидимые места для курсора у таблеток не в счёт. */
const shown = (el: Element) => (el.textContent ?? "").replaceAll("\u200b", "");
const saved = () => vi.mocked(actions.commitCellText).mock.calls.map((c) => (c[3] as TextContent).body.paragraphs[0].runs[0].text);

test("плашка на верхнем крае ячейки: ссылка таблеткой, умножение знаком ×", () => {
  mount();
  const field = q("[aria-label='Формула']");
  expect(q(".formula-pill").textContent).toBe("A1");
  expect(shown(field)).toBe("A1×2");
  const bar = box(".formula-bar");
  expect(Math.round(bar.top)).toBe(52);
  // Как у Keynote: поле правым краем по правому краю ячейки, кнопки сразу за ним,
  // вся плашка с кнопками — около 250 точек, хоть ячейка и уже.
  expect(Math.round(bar.right)).toBe(250);
  expect(Math.round(box(".formula-bar__buttons").left)).toBe(250);
  expect(Math.abs(box(".formula-bar__buttons").right - bar.left - 250)).toBeLessThanOrEqual(2);
});

test("в широкой ячейке поле во всю её ширину, «fx» левее ячейки, как у Keynote", () => {
  // B1 — x 350…650: ячейка шире наименьшей плашки.
  const wide = setCellText(newTable(2, 2, { columnWidth: 300, rowHeight: 40 }), 0, 0, "5");
  mount(false, false, { ...object, frame: { ...object.frame, width: 600 }, content: { type: "table", ...wide } } as unknown as SlideObject);
  expect(Math.round(box(".formula-bar").right)).toBe(650);
  expect(Math.round(box("[aria-label='Формула']").left)).toBe(350);
  expect(box(".formula-bar__zone").right).toBeLessThanOrEqual(351);
});

test("функция — белая плашка «СУММ ▾» без скобок, её аргументы — таблетки внутри; формула сохраняется со скобками", () => {
  mount(false, false, tableWith("=A1+СУММ(A1:B2;МАКС(A2;1))"));
  const field = q("[aria-label='Формула']");
  expect(all(".formula-fn__name").map((n) => n.textContent)).toEqual(["СУММ", "МАКС"]);
  expect(css(q(".formula-fn__name"), "background-color")).toBe("rgb(255, 255, 255)");
  // Треугольник ▾ нарисован, а не символом: тот в окне приложения выходит точкой. У имени — чёрный, у таблетки — цвета ссылки.
  const tri = (el: Element) => getComputedStyle(el, "::after");
  expect(parseFloat(tri(q(".formula-fn__name")).borderTopWidth)).toBeGreaterThanOrEqual(4);
  expect(tri(q(".formula-fn__name")).borderTopColor).toBe("rgb(29, 29, 31)");
  expect(parseFloat(tri(q(".formula-pill")).borderTopWidth)).toBeGreaterThanOrEqual(4);
  expect(tri(q(".formula-pill")).borderTopColor).not.toMatch(/^rgba?\(0, 0, 0(, 0)?\)$|rgb\(29, 29, 31\)/);
  expect(shown(field)).not.toMatch(/[()]/);
  // Ссылки-аргументы — внутри плашки своей функции, вложенная функция — внутри внешней.
  const outer = q(".formula-fn");
  expect(all(".formula-pill").filter((p) => outer.contains(p)).map((p) => p.textContent)).toEqual(["A1:B2", "A2"]);
  expect(outer.querySelector(".formula-fn")?.querySelector(".formula-fn__name")?.textContent).toBe("МАКС");
  typeAtEnd("+1");
  flushSync(() => q<HTMLButtonElement>("[aria-label='Принять']").click());
  expect(saved()).toEqual(["=A1+СУММ(A1:B2;МАКС(A2;1))+1"]);
});

test("плашка — только у имени функции, аргументы — в бледных скобках-дугах, шрифт мельче, как у Keynote", () => {
  mount(false, false, tableWith("=СУММ(A1:B2)"));
  const call = q(".formula-fn");
  expect(css(call, "background-color")).toBe("rgba(0, 0, 0, 0)");
  expect(css(call, "box-shadow")).toBe("none");
  expect(css(q(".formula-fn__name"), "box-shadow")).not.toBe("none");
  // «(» — дуга сразу за именем, «)» — правый край функции; обе бледные.
  const pale = (color: string) => Number(color.match(/rgba\(.*, ([\d.]+)\)$/)?.[1] ?? 1) < 0.5;
  const open = getComputedStyle(q(".formula-fn__name"), "::before");
  expect(parseFloat(open.borderLeftWidth)).toBeGreaterThanOrEqual(1);
  expect(pale(open.borderLeftColor)).toBe(true);
  const end = getComputedStyle(q(".formula-fn__end"));
  expect(parseFloat(end.borderRightWidth)).toBeGreaterThanOrEqual(1);
  expect(pale(end.borderRightColor)).toBe(true);
  // Зазор от имени до таблетки — только под дугу «(»: дуга прижата к таблетке.
  const gap = box(".formula-pill").left - box(".formula-fn__name").right;
  expect(gap).toBeGreaterThan(4);
  expect(gap).toBeLessThanOrEqual(7);
  expect(box(".formula-fn__end").left - box(".formula-pill").right).toBeLessThanOrEqual(3);
  // Текст таблеток и имени — средний (500), как у Keynote: 600 по замеру на полшага жирнее.
  expect(Number(css(q(".formula-pill"), "font-weight"))).toBe(500);
  expect(Number(css(q(".formula-fn__name"), "font-weight"))).toBe(500);
  expect(css(q("[aria-label='Формула']"), "font-size")).toBe("11.5px");
});

test("ячейка в синей рамке, ячейка из ссылки подсвечена", () => {
  mount();
  const frame = box(".cell-edit-frame");
  expect([frame.left, frame.top, frame.width, frame.height].map(Math.round)).toEqual([150, 50, 100, 40]);
  const ref = box(".formula-ref-cells");
  expect([ref.left, ref.top, ref.width, ref.height].map(Math.round)).toEqual([50, 50, 100, 40]);
});

test("пока правится формула, в ячейке — крупное «…» поверх старого значения, как у Keynote", () => {
  mount(false, false, object, undefined, "rgb(250, 240, 230)");
  const frame = q(".cell-edit-frame");
  expect(css(frame, "background-color")).toBe("rgb(250, 240, 230)");
  const dots = getComputedStyle(frame, "::after");
  // Три точки врозь, как у Keynote, а не слитный знак «…».
  expect(dots.content).toBe('"..."');
  expect(parseFloat(dots.letterSpacing)).toBeGreaterThan(0);
  // Точки — 600: 700 по замеру жирнее Keynote.
  expect(Number(dots.fontWeight)).toBe(600);
});

const typeAtEnd = (text: string) => {
  const field = q("[aria-label='Формула']");
  field.focus();
  const sel = window.getSelection()!;
  sel.selectAllChildren(field);
  sel.collapseToEnd();
  document.execCommand("insertText", false, text);
};

test("✓ сохраняет формулу со знаками * и =, ✕ — ничего", () => {
  mount();
  typeAtEnd("+1");
  flushSync(() => q<HTMLButtonElement>("[aria-label='Принять']").click());
  expect(saved()).toEqual(["=A1*2+1"]);
  expect(cellActions.cellEditingDone).toHaveBeenCalledWith("t", 0, 1);
  root!.unmount();
  host!.remove();
  vi.clearAllMocks();
  mount();
  typeAtEnd("+1");
  flushSync(() => q<HTMLButtonElement>("[aria-label='Отменить']").click());
  root!.unmount();
  root = null;
  expect(saved()).toEqual([]);
  expect(cellActions.cellEditingDone).toHaveBeenCalledWith("t", 0, 1);
});

test("«=» с чистого листа: щелчок по ячейке вставляет ссылку, протяжка — диапазон, Return принимает", () => {
  mount(true);
  expect(shown(q("[aria-label='Формула']"))).toBe("");
  const pick = q(".formula-pick");
  const at = (x: number, y: number, type: string) => pick.dispatchEvent(new PointerEvent(type, { bubbles: true, clientX: x, clientY: y, pointerId: 1 }));
  flushSync(() => at(100, 70, "pointerdown"));
  expect(q(".formula-pill").textContent).toBe("A1");
  flushSync(() => at(200, 110, "pointermove"));
  flushSync(() => at(200, 110, "pointerup"));
  expect(q(".formula-pill").textContent).toBe("A1:B2");
  flushSync(() => q("[aria-label='Формула']").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })));
  expect(saved()).toEqual(["=A1:B2"]);
});

test("набранный в поле знак * показан как ×, курсор остаётся за ним", () => {
  mount();
  const field = q("[aria-label='Формула']");
  field.focus();
  const sel = window.getSelection()!;
  sel.selectAllChildren(field);
  sel.collapseToEnd();
  document.execCommand("insertText", false, "*3");
  expect(shown(field)).toBe("A1×2×3");
  document.execCommand("insertText", false, "1");
  expect(shown(field)).toBe("A1×2×31");
});

test("в StrictMode Return принимает формулу, щелчок мимо — тоже", () => {
  mount(false, true);
  typeAtEnd("+1");
  flushSync(() => q("[aria-label='Формула']").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })));
  expect(saved()).toEqual(["=A1*2+1"]);
  root!.unmount();
  host!.remove();
  vi.clearAllMocks();
  mount(false, true);
  typeAtEnd("+2");
  root!.unmount();
  root = null;
  expect(saved()).toEqual(["=A1*2+2"]);
});

test("✓ без правки и пустое «=» ничего не пишут: старый текст ячейки остаётся", () => {
  mount();
  flushSync(() => q<HTMLButtonElement>("[aria-label='Принять']").click());
  root!.unmount();
  host!.remove();
  mount(true);
  flushSync(() => q<HTMLButtonElement>("[aria-label='Принять']").click());
  expect(saved()).toEqual([]);
  expect(cellActions.cellEditingDone).toHaveBeenCalledTimes(2);
});

test("функция из обзора встаёт в место курсора, курсор — в скобки; закрыли — обзор пропал", () => {
  mount();
  typeAtEnd("+");
  flushSync(() => useFormulaInsert.getState().insert!("СУММ"));
  document.execCommand("insertText", false, "A1");
  expect(shown(q("[aria-label='Формула']"))).toBe("A1×2+СУММA1");
  expect(q(".formula-fn").contains(all(".formula-pill").at(-1)!)).toBe(true);
  flushSync(() => q<HTMLButtonElement>("[aria-label='Принять']").click());
  expect(saved()).toEqual(["=A1*2+СУММ(A1)"]);
  root!.unmount();
  root = null;
  expect(useFormulaInsert.getState().insert).toBeNull();
});

/** Таблица 2×2 по 100×40 в (`x`, `y`) с формулой `formula` в B1. */
function tableWith(formula: string, id = "t", x = 50, y = 50): SlideObject {
  const t = setCellText(newTable(2, 2, { columnWidth: 100, rowHeight: 40 }), 0, 1, formula);
  return { id, frame: { x, y, width: 200, height: 80, rotation: 0 }, content: { type: "table", ...t } } as unknown as SlideObject;
}
const all = <T extends Element = HTMLElement>(s: string) => [...host!.querySelectorAll<T>(s)];
const css = (el: Element, prop: string) => getComputedStyle(el).getPropertyValue(prop);

test("каждая ссылка — свой цвет Keynote по кругу из шести; ячейки ссылки обведены и залиты тем же цветом", () => {
  mount(false, false, tableWith("=A1+B1+A2+B2+A1:B2+A1:A2+B1:B2+A1"));
  const pills = all(".formula-pill");
  expect(pills.map((p) => p.textContent)).toEqual(["A1", "B1", "A2", "B2", "A1:B2", "A1:A2", "B1:B2", "A1"]);
  const strong = ["rgb(106, 142, 230)", "rgb(207, 148, 95)", "rgb(189, 103, 211)", "rgb(181, 115, 115)", "rgb(157, 200, 112)", "rgb(164, 143, 223)"];
  const light = ["rgb(207, 219, 243)", "rgb(250, 228, 207)", "rgb(239, 211, 246)", "rgb(247, 213, 210)", "rgb(211, 234, 189)", "rgb(221, 211, 249)"];
  // Последняя таблетка стоит у курсора — она сплошная; остальные светлые.
  pills.slice(0, 7).forEach((p, i) => expect(css(p, "background-color"), p.textContent!).toBe(light[i % 6]));
  const cells = all(".formula-ref-cells");
  expect(cells).toHaveLength(8);
  cells.slice(0, 7).forEach((c, i) => expect(css(c, "box-shadow"), `ячейки ${i}`).toContain(strong[i % 6]));
});

test("таблетка у курсора — сплошная с белым текстом, как у Keynote; курсор ушёл — снова светлая", () => {
  mount(false, false, tableWith("=A1+B1"));
  const [a1, b1] = all(".formula-pill");
  expect(css(b1, "background-color")).toBe("rgb(207, 148, 95)");
  expect(css(b1, "color")).toBe("rgb(255, 255, 255)");
  expect(css(a1, "background-color")).toBe("rgb(207, 219, 243)");
  // Курсор уже в конце поля, за таблеткой: печатаем туда.
  document.execCommand("insertText", false, "+1");
  expect(shown(q("[aria-label='Формула']"))).toBe("A1+B1+1");
  expect(css(all(".formula-pill")[1], "background-color")).toBe("rgb(250, 228, 207)");
});

test("ссылка на другую таблицу слайда — таблетка, её ячейки обведены на той таблице; щелчок по той таблице вставляет «Имя::ячейка»", () => {
  const own = tableWith("=Цены::B1+A1+");
  const prices = tableWith("1", "p", 300, 200);
  mount(false, false, own, [
    { id: "t", name: "Таблица 1", object: own },
    { id: "p", name: "Цены", object: prices },
  ]);
  expect(all(".formula-pill").map((p) => p.textContent)).toEqual(["Цены::B1", "A1"]);
  const boxes = all(".formula-ref-cells").map((c) => c.getBoundingClientRect()).map((r) => [r.left, r.top, r.width, r.height].map(Math.round));
  expect(boxes).toContainEqual([400, 200, 100, 40]);
  expect(boxes).toContainEqual([50, 50, 100, 40]);
  const pick = all(".formula-pick").find((p) => Math.round(p.getBoundingClientRect().left) === 300)!;
  expect(pick, "над другой таблицей тоже можно выбирать ячейки").toBeTruthy();
  const at = (x: number, y: number, type: string) => pick.dispatchEvent(new PointerEvent(type, { bubbles: true, clientX: x, clientY: y, pointerId: 1 }));
  flushSync(() => at(350, 260, "pointerdown"));
  flushSync(() => at(350, 260, "pointerup"));
  flushSync(() => q("[aria-label='Формула']").dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })));
  expect(saved()).toEqual(["=Цены::B1+A1+Цены::A2"]);
});

test("длинная формула: плашка растёт вправо, как у Keynote, — все таблетки видны, кнопки за ними", () => {
  mount(false, false, tableWith("=A1+B2:B2+A2+A1+B1+A2+B2+A1:B2+A1"));
  const field = box(".formula-bar__field");
  const last = all(".formula-pill").at(-1)!.getBoundingClientRect();
  expect(last.right).toBeLessThanOrEqual(field.right);
  expect(Math.round(box(".formula-bar").left)).toBe(250 - 198);
  expect(box("[aria-label='Принять']").left).toBeGreaterThan(last.right);
});

test("светлая таблетка обведена тонкой линией своего цвета, как у Keynote (кадр 30.11: A2 синяя, B2:C3 оранжевая)", () => {
  mount(false, false, tableWith("=A1+B1:B2+1"));
  const [a1, b1] = all(".formula-pill");
  const edge = (p: Element) => css(p, "box-shadow");
  expect(edge(a1)).toMatch(/inset/);
  expect(edge(a1)).toMatch(/1px/);
  expect(edge(b1)).toMatch(/inset/);
  expect(edge(a1), "у каждой таблетки обводка своего цвета").not.toBe(edge(b1));
});

test("строка формулы не меняет размер с масштабом слайда: плашка, таблетки и шрифт одни и те же", () => {
  const sizes = [0.5, 2].map((scale) => {
    mount(false, false, tableWith("=A1+СУММ(A1:B2)"), undefined, undefined, scale);
    const pill = box(".formula-pill");
    const got = [box(".formula-bar").height, pill.height, pill.width, box(".formula-fn__name").height, box("[aria-label='Принять']").width, css(q(".formula-bar__field"), "font-size")];
    root!.unmount();
    host!.remove();
    root = null;
    return got;
  });
  expect(sizes[0]).toEqual(sizes[1]);
});

/** Нажать мышью в точке таблетки: `dx` — от её правого края. */
function pressPill(i: number, dx: number) {
  const r = all(".formula-pill")[i].getBoundingClientRect();
  const at = { clientX: r.right - dx, clientY: r.top + r.height / 2, bubbles: true, cancelable: true };
  flushSync(() => all(".formula-pill")[i].dispatchEvent(new MouseEvent("mousedown", at)));
}

test("▾ таблетки открывает меню, как у Keynote (замер 01.12): «Сохранить строку», «Сохранить столбец» и подпись под чертой", () => {
  mount(false, false, tableWith("=A1+B1+1"));
  expect(host!.querySelector(".formula-pin-menu"), "без щелчка меню нет").toBeNull();
  pressPill(0, 20);
  expect(host!.querySelector(".formula-pin-menu"), "щелчок по самой таблетке меню не открывает").toBeNull();
  pressPill(0, 6);
  const menu = q(".formula-pin-menu");
  const boxes = all<HTMLInputElement>(".formula-pin-menu input[type=checkbox]");
  expect(boxes.map((b) => b.closest("label")!.textContent!.trim())).toEqual(["Сохранить строку", "Сохранить столбец"]);
  expect(boxes.map((b) => b.checked)).toEqual([false, false]);
  expect(menu.textContent).toContain("Сохранять адреса строк и столбцов при вставке или заливке");
  // Стрелка меню — под треугольником таблетки, меню ниже таблетки.
  const pill = all(".formula-pill")[0].getBoundingClientRect();
  const m = menu.getBoundingClientRect();
  expect(m.top).toBeGreaterThanOrEqual(pill.bottom - 1);
  expect(Math.abs(m.left + m.width / 2 - (pill.right - 10.5))).toBeLessThanOrEqual(1);
});

test("флажок закрепляет строку знаком $, редактор остаётся открытым, ✓ сохраняет формулу с $", () => {
  mount(false, false, tableWith("=A1+B1+1"));
  pressPill(1, 6);
  flushSync(() => all<HTMLInputElement>(".formula-pin-menu input")[0].click());
  expect(all(".formula-pill").map((p) => p.textContent)).toEqual(["A1", "B$1"]);
  flushSync(() => all<HTMLInputElement>(".formula-pin-menu input")[1].click());
  expect(all(".formula-pill")[1].textContent).toBe("$B$1");
  expect(all<HTMLInputElement>(".formula-pin-menu input").map((b) => b.checked)).toEqual([true, true]);
  expect(cellActions.cellEditingDone).not.toHaveBeenCalled();
  flushSync(() => q<HTMLButtonElement>("[aria-label='Принять']").click());
  expect(saved()).toEqual(["=A1+$B$1+1"]);
});

test("снятый флажок убирает $; Escape закрывает меню, а не редактор", () => {
  mount(false, false, tableWith("=$A$1+1"));
  pressPill(0, 6);
  expect(all<HTMLInputElement>(".formula-pin-menu input").map((b) => b.checked)).toEqual([true, true]);
  flushSync(() => all<HTMLInputElement>(".formula-pin-menu input")[1].click());
  expect(q(".formula-pill").textContent).toBe("A$1");
  flushSync(() => q(".formula-pin-menu").dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
  expect(host!.querySelector(".formula-pin-menu")).toBeNull();
  expect(cellActions.cellEditingDone).not.toHaveBeenCalled();
});

test("сплошная таблетка у курсора — без ▾, как у Keynote (кадр 01.12: «B1:C2» у курсора без треугольника)", () => {
  mount(false, false, tableWith("=A1+B1"));
  const [a1, b1] = all(".formula-pill");
  expect(b1.classList.contains("formula-pill--on")).toBe(true);
  expect(getComputedStyle(a1, "::after").display).not.toBe("none");
  expect(getComputedStyle(b1, "::after").display).toBe("none");
});

test("у диапазона флажки для начала и конца: «Конец › Сохранить столбец» даёт A1:$B2", () => {
  mount(false, false, tableWith("=A1:B2+1"));
  pressPill(0, 6);
  expect(all(".formula-pin-menu__title").map((t) => t.textContent)).toEqual(["Начало", "Конец"]);
  flushSync(() => all<HTMLInputElement>(".formula-pin-menu input")[3].click());
  expect(q(".formula-pill").textContent).toBe("A1:$B2");
});

test("таблетка с открытым меню — сплошная и с ▾, у диапазона колонки «Начало» и «Конец» рядом (кадр Keynote 01.12)", () => {
  mount(false, false, tableWith("=A1:B2+1"));
  pressPill(0, 6);
  const pill = all(".formula-pill")[0];
  expect(pill.classList.contains("formula-pill--menu")).toBe(true);
  expect(getComputedStyle(pill, "::after").display).not.toBe("none");
  const [start, end] = all(".formula-pin-menu__group").map((g) => g.getBoundingClientRect());
  expect(Math.abs(start.top - end.top)).toBeLessThanOrEqual(1);
  expect(end.left).toBeGreaterThan(start.right - 1);
  flushSync(() => q(".formula-pin-menu").dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
  expect(all(".formula-pill")[0].classList.contains("formula-pill--menu")).toBe(false);
});

test("меню у края холста сдвигается внутрь, стрелка остаётся под ▾; подписи в одну строку", () => {
  mount(false, false, tableWith("=A1:B2+1"));
  host!.style.overflow = "hidden";
  pressPill(0, 6);
  const m = box(".formula-pin-menu");
  const pill = all(".formula-pill")[0].getBoundingClientRect();
  expect(m.left).toBeGreaterThanOrEqual(host!.getBoundingClientRect().left);
  const arrow = parseFloat(getComputedStyle(q(".formula-pin-menu"), "::before").left);
  expect(Math.abs(m.left + arrow - (pill.right - 10.5))).toBeLessThanOrEqual(1);
  for (const l of all(".formula-pin-menu label")) expect(l.getBoundingClientRect().height).toBeLessThanOrEqual(21);
});

test("у правого края узкого холста меню сдвигается влево, стрелка остаётся под ▾", () => {
  mount(false, false, tableWith("=A1+B1+A1+B1+A1+B1+C1+1"));
  host!.style.cssText += "width: 320px; overflow: hidden;";
  const i = all(".formula-pill").length - 1;
  pressPill(i, 6);
  const m = box(".formula-pin-menu");
  const pill = all(".formula-pill")[i].getBoundingClientRect();
  expect(pill.right, "таблетка у правого края").toBeGreaterThan(320 - 255 / 2);
  expect(m.right).toBeLessThanOrEqual(host!.getBoundingClientRect().right);
  const arrow = parseFloat(getComputedStyle(q(".formula-pin-menu"), "::before").left);
  expect(Math.abs(m.left + arrow - (pill.right - 10.5))).toBeLessThanOrEqual(1);
});

test("повторный щелчок по ▾ таблетки с открытым меню закрывает его", () => {
  mount(false, false, tableWith("=A1+B1+1"));
  pressPill(0, 6);
  expect(host!.querySelector(".formula-pin-menu")).not.toBeNull();
  pressPill(0, 6);
  expect(host!.querySelector(".formula-pin-menu")).toBeNull();
  pressPill(0, 6);
  expect(host!.querySelector(".formula-pin-menu"), "третий щелчок открывает снова").not.toBeNull();
});
