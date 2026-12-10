// Зелёные ручки формы на холсте: видны цветом Keynote, протяжка меняет форму
// одним шагом отмены.
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";

vi.mock("../../core/api", () => ({
  // Любой вызов ядра отдаёт пустой SVG; `then` и символы не подменяем, иначе модуль сочтут обещанием.
  core: new Proxy({}, { get: (_, key) => (typeof key === "symbol" || key === "then" ? undefined : async () => "<svg xmlns='http://www.w3.org/2000/svg'/>") }),
}));
// Настоящие действия под наблюдением: холсту они нужны целиком, тест ручек формы подменяет два из них.
vi.mock("../actions", { spy: true });

import { ShapeControls } from "./ShapeControls";
import { SlideCanvas } from "./SlideCanvas";
import type { Presentation } from "../../bindings/Presentation";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { plainText } from "../logic/objects";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import * as actions from "../actions";

const star = {
  id: "s",
  frame: { x: 0, y: 0, width: 200, height: 200, rotation: 0 },
  opacity: 1,
  flipHorizontal: false,
  flipVertical: false,
  content: { type: "shape", geometry: { type: "star", points: 5, innerRatio: 0.38 }, fill: { type: "none" } },
} as unknown as SlideObject;

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  // Сброс возвращает настоящий код действий.
  vi.mocked(actions.updateObjects).mockReset();
  vi.mocked(actions.seal).mockReset();
  root?.unmount();
  host?.remove();
});

test("ручки звезды зелёные, протяжка глубины — один шаг с общим ключом, в конце печать", () => {
  const calls = { update: [] as { geometry: unknown; key?: string }[], seal: 0 };
  vi.mocked(actions.updateObjects).mockImplementation(async (edit, opts) => {
    calls.update.push({ geometry: (edit(star) as { content: { geometry: unknown } }).content.geometry, key: opts?.coalesceKey });
  });
  vi.mocked(actions.seal).mockImplementation(async () => {
    calls.seal++;
  });
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 200px; height: 200px;";
  document.body.append(host);
  root = createRoot(host);
  const toSlide = (e: { clientX: number; clientY: number }) => ({ x: e.clientX, y: e.clientY });
  flushSync(() =>
    root!.render(
      <svg width={200} height={200}>
        <ShapeControls object={star} scale={1} toSlide={toSlide} />
      </svg>,
    ),
  );
  const dots = host.querySelectorAll<SVGCircleElement>(".shape-control");
  expect(dots.length).toBe(2);
  expect(getComputedStyle(dots[0]).fill).toMatch(/display-p3 0\.608 0\.851 0\.392|rgb\(155, 217, 100\)/);
  expect(dots[0].getAttribute("r")).toBe("3");

  const hit = host.querySelector<SVGCircleElement>('.shape-control__hit[data-control="innerRadius"]')!;
  const a = -0.3 * Math.PI;
  const at = (r: number) => ({ clientX: 100 + r * 100 * Math.cos(a), clientY: 100 + r * 100 * Math.sin(a), pointerId: 1, bubbles: true });
  hit.dispatchEvent(new PointerEvent("pointerdown", at(0.38)));
  hit.dispatchEvent(new PointerEvent("pointermove", at(0.5)));
  hit.dispatchEvent(new PointerEvent("pointermove", at(0.7)));
  hit.dispatchEvent(new PointerEvent("pointerup", at(0.7)));
  expect(calls.update.map((c) => c.geometry)).toEqual([
    { type: "star", points: 5, innerRatio: 0.5 },
    { type: "star", points: 5, innerRatio: 0.7 },
  ]);
  expect(new Set(calls.update.map((c) => c.key)).size).toBe(1);
  expect(calls.seal).toBe(1);
});

