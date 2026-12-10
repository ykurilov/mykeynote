// Направляющие макета на слайде, как в Keynote 14.5 (замеры k108, k109): видны только с «Вид › Направляющие ›
// Показать направляющие на макете слайда», тем же жёлтым в одну точку через весь холст; «Скрыть направляющие» их не прячет;
// на слайде их не схватить; объект к ним прилипает всегда — и когда их не видно.
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { SlideGuide } from "../../bindings/SlideGuide";
import type { SlideObject } from "../../bindings/SlideObject";

vi.mock("../../core/api", () => ({
  core: new Proxy({}, { get: (_, key) => (typeof key === "symbol" || key === "then" ? undefined : async () => "<svg xmlns='http://www.w3.org/2000/svg'/>") }),
}));

import { SlideCanvas } from "./SlideCanvas";
import type { Presentation } from "../../bindings/Presentation";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { plainText } from "../logic/objects";
import { layoutSurface, layoutView } from "../logic/layouts";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { useAppSettings } from "../../prefs/appSettings";

let root: Root | null = null;
let host: HTMLElement | null = null;
let execute = vi.fn(async (..._: unknown[]) => null);
afterEach(() => {
  root?.unmount();
  host?.remove();
  useDocument.setState({ documentPresentation: undefined } as never);
});

const LAYOUT_GUIDES: SlideGuide[] = [{ axis: "vertical", position: 701 }];
const OWN_GUIDES: SlideGuide[] = [{ axis: "horizontal", position: 270 }];
const SETTLE = { timeout: 10_000, interval: 20 };

function presentationWithLayoutGuides(): Presentation {
  const theme = structuredClone(rendered.theme) as unknown as Theme;
  const layout = theme.layouts[0];
  theme.layouts[0] = { ...layout, guides: LAYOUT_GUIDES };
  // Квадрат 200 × 200, середина по x на 660 — левее направляющей макета на 41 пт.
  const box = { id: "t", frame: { x: 560, y: 600, width: 200, height: 200, rotation: 0 }, opacity: 1, flipHorizontal: false, flipVertical: false, content: { type: "text", text: plainText("textBox", "Раз"), fill: { type: "none" } } } as unknown as SlideObject;
  return { slideSize: { width: 1920, height: 1080 }, theme, slides: [{ id: "s1", layout: layout.id, objects: [box], notes: "", builds: [], skipped: false, indent: 0, collapsed: false, guides: OWN_GUIDES }] } as unknown as Presentation;
}

async function mount(view: Record<string, unknown>, opts: { surface?: boolean } = {}) {
  const base = presentationWithLayoutGuides();
  const presentation = opts.surface ? layoutView(base) : base;
  const current = opts.surface ? layoutSurface(base.theme.layouts[0].id) : "s1";
  execute = vi.fn(async (..._: unknown[]) => null);
  useDocument.setState({ doc: "d1", presentation, documentPresentation: { view: { navigatorHidden: false, ...view } }, currentSlide: current, svgs: { [current]: "<svg xmlns='http://www.w3.org/2000/svg'/>" }, execute } as never);
  useEditor.setState({ selectedObjects: opts.surface ? [] : ["t"], editing: null } as never);
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 960px; height: 540px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideCanvas />));
  await vi.waitUntil(() => Math.abs((useEditor.getState().viewZoom ?? 0) - 0.5) < 1e-3, SETTLE);
  await nextFrame();
}

const nextFrame = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
const at = (x: number, y: number) => ({ clientX: x, clientY: y, pointerId: 1, bubbles: true, button: 0 });
const stage = () => host!.querySelector(".stage")!.getBoundingClientRect();
const scaleNow = () => stage().width / 1920;
const layoutLines = () => [...host!.querySelectorAll<SVGLineElement>(".layout-guide")];

