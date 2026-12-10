// Геометрия рамок объектов в точках слайда. Рамка: левый верхний угол,
// размер и поворот по часовой (градусы) вокруг центра — как в mk-model.
import type { Elbow } from "../../bindings/Elbow";
import type { Frame } from "../../bindings/Frame";

export interface Point {
  x: number;
  y: number;
}

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export type Handle = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";
export const HANDLES: Handle[] = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];

const rad = (deg: number) => (deg * Math.PI) / 180;

export function center(f: Rect): Point {
  return { x: f.x + f.width / 2, y: f.y + f.height / 2 };
}

/** Повернуть точку вокруг центра на угол (по часовой, градусы). */
export function rotatePoint(p: Point, c: Point, deg: number): Point {
  if (!deg) return p;
  const a = rad(deg);
  const cos = Math.cos(a);
  const sin = Math.sin(a);
  const dx = p.x - c.x;
  const dy = p.y - c.y;
  return { x: c.x + dx * cos - dy * sin, y: c.y + dx * sin + dy * cos };
}

/** Положение точки в системе рамки без поворота. */
export function toLocal(p: Point, f: Frame): Point {
  return rotatePoint(p, center(f), -(f.rotation ?? 0));
}

export function frameCorners(f: Frame): Point[] {
  const c = center(f);
  return [
    { x: f.x, y: f.y },
    { x: f.x + f.width, y: f.y },
    { x: f.x + f.width, y: f.y + f.height },
    { x: f.x, y: f.y + f.height },
  ].map((p) => rotatePoint(p, c, f.rotation));
}

/** Габариты рамки с учётом поворота. */
export function frameBounds(f: Frame): Rect {
  if (!f.rotation) return { x: f.x, y: f.y, width: f.width, height: f.height };
  return pointsBounds(frameCorners(f));
}

export function pointsBounds(points: Point[]): Rect {
  const xs = points.map((p) => p.x);
  const ys = points.map((p) => p.y);
  const x = Math.min(...xs);
  const y = Math.min(...ys);
  return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y };
}

export function unionRects(rects: Rect[]): Rect | null {
  if (rects.length === 0) return null;
  return pointsBounds(
    rects.flatMap((r) => [
      { x: r.x, y: r.y },
      { x: r.x + r.width, y: r.y + r.height },
    ]),
  );
}

export function pointInFrame(p: Point, f: Frame, tolerance = 0): boolean {
  const l = toLocal(p, f);
  return (
    l.x >= f.x - tolerance &&
    l.x <= f.x + f.width + tolerance &&
    l.y >= f.y - tolerance &&
    l.y <= f.y + f.height + tolerance
  );
}

export function rectsIntersect(a: Rect, b: Rect): boolean {
  return (
    a.x <= b.x + b.width &&
    b.x <= a.x + a.width &&
    a.y <= b.y + b.height &&
    b.y <= a.y + a.height
  );
}

/** Прямоугольник по двум углам (рамка выбора мышью). */
export function rectFromPoints(a: Point, b: Point): Rect {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(a.x - b.x),
    height: Math.abs(a.y - b.y),
  };
}

const HANDLE_UNIT: Record<Handle, [number, number]> = {
  nw: [0, 0],
  n: [0.5, 0],
  ne: [1, 0],
  e: [1, 0.5],
  se: [1, 1],
  s: [0.5, 1],
  sw: [0, 1],
  w: [0, 0.5],
};

/** Какие ручки рамки видны при таком размере блока на экране (в точках), как у Keynote 14.5:
 *  ниже 14 по высоте прячутся боковые средние, уже 14 по ширине — верхняя и нижняя средние. */
export function resizeHandlesOnScreen(widthPx: number, heightPx: number): Handle[] {
  return HANDLES.filter((h) => !((h === "e" || h === "w") && heightPx < 14) && !((h === "n" || h === "s") && widthPx < 14));
}

/** Где стоят ручки (с учётом поворота). */
export function handlePoints(f: Frame): Record<Handle, Point> {
  const c = center(f);
  const out = {} as Record<Handle, Point>;
  for (const h of HANDLES) {
    const [u, v] = HANDLE_UNIT[h];
    out[h] = rotatePoint(
      { x: f.x + f.width * u, y: f.y + f.height * v },
      c,
      f.rotation,
    );
  }
  return out;
}

export interface ResizeOptions {
  /** Сохранять пропорции: угол — по большей стороне, боковая ручка — другая сторона от её середины. */
  keepAspect?: boolean;
  /** Option: менять размер от центра. */
  fromCenter?: boolean;
  minSize?: number;
}

/**
 * Новая рамка, когда ручку `handle` тянут в точку `pointer`.
 * Противоположная сторона (или центр с Option) остаётся на месте даже
 * у повёрнутой рамки.
 */