test("зелёная точка линии мельче ручки конца: поперечник 3,5 точки, у простой «Линии» точки нет — как у Keynote (k23)", () => {
  const line = (connector: boolean) =>
    ({ ...star, content: { type: "shape", geometry: { type: "line", arrowStart: false, arrowEnd: false, ...(connector ? { connector } : {}) }, fill: { type: "none" } } }) as unknown as SlideObject;
  const show = (o: SlideObject) => {
    root?.unmount();
    host?.remove();
    host = document.createElement("div");
    document.body.append(host);
    root = createRoot(host);
    flushSync(() =>
      root!.render(
        <svg width={200} height={200}>
          <ShapeControls object={o} scale={1} toSlide={(e) => ({ x: e.clientX, y: e.clientY })} />
        </svg>,
      ),
    );
  };
  // Соединительная прямая, даже свободная, — с точкой посередине.
  show(line(true));
  const dot = host!.querySelector<SVGCircleElement>("circle.shape-control")!;
  expect(dot.getAttribute("r")).toBe("1.75");
  expect(dot.getBoundingClientRect().width).toBeCloseTo(3.5, 0);
  // Простая «Линия» — без зелёной точки.
  show(line(false));
  expect(host!.querySelector("circle.shape-control")).toBeNull();
});

test("при правке текста видны рамка и 8 ручек; ручка меняет размер и не теряет набранный текст — как у Keynote", async () => {
  const box = { id: "t", frame: { x: 200, y: 200, width: 600, height: 200, rotation: 0 }, opacity: 1, flipHorizontal: false, flipVertical: false, content: { type: "text", text: plainText("textBox", "Раз"), fill: { type: "none" } } } as unknown as SlideObject;
  const presentation = { slideSize: { width: 1920, height: 1080 }, theme: rendered.theme as unknown as Theme, slides: [{ id: "s1", layout: "", objects: [box], notes: "", builds: [], skipped: false, indent: 0, collapsed: false }] } as unknown as Presentation;
  const execute = vi.fn(async () => null);
  useDocument.setState({ doc: "d1", presentation, currentSlide: "s1", svgs: { s1: "<svg xmlns='http://www.w3.org/2000/svg'/>" }, execute } as never);
  useEditor.setState({ selectedObjects: ["t"], editing: { kind: "text", object: "t", selectAll: false } } as never);
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 960px; height: 540px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideCanvas />));
  await vi.waitUntil(() => host!.querySelector("[contenteditable]"));
  expect(host.querySelectorAll(".handle").length).toBe(8);
  expect(host.querySelector(".selection")).not.toBeNull();
  const field = host.querySelector<HTMLElement>("[contenteditable]")!;
  field.focus();
  document.execCommand("selectAll");
  document.execCommand("insertText", false, "Набрано");
  // Правая средняя ручка — та, что правее всех и посередине по высоте.
  const hits = [...host.querySelectorAll<SVGRectElement>(".handle-hit")].map((el) => ({ el, r: el.getBoundingClientRect() }));
  const right = Math.max(...hits.map((h) => h.r.x));
  const east = hits.filter((h) => h.r.x === right).sort((a, b) => a.r.y - b.r.y)[1];
  const at = (dx: number) => ({ clientX: east.r.x + east.r.width / 2 + dx, clientY: east.r.y + east.r.height / 2, pointerId: 1, bubbles: true, button: 0 });
  east.el.dispatchEvent(new PointerEvent("pointerdown", at(0)));
  east.el.dispatchEvent(new PointerEvent("pointermove", at(50)));
  east.el.dispatchEvent(new PointerEvent("pointerup", at(50)));
  await vi.waitUntil(() => execute.mock.calls.length > 0);
  const [command] = execute.mock.calls.at(-1) as unknown as [{ type: string; frames: { id: string; frame: { x: number; width: number } }[] }];
  expect(command.type).toBe("setObjectFrames");
  expect(command.frames[0].frame.x).toBe(200);
  expect(command.frames[0].frame.width).toBeGreaterThan(650);
  expect(useEditor.getState().editing).toMatchObject({ kind: "text", object: "t" });
  expect(host.querySelector<HTMLElement>("[contenteditable]")!.textContent).toBe("Набрано");
});
