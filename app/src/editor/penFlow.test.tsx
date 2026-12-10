// @vitest-environment happy-dom
// Перо как у Keynote: после Return фигура остаётся в правке точек с выбранной
// последней вершиной; пока рисуют и правят — тёмная подсказка; вид будущей
// линии задают во время рисования, и фигура его получает.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { SlideObject } from "../bindings/SlideObject";

let inserted: SlideObject[] = [];
let onSlide: SlideObject[] = [];
const updates: ((o: SlideObject) => SlideObject)[] = [];
vi.mock("./actions", async () => {
  const { useEditor } = await import("./editorState");
  return {
    insertObjects: vi.fn(async (objects: SlideObject[]) => {
      inserted = objects;
      useEditor.setState({ selectedObjects: objects.map((o) => o.id) });
    }),
    seal: vi.fn(async () => {}),
    // Как в приложении: документ узнаёт о новой фигуре позже, чем она выделена.
    selectedObjects: () => [],
    currentSlide: () => ({ id: "s", objects: onSlide }),
    updateObjects: vi.fn(async (f: (o: SlideObject) => SlideObject) => void updates.push(f)),
  };
});

import { useDocument } from "../core/store";
import { testTheme } from "./logic/testTheme";
import { editPenDraft, finishPenDrawing, penAfterHistory, setDrawingPath, setEditPaths, startPenDrawing, usePenMode } from "./penActions";
import { PenLayer } from "./ui/PenLayer";
import { setNodeKind } from "./logic/penPath";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  usePenMode.setState({ mode: null });
  inserted = [];
  onSlide = [];
  updates.length = 0;
});

function draw() {
  useDocument.setState({ presentation: { theme: testTheme } } as never);
  startPenDrawing();
  setDrawingPath({ nodes: [{ x: 100, y: 100 }, { x: 300, y: 50 }, { x: 400, y: 200 }], closed: false });
}

function mountLayer() {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  const mode = usePenMode.getState().mode!;
  act(() => root!.render(createElement(PenLayer, { mode, scale: 1, width: 1920, height: 1080, toSlide: (e) => ({ x: e.clientX, y: e.clientY }) })));
}