export function resizeFrame(
  start: Frame,
  handle: Handle,
  pointer: Point,
  opts: ResizeOptions,
): Frame {
  const min = opts.minSize ?? 1;
  const c = center(start);
  const p = rotatePoint(pointer, c, -start.rotation);
  const [u, v] = HANDLE_UNIT[handle];
  let x0 = start.x;
  let x1 = start.x + start.width;
  let y0 = start.y;
  let y1 = start.y + start.height;

  if (opts.fromCenter) {
    if (u !== 0.5) {
      const half = Math.max(min / 2, u === 1 ? p.x - c.x : c.x - p.x);
      x0 = c.x - half;
      x1 = c.x + half;
    }
    if (v !== 0.5) {
      const half = Math.max(min / 2, v === 1 ? p.y - c.y : c.y - p.y);
      y0 = c.y - half;
      y1 = c.y + half;
    }
  } else {
    if (u === 1) x1 = Math.max(x0 + min, p.x);
    if (u === 0) x0 = Math.min(x1 - min, p.x);
    if (v === 1) y1 = Math.max(y0 + min, p.y);
    if (v === 0) y0 = Math.min(y1 - min, p.y);
  }

  if (
    opts.keepAspect &&
    u !== 0.5 &&
    v !== 0.5 &&
    start.width > 0 &&
    start.height > 0
  ) {
    const ratio = start.width / start.height;
    let w = x1 - x0;
    let h = y1 - y0;
    if (w / ratio >= h) h = w / ratio;
    else w = h * ratio;
    if (opts.fromCenter) {
      x0 = c.x - w / 2;
      x1 = c.x + w / 2;
      y0 = c.y - h / 2;
      y1 = c.y + h / 2;
    } else {
      if (u === 1) x1 = x0 + w;
      else x0 = x1 - w;
      if (v === 1) y1 = y0 + h;
      else y0 = y1 - h;
    }
  }

  // Боковая ручка с пропорциями (Keynote, замер k87): другая сторона — по отношению сторон, поровну от её середины.
  if (opts.keepAspect && (u === 0.5) !== (v === 0.5) && start.width > 0 && start.height > 0) {
    const ratio = start.width / start.height;
    if (u === 0.5) {
      const half = ((y1 - y0) * ratio) / 2;
      x0 = c.x - half;
      x1 = c.x + half;
    } else {
      const half = (x1 - x0) / ratio / 2;
      y0 = c.y - half;
      y1 = c.y + half;
    }
  }

  const width = x1 - x0;
  const height = y1 - y0;
  // Центр новой рамки в системе без поворота → на слайд.
  const nc = rotatePoint(
    { x: (x0 + x1) / 2, y: (y0 + y1) / 2 },
    c,
    start.rotation,
  );
  // Без округления: его делает холст, иначе «уплывает» неподвижный угол.
  return {
    x: nc.x - width / 2,
    y: nc.y - height / 2,
    width,
    height,
    rotation: start.rotation,
  };
}

const round = (n: number) => Math.round(n * 1000) / 1000;

/**
 * Поворот за ручку с ⌘, как в Keynote: объект поворачивается на угол, на
 * который мышь ушла вокруг центра от точки, где ручку взяли. Shift — шаг 15°.
 */
export function rotationByHandle(start: Frame, grab: Point, pointer: Point, snap: boolean): number {
  const c = center(start);
  const angle = (p: Point) => (Math.atan2(p.x - c.x, -(p.y - c.y)) * 180) / Math.PI;
  let deg = start.rotation + angle(pointer) - angle(grab);
  if (snap) deg = Math.round(deg / 15) * 15;
  return normalizeAngle(deg);
}

export function normalizeAngle(deg: number): number {
  const a = ((deg % 360) + 360) % 360;
  return Math.abs(a - 360) < 1e-9 ? 0 : round(a);
}

export function moveFrame(f: Frame, dx: number, dy: number): Frame {
  return { ...f, x: round(f.x + dx), y: round(f.y + dy) };
}

/** Концы линии: середины левой и правой сторон рамки (с поворотом). */
export function lineEndpoints(f: Frame): { start: Point; end: Point } {
  const h = handlePoints(f);
  return { start: h.w, end: h.e };
}

/** Рамка линии по двум концам; высота рамки (зона попадания) сохраняется. */
export function lineFrameFromEndpoints(
  start: Point,
  end: Point,
  height: number,
): Frame {
  const width = Math.hypot(end.x - start.x, end.y - start.y);
  const deg = (Math.atan2(end.y - start.y, end.x - start.x) * 180) / Math.PI;
  const rotation = ((deg % 360) + 360) % 360;
  const cx = (start.x + end.x) / 2;
  const cy = (start.y + end.y) / 2;
  return { x: cx - width / 2, y: cy - height / 2, width, height, rotation };
}

/** «Вверх» линии: перпендикуляр к хорде, повёрнутый вместе с рамкой. */
function lineUp(f: Frame): Point {
  const r = (f.rotation * Math.PI) / 180;
  return { x: Math.sin(r), y: -Math.cos(r) };
}

/** Середина кривой (ручка изгиба, как у «Кривой» Keynote): над серединой хорды на `bend`. */
export function curveMidpoint(f: Frame, bend: number): Point {
  const up = lineUp(f);
  const c = { x: f.x + f.width / 2, y: f.y + f.height / 2 };
  return { x: c.x + up.x * bend, y: c.y + up.y * bend };
}

