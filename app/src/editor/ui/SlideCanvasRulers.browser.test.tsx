// «Вид › Показать линейки» (⌘R) на холсте: линейки 16 точек сверху и слева, слайд «По размеру окна» ужимается под них,
// а не схлопывается; пока объект тянут, на линейке — три тёмные метки: края и середина (как в Keynote, k93–k94).
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";

vi.mock("../../core/api", () => ({
  core: new Proxy({}, { get: (_, key) => (typeof key === "symbol" || key === "then" ? undefined : async () => "<svg xmlns='http://www.w3.org/2000/svg'/>") }),
}));

import { SlideCanvas } from "./SlideCanvas";
import type { Presentation } from "../../bindings/Presentation";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { plainText } from "../logic/objects";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { useAppSettings } from "../../prefs/appSettings";

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  useAppSettings.setState({ rulersShown: false });
  useDocument.setState({ documentPresentation: undefined } as never);
});

function mount() {
  const box = { id: "t", frame: { x: 200, y: 200, width: 600, height: 200, rotation: 0 }, opacity: 1, flipHorizontal: false, flipVertical: false, content: { type: "text", text: plainText("textBox", "Раз"), fill: { type: "none" } } } as unknown as SlideObject;
  const presentation = { slideSize: { width: 1920, height: 1080 }, theme: rendered.theme as unknown as Theme, slides: [{ id: "s1", layout: "", objects: [box], notes: "", builds: [], skipped: false, indent: 0, collapsed: false }] } as unknown as Presentation;
  useDocument.setState({ doc: "d1", presentation, currentSlide: "s1", svgs: { s1: "<svg xmlns='http://www.w3.org/2000/svg'/>" }, execute: vi.fn(async () => null) } as never);
  useEditor.setState({ selectedObjects: ["t"], editing: null } as never);
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 960px; height: 540px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideCanvas />));
}

/** Сколько ждать перерисовки холста: в полном прогоне на Mac браузеры делят ядра, обычной секунды мало. */
const SETTLE = { timeout: 10_000, interval: 20 };

const nextFrame = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));

test("⌘R после открытия: линейки по 16 точек, слайд по размеру окна ужат под них, а не схлопнут", async () => {
  mount();
  // Ждём не «масштаб сменился», а нужный: до первого замера холста масштаб от запасного размера,
  // а при полном прогоне (много браузеров разом) замер и перерисовка приходят позже обычного.
  const zoomIs = (z: number) => vi.waitUntil(() => Math.abs((useEditor.getState().viewZoom ?? 0) - z) < 1e-3, SETTLE);
  await zoomIs(0.5);
  flushSync(() => useAppSettings.setState({ rulersShown: true }));
  // 960 × 540 без линеек — 0,5; с ними место 944 × 524: 524 / 1080. Схлопнутый слайд сюда не придёт.
  await zoomIs(524 / 1080);
  const top = host!.querySelector(".ruler--top")!.getBoundingClientRect();
  const left = host!.querySelector(".ruler--left")!.getBoundingClientRect();
  expect([top.height, left.width]).toEqual([16, 16]);
  const stage = host!.querySelector(".stage")!.getBoundingClientRect();
  expect(stage.height).toBeCloseTo(524, 0);
  flushSync(() => useAppSettings.setState({ rulersShown: false }));
  await zoomIs(0.5);
  expect(host!.querySelector(".ruler")).toBeNull();
});

/** Столбцы верхней линейки, где сверху донизу тёмная линия (метка перетаскивания), группами. Метки — в слое делений. */
function markColumns(): number[] {
  const canvas = host!.querySelector<HTMLCanvasElement>(".ruler-ink--top")!;
  const ctx = canvas.getContext("2d")!;
  const { data, width } = ctx.getImageData(0, 0, canvas.width, canvas.height);
  const dpr = canvas.width / canvas.getBoundingClientRect().width;
  // Выше подписей (они с 2,75 точки), где у делений только светлые длинные черты.
  const y = Math.round(1 * dpr);
  const out: number[] = [];
  for (let x = 0; x < width; x++) {
    const i = (y * width + x) * 4;
    if (data[i] < 150 && data[i + 3] > 200 && !(out.length && x / dpr - out[out.length - 1] < 2)) out.push(x / dpr);
  }
  return out;
}

