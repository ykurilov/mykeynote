// «Настройки › Линейки» на холсте. «Показывать размеры и позицию при перемещении объектов»: выключено — у курсора
// нет ярлычков ни при перемещении, ни при изменении размера (как в Keynote). «Тактильный отклик»: трекпад щёлкает
// в миг прилипания к направляющей, а не на каждом шаге, пока объект держится у неё.
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";

vi.mock("../../core/api", () => ({
  core: new Proxy({}, { get: (_, key) => (typeof key === "symbol" || key === "then" ? undefined : async () => "<svg xmlns='http://www.w3.org/2000/svg'/>") }),
}));
vi.mock("../haptic", () => ({ hapticAlignment: vi.fn() }));

import { hapticAlignment } from "../haptic";
import { SlideCanvas } from "./SlideCanvas";
import type { Presentation } from "../../bindings/Presentation";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { plainText } from "../logic/objects";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { KEYNOTE_GUIDE_COLOUR, useAppSettings } from "../../prefs/appSettings";

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  useAppSettings.setState({ showSizeAndPosition: true, snapHaptics: true, guideColour: KEYNOTE_GUIDE_COLOUR });
  vi.mocked(hapticAlignment).mockClear();
});

function mount(extra: Partial<SlideObject> = {}) {
  const box = { id: "t", frame: { x: 200, y: 200, width: 600, height: 200, rotation: 0 }, opacity: 1, flipHorizontal: false, flipVertical: false, content: { type: "text", text: plainText("textBox", "Раз"), fill: { type: "none" } }, ...extra } as unknown as SlideObject;
  const presentation = { slideSize: { width: 1920, height: 1080 }, theme: rendered.theme as unknown as Theme, slides: [{ id: "s1", layout: "", objects: [box], notes: "", builds: [], skipped: false, indent: 0, collapsed: false }] } as unknown as Presentation;
  useDocument.setState({ doc: "d1", presentation, currentSlide: "s1", svgs: { s1: "<svg xmlns='http://www.w3.org/2000/svg'/>" }, execute: vi.fn(async () => null) } as never);
  useEditor.setState({ selectedObjects: ["t"], editing: null } as never);
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 960px; height: 540px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideCanvas />));
}

const at = (x: number, y: number) => ({ clientX: x, clientY: y, pointerId: 1, bubbles: true, button: 0 });

async function dragBody(): Promise<Element | null> {
  const overlay = host!.querySelector<SVGSVGElement>(".stage__overlay")!;
  const box = host!.querySelector<SVGRectElement>(".selection")!.getBoundingClientRect();
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  overlay.dispatchEvent(new PointerEvent("pointerdown", at(x, y)));
  overlay.dispatchEvent(new PointerEvent("pointermove", at(x + 40, y + 30)));
  await new Promise((r) => requestAnimationFrame(r));
  const tip = host!.querySelector(".move-tip");
  overlay.dispatchEvent(new PointerEvent("pointerup", at(x + 40, y + 30)));
  return tip;
}

async function dragRightHandle(shiftKey = false): Promise<Element | null> {
  const hits = [...host!.querySelectorAll<SVGRectElement>(".handle-hit")].map((el) => ({ el, r: el.getBoundingClientRect() }));
  const right = Math.max(...hits.map((h) => h.r.x));
  const east = hits.filter((h) => h.r.x === right).sort((a, b) => a.r.y - b.r.y)[1];
  const x = east.r.x + east.r.width / 2;
  const y = east.r.y + east.r.height / 2;
  east.el.dispatchEvent(new PointerEvent("pointerdown", at(x, y)));
  east.el.dispatchEvent(new PointerEvent("pointermove", { ...at(x + 50, y), shiftKey }));
  await new Promise((r) => requestAnimationFrame(r));
  const tip = host!.querySelector(".move-tip");
  east.el.dispatchEvent(new PointerEvent("pointerup", at(x + 50, y)));
  return tip;
}

test("флажок включён — ярлычки у курсора есть при перемещении и при изменении размера", async () => {
  useAppSettings.setState({ showSizeAndPosition: true });
  mount();
  await vi.waitUntil(() => host!.querySelector(".selection"));
  expect((await dragBody())?.textContent).toMatch(/^x: .* пт/);
  expect((await dragRightHandle())?.textContent).toMatch(/^шир\.: .* пт/);
});

test("флажок выключен — ни ярлычка перемещения, ни ярлычка размера", async () => {
  useAppSettings.setState({ showSizeAndPosition: false });
  mount();
  await vi.waitUntil(() => host!.querySelector(".selection"));
  expect(await dragBody()).toBeNull();
  expect(await dragRightHandle()).toBeNull();
});

