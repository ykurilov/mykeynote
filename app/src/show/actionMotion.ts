// Действия объекта (перемещение, вращение, масштаб, прозрачность, акценты):
// где и каким объект будет в любой момент. Чистые функции — без DOM.
import type { Acceleration } from "../bindings/Acceleration";
import type { BuildEffect } from "../bindings/BuildEffect";
import type { Emphasis } from "../bindings/Emphasis";
import type { PathPoint } from "../bindings/PathPoint";

/** Состояние объекта относительно исходного: сдвиг, поворот (°), масштаб, непрозрачность. */
export interface Pose {
  dx: number;
  dy: number;
  rotation: number;
  sx: number;
  sy: number;
  opacity: number;
}

export const IDENTITY_POSE: Pose = { dx: 0, dy: 0, rotation: 0, sx: 1, sy: 1, opacity: 1 };

/** Действие объекта и насколько оно сыграно (0 — не начато, 1 — закончено). */
export interface ActionProgress {
  effect: BuildEffect;
  progress: number;
}

export function ease(a: Acceleration, p: number): number {
  const t = Math.min(1, Math.max(0, p));
  switch (a) {
    case "none":
      return t;
    case "easeIn":
      return t * t * t;
    case "easeOut":
      return 1 - (1 - t) ** 3;
    case "easeInOut":
      return t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2;
  }
}

const SAMPLES_PER_SEGMENT = 24;

/** Точки пути от начала (0,0): ломаная или кривая Катмулла — Рома через все точки. */
export function pathSamples(points: PathPoint[], curved: boolean): PathPoint[] {
  const all = [{ x: 0, y: 0 }, ...points];
  if (!curved || all.length < 3) return all;
  const out: PathPoint[] = [all[0]];
  for (let i = 0; i < all.length - 1; i++) {
    const p0 = all[Math.max(0, i - 1)];
    const p1 = all[i];
    const p2 = all[i + 1];
    const p3 = all[Math.min(all.length - 1, i + 2)];
    for (let k = 1; k <= SAMPLES_PER_SEGMENT; k++) {
      const t = k / SAMPLES_PER_SEGMENT;
      const t2 = t * t;
      const t3 = t2 * t;
      const f = (a: number, b: number, c: number, d: number) =>
        0.5 * (2 * b + (-a + c) * t + (2 * a - 5 * b + 4 * c - d) * t2 + (-a + 3 * b - 3 * c + d) * t3);
      out.push({ x: f(p0.x, p1.x, p2.x, p3.x), y: f(p0.y, p1.y, p2.y, p3.y) });
    }
  }
  return out;
}

/** Точка пути на доле `p` его длины: скорость по пути постоянная. */
export function pathPoint(points: PathPoint[], curved: boolean, p: number): PathPoint {
  const pts = pathSamples(points, curved);
  if (pts.length < 2) return pts[0];
  const lengths = [0];
  for (let i = 1; i < pts.length; i++) lengths.push(lengths[i - 1] + Math.hypot(pts[i].x - pts[i - 1].x, pts[i].y - pts[i - 1].y));
  const total = lengths[lengths.length - 1];
  if (p >= 1 || total === 0) return p >= 1 ? pts[pts.length - 1] : pts[0];
  if (p <= 0) return pts[0];
  const want = p * total;
  let i = 1;
  while (lengths[i] < want) i++;
  const k = (want - lengths[i - 1]) / (lengths[i] - lengths[i - 1] || 1);
  return { x: pts[i - 1].x + (pts[i].x - pts[i - 1].x) * k, y: pts[i - 1].y + (pts[i].y - pts[i - 1].y) * k };
}

/** Направление пути (°, по часовой от оси x) в доле `p` его длины. */
export function pathHeading(points: PathPoint[], curved: boolean, p: number): number {
  const a = pathPoint(points, curved, Math.max(0, Math.min(p, 1) - 0.01));
  const b = pathPoint(points, curved, Math.min(1, Math.max(p, 0) + 0.01));
  return (Math.atan2(b.y - a.y, b.x - a.x) * 180) / Math.PI;
}

