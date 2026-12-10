// Перо на холсте, как в Keynote: рисование точками и правка точек фигуры.
// Режимы и правки — в penActions.ts, геометрия контура — в logic/penPath.ts.
import { useEffect, useRef, useState } from "react";

import { useEditor } from "../editorState";
import { center, rotatePoint, toLocal, type Point } from "../logic/geometry";
import { insertNodeAt, moveNode, showsAsRound, nearestSegment, setNodeKind, type PenNode, type PenPath } from "../logic/penPath";
import {
  cancelPen,
  deleteSelectedNode,
  finishPenDrawing,
  finishPointEdit,
  selectNode,
  setDrawingPath,
  setEditPaths,
  usePenMode,
  type NodeRef,
  type PenMode,
} from "../penActions";

/** Тёмная подсказка внизу холста, как у Keynote; два абзаца на режим. */
export const PEN_HINTS: Record<"draw" | "edit", [string, string]> = {
  draw: [
    "Нажмите, чтобы нарисовать прямые линии. Перетяните, чтобы нарисовать кривые линии.",
    "Чтобы завершить фигуру, нажмите ее первую вершину. Чтобы оставить фигуру открытой, нажмите Return.",
  ],
  edit: [
    "Дважды нажимайте вершины для переключения между прямыми и кривыми линиями.",
    "Перетяните линию за середину, чтобы разделить ее и создать новую вершину.",
  ],
};

/** Вершина как у Keynote (замер в одном масштабе): около 7 px вместе с обводкой в 1 px. */
const NODE_PX = 6;
const HIT_PX = 8;
/** Протяжка короче — это щелчок (острая точка), а не ручки. */
const DRAG_PX = 3;

/** SVG-путь контура в точках экрана. */
function svgPath(p: PenPath, map: (q: Point) => Point): string {
  const n = p.nodes.length;
  if (!n) return "";
  const xy = (q: Point) => `${map(q).x} ${map(q).y}`;
  let d = `M${xy(p.nodes[0])}`;
  const count = p.closed ? n : n - 1;
  for (let i = 0; i < count; i++) {
    const a = p.nodes[i], b = p.nodes[(i + 1) % n];
    d += a.out || b.in ? `C${xy(a.out ?? a)} ${xy(b.in ?? b)} ${xy(b)}` : `L${xy(b)}`;
  }
  return p.closed ? d + "Z" : d;
}

type Drag =
  | { kind: "draw-node"; index: number; start: Point; moved: boolean }
  | { kind: "node"; at: NodeRef; paths: PenPath[]; last: PenPath[] };

