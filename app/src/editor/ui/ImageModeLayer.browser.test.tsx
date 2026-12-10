// Режимы картинки на холсте: протяжка картинки в маске, ползунок и «Готово»,
// щелчок Мгновенной альфы в точку картинки, Esc заканчивает режим.
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

vi.mock("../imageActions", () => ({
  alphaPointerDown: vi.fn(),
  alphaPointerMove: vi.fn(),
  alphaPointerUp: vi.fn(),
  editImages: vi.fn(),
  finishImageMode: vi.fn(),
  removeBackground: vi.fn(),
  resetInstantAlpha: vi.fn(),
  undoBackgroundRemoval: vi.fn(),
  setMaskImageRect: vi.fn(),
  setMaskScale: vi.fn(),
  useImageMode: (pick: (s: { backgroundRemoval?: boolean }) => unknown) => pick({}),
}));

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";
import { useDocument } from "../../core/store";
import * as actions from "../imageActions";
import { ALPHA_HINT, BACKGROUND_REMOVED_HINT, ImageModeLayer } from "./ImageModeLayer";

const picture = (): SlideObject =>
  ({
    id: "pic",
    frame: { x: 100, y: 100, width: 200, height: 100, rotation: 0 },
    content: { type: "image", media: "m1", crop: { left: 0, top: 0, right: 0.5, bottom: 0.5 } },
  }) as unknown as SlideObject;

let root: Root | null = null;
let host: HTMLElement | null = null;
beforeEach(() => {
  vi.clearAllMocks();
  useDocument.setState({ doc: "d1" } as never);
});
afterEach(() => {
  root?.unmount();
  host?.remove();
});

