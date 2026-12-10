// Свои направляющие слайда на холсте, как в Keynote 14.5 (кадры k99): жёлтая линия в одну точку экрана через весь холст,
// тянут из линейки (сверху — горизонтальную, слева — вертикальную), переносят за саму линию, за край слайда — убирают.
// Пока тянут — ярлычок «y: 280 пт  25,95 %» у курсора и тёмная метка на другой линейке.
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { SlideGuide } from "../../bindings/SlideGuide";

vi.mock("../../core/api", () => ({
  core: new Proxy({}, { get: (_, key) => (typeof key === "symbol" || key === "then" ? undefined : async () => "<svg xmlns='http://www.w3.org/2000/svg'/>") }),
}));

import { SlideCanvas } from "./SlideCanvas";
import type { Presentation } from "../../bindings/Presentation";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { useAppSettings } from "../../prefs/appSettings";
import { guideTipText } from "../logic/ownGuides";

let root: Root | null = null;
let host: HTMLElement | null = null;
let execute = vi.fn(async (..._: unknown[]) => null);
afterEach(() => {
  root?.unmount();
  host?.remove();
  useAppSettings.setState({ rulersShown: false });
  useDocument.setState({ documentPresentation: undefined } as never);
});

const GUIDES: SlideGuide[] = [
  { axis: "horizontal", position: 270 },
  { axis: "vertical", position: 960 },
];

async function mount(rulers = true, view: Record<string, unknown> = {}) {
  useAppSettings.setState({ rulersShown: rulers });
  const presentation = { slideSize: { width: 1920, height: 1080 }, theme: rendered.theme as unknown as Theme, slides: [{ id: "s1", layout: "", objects: [], notes: "", builds: [], skipped: false, indent: 0, collapsed: false, guides: GUIDES }] } as unknown as Presentation;
  execute = vi.fn(async (..._: unknown[]) => null);
  useDocument.setState({ doc: "d1", presentation, documentPresentation: { view: { navigatorHidden: false, ...view } }, currentSlide: "s1", svgs: { s1: "<svg xmlns='http://www.w3.org/2000/svg'/>" }, execute } as never);
  useEditor.setState({ selectedObjects: [], editing: null } as never);
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 960px; height: 540px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideCanvas />));
  const fit = (rulers ? 524 : 540) / 1080;
  await vi.waitUntil(() => Math.abs((useEditor.getState().viewZoom ?? 0) - fit) < 1e-3);
  await nextFrame();
}

const nextFrame = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
const at = (x: number, y: number) => ({ clientX: x, clientY: y, pointerId: 1, bubbles: true, button: 0 });
const stage = () => host!.querySelector(".stage")!.getBoundingClientRect();
const scaleNow = () => stage().width / 1920;
const lines = () => [...host!.querySelectorAll<SVGLineElement>(".own-guide")].map((el) => ({ el, r: el.getBoundingClientRect(), vertical: el.getAttribute("x1") === el.getAttribute("x2") }));
const tipText = () => host!.querySelector(".guide-tip")?.textContent ?? null;
const lastGuides = () => (execute.mock.calls.at(-1)?.[0] as { type: string; slide: string; guides: SlideGuide[] } | undefined);

/** Строки левой линейки с тёмной меткой во всю ширину (слой делений), группами. */
function leftMarkRows(): number[] {
  const canvas = host!.querySelector<HTMLCanvasElement>(".ruler-ink--left")!;
  const { data, width, height } = canvas.getContext("2d")!.getImageData(0, 0, canvas.width, canvas.height);
  const dpr = canvas.width / canvas.getBoundingClientRect().width;
  const x = Math.round(1 * dpr);
  const out: number[] = [];
  for (let y = 0; y < height; y++) {
    const i = (y * width + x) * 4;
    if (data[i] < 150 && data[i + 3] > 200 && !(out.length && y / dpr - out[out.length - 1] < 2)) out.push(y / dpr);
  }
  return out;
}