test("пока объект тянут, на линейке три метки — левый край, середина, правый край; отпустили — меток нет", async () => {
  useAppSettings.setState({ rulersShown: true });
  mount();
  await vi.waitUntil(() => host!.querySelector(".selection"));
  await nextFrame();
  expect(markColumns()).toEqual([]);
  const overlay = host!.querySelector<SVGSVGElement>(".stage__overlay")!;
  const sel = host!.querySelector<SVGRectElement>(".selection")!.getBoundingClientRect();
  const x = sel.x + sel.width / 2;
  const y = sel.y + sel.height / 2;
  const at = (cx: number, cy: number) => ({ clientX: cx, clientY: cy, pointerId: 1, bubbles: true, button: 0 });
  overlay.dispatchEvent(new PointerEvent("pointerdown", at(x, y)));
  overlay.dispatchEvent(new PointerEvent("pointermove", at(x + 40, y + 30)));
  await nextFrame();
  const marks = markColumns();
  const ruler = host!.querySelector(".ruler--top")!.getBoundingClientRect();
  const stage = host!.querySelector(".stage")!.getBoundingClientRect();
  const scale = stage.width / 1920;
  const moved = Math.round(40 / scale);
  expect(marks).toHaveLength(3);
  [200 + moved, 500 + moved, 800 + moved].forEach((v, i) => expect(Math.abs(marks[i] - (stage.left - ruler.left + v * scale))).toBeLessThan(1.5));
  overlay.dispatchEvent(new PointerEvent("pointerup", at(x + 40, y + 30)));
  await nextFrame();
  expect(markColumns()).toEqual([]);
});

test("пока тянут правую ручку, метки по новой рамке: левый край на месте, середина и правый край уехали; отпустили — меток нет", async () => {
  useAppSettings.setState({ rulersShown: true });
  mount();
  await vi.waitUntil(() => host!.querySelector(".selection"));
  await nextFrame();
  const hits = [...host!.querySelectorAll<SVGRectElement>(".handle-hit")].map((el) => ({ el, r: el.getBoundingClientRect() }));
  const right = Math.max(...hits.map((h) => h.r.x));
  const east = hits.filter((h) => h.r.x === right).sort((a, b) => a.r.y - b.r.y)[1];
  const x = east.r.x + east.r.width / 2;
  const y = east.r.y + east.r.height / 2;
  const at = (cx: number, cy: number) => ({ clientX: cx, clientY: cy, pointerId: 1, bubbles: true, button: 0 });
  east.el.dispatchEvent(new PointerEvent("pointerdown", at(x, y)));
  east.el.dispatchEvent(new PointerEvent("pointermove", at(x + 50, y)));
  await nextFrame();
  const marks = markColumns();
  const ruler = host!.querySelector(".ruler--top")!.getBoundingClientRect();
  const stage = host!.querySelector(".stage")!.getBoundingClientRect();
  const scale = stage.width / 1920;
  const onRuler = (v: number) => stage.left - ruler.left + v * scale;
  expect(marks).toHaveLength(3);
  expect(Math.abs(marks[0] - onRuler(200))).toBeLessThan(1.5);
  expect(marks[2]).toBeGreaterThan(onRuler(800) + 40);
  expect(Math.abs(marks[1] - (marks[0] + marks[2]) / 2)).toBeLessThan(1.5);
  east.el.dispatchEvent(new PointerEvent("pointerup", at(x + 50, y)));
  await nextFrame();
  expect(markColumns()).toEqual([]);
});

// Keynote k96: холст прокручивается под линейками, линейки — полупрозрачный слой поверх
// (над серым полем 244, над белым слайдом 248, над тенью слайда 242).
const zoomTo = (zoom: number) => flushSync(() => useDocument.setState({ documentPresentation: { view: { zoom } } } as never));
const canvasEl = () => host!.querySelector<HTMLElement>(".canvas")!;
const stageEl = () => host!.querySelector<HTMLElement>(".stage")!;

