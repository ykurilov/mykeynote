// Ввод в плашке «Что будет сегодня» (тестовая презентация): жёлтая полоса — отдельная фигура поверх плашки.
// Как у Keynote, при вводе она остаётся на месте: ядро рисует слайд двумя слоями (до плашки
// включительно, без её текста, и всё, что выше), поле ввода стоит между ними.
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";
import type { EditingText } from "../../bindings/EditingText";

const BAR = "<rect data-bar='' x='196' y='306' width='12' height='80' fill='#f5b83d'/>";
const PLATE = "<rect data-plate='' x='-100' y='230' width='1600' height='232' fill='#f1e5c8'/>";
const TEXT = "<text data-text='' x='-10' y='360'>Мы разберёмся</text>";
const svg = (inner: string) => `<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1920 1080'>${inner}</svg>`;
const layerAsked: EditingText[] = [];
vi.mock("../../core/api", () => ({
  core: new Proxy(
    {},
    {
      get: (_, key) => {
        if (typeof key === "symbol" || key === "then") return undefined;
        if (key === "renderSlideSvg")
          return async (...args: unknown[]) => {
            const editing = args[7] as EditingText | undefined;
            if (editing) layerAsked.push(editing);
            // Верхний слой — только полоса; нижний и обычный слайд — без неё не нужны тесту.
            return editing?.layer === "above" ? svg(BAR) : svg(editing ? PLATE : PLATE + TEXT + BAR);
          };
        return async () => svg("");
      },
    },
  ),
}));

import { SlideCanvas } from "./SlideCanvas";
import type { Presentation } from "../../bindings/Presentation";
import type { Theme } from "../../bindings/Theme";
import type { LineBoxQuery } from "../../bindings/LineBoxQuery";
import rendered from "../logic/textGeometry/render-lines.json";
import { setLineBoxSource } from "../logic/lineBoxes";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";

setLineBoxSource(async (queries: LineBoxQuery[]) =>
  queries.map((q) => {
    const size = q.style.fontSize ?? 30;
    const line = { height: size * 1.21, baseline: size * 0.97 };
    return { columnTop: line, next: line, natural: line.height, multiple: 1 };
  }),
);

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  root = host = null;
});

const plate = {
  id: "plate",
  frame: { x: 160, y: 230, width: 1600, height: 232, rotation: 0 },
  opacity: 1,
  locked: false,
  content: {
    type: "shape",
    geometry: { type: "roundedRectangle", cornerRadius: 15 },
    fill: { type: "solid", color: "#f1e5c8" },
    text: {
      body: { paragraphs: [{ runs: [{ text: "Мы разберёмся в визуальных стилях игр", style: {} }], style: {}, level: 0 }] },
      role: "label",
      charStyle: { fontFamily: "Inter", fontSize: 48, color: "#1b4535", fontWeight: 400 },
      paragraphStyle: { align: "left", bullet: { type: "none" } },
      insets: { top: 30, right: 40, bottom: 30, left: 90 },
      verticalAlign: "middle",
      autofit: "none",
      columns: 1,
      columnGap: 18,
    },
  },
} as unknown as SlideObject;
const bar = {
  id: "bar",
  frame: { x: 196, y: 306, width: 12, height: 80, rotation: 0 },
  opacity: 1,
  locked: false,
  content: { type: "shape", geometry: { type: "roundedRectangle", cornerRadius: 15 }, fill: { type: "solid", color: "#f5b83d" } },
} as unknown as SlideObject;

test("ввод в плашке: полоса поверх неё на месте — верхний слой ядра над полем ввода", async () => {
  const presentation = {
    slideSize: { width: 1920, height: 1080 },
    theme: rendered.theme as unknown as Theme,
    slides: [{ id: "s1", layout: "", objects: [plate, bar], notes: "", builds: [], skipped: false, indent: 0, collapsed: false }],
  } as unknown as Presentation;
  useDocument.setState({ doc: "d1", presentation, currentSlide: "s1", svgs: { s1: svg(BAR) }, execute: vi.fn(async () => null) } as never);
  useEditor.setState({ selectedObjects: ["plate"], focus: "canvas", editing: { kind: "text", object: "plate", selectAll: false } } as never);
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 1037px; height: 583px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideCanvas />));

  const field = await vi.waitUntil(() => host!.querySelector<HTMLElement>("[contenteditable]"));
  const above = await vi.waitUntil(() => host!.querySelector<HTMLElement>(".stage__above-edit"));
  expect(layerAsked).toEqual(expect.arrayContaining([{ object: "plate", layer: "below" }, { object: "plate", layer: "above" }]));
  // Полоса — в верхнем слое, а он в холсте после поля ввода: рисуется поверх плашки с полем.
  const drawnBar = above.querySelector("[data-bar]")!;
  expect(drawnBar).toBeTruthy();
  expect(field.compareDocumentPosition(above) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(getComputedStyle(above).visibility).toBe("visible");
  // Полоса внутри рамки поля ввода — там же, где на слайде.
  const b = drawnBar.getBoundingClientRect();
  const f = field.closest<HTMLElement>(".text-editor-frame")!.getBoundingClientRect();
  expect(b.width).toBeGreaterThan(0);
  expect(b.left).toBeGreaterThan(f.left);
  expect(b.top).toBeGreaterThan(f.top);
  expect(b.bottom).toBeLessThan(f.bottom);
  // Поле видно (слои пришли), полоса не перекрыта: у поля нет своего слоя выше верхнего.
  expect(getComputedStyle(field.closest(".edit-field")!).opacity).toBe("1");
});

// Плашка заходит за левый край слайда: бледная копия за краем (OffSlideLayer) при вводе — из тех же
// слоёв ядра без текста плашки. Иначе текст за краем рисовался дважды: в копии и в поле ввода.
test("ввод в плашке за краем слайда: текст за краем один — в поле, копия за краем без него", async () => {
  const past = { ...plate, frame: { ...plate.frame, x: -100 } } as unknown as SlideObject;
  const presentation = {
    slideSize: { width: 1920, height: 1080 },
    theme: rendered.theme as unknown as Theme,
    slides: [{ id: "s1", layout: "", objects: [past, bar], notes: "", builds: [], skipped: false, indent: 0, collapsed: false }],
  } as unknown as Presentation;
  useDocument.setState({ doc: "d1", presentation, currentSlide: "s1", svgs: { s1: svg(PLATE + TEXT + BAR) }, execute: vi.fn(async () => null) } as never);
  useEditor.setState({ selectedObjects: ["plate"], focus: "canvas", editing: { kind: "text", object: "plate", selectAll: false } } as never);
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 1037px; height: 583px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideCanvas />));

  await vi.waitUntil(() => host!.querySelector(".stage__above-edit"));
  const offSlide = await vi.waitUntil(() => host!.querySelectorAll(".stage__offslide").length > 0 && Array.from(host!.querySelectorAll(".stage__offslide")));
  expect(offSlide.some((layer) => layer.querySelector("[data-plate]")), "плашка за краем видна").toBe(true);
  expect(offSlide.some((layer) => layer.querySelector("[data-bar]")), "полоса — из верхнего слоя").toBe(true);
  expect(offSlide.some((layer) => layer.querySelector("[data-text]")), "текста плашки в копии нет — он в поле").toBe(false);
});