describe("перо", () => {
  it("после Return фигура остаётся в правке точек, выбрана последняя вершина", async () => {
    draw();
    await finishPenDrawing(false);
    expect(inserted).toHaveLength(1);
    const m = usePenMode.getState().mode;
    expect(m?.kind).toBe("edit");
    expect(m?.kind === "edit" && m.object).toBe(inserted[0].id);
    expect(m?.kind === "edit" && m.selected).toEqual({ path: 0, node: 2 });
  });

  it("вид, выбранный во время рисования, получает готовая линия", async () => {
    draw();
    editPenDraft((o) => (o.content.type === "shape" ? { ...o, content: { ...o.content, stroke: { color: "#ff0000", width: 4, dash: "dash" } } } : o));
    await finishPenDrawing(false);
    expect(inserted[0].content).toMatchObject({ type: "shape", geometry: { type: "path" }, fill: { type: "none" }, stroke: { color: "#ff0000", width: 4, dash: "dash" } });
  });

  it("подсказка: при рисовании — как ставить точки и закончить, в правке — как менять вершины; крестик её прячет", async () => {
    draw();
    mountLayer();
    const hint = () => document.querySelector('[role="note"]');
    expect(hint()?.textContent).toContain("Return");
    act(() => (document.querySelector('[aria-label="Скрыть подсказку"]') as HTMLElement).click());
    expect(hint()).toBeNull();
    act(() => root?.unmount());
    await finishPenDrawing(false);
    mountLayer();
    expect(hint()?.textContent).toContain("Дважды");
  });

  it("вершины при рисовании — красные квадраты, последняя закрашена", () => {
    draw();
    mountLayer();
    const nodes = [...document.querySelectorAll(".pen__node")];
    expect(nodes).toHaveLength(3);
    expect(nodes[2].classList.contains("pen__node--selected")).toBe(true);
    expect(nodes[0].classList.contains("pen__node--selected")).toBe(false);
  });

  it("правка точек как у Keynote: без обводки контура и без ручек, вершины — квадраты около 7 px, округлые — кружки", () => {
    const frame = { x: 0, y: 0, width: 300, height: 200, rotation: 0 };
    const smooth = { x: 300, y: 200, in: { x: 350, y: 150 }, out: { x: 250, y: 250 } };
    // Округлая вершина по правилу Keynote: ручки разной длины и не на одной прямой.
    const rounded = { x: 0, y: 200, in: { x: 0, y: 150 }, out: { x: 40, y: 230 } };
    usePenMode.setState({ mode: { kind: "edit", object: "o", origin: frame, paths: [{ closed: true, nodes: [{ x: 0, y: 0 }, { x: 300, y: 0 }, smooth, rounded] }], selected: { path: 0, node: 2 } } });
    mountLayer();
    expect(document.querySelector(".pen__path")).toBeNull();
    expect(document.querySelector(".pen__handle")).toBeNull();
    const node = document.querySelector(".pen__node")!;
    expect(node.getAttribute("width")).toBe("6");
    // Округлая вершина — кружок, острая — квадрат.
    const nodes = [...document.querySelectorAll(".pen__node")];
    expect(nodes[2].getAttribute("rx")).toBe("3");
    expect(nodes[3].getAttribute("rx")).toBe("3");
    expect(nodes[3].classList.contains("pen__node--smooth")).toBe(true);
    expect(nodes[0].getAttribute("rx")).toBe("0");
  });

  it("двойной щелчок по острой вершине с хвостом делает её округлой", async () => {
    const frame = { x: 0, y: 0, width: 400, height: 120, rotation: 0 };
    const rect = { closed: true, nodes: [{ x: 0, y: 0 }, { x: 400, y: 0 }, { x: 400, y: 120 }, { x: 0, y: 120 }] };
    // Округлый нижний правый угол даёт левому нижнему хвост — одну ручку; на экране он квадрат.
    const withTail = setNodeKind(rect, 2, "round");
    expect(withTail.nodes[3].in).toBeDefined();
    usePenMode.setState({ mode: { kind: "edit", object: "o", origin: frame, paths: [withTail], selected: { path: 0, node: 2 } } });
    mountLayer();
    expect(document.querySelectorAll(".pen__node")[3].getAttribute("rx")).toBe("0");
    const hit = document.querySelectorAll(".pen__hit")[3];
    await act(async () => {
      hit.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, detail: 2, clientX: 0, clientY: 120 }));
    });
    const node = (usePenMode.getState().mode as { paths: { nodes: { in?: unknown; out?: unknown }[] }[] }).paths[0].nodes[3];
    expect(node.in && node.out).toBeTruthy();
  });

  it("эллипс в правке точек — четыре точки по диагоналям", async () => {
    draw();
    await finishPenDrawing(true);
    const shape = inserted[0];
    const ellipse = { ...shape, frame: { x: 100, y: 100, width: 200, height: 100, rotation: 0 }, content: { ...shape.content, geometry: { type: "ellipse" } } } as SlideObject;
    onSlide = [ellipse];
    penAfterHistory();
    const m = usePenMode.getState().mode;
    const nodes = m?.kind === "edit" ? m.paths[0].nodes : [];
    expect(nodes).toHaveLength(4);
    expect(nodes[0].x).toBeCloseTo(200 + 100 * Math.SQRT1_2);
    expect(nodes[0].y).toBeCloseTo(150 + 50 * Math.SQRT1_2);
  });

  it("отмена во время правки точек: перо берёт точки из документа, а не держит старые", async () => {
    draw();
    await finishPenDrawing(false);
    const before = inserted[0];
    const m = usePenMode.getState().mode!;
    if (m.kind !== "edit") throw new Error("нет правки точек");
    await setEditPaths(m.paths.map((p) => ({ ...p, nodes: p.nodes.map((n) => ({ ...n, x: n.x + 50 })) })), m.selected, true);
    // ⌘Z вернул фигуру к прежнему виду.
    onSlide = [before];
    penAfterHistory();
    const after = usePenMode.getState().mode;
    expect(after?.kind === "edit" && after.origin).toEqual(before.frame);
    expect(after?.kind === "edit" && after.paths[0].nodes[0].x).toBeCloseTo(m.paths[0].nodes[0].x);
    // Отмена убрала саму фигуру — правка точек кончается.
    onSlide = [];
    penAfterHistory();
    expect(usePenMode.getState().mode).toBeNull();
  });

  it("правка точек открытого пути не теряет его концы", async () => {
    draw();
    editPenDraft((o) => (o.content.type === "shape" ? { ...o, content: { ...o.content, geometry: { type: "line", arrowStart: false, arrowEnd: false } } } : o));
    await finishPenDrawing(false);
    const m = usePenMode.getState().mode!;
    if (m.kind !== "edit") throw new Error("нет правки точек");
    await setEditPaths(m.paths, m.selected, true);
    const withEnds = { ...inserted[0], content: { ...inserted[0].content, geometry: { type: "path", d: "M0 0L1 1", endHead: "arrow" } } } as SlideObject;
    const next = updates.at(-1)!(withEnds);
    expect(next.content.type === "shape" && next.content.geometry).toMatchObject({ type: "path", endHead: "arrow" });
  });
});
