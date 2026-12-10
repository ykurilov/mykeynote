// Перетаскивание миниатюры вбок в ленте, как в Keynote 14.5: вправо — слайд вкладывается,
// влево — выходит из группы; бросок — одна команда ядра, то есть один шаг отмены.
// Вложенная миниатюра сужается, правый край на месте; плашка выделения во всю ширину.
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
import { SlideNavigator } from "./SlideNavigator";

const indents = [0, 0, 1, 1, 0, 0];
const deck = () => ({
  slides: indents.map((indent, i) => ({ id: `s${i}`, layout: "l", indent, collapsed: false, skipped: false, objects: [] })),
  theme: { layouts: [] },
  slideSize: { width: 1920, height: 1080 },
});

let root: Root | null = null;
let host: HTMLElement | null = null;
const execute = vi.fn(async () => null);

beforeEach(() => {
  execute.mockClear();
  // Синтетический указатель захватить нельзя — захват проверяется в приложении.
  vi.spyOn(HTMLElement.prototype, "setPointerCapture").mockImplementation(() => {});
  useDocument.setState({ doc: "d1", presentation: deck(), currentSlide: "s0", svgs: {}, layoutMode: false, execute, selectSlide: () => {} } as never);
  useEditor.setState({ selectedSlides: [], slideAnchor: null } as never);
  host = document.createElement("div");
  host.className = "editor";
  host.style.cssText = "position: absolute; inset: 0; --nav-top: 0px; --nav-w: 140px; --nav-thumb-w: 90px; --nav-thumb-h: 51px; --nav-aspect: 1.7778;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideNavigator />));
});
afterEach(() => {
  root?.unmount();
  host?.remove();
  vi.restoreAllMocks();
});

const row = (n: number) => host!.querySelector<HTMLElement>(`[aria-label="Слайд ${n}"]`)!;
const nav = () => host!.querySelector("nav")!;

// React применяет состояние после события не сразу — между событиями мыши ждём такт, как в жизни.
const tick = () => new Promise((resolve) => setTimeout(resolve, 0));
const fire = async (el: Element, type: string, init: PointerEventInit) => {
  el.dispatchEvent(new PointerEvent(type, init));
  await tick();
};

/** Тянет слайд n по горизонтали на dx шагами по 3 px, как мышь. */
async function dragSideways(n: number, dx: number) {
  const r = row(n).getBoundingClientRect();
  const x = r.left + r.width / 2;
  // Берём ниже середины строки: слайд всё равно остаётся на своём месте.
  const y = r.top + r.height * 0.8;
  const at = (cx: number) => ({ clientX: cx, clientY: y, pointerId: 1, button: 0, buttons: 1, bubbles: true });
  await fire(row(n), "pointerdown", at(x));
  const steps = Math.ceil(Math.abs(dx) / 3);
  for (let i = 1; i <= steps; i++) await fire(nav(), "pointermove", at(x + (dx * i) / steps));
  await fire(nav(), "pointerup", at(x + dx));
}

test("вправо на 30 pt — слайд 5 вкладывается на уровень 2 одной командой «перемещение слайда»", async () => {
  await dragSideways(5, 30);
  await vi.waitFor(() => expect(execute).toHaveBeenCalledTimes(1));
  expect((execute.mock.calls[0] as unknown[])[0]).toEqual({ type: "batch", label: "перемещение слайда", commands: [{ type: "setSlideIndent", slide: "s4", indent: 2 }] });
});

test("влево — вложенный слайд 4 выходит на уровень 0 одной командой", async () => {
  await dragSideways(4, -8);
  await vi.waitFor(() => expect(execute).toHaveBeenCalledTimes(1));
  expect((execute.mock.calls[0] as unknown[])[0]).toEqual({ type: "batch", label: "перемещение слайда", commands: [{ type: "setSlideIndent", slide: "s3", indent: 0 }] });
});

test("пока тянешь, на месте — черта на уровне броска; вложенная миниатюра уже на 12 pt, правый край на месте", async () => {
  const thumb = (n: number) => row(n).querySelector(".navigator__thumb")!.getBoundingClientRect();
  const top = thumb(2);
  const nested = thumb(3);
  expect(nested.width).toBeCloseTo(top.width - 12, 0);
  expect(nested.right).toBeCloseTo(top.right, 0);
  expect(nested.height).toBeCloseTo((top.width - 12) / 1.7778, 0);
  // Плашка выделения вложенного слайда — во всю ширину ленты, как у Keynote.
  expect(row(4).getBoundingClientRect().left).toBeCloseTo(row(2).getBoundingClientRect().left, 0);
  expect(row(4).getBoundingClientRect().width).toBeCloseTo(row(2).getBoundingClientRect().width, 0);

  const r = row(5).getBoundingClientRect();
  const at = (cx: number) => ({ clientX: cx, clientY: r.top + r.height / 2, pointerId: 1, button: 0, buttons: 1, bubbles: true });
  await fire(row(5), "pointerdown", at(r.left + 40));
  for (const dx of [3, 6, 9, 12, 15]) await fire(nav(), "pointermove", at(r.left + 40 + dx));
  const slot = host!.querySelector<HTMLElement>(".navigator__slot")!;
  expect(slot.dataset.level).toBe("1");
  const line = slot.querySelector(".navigator__slot-line")!.getBoundingClientRect();
  expect(line.left).toBeCloseTo(nested.left, 0);
  expect(line.height).toBeCloseTo(nested.height, 0);
  await fire(nav(), "pointercancel", at(r.left + 55));
});