test("не показаны — линий макета нет; показаны — жёлтая вертикаль на 701 пт в одну точку через весь холст", async () => {
  await mount({});
  expect(layoutLines()).toHaveLength(0);
  root!.unmount();
  host!.remove();
  await mount({ layoutGuidesShown: true });
  const ls = layoutLines();
  expect(ls).toHaveLength(1);
  const r = ls[0].getBoundingClientRect();
  expect(Math.abs(r.left + r.width / 2 - (stage().left + 701 * scaleNow()))).toBeLessThan(0.75);
  const frame = host!.getBoundingClientRect();
  expect(r.top).toBeLessThanOrEqual(frame.top);
  expect(r.bottom).toBeGreaterThanOrEqual(frame.bottom);
  const css = getComputedStyle(ls[0]);
  expect(css.strokeWidth).toBe("1px");
  // Цвет по умолчанию у Keynote тот же, что у своих (замер k109: #e8cb44).
  expect(css.stroke).toBe(getComputedStyle(host!.querySelector(".own-guide")!).stroke);
});

test("цвет — из «Настройки › Линейки › Направляющие на макете слайда»", async () => {
  useAppSettings.setState({ layoutGuideColour: "#3366ff" });
  try {
    await mount({ layoutGuidesShown: true });
    expect(getComputedStyle(layoutLines()[0]).stroke).toBe("rgb(51, 102, 255)");
  } finally {
    useAppSettings.setState({ layoutGuideColour: "#e8cb44" });
  }
});

test("«Скрыть направляющие» прячет свои, а линии макета остаются", async () => {
  await mount({ layoutGuidesShown: true, guidesHidden: true });
  expect(host!.querySelectorAll(".own-guide")).toHaveLength(0);
  expect(layoutLines()).toHaveLength(1);
});

test("на слайде линию макета не схватить: под ней не полоса захвата, перетаскивание не шлёт setGuides", async () => {
  await mount({ layoutGuidesShown: true });
  const r = layoutLines()[0].getBoundingClientRect();
  const x = r.left + r.width / 2;
  const y = stage().top + 100 * scaleNow();
  const el = document.elementFromPoint(x, y)!;
  expect(el.classList.contains("own-guide__hit")).toBe(false);
  el.dispatchEvent(new PointerEvent("pointerdown", at(x, y)));
  el.dispatchEvent(new PointerEvent("pointermove", at(x + 40, y)));
  el.dispatchEvent(new PointerEvent("pointerup", at(x + 40, y)));
  await nextFrame();
  expect(execute.mock.calls.some((c) => (c[0] as { type: string }).type === "setGuides")).toBe(false);
});

/** Тянем квадрат так, чтобы его середина по x пришла на `to` пт; возвращаем x рамки в последней команде. */
async function dragCentreTo(to: number): Promise<number | undefined> {
  const overlay = host!.querySelector<SVGSVGElement>(".stage__overlay")!;
  const sel = host!.querySelector<SVGRectElement>(".selection")!.getBoundingClientRect();
  const x = sel.x + sel.width / 2;
  const y = sel.y + sel.height / 2;
  const dx = (to - 660) * scaleNow();
  overlay.dispatchEvent(new PointerEvent("pointerdown", at(x, y)));
  overlay.dispatchEvent(new PointerEvent("pointermove", at(x + dx, y)));
  await nextFrame();
  const json = JSON.stringify(execute.mock.calls.at(-1)?.[0] ?? null);
  overlay.dispatchEvent(new PointerEvent("pointerup", at(x + dx, y)));
  const m = json.match(/"id":"t","frame":\{"x":(-?[\d.]+)/);
  return m ? Number(m[1]) : undefined;
}

test("объект прилипает серединой к направляющей макета, даже когда её не видно (k109: 705 → 701)", async () => {
  await mount({});
  await vi.waitUntil(() => host!.querySelector(".selection"), SETTLE);
  expect(await dragCentreTo(705)).toBe(601);
});

test("и когда видны, и когда «Скрыть направляющие» (k109)", async () => {
  await mount({ layoutGuidesShown: true, guidesHidden: true });
  await vi.waitUntil(() => host!.querySelector(".selection"), SETTLE);
  expect(await dragCentreTo(697)).toBe(601);
});

test("на самой поверхности макета линии — свои (их тянут), второй линией макета не рисуются", async () => {
  await mount({ layoutGuidesShown: true }, { surface: true });
  expect(layoutLines()).toHaveLength(0);
  expect(host!.querySelectorAll(".own-guide")).toHaveLength(1);
});
