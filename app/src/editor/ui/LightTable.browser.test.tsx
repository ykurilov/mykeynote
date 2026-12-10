// «Вид › Световой стол» Keynote 14.5: сетка по замеру (миниатюра 180 pt, поля и промежуток 35),
// перетаскивание раздвигает соседей и кончается одной командой moveSlides, двойной щелчок
// возвращает в прежний вид, флажок и ползунок пишут вид документа.
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

vi.mock("../../core/api", () => ({
  core: new Proxy({}, { get: (_, key) => (typeof key === "symbol" || key === "then" ? undefined : async () => "<svg xmlns='http://www.w3.org/2000/svg'/>") }),
}));

import "../../styles.css";
import "../editor.css";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { LightTable } from "./LightTable";
import { lightTableArrowTarget } from "../lightTableView";

const skipped = [false, false, true, false, false, false];
const deck = () => ({
  slides: skipped.map((skip, i) => ({ id: `s${i}`, layout: "l", indent: 0, collapsed: false, skipped: skip, objects: [] })),
  theme: { layouts: [] },
  slideSize: { width: 1920, height: 1080 },
});

let root: Root | null = null;
let host: HTMLElement | null = null;
const execute = vi.fn(async () => null);
const selectSlide = vi.fn();

function mount(view: Record<string, unknown> = { navigatorHidden: true, lightTable: true }) {
  useDocument.setState({ doc: "d1", presentation: deck(), documentPresentation: { view }, currentSlide: "s1", svgs: {}, layoutMode: false, execute, selectSlide } as never);
  flushSync(() => root!.render(<LightTable />));
}

beforeEach(() => {
  execute.mockClear();
  selectSlide.mockClear();
  vi.spyOn(HTMLElement.prototype, "setPointerCapture").mockImplementation(() => {});
  useEditor.setState({ selectedSlides: [], slideAnchor: null } as never);
  host = document.createElement("div");
  host.className = "editor";
  // Ширина под 4 миниатюры при 100 %: 34,5 + 4 × 180 + 3 × 35 + 34,5 = 894.
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 894px; height: 700px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  mount();
});
afterEach(() => {
  root?.unmount();
  host?.remove();
  vi.restoreAllMocks();
});

const item = (label: string) => host!.querySelector<HTMLElement>(`[aria-label="${label}"]`)!;
const thumb = (label: string) => item(label).querySelector(".light-table__thumb")!.getBoundingClientRect();
const scroll = () => host!.querySelector<HTMLElement>(".light-table__scroll")!;
const tick = () => new Promise((resolve) => setTimeout(resolve, 0));
const fire = async (el: Element, type: string, init: PointerEventInit) => {
  el.dispatchEvent(new PointerEvent(type, init));
  await tick();
};

test("сетка по замеру Keynote: 180 × 101, по центру области, сверху и промежуток 35, номер под миниатюрой, у текущего — в пилюле", async () => {
  await vi.waitFor(() => expect(thumb("Слайд 1").width).toBe(180));
  const first = thumb("Слайд 1");
  expect(first.height).toBeCloseTo(101, 0);
  expect(first.left).toBeCloseTo(34.5, 1);
  expect(first.top).toBeCloseTo(35, 0);
  expect(thumb("Слайд 2").left - first.right).toBeCloseTo(35, 0);
  // Четыре в ряд: пятая миниатюра — на второй строке.
  expect(thumb("Слайд 4").left).toBeCloseTo(34.5, 1);
  // Шаг рядов по замеру Keynote: высота миниатюры + 46,5.
  expect(thumb("Слайд 4").top - first.top).toBeCloseTo(first.height + 46.5, 0);
  const pill = item("Слайд 2").querySelector(".light-table__number")!;
  expect(getComputedStyle(pill).color).toBe("rgb(255, 255, 255)");
  const number = item("Слайд 1").querySelector(".light-table__number")!.getBoundingClientRect();
  expect(number.left + number.width / 2).toBeCloseTo(first.left + first.width / 2, 0);
  expect(item("Пропущенный слайд").textContent).toBe("");
});

test("перетаскивание: соседи раздвигаются, бросок — одна команда moveSlides", async () => {
  await vi.waitFor(() => expect(thumb("Слайд 1").width).toBe(180));
  const from = thumb("Слайд 1");
  const target = thumb("Слайд 3");
  const at = (x: number, y: number) => ({ clientX: x, clientY: y, pointerId: 1, button: 0, buttons: 1, bubbles: true });
  await fire(item("Слайд 1"), "pointerdown", at(from.left + 20, from.top + 20));
  for (let i = 1; i <= 10; i++) await fire(scroll(), "pointermove", at(from.left + 20 + ((target.right - 10 - from.left - 20) * i) / 10, from.top + 20));
  // Взятая миниатюра ушла со стола, остальные сдвинулись: в четвёртой клетке теперь «Слайд 4»,
  // мышь на её правой половине — пустая клетка после него. Слайд 2 — на первом месте.
  expect(host!.querySelector(".light-table__slot")).not.toBeNull();
  expect(thumb("Слайд 2").left).toBeCloseTo(34.5, 1);
  await fire(scroll(), "pointerup", { ...at(target.right - 10, from.top + 20), buttons: 0 });
  await vi.waitFor(() => expect(execute).toHaveBeenCalledTimes(1));
  expect((execute.mock.calls[0] as unknown[])[0]).toEqual({ type: "moveSlides", slides: ["s0"], toIndex: 4 });
});

test("двойной щелчок — этот слайд текущий, вид прежний", async () => {
  item("Слайд 4").dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
  await vi.waitFor(() => expect(execute).toHaveBeenCalledTimes(1));
  expect(selectSlide).toHaveBeenCalledWith("s4");
  expect((execute.mock.calls[0] as unknown[])[0]).toEqual({ type: "setView", view: { navigatorHidden: true } });
});

test("«Скрыть пропущенные слайды» прячет пропущенный и снимается флажком, масштаб 50 % — миниатюра 90", async () => {
  mount({ navigatorHidden: false, lightTable: true, skippedHidden: true, lightTableScale: 0.5 });
  expect(item("Пропущенный слайд")).toBeNull();
  await vi.waitFor(() => expect(thumb("Слайд 1").width).toBe(90));
  host!.querySelector<HTMLInputElement>(".light-table__skipped input")!.click();
  await vi.waitFor(() => expect(execute).toHaveBeenCalledTimes(1));
  expect((execute.mock.calls[0] as unknown[])[0]).toEqual({ type: "setView", view: { navigatorHidden: false, lightTable: true, lightTableScale: 0.5 } });
});

test("стрелки знают столбцы настоящей сетки: ↓ с «Слайда 1» — на ряд ниже, ← у края — никуда", async () => {
  await vi.waitFor(() => expect(thumb("Слайд 1").width).toBe(180));
  // Четыре в ряд: s0 s1 s2 s3 | s4 s5 — вниз от s1 будет s5.
  expect(lightTableArrowTarget("ArrowDown")).toBe("s5");
  expect(lightTableArrowTarget("ArrowRight")).toBe("s2");
  useDocument.setState({ currentSlide: "s0" } as never);
  expect(lightTableArrowTarget("ArrowLeft")).toBeNull();
});