test("призрак под мышью — как у Keynote (замер 05.12): крупнее в 1,07 от середины миниатюры и на 10 pt выше места, за которое взяли", async () => {
  const thumb = row(2).querySelector(".navigator__thumb")!.getBoundingClientRect();
  const grab = { x: 43, y: 24 };
  const at = (dy: number) => ({ clientX: thumb.left + grab.x, clientY: thumb.top + grab.y + dy, pointerId: 1, button: 0, buttons: 1, bubbles: true });
  await fire(row(2), "pointerdown", at(0));
  for (let dy = 4; dy <= 120; dy += 4) await fire(nav(), "pointermove", at(dy));
  const ghost = host!.querySelector(".navigator__ghost .navigator__thumb")!.getBoundingClientRect();
  const pointer = { x: thumb.left + grab.x, y: thumb.top + grab.y + 120 };
  expect(ghost.width).toBeCloseTo(thumb.width * 1.07, 0);
  expect(ghost.left + ghost.width / 2).toBeCloseTo(pointer.x - grab.x + thumb.width / 2, 0);
  expect(ghost.top + ghost.height / 2).toBeCloseTo(pointer.y - grab.y + thumb.height / 2 - 10, 0);
  await fire(nav(), "pointercancel", at(120));
});

test("место вставки — по середине взятого слайда, а не по мыши, как у Keynote 14.5 (замер 05.12): за верх — черта раньше, за низ — позже", async () => {
  const item = (n: number) => row(n).getBoundingClientRect();
  const r1 = item(1);
  const mid4 = item(4).top + item(4).height / 2;
  const lineAfter = () => {
    const slot = host!.querySelector(".navigator__slot")!;
    return [2, 3, 4, 5, 6].filter((n) => row(n).compareDocumentPosition(slot) & Node.DOCUMENT_POSITION_FOLLOWING).length + 1;
  };
  /** Тянет слайд 1, взятый на grabDy от верха, пока середина слайда не станет на dc от середины слайда 4. */
  const dragTo = async (grabDy: number, dc: number) => {
    const at = (y: number) => ({ clientX: r1.left + 40, clientY: y, pointerId: 1, button: 0, buttons: 1, bubbles: true });
    const y0 = r1.top + grabDy;
    const y1 = mid4 + dc + grabDy - r1.height / 2;
    await fire(row(1), "pointerdown", at(y0));
    for (let y = y0 + 4; y < y1; y += 4) await fire(nav(), "pointermove", at(y));
    await fire(nav(), "pointermove", at(y1));
    const n = lineAfter();
    await fire(nav(), "pointercancel", at(y1));
    await tick();
    return n;
  };
  // Середина слайда на 3 pt выше середины слайда 4 — у Keynote уже после него; на 12 pt выше — ещё перед ним.
  expect(await dragTo(4, -3), "за верх").toBe(4);
  expect(await dragTo(r1.height - 4, -3), "за низ").toBe(4);
  expect(await dragTo(4, -12), "за верх, далеко").toBe(3);
  expect(await dragTo(r1.height - 4, -12), "за низ, далеко").toBe(3);
});

test("щелчок без сдвига ленту не захватывает: двойной щелчок и меню остаются у строки, бросков нет", async () => {
  const r = row(3).getBoundingClientRect();
  const at = { clientX: r.left + 40, clientY: r.top + 20, pointerId: 1, button: 0, buttons: 1, bubbles: true };
  await fire(row(3), "pointerdown", at);
  await fire(row(3), "pointerup", { ...at, buttons: 0 });
  expect(HTMLElement.prototype.setPointerCapture).not.toHaveBeenCalled();
  expect(execute).not.toHaveBeenCalled();
  expect(useEditor.getState().selectedSlides).toEqual(["s2"]);
});

test("выделенный слайд исчез (отменили вставку) — подсвечен текущий слайд, как в Keynote", async () => {
  flushSync(() => {
    useDocument.setState({ currentSlide: "s1" } as never);
    useEditor.setState({ selectedSlides: ["вставленный"] } as never);
  });
  await tick();
  expect(row(2).getAttribute("aria-selected")).toBe("true");
});