/** Временное отклонение акцента в доле `p` (в конце — ноль). */
function emphasisOffset(kind: Emphasis, p: number): Partial<Pose> {
  const wave = Math.sin(Math.PI * p);
  switch (kind) {
    case "pulse":
      return { sx: 1 + 0.15 * wave, sy: 1 + 0.15 * wave };
    case "pop": {
      const s = p < 0.3 ? 1 - 0.15 * Math.sin((Math.PI * p) / 0.6) : 1 + 0.2 * Math.sin((Math.PI * (p - 0.3)) / 0.7);
      return { sx: s, sy: s };
    }
    case "blink":
      return { opacity: 0.5 + 0.5 * Math.cos(6 * Math.PI * p) };
    case "bounce":
      return { dy: -60 * Math.abs(Math.sin(2 * Math.PI * p)) * (1 - p) };
    case "jiggle":
      return { rotation: 6 * Math.sin(8 * Math.PI * p) * (1 - p) };
    case "flip":
      return { sx: Math.cos(2 * Math.PI * p) };
  }
}

/**
 * Состояние объекта при данном ходе его действий (в порядке сборок).
 * Сдвиг и поворот складываются; масштаб и прозрачность идут к значению действия
 * от итога предыдущих; акцент действует только пока идёт.
 */
export function objectPose(actions: ActionProgress[], baseOpacity: number): Pose {
  const pose: Pose = { ...IDENTITY_POSE, opacity: baseOpacity };
  let scaleBefore = 1;
  let opacityBefore = baseOpacity;
  let scale = 1;
  let opacity = baseOpacity;
  const extra: Partial<Pose>[] = [];
  for (const { effect: e, progress } of actions) {
    if (progress <= 0) continue;
    switch (e.type) {
      case "move": {
        const k = ease(e.acceleration, progress);
        const at = pathPoint(e.points, e.curved, k);
        pose.dx += at.x;
        pose.dy += at.y;
        if (e.alignToPath) pose.rotation += pathHeading(e.points, e.curved, k) - pathHeading(e.points, e.curved, 0);
        break;
      }
      case "rotate":
        pose.rotation += e.degrees * ease(e.acceleration, progress);
        break;
      case "resize": {
        const to = e.percent / 100;
        scale += (to - scaleBefore) * ease(e.acceleration, progress);
        scaleBefore = to;
        break;
      }
      case "opacity":
        opacity += (e.opacity - opacityBefore) * ease(e.acceleration, progress);
        opacityBefore = e.opacity;
        break;
      case "emphasis":
        if (progress < 1) extra.push(emphasisOffset(e.kind, progress));
        break;
      default:
        break;
    }
  }
  pose.sx = scale;
  pose.sy = scale;
  pose.opacity = opacity;
  for (const x of extra) {
    pose.dx += x.dx ?? 0;
    pose.dy += x.dy ?? 0;
    pose.rotation += x.rotation ?? 0;
    pose.sx *= x.sx ?? 1;
    pose.sy *= x.sy ?? 1;
    pose.opacity *= x.opacity ?? 1;
  }
  return pose;
}

const n = (v: number) => String(Math.round(v * 1000) / 1000);

/** SVG-атрибут transform: сдвиг, затем поворот и масштаб вокруг центра объекта. */
export function poseTransform(pose: Pose, center: { x: number; y: number }): string {
  if (pose.dx === 0 && pose.dy === 0 && pose.rotation === 0 && pose.sx === 1 && pose.sy === 1) return "";
  return `translate(${n(pose.dx)} ${n(pose.dy)}) translate(${n(center.x)} ${n(center.y)}) rotate(${n(pose.rotation)}) scale(${n(pose.sx)} ${n(pose.sy)}) translate(${n(-center.x)} ${n(-center.y)})`;
}