test("холст под линейками: при 200 % с прокруткой слайд уходит под обе линейки, линейки сверху и полупрозрачные", async () => {
  useAppSettings.setState({ rulersShown: true });
  mount();
  zoomTo(2);
  await vi.waitUntil(() => Math.abs((useEditor.getState().viewZoom ?? 0) - 2) < 1e-3);
  const frame = host!.getBoundingClientRect();
  const area = canvasEl().getBoundingClientRect();
  expect([area.left, area.top, area.width, area.height]).toEqual([frame.left, frame.top, frame.width, frame.height]);
  canvasEl().scrollLeft = 300;
  canvasEl().scrollTop = 300;
  canvasEl().dispatchEvent(new Event("scroll"));
  await nextFrame();
  const stage = stageEl().getBoundingClientRect();
  expect(stage.left).toBeLessThan(frame.left + 16);
  expect(stage.top).toBeLessThan(frame.top + 16);
  expect(document.elementFromPoint(frame.left + 8, frame.top + 300)?.classList.contains("ruler--left")).toBe(true);
  expect(document.elementFromPoint(frame.left + 300, frame.top + 8)?.classList.contains("ruler--top")).toBe(true);
  for (const sel of [".ruler--left", ".ruler--top"]) {
    const c = host!.querySelector<HTMLCanvasElement>(sel)!;
    // Угол линейки у края окна: там нет ни делений, ни подписей, только фон.
    const alpha = c.getContext("2d")!.getImageData(1, 1, 1, 1).data[3];
    expect(alpha).toBeGreaterThan(190);
    expect(alpha).toBeLessThan(240);
  }
});

test("смена масштаба при линейках держит середину видимой части — правее и ниже линеек", async () => {
  useAppSettings.setState({ rulersShown: true });
  mount();
  zoomTo(1);
  await vi.waitUntil(() => Math.abs((useEditor.getState().viewZoom ?? 0) - 1) < 1e-3);
  await nextFrame();
  const frame = host!.getBoundingClientRect();
  const cx = frame.left + 16 + (frame.width - 16) / 2;
  const cy = frame.top + 16 + (frame.height - 16) / 2;
  const centre = (scale: number) => {
    const s = stageEl().getBoundingClientRect();
    return [(cx - s.left) / scale, (cy - s.top) / scale];
  };
  canvasEl().scrollLeft = 200;
  canvasEl().scrollTop = 120;
  canvasEl().dispatchEvent(new Event("scroll"));
  await nextFrame();
  const before = centre(1);
  zoomTo(2);
  await vi.waitUntil(() => Math.abs((useEditor.getState().viewZoom ?? 0) - 2) < 1e-3);
  await nextFrame();
  const after = centre(2);
  expect(Math.abs(after[0] - before[0])).toBeLessThan(1.5);
  expect(Math.abs(after[1] - before[1])).toBeLessThan(1.5);
});

test("сменили тему системы при открытых линейках — фон линеек перерисован в новой теме, а не остался прежним", async () => {
  // Тему в браузере теста не переключить: подменяем matchMedia и цвет фона, как это сделала бы смена темы.
  const listeners: Array<() => void> = [];
  const real = window.matchMedia;
  window.matchMedia = ((query: string) => {
    const m = real.call(window, query);
    if (!query.includes("prefers-color-scheme")) return m;
    const fake = {
      matches: m.matches,
      media: m.media,
      onchange: null,
      addEventListener: (_: string, fn: () => void) => listeners.push(fn),
      removeEventListener: () => {},
      addListener: (fn: () => void) => listeners.push(fn),
      removeListener: () => {},
      dispatchEvent: () => true,
    };
    return fake as unknown as MediaQueryList;
  }) as typeof window.matchMedia;
  try {
    useAppSettings.setState({ rulersShown: true });
    mount();
    await vi.waitUntil(() => host!.querySelector(".ruler--top"));
    await nextFrame();
    const canvas = host!.querySelector<HTMLCanvasElement>(".ruler--top")!;
    const pixel = () => [...canvas.getContext("2d")!.getImageData(Math.round(canvas.width / 2), 2, 1, 1).data];
    expect(pixel()[0]).toBeGreaterThan(200);
    expect(listeners.length).toBeGreaterThan(0);
    host!.style.setProperty("--ruler-top-bg", "rgb(60, 58, 58)");
    for (const fn of [...listeners]) fn();
    await nextFrame();
    expect(pixel()[0]).toBeLessThan(80);
  } finally {
    window.matchMedia = real;
  }
});