test("направляющие слайда видны жёлтой линией в одну точку через весь холст, за краями слайда тоже", async () => {
  await mount(false);
  const ls = lines();
  expect(ls).toHaveLength(2);
  const s = stage();
  const frame = host!.getBoundingClientRect();
  const h = ls.find((l) => !l.vertical)!;
  const v = ls.find((l) => l.vertical)!;
  expect(Math.abs(h.r.top + h.r.height / 2 - (s.top + 270 * scaleNow()))).toBeLessThan(0.75);
  expect(Math.abs(v.r.left + v.r.width / 2 - (s.left + 960 * scaleNow()))).toBeLessThan(0.75);
  expect(h.r.left).toBeLessThanOrEqual(frame.left);
  expect(h.r.right).toBeGreaterThanOrEqual(frame.right);
  expect(v.r.top).toBeLessThanOrEqual(frame.top);
  expect(v.r.bottom).toBeGreaterThanOrEqual(frame.bottom);
  const css = getComputedStyle(h.el);
  expect(css.strokeWidth).toBe("1px");
  // Цвет тот же, что у линий выравнивания («Настройки › Линейки › Направляющие»).
  const probe = document.createElementNS("http://www.w3.org/2000/svg", "line");
  probe.setAttribute("class", "guide");
  host!.querySelector(".stage__overlay")!.append(probe);
  expect(css.stroke).toBe(getComputedStyle(probe).stroke);
  probe.remove();
});

test("из верхней линейки на слайд — новая горизонтальная: ярлычок «y: … пт  … %», метка на левой линейке; отпустили — команда setGuides", async () => {
  await mount();
  const ruler = host!.querySelector<HTMLCanvasElement>(".ruler--top")!;
  const r = ruler.getBoundingClientRect();
  const s = stage();
  const x = s.left + 400 * scaleNow();
  const y = s.top + 300 * scaleNow();
  ruler.dispatchEvent(new PointerEvent("pointerdown", at(x, r.top + 8)));
  ruler.dispatchEvent(new PointerEvent("pointermove", at(x, y)));
  await nextFrame();
  // Курсор в событии — целые точки экрана, при этом масштабе точка — около 2 пт слайда; ярлычок — по месту, куда встала.
  const tip = tipText();
  expect(tip).toMatch(/^y: \d+ пт  \d+,\d\d %$/);
  expect(lines().filter((l) => !l.vertical)).toHaveLength(2);
  const left = host!.querySelector(".ruler--left")!.getBoundingClientRect();
  const marks = leftMarkRows();
  expect(marks).toHaveLength(1);
  expect(Math.abs(marks[0] - (y - left.top))).toBeLessThan(1.5);
  ruler.dispatchEvent(new PointerEvent("pointerup", at(x, y)));
  await nextFrame();
  expect(tipText()).toBeNull();
  expect(leftMarkRows()).toEqual([]);
  const cmd = lastGuides()!;
  expect(cmd.type).toBe("setGuides");
  expect(cmd.slide).toBe("s1");
  expect(cmd.guides.slice(0, 2)).toEqual(GUIDES);
  expect(cmd.guides[2].axis).toBe("horizontal");
  expect(Math.abs(cmd.guides[2].position - 300)).toBeLessThan(2.5);
  expect(tip).toBe(guideTipText("horizontal", cmd.guides[2].position, { width: 1920, height: 1080 }, "points"));
});

test("из левой линейки и обратно, не дойдя до слайда, — направляющей нет и команды нет", async () => {
  await mount();
  const ruler = host!.querySelector<HTMLCanvasElement>(".ruler--left")!;
  const r = ruler.getBoundingClientRect();
  const y = stage().top + 500 * scaleNow();
  ruler.dispatchEvent(new PointerEvent("pointerdown", at(r.left + 8, y)));
  ruler.dispatchEvent(new PointerEvent("pointermove", at(r.left + 10, y)));
  ruler.dispatchEvent(new PointerEvent("pointerup", at(r.left + 10, y)));
  await nextFrame();
  expect(execute).not.toHaveBeenCalled();
  expect(lines()).toHaveLength(2);
});

test("свою направляющую тянут за линию — переносится, ярлычок «x: … пт  … %»", async () => {
  await mount();
  const v = lines().find((l) => l.vertical)!;
  const hit = host!.querySelector<SVGLineElement>(".own-guide__hit--vertical")!;
  const y = stage().top + 300;
  const x0 = v.r.left + v.r.width / 2;
  hit.dispatchEvent(new PointerEvent("pointerdown", at(x0, y)));
  const x = stage().left + 1400 * scaleNow();
  hit.dispatchEvent(new PointerEvent("pointermove", at(x, y)));
  await nextFrame();
  const tip = tipText();
  expect(tip).toMatch(/^x: \d+ пт  \d+,\d\d %$/);
  hit.dispatchEvent(new PointerEvent("pointerup", at(x, y)));
  await nextFrame();
  const cmd = lastGuides()!;
  expect(tip).toBe(guideTipText("vertical", cmd.guides[1].position, { width: 1920, height: 1080 }, "points"));
  expect(cmd.guides).toHaveLength(2);
  expect(cmd.guides[0]).toEqual(GUIDES[0]);
  expect(cmd.guides[1].axis).toBe("vertical");
  expect(Math.abs(cmd.guides[1].position - 1400)).toBeLessThan(2.5);
});

