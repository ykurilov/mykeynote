// Знаки поверх выбранного объекта в размерах Keynote (замер Q40, экран 2×).
import { handlePoints, type Point } from "./geometry";
import type { Frame } from "../../bindings/Frame";

/** Ручка выделения: снаружи 6 точек вместе с каймой. */
export const HANDLE_PX = 6;
/** Значок «текст не влез»: квадрат 11 точек с каймой в 1 точку, плюс 7 точек. */
const OVERFLOW_MARK_PX = 11;
const OVERFLOW_PLUS_PX = 7;

/** Один пиксель экрана в точках: кайма ручки у Keynote — ровно пиксель. */
export const hairlinePx = () => (globalThis.devicePixelRatio >= 2 ? 0.5 : 1);

/** Прямоугольник ручки с центром в `p` (точки экрана): кайма лежит наполовину снаружи, вместе с ней снаружи ровно `size`. */
export function handleBox(p: Point, size = HANDLE_PX) {
  const inner = size - hairlinePx();
  return { x: p.x - inner / 2, y: p.y - inner / 2, width: inner, height: inner };
}

/** Значок под рамкой текста, который не влез в последнюю колонку: центр — середина нижнего края рамки (с поворотом). */
export function overflowMark(frame: Frame, scale: number) {
  const s = handlePoints(frame).s;
  const grid = (v: number) => (frame.rotation ? v : Math.round(v));
  const center = { x: grid(s.x * scale), y: grid(s.y * scale) };
  const inner = OVERFLOW_MARK_PX - 1;
  return {
    center,
    rotation: frame.rotation,
    box: { x: center.x - inner / 2, y: center.y - inner / 2, width: inner, height: inner },
    plus: OVERFLOW_PLUS_PX,
  };
}

/** Объекты, у которых ядро спрятало текст за последней колонкой (`data-text-clipped` в SVG слайда). */
export function clippedTextObjects(svg: string | undefined): Set<string> {
  const out = new Set<string>();
  for (const [tag] of (svg ?? "").matchAll(/<g\b[^>]*>/g)) {
    if (!tag.includes("data-text-clipped")) continue;
    const id = /data-object-id="([^"]*)"/.exec(tag)?.[1];
    if (id) out.add(id.replace(/&quot;/g, '"').replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&amp;/g, "&"));
  }
  return out;
}