export function PenLayer({ mode, scale, width, height, toSlide }: { mode: Exclude<PenMode, null>; scale: number; width: number; height: number; toSlide: (e: { clientX: number; clientY: number }) => Point }) {
  const drag = useRef<Drag | null>(null);
  const [hover, setHover] = useState<Point | null>(null);
  // Крестик прячет подсказку до смены режима.
  const [hintHidden, setHintHidden] = useState<string | null>(null);

  // Точки правки — в осях рамки фигуры; на экран — с её поворотом.
  const origin = mode.kind === "edit" ? mode.origin : null;
  const toScreen = (q: Point): Point => {
    const r = origin ? rotatePoint(q, center(origin), origin.rotation) : q;
    return { x: r.x * scale, y: r.y * scale };
  };
  const pointer = (e: { clientX: number; clientY: number }): Point => (origin ? toLocal(toSlide(e), origin) : toSlide(e));
  const tol = HIT_PX / scale;

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const m = usePenMode.getState().mode;
      if (!m) return;
      if ((e.target as HTMLElement | null)?.closest?.("input, textarea, [contenteditable='true']")) return;
      if (e.key === "Escape" || e.key === "Enter") {
        if (m.kind === "draw") {
          if (m.path.nodes.length >= 2) void finishPenDrawing(false);
          else cancelPen();
        } else finishPointEdit();
      } else if ((e.key === "Backspace" || e.key === "Delete") && m.kind === "edit" && m.selected) deleteSelectedNode();
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  const capture = (e: React.PointerEvent) => {
    e.stopPropagation();
    e.preventDefault();
    try {
      (e.currentTarget as Element).setPointerCapture(e.pointerId);
    } catch {
      // Указатель уже отпущен — протяжка всё равно дойдёт до слоя.
    }
  };

  // ---------- Рисование

  const onDrawDown = (e: React.PointerEvent) => {
    if (mode.kind !== "draw") return;
    capture(e);
    const p = pointer(e);
    const nodes = mode.path.nodes;
    if (nodes.length >= 2 && Math.hypot(p.x - nodes[0].x, p.y - nodes[0].y) <= tol) {
      void finishPenDrawing(true);
      return;
    }
    setDrawingPath({ ...mode.path, nodes: [...nodes, { x: p.x, y: p.y }] });
    drag.current = { kind: "draw-node", index: nodes.length, start: p, moved: false };
  };

  const onDrawMove = (e: React.PointerEvent) => {
    const p = pointer(e);
    setHover(p);
    const d = drag.current;
    const m = usePenMode.getState().mode;
    if (d?.kind !== "draw-node" || m?.kind !== "draw") return;
    if (!d.moved && Math.hypot(p.x - d.start.x, p.y - d.start.y) * scale < DRAG_PX) return;
    d.moved = true;
    // Протяжка — гладкая точка: ручка «из» под указателем, «в» — зеркально.
    const node: PenNode = { x: d.start.x, y: d.start.y, out: p, in: { x: 2 * d.start.x - p.x, y: 2 * d.start.y - p.y } };
    setDrawingPath({ ...m.path, nodes: m.path.nodes.map((n, i) => (i === d.index ? node : n)) });
  };

  // ---------- Правка точек

  const paths = mode.kind === "edit" ? mode.paths : [mode.path];
  const selected = mode.kind === "edit" ? mode.selected : null;

  const startNodeDrag = (e: React.PointerEvent, at: NodeRef) => {
    if (mode.kind !== "edit") return;
    capture(e);
    if (e.detail >= 2) {
      // Двойной щелчок: острая ↔ округлая, как в Keynote.
      // Хвост от округлой соседки — одна ручка, но точка острая: её щелчок делает округлой.
      const next = mode.paths.map((p, i) => (i === at.path ? setNodeKind(p, at.node, showsAsRound(p, at.node) ? "sharp" : "round") : p));
      void setEditPaths(next, at, true);
      return;
    }
    selectNode(at);
    drag.current = { kind: "node", at, paths: mode.paths, last: mode.paths };
  };

  const onEditDown = (e: React.PointerEvent) => {
    if (mode.kind !== "edit") return;
    const p = pointer(e);
    // Щелчок по контуру — новая точка; её сразу можно тянуть.
    for (let i = 0; i < mode.paths.length; i++) {
      const hit = nearestSegment(mode.paths[i], p, tol);
      if (!hit) continue;
      capture(e);
      const at = { path: i, node: hit.index + 1 };
      const next = mode.paths.map((q, k) => (k === i ? insertNodeAt(q, hit.index, hit.t) : q));
      void setEditPaths(next, at, false);
      drag.current = { kind: "node", at, paths: next, last: next };
      return;
    }
    // Мимо фигуры — правка кончается, выбор снимается, как в Keynote.
    finishPointEdit();
    useEditor.setState({ selectedObjects: [] });
  };

  const onEditMove = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d || d.kind === "draw-node") return;
    const p = pointer(e);
    const edited = d.paths.map((q, i) => (i !== d.at.path ? q : moveNode(q, d.at.node, p)));
    d.last = edited;
    void setEditPaths(edited, d.at, false);
  };

  const onUp = () => {
    const d = drag.current;
    drag.current = null;
    if (d && d.kind !== "draw-node") void setEditPaths(d.last, d.at, true);
  };

  const node = (n: PenNode, at: NodeRef, first: boolean, curved: boolean) => {
    const q = toScreen(n);
    // Как у Keynote: при рисовании закрашена последняя поставленная вершина, в правке — выбранная.
    const on = mode.kind === "draw" ? at.node === mode.path.nodes.length - 1 : selected?.path === at.path && selected.node === at.node;
    const cls = `pen__node${on ? " pen__node--selected" : ""}${first && mode.kind === "draw" ? " pen__node--first" : ""}${curved ? " pen__node--smooth" : ""}`;
    return (
      <g key={`n${at.path}:${at.node}`}>
        {/* Как у Keynote: острая вершина — квадрат, округлая — кружок (rx атрибутом: CSS-rx WebKit не берёт). */}
        <rect className={cls} x={q.x - NODE_PX / 2} y={q.y - NODE_PX / 2} width={NODE_PX} height={NODE_PX} rx={curved ? NODE_PX / 2 : 0} />
        <rect className="pen__hit" x={q.x - HIT_PX} y={q.y - HIT_PX} width={HIT_PX * 2} height={HIT_PX * 2} onPointerDown={mode.kind === "edit" ? (e) => startNodeDrag(e, at) : undefined} />
      </g>
    );
  };

  const handles = (n: PenNode, at: NodeRef) =>
    (["in", "out"] as const).map((which) => {
      const h = n[which];
      if (!h) return null;
      const a = toScreen(n), b = toScreen(h);
      return (
        <g key={`h${at.path}:${at.node}:${which}`}>
          <line className="pen__arm" x1={a.x} y1={a.y} x2={b.x} y2={b.y} />
          <circle className="pen__handle" cx={b.x} cy={b.y} r={4} />
        </g>
      );
    });

  const draw = mode.kind === "draw" ? mode.path : null;
  const last = draw?.nodes[draw.nodes.length - 1];
  const rubber = draw && last && hover && !drag.current ? `M${toScreen(last).x} ${toScreen(last).y}L${toScreen(hover).x} ${toScreen(hover).y}` : null;

  return (
    <div className="pen" data-mode={mode.kind}>
      <svg
        className="pen__svg"
        width={width}
        height={height}
        onPointerDown={mode.kind === "draw" ? onDrawDown : onEditDown}
        onPointerMove={mode.kind === "draw" ? onDrawMove : onEditMove}
        onPointerUp={onUp}
        onPointerCancel={onUp}
        onPointerLeave={() => setHover(null)}
      >
        {/* Как у Keynote: в правке точек контур не обводится — видна сама фигура. */}
        {draw ? <path className="pen__path" d={svgPath(draw, toScreen)} /> : null}
        {rubber ? <path className="pen__rubber" d={rubber} /> : null}
        {paths.map((p, i) =>
          p.nodes.map((n, k) => {
            const at = { path: i, node: k };
            // Ручки — только у пера; в правке точек Keynote их не показывает: округлая вершина считается по соседям.
            const showHandles = mode.kind === "draw" && k === p.nodes.length - 1;
            return (
              <g key={`g${i}:${k}`}>
                {showHandles ? handles(n, at) : null}
                {node(n, at, k === 0, showsAsRound(p, k))}
              </g>
            );
          }),
        )}
      </svg>
      {hintHidden !== mode.kind ? (
        <div className="pen-hint" role="note" onPointerDown={(e) => e.stopPropagation()}>
          <button type="button" className="pen-hint__close" aria-label="Скрыть подсказку" onClick={() => setHintHidden(mode.kind)}>
            <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden>
              <circle cx="8" cy="8" r="7" />
              <path d="M5.5 5.5l5 5M10.5 5.5l-5 5" />
            </svg>
          </button>
          <div className="pen-hint__text">
            {PEN_HINTS[mode.kind].map((line) => (
              <p key={line}>{line}</p>
            ))}
          </div>
        </div>
      ) : null}
    </div>
  );
}