test("утащили на линейку, за край слайда, — линия пропадает ещё в пути, после — направляющая убрана", async () => {
  await mount();
  const v = lines().find((l) => l.vertical)!;
  const hit = host!.querySelector<SVGLineElement>(".own-guide__hit--vertical")!;
  const y = stage().top + 300;
  hit.dispatchEvent(new PointerEvent("pointerdown", at(v.r.left, y)));
  const left = host!.querySelector(".ruler--left")!.getBoundingClientRect();
  hit.dispatchEvent(new PointerEvent("pointermove", at(left.left + 8, y)));
  await nextFrame();
  expect(lines().filter((l) => l.vertical)).toHaveLength(0);
  hit.dispatchEvent(new PointerEvent("pointerup", at(left.left + 8, y)));
  await nextFrame();
  expect(lastGuides()!.guides).toEqual([GUIDES[0]]);
});

test("щелчок по своей направляющей без сдвига — команды нет, пустого шага отмены нет", async () => {
  await mount();
  const v = lines().find((l) => l.vertical)!;
  const hit = host!.querySelector<SVGLineElement>(".own-guide__hit--vertical")!;
  const p = at(v.r.left + v.r.width / 2 + 0.4, stage().top + 300);
  hit.dispatchEvent(new PointerEvent("pointerdown", p));
  hit.dispatchEvent(new PointerEvent("pointerup", p));
  await nextFrame();
  expect(execute).not.toHaveBeenCalled();
  expect(lines()).toHaveLength(2);
});

test("«Вид › Направляющие › Скрыть направляющие» — своих линий нет и схватить их нельзя", async () => {
  await mount(true, { guidesHidden: true });
  expect(lines()).toHaveLength(0);
  expect(host!.querySelector(".own-guide__hit")).toBeNull();
});

test("направляющие скрыты, новую тянут из линейки — как у Keynote (k100): появляется она и снова видны все", async () => {
  await mount(true, { guidesHidden: true });
  const ruler = host!.querySelector<HTMLCanvasElement>(".ruler--top")!;
  const r = ruler.getBoundingClientRect();
  const x = stage().left + 400 * scaleNow();
  const y = stage().top + 600 * scaleNow();
  ruler.dispatchEvent(new PointerEvent("pointerdown", at(x, r.top + 8)));
  ruler.dispatchEvent(new PointerEvent("pointermove", at(x, y)));
  await nextFrame();
  expect(lines().filter((l) => !l.vertical)).toHaveLength(1);
  ruler.dispatchEvent(new PointerEvent("pointerup", at(x, y)));
  await nextFrame();
  const calls = execute.mock.calls.map((c) => c[0] as { type: string; view?: Record<string, unknown>; guides?: SlideGuide[] });
  const shown = calls.find((c) => c.type === "setView");
  expect(shown?.view?.guidesHidden ?? false).toBe(false);
  expect(calls.find((c) => c.type === "setGuides")?.guides).toHaveLength(3);
});

test("линию хватают в 5 точках экрана от неё и поверх объектов, в 6 — уже нет, как у Keynote (k103)", async () => {
  await mount(false);
  // Горизонтальная — у левого края слайда: окно браузера в тестах уже холста.
  const h = lines().find((l) => !l.vertical)!;
  const y = h.r.top + h.r.height / 2;
  const x = stage().left + 100 * scaleNow();
  const under = (dy: number) => {
    const el = document.elementFromPoint(x, y + dy);
    return el?.classList.contains("own-guide__hit") ? "линия" : `${el?.tagName}.${el?.getAttribute("class")}`;
  };
  expect([under(0), under(5), under(-5)]).toEqual(["линия", "линия", "линия"]);
  expect([under(6), under(-6)].map((u) => u === "линия")).toEqual([false, false]);
});