/** Изгиб, при котором середина кривой окажется против точки `p`. */
export function bendFromPoint(f: Frame, p: Point): number {
  const up = lineUp(f);
  const c = { x: f.x + f.width / 2, y: f.y + f.height / 2 };
  return (p.x - c.x) * up.x + (p.y - c.y) * up.y;
}

/** Кривая как SVG-путь в пикселях окна: концы хорды, опора — вдвое дальше середины (как в crates/render). */
export function curveSvgPath(f: Frame, bend: number, scale: number): string {
  const { start, end } = lineEndpoints(f);
  const control = curveMidpoint(f, 2 * bend);
  const n = (v: number) => String(Math.round(v * scale * 100) / 100);
  return `M${n(start.x)} ${n(start.y)}Q${n(control.x)} ${n(control.y)} ${n(end.x)} ${n(end.y)}`;
}

/** Точка `p` не дальше `tolerance` от кривой (по 32 отрезкам). */
export function curveHit(f: Frame, bend: number, p: Point, tolerance: number): boolean {
  const { start: a, end: b } = lineEndpoints(f);
  const c = curveMidpoint(f, 2 * bend);
  const at = (t: number): Point => ({
    x: (1 - t) * (1 - t) * a.x + 2 * t * (1 - t) * c.x + t * t * b.x,
    y: (1 - t) * (1 - t) * a.y + 2 * t * (1 - t) * c.y + t * t * b.y,
  });
  const STEPS = 32;
  let prev = a;
  for (let i = 1; i <= STEPS; i++) {
    const next = at(i / STEPS);
    const dx = next.x - prev.x;
    const dy = next.y - prev.y;
    const t = Math.max(0, Math.min(1, ((p.x - prev.x) * dx + (p.y - prev.y) * dy) / Math.max(dx * dx + dy * dy, 1e-9)));
    if (Math.hypot(p.x - (prev.x + t * dx), p.y - (prev.y + t * dy)) <= tolerance) return true;
    prev = next;
  }
  return false;
}

/** Вершины угловой линии в точках слайда (как Elbow::points в mk-model; рамка без поворота). */
export function elbowPoints(f: Frame, e: Elbow): Point[] {
  if (e.route && e.route.length >= 2) return e.route.map(([u, v]) => ({ x: f.x + u * f.width, y: f.y + v * f.height }));
  const [sx, ex] = e.startRight ? [f.x + f.width, f.x] : [f.x, f.x + f.width];
  const [sy, ey] = e.startBottom ? [f.y + f.height, f.y] : [f.y, f.y + f.height];
  if (e.vertical) {
    const my = sy + (ey - sy) * e.middle;
    return [{ x: sx, y: sy }, { x: sx, y: my }, { x: ex, y: my }, { x: ex, y: ey }];
  }
  const mx = sx + (ex - sx) * e.middle;
  return [{ x: sx, y: sy }, { x: mx, y: sy }, { x: mx, y: ey }, { x: ex, y: ey }];
}

/** Концы угловой линии: противоположные углы рамки. */
export function elbowEndpoints(f: Frame, e: Elbow): { start: Point; end: Point } {
  const p = elbowPoints(f, e);
  return { start: p[0], end: p[p.length - 1] };
}

/** Угловая линия по двум концам: рамка — их габарит, угол начала по их положению; направление и место поворота прежние.
 *  Обход через точку прохода снимается — линия снова из трёх отрезков. */
export function elbowFromEndpoints(start: Point, end: Point, e: Elbow): { frame: Frame; elbow: Elbow } {
  const { via: _via, route: _route, ...plain } = e;
  return {
    frame: { x: Math.min(start.x, end.x), y: Math.min(start.y, end.y), width: Math.abs(end.x - start.x), height: Math.abs(end.y - start.y), rotation: 0 },
    elbow: { ...plain, startRight: start.x > end.x, startBottom: start.y > end.y },
  };
}

/** Угловая линия как SVG-путь в пикселях окна. */
export function elbowSvgPath(f: Frame, e: Elbow, scale: number): string {
  const n = (v: number) => String(Math.round(v * scale * 100) / 100);
  return elbowPoints(f, e).map((p, i) => `${i ? "L" : "M"}${n(p.x)} ${n(p.y)}`).join("");
}

/** Точка `p` не дальше `tolerance` от отрезков угловой линии. */
export function elbowHit(f: Frame, e: Elbow, p: Point, tolerance: number): boolean {
  const pts = elbowPoints(f, e);
  return pts.slice(1).some((b, i) => {
    const a = pts[i];
    const x = Math.min(Math.max(p.x, Math.min(a.x, b.x)), Math.max(a.x, b.x));
    const y = Math.min(Math.max(p.y, Math.min(a.y, b.y)), Math.max(a.y, b.y));
    return Math.hypot(p.x - x, p.y - y) <= tolerance;
  });
}