async function dragToSlideCentre(whileHeld?: () => void) {
  const overlay = host!.querySelector<SVGSVGElement>(".stage__overlay")!;
  const box = host!.querySelector<SVGRectElement>(".selection")!.getBoundingClientRect();
  const x = box.x + box.width / 2;
  const y = box.y + box.height / 2;
  const frame = () => new Promise((r) => requestAnimationFrame(r));
  overlay.dispatchEvent(new PointerEvent("pointerdown", at(x, y)));
  // Центр объекта (500 пт) в 2 пт от центра слайда (960 пт), потом ровно на нём; масштаб — по рамке выделения (600 пт).
  const px = box.width / 600;
  overlay.dispatchEvent(new PointerEvent("pointermove", at(x + 458 * px, y)));
  await frame();
  overlay.dispatchEvent(new PointerEvent("pointermove", at(x + 460 * px, y)));
  await frame();
  whileHeld?.();
  overlay.dispatchEvent(new PointerEvent("pointerup", at(x + 460 * px, y)));
}

test("прилипание к центру слайда — один щелчок трекпада, пока объект держится у линии", async () => {
  useAppSettings.setState({ snapHaptics: true });
  mount();
  await vi.waitUntil(() => host!.querySelector(".selection"));
  await dragToSlideCentre();
  expect(hapticAlignment).toHaveBeenCalledTimes(1);
});

test("тактильный отклик выключен — трекпад молчит", async () => {
  useAppSettings.setState({ snapHaptics: false });
  mount();
  await vi.waitUntil(() => host!.querySelector(".selection"));
  await dragToSlideCentre();
  expect(hapticAlignment).not.toHaveBeenCalled();
});

// Замер k87: «Поместить начало в центр линейки» — ярлычок перемещения считает от центра слайда; единицы — из настроек.
test("начало в центре и сантиметры — ярлычок перемещения от центра слайда в см", async () => {
  useAppSettings.setState({ rulerOriginCentre: true, rulerUnits: "centimetres" });
  mount();
  await vi.waitUntil(() => host!.querySelector(".selection"));
  expect((await dragBody())?.textContent).toMatch(/^x: -[\d,]+ см {2}y: -[\d,]+ см$/);
  useAppSettings.setState({ rulerOriginCentre: false, rulerUnits: "points" });
});

// «Направляющие:» в настройках — цвет линий прилипания. Свой цвет — как выбран; цвет Keynote — откалиброванный по кадру.
async function guideStroke(): Promise<string> {
  mount();
  await vi.waitUntil(() => host!.querySelector(".selection"));
  let stroke = "";
  await dragToSlideCentre(() => {
    const guide = host!.querySelector(".guide");
    stroke = guide ? getComputedStyle(guide).stroke : "нет линии";
  });
  return stroke;
}

test("свой цвет направляющих — линии прилипания этого цвета", async () => {
  useAppSettings.setState({ guideColour: "#ff0000" });
  expect(await guideStroke()).toBe("rgb(255, 0, 0)");
});

test("цвет Keynote по умолчанию — линии прежнего откалиброванного жёлтого", async () => {
  expect(await guideStroke()).toBe("color(display-p3 0.91 0.796 0.267)");
});

// Замер k87: боковая ручка объекта с «Сохранять пропорции» меняет обе стороны (у Keynote 200×200 → 250×250).
test("с «Сохранять пропорции» боковая ручка тянет пропорционально", async () => {
  mount({ lockAspect: true });
  await vi.waitUntil(() => host!.querySelector(".selection"));
  const [w, h] = ((await dragRightHandle())?.textContent ?? "").match(/\d+/g)!.map(Number);
  expect(w).toBeGreaterThan(600);
  expect(w / h).toBeCloseTo(3, 1);
});

// Замер k91: без «Сохранять пропорции» боковая ручка с Shift тоже тянет пропорционально (200×200 → 250×250),
// а с ними Shift пропорций не снимает (250×250), в отличие от угла.
test("Shift на боковой ручке — пропорционально и без «Сохранять пропорции»", async () => {
  mount({ lockAspect: false });
  await vi.waitUntil(() => host!.querySelector(".selection"));
  const [w, h] = ((await dragRightHandle(true))?.textContent ?? "").match(/\d+/g)!.map(Number);
  expect(w).toBeGreaterThan(600);
  expect(w / h).toBeCloseTo(3, 1);
});

test("с «Сохранять пропорции» Shift на боковой ручке пропорций не снимает", async () => {
  mount({ lockAspect: true });
  await vi.waitUntil(() => host!.querySelector(".selection"));
  const [w, h] = ((await dragRightHandle(true))?.textContent ?? "").match(/\d+/g)!.map(Number);
  expect(w / h).toBeCloseTo(3, 1);
});

// Замер k91: у картинки со снятым «Сохранять пропорции» боковая ручка тянет одну сторону (200×200 → 250×200).
test("картинка без «Сохранять пропорции» — боковая ручка тянет одну сторону", async () => {
  mount({ lockAspect: false, content: { type: "image", media: "m1" } } as unknown as Partial<SlideObject>);
  // Картинку Keynote выделяет одними ручками, без контура.
  await vi.waitUntil(() => host!.querySelector(".handle-hit"));
  const [w, h] = ((await dragRightHandle())?.textContent ?? "").match(/\d+/g)!.map(Number);
  expect(w).toBeGreaterThan(600);
  expect(h).toBe(200);
});