function mount(kind: "mask" | "instantAlpha", object: SlideObject = picture()) {
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 960px; height: 540px;";
  document.body.append(host);
  root = createRoot(host);
  const toSlide = (e: { clientX: number; clientY: number }) => {
    const r = host!.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  flushSync(() => root!.render(<ImageModeLayer object={object} kind={kind} scale={1} width={960} height={540} toSlide={toSlide} />));
  return host;
}

const pointer = (el: Element, type: string, x: number, y: number, extra: PointerEventInit = {}) =>
  el.dispatchEvent(new PointerEvent(type, { clientX: x, clientY: y, bubbles: true, pointerId: 1, ...extra }));

test("маска: картинку тянут — она едет внутри маски, отпустили — один шаг", () => {
  const el = mount("mask");
  const image = el.querySelector(".image-mode__image")!;
  pointer(image, "pointerdown", 200, 150);
  pointer(image, "pointermove", 150, 130);
  expect(actions.setMaskImageRect).toHaveBeenLastCalledWith("pic", { x: 50, y: 80, width: 400, height: 200 }, false);
  pointer(image, "pointerup", 150, 130);
  expect(actions.setMaskImageRect).toHaveBeenLastCalledWith("pic", { x: 50, y: 80, width: 400, height: 200 }, true);
  // Часть картинки за маской видна бледной, под объектом — ползунок и «Готово».
  expect(el.querySelector(".image-mode__outside")).not.toBeNull();
  expect(el.querySelector<HTMLInputElement>(".image-mode__scale")!.value).toBe("2");
  expect(el.querySelector<HTMLInputElement>(".image-mode__scale")!.max).toBe("3"); // шкала Keynote: до трёх вписанных размеров
  el.querySelector<HTMLButtonElement>(".image-mode__button--done")!.click();
  expect(actions.finishImageMode).toHaveBeenCalledTimes(1);
  // Return — тоже «Готово», как в Keynote.
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  expect(actions.finishImageMode).toHaveBeenCalledTimes(2);
});

test("ручки маски как у Keynote: мелкие тёмные квадраты в 5 точек (замер k41)", () => {
  const el = mount("mask");
  const handles = [...el.querySelectorAll<SVGRectElement>(".image-mode .handle")];
  expect(handles).toHaveLength(8);
  const box = handles[0].getBBox();
  const style = getComputedStyle(handles[0]);
  expect(box.width + parseFloat(style.strokeWidth)).toBeCloseTo(5, 1);
  const [r, g, b] = style.fill.match(/[\d.]+/g)!.map(Number);
  expect(Math.max(r, g, b)).toBeLessThan(60);
});

test("маска фигурой: зелёная ручка радиуса скругления, протяжка меняет фигуру маски одним шагом", () => {
  const masked = picture();
  if (masked.content.type === "image") masked.content.maskShape = { type: "roundedRectangle", cornerRadius: 20 };
  const el = mount("mask", masked);
  const hit = el.querySelector<SVGCircleElement>(".image-mode .shape-control__hit")!;
  expect(Number(hit.getAttribute("cx"))).toBeCloseTo(120);
  expect(Number(hit.getAttribute("cy"))).toBeCloseTo(100);
  pointer(hit, "pointerdown", 120, 100);
  pointer(hit, "pointermove", 140, 102);
  pointer(hit, "pointerup", 140, 102);
  const calls = vi.mocked(actions.editImages).mock.calls;
  expect(calls.at(-1)!.slice(0, 2)).toEqual([["pic"], "mask"]);
  expect(calls.at(-1)![3]).toBe(true);
  const next = calls.at(-1)![2](masked);
  expect(next.content.type === "image" && next.content.maskShape).toEqual({ type: "roundedRectangle", cornerRadius: 40 });
});

test("Мгновенная альфа: щелчок — точка в рамке картинки, с Option — по всей картинке; Esc — готово", () => {
  const el = mount("instantAlpha");
  expect(el.querySelector(".image-mode__hint")!.textContent).toBe(ALPHA_HINT);
  const area = el.querySelector(".image-mode__alpha")!;
  pointer(area, "pointerdown", 130, 120, { altKey: true });
  expect(actions.alphaPointerDown).toHaveBeenCalledWith("pic", { x: 30, y: 20 }, true);
  pointer(area, "pointermove", 160, 160);
  expect(actions.alphaPointerMove).toHaveBeenCalledWith(50);
  pointer(area, "pointerup", 160, 160);
  expect(actions.alphaPointerUp).toHaveBeenCalledTimes(1);
  window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  expect(actions.finishImageMode).toHaveBeenCalledTimes(1);
});

test("полоса Мгновенной альфы как у Keynote: без удалённого фона — «Авто», после удаления — «Фон удален…» и «Сбросить»", () => {
  const buttons = (el: HTMLElement) => [...el.querySelectorAll(".image-mode__button")].map((b) => b.textContent);
  const el = mount("instantAlpha");
  expect(ALPHA_HINT).toBe("Нажмите цвета или выберите их перетягиванием, чтобы сделать их прозрачными.");
  expect(buttons(el)).toEqual(["Авто", "Готово"]);
  (el.querySelector(".image-mode__button") as HTMLElement).click();
  expect(actions.removeBackground).toHaveBeenCalledWith(expect.objectContaining({ id: "pic" }));
  root!.unmount();
  host!.remove();

  const p = picture();
  const cut = { ...p, content: { ...p.content, media: "cut", originalMedia: "m1" } } as SlideObject;
  const el2 = mount("instantAlpha", cut);
  expect(el2.querySelector(".image-mode__hint")!.textContent).toBe(BACKGROUND_REMOVED_HINT);
  expect(buttons(el2)).toEqual(["Сбросить", "Готово"]);
  (el2.querySelector(".image-mode__button") as HTMLElement).click();
  expect(actions.undoBackgroundRemoval).toHaveBeenCalledWith("pic");
});

test("полоса остаётся на холсте, когда картинка доходит до низа слайда; подсказка в несколько строк, как у Keynote", () => {
  const p = picture();
  const tall = { ...p, frame: { ...p.frame, x: 0, y: 0, width: 960, height: 540 } } as SlideObject;
  const el = mount("instantAlpha", tall);
  const bar = el.querySelector(".image-mode__bar")!.getBoundingClientRect();
  const layer = el.getBoundingClientRect();
  expect(bar.bottom).toBeLessThanOrEqual(layer.bottom);
  expect(bar.width).toBeLessThan(560);
  expect(el.querySelector(".image-mode__hint")!.getBoundingClientRect().height).toBeGreaterThan(30);
});

test("полоса Мгновенной альфы по замеру Keynote (k57): 556 точек, скругление 14, переносы строк, цвета кнопок, палочка у «Авто»", () => {
  const lines = (el: HTMLElement) => [...el.querySelectorAll(".image-mode__hint-line")].map((l) => l.textContent!.trim());
  const look = (el: Element) => getComputedStyle(el);
  const el = mount("instantAlpha");
  const bar = el.querySelector(".image-mode__bar")!;
  expect(bar.getBoundingClientRect().width).toBeCloseTo(556, -1);
  expect(look(bar).borderTopLeftRadius).toBe("14px");
  expect(look(bar).backgroundColor).toBe("rgb(42, 42, 42)");
  expect(look(el.querySelector(".image-mode__hint")!).color).toBe("rgb(255, 255, 255)");
  expect(lines(el)).toEqual(["Нажмите цвета или выберите их перетягиванием,", "чтобы сделать их прозрачными."]);
  const [auto, done] = [...el.querySelectorAll(".image-mode__button")];
  expect(auto.querySelector("svg.image-mode__wand")).not.toBeNull();
  expect([look(auto).backgroundColor, look(auto).color]).toEqual(["rgb(103, 103, 103)", "rgb(255, 255, 255)"]);
  expect(look(done).backgroundColor).toBe("rgb(182, 182, 182)");
  expect(auto.getBoundingClientRect().width).toBeCloseTo(82, -1);
  expect(done.getBoundingClientRect().width).toBeCloseTo(82, -1);
  // Без удалённого фона бледного фона нет.
  expect(el.querySelector(".image-mode__removed")).toBeNull();
  root!.unmount();
  host!.remove();

  const p = picture();
  const cut = { ...p, content: { ...p.content, media: "cut", originalMedia: "m1" } } as SlideObject;
  const el2 = mount("instantAlpha", cut);
  expect(el2.querySelector(".image-mode__bar")!.getBoundingClientRect().width).toBeCloseTo(556, -1);
  expect(lines(el2)).toEqual(["Фон удален. Нажмите цвета или выберите их", "перетягиванием, чтобы также сделать их", "прозрачными."]);
  const [reset, done2] = [...el2.querySelectorAll(".image-mode__button")];
  expect([look(reset).backgroundColor, look(reset).color]).toEqual(["rgb(103, 103, 103)", "rgb(255, 255, 255)"]);
  expect([look(done2).backgroundColor, look(done2).color]).toEqual(["rgb(182, 182, 182)", "rgb(29, 29, 31)"]);
  // Удалённый фон проступает бледно, как у Keynote: исходный файл поверх выреза, полупрозрачный, без щелчков.
  const removed = el2.querySelector(".image-mode__removed")!;
  expect(removed.getAttribute("href")).toBe("mkmedia://localhost/d1/m1");
  const opacity = Number(look(removed).opacity);
  expect(opacity).toBeGreaterThan(0.1);
  expect(opacity).toBeLessThan(0.5);
  expect(look(removed).pointerEvents).toBe("none");
});
