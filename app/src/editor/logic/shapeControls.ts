// Зелёные ручки формы у выбранной фигуры, как в Keynote: у звезды — глубина
// лучей и их число, у многоугольника — число сторон, у скруглённого
// прямоугольника — радиус угла, у кривой — её середина. Точки — в координатах слайда, с учётом
// поворота и отражения рамки. Положение ручек звезды снято замером Keynote.
import type { Frame } from "../../bindings/Frame";
import type { ShapeGeometry } from "../../bindings/ShapeGeometry";
import type { SlideObject } from "../../bindings/SlideObject";
import { bendFromPoint, center, curveMidpoint, elbowPoints, rotatePoint, type Point } from "./geometry";

export type ShapeControlId = "innerRadius" | "points" | "sides" | "cornerRadius" | "bend" | "middle";
export type ShapeControl = { id: ShapeControlId; at: Point };

const MIN_POINTS = 3;
const MAX_POINTS = 20;
/** Ручка числа лучей у Keynote стоит чуть дальше по кругу, чем внутренняя вершина. */
const POINTS_ANGLE = 1.1;

type Local = { u: number; v: number };

/** Точка слайда → доли полуосей рамки от её центра (вправо и вниз), без поворота и отражения. */
function toUnit(o: SlideObject, p: Point): Local {
  const f = o.frame;
  const c = center(f);
  const q = rotatePoint(p, c, -f.rotation);
  const u = (q.x - c.x) / (f.width / 2);
  const v = (q.y - c.y) / (f.height / 2);
  return { u: o.flipHorizontal ? -u : u, v: o.flipVertical ? -v : v };
}

function fromUnit(o: SlideObject, { u, v }: Local): Point {
  const f = o.frame;
  const c = center(f);
  const x = c.x + (o.flipHorizontal ? -u : u) * (f.width / 2);
  const y = c.y + (o.flipVertical ? -v : v) * (f.height / 2);
  return rotatePoint({ x, y }, c, f.rotation);
}

/** Точка на луче под углом `fromTop` (по часовой от верха) на доле `r` полуосей. */
const onRay = (fromTop: number, r: number): Local => ({ u: Math.sin(fromTop) * r, v: -Math.cos(fromTop) * r });
/** Угол точки от верха по часовой, 0…2π. */
const angleFromTop = ({ u, v }: Local) => (Math.atan2(u, -v) + 2 * Math.PI) % (2 * Math.PI);
const countFor = (angle: number, k: number) => Math.max(MIN_POINTS, Math.min(MAX_POINTS, Math.round((k * Math.PI) / Math.max(angle, 1e-6))));
const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));

/** Форма с ручками: у фигуры — она сама, у картинки — фигура её маски (у Keynote в режиме маски те же зелёные ручки). */
function geometryOf(o: SlideObject): ShapeGeometry | null {
  if (o.content.type === "shape") return o.content.geometry;
  if (o.content.type === "image") return o.content.maskShape ?? null;
  return null;
}

/** Ручки концов линии — 4,5 точки экрана: у Keynote они мельче ручек рамки (замер, 6). */
export const LINE_MARK_PX = 4.5;
/** Зелёная точка линии у Keynote ещё мельче ручки конца — 3,5 точки (замер около 4). */
const LINE_CONTROL_PX = 3.5;
const SHAPE_CONTROL_PX = 6;
/** Зелёная точка фигуры маски в режиме маски у Keynote мельче — около 5 точек (кадр k41). */
const MASK_CONTROL_PX = 5;

/** Поперечник зелёной точки на экране. */
export function controlDiameter(o: SlideObject): number {
  if (o.content.type === "image") return MASK_CONTROL_PX;
  return o.content.type === "shape" && o.content.geometry.type === "line" ? LINE_CONTROL_PX : SHAPE_CONTROL_PX;
}

export function shapeControls(o: SlideObject): ShapeControl[] {
  const g = geometryOf(o);
  if (!g) return [];
  const at = (l: Local) => fromUnit(o, l);
  switch (g.type) {
    case "star": {
      const n = Math.max(MIN_POINTS, g.points);
      const ir = clamp(g.innerRatio, 0.05, 1);
      return [
        { id: "points", at: at(onRay((POINTS_ANGLE * Math.PI) / n, (1 + ir) / 2)) },
        { id: "innerRadius", at: at(onRay(Math.PI / n, ir)) },
      ];
    }
    case "polygon": {
      const n = Math.max(MIN_POINTS, g.sides);
      return [{ id: "sides", at: at(onRay(Math.PI / n, Math.cos(Math.PI / n))) }];
    }
    case "roundedRectangle": {
      const f: Frame = o.frame;
      const r = clamp(g.cornerRadius, 0, Math.min(f.width, f.height) / 2);
      return [{ id: "cornerRadius", at: at({ u: -1 + r / (f.width / 2), v: -1 }) }];
    }
    case "line":
      if (g.elbow?.via) return [{ id: "middle", at: { x: g.elbow.via[0], y: g.elbow.via[1] } }];
      if (g.elbow) {
        // Угловая, как в Keynote: зелёная точка посередине среднего отрезка двигает поворот;
        // упёрся средний отрезок в конец (поворот один, как у новой свободной угловой) — точка в углу изгиба.
        const p = elbowPoints(o.frame, g.elbow);
        if (g.elbow.middle >= 1) return [{ id: "middle", at: p[1] }];
        if (g.elbow.middle <= 0) return [{ id: "middle", at: p[2] }];
        return [{ id: "middle", at: { x: (p[1].x + p[2].x) / 2, y: (p[1].y + p[2].y) / 2 } }];
      }
      // Как в Keynote 14 (k23): зелёная точка посередине — у кривой и у соединительной прямой,
      // даже свободной; у простой «Линии» её нет.
      if (g.bend == null && !g.connector && !(o.content.type === "shape" && o.content.connection)) return [];
      return [{ id: "bend", at: curveMidpoint(o.frame, g.bend ?? 0) }];
    default:
      return [];
  }
}

/** Ручку формы `id` дотянули до точки слайда `p`: новая форма фигуры. */
export function dragShapeControl(o: SlideObject, id: ShapeControlId, p: Point): ShapeGeometry {
  const g = geometryOf(o)!;
  const l = toUnit(o, p);
  if (g.type === "star" && id === "innerRadius") {
    const a = Math.PI / Math.max(MIN_POINTS, g.points);
    const along = l.u * Math.sin(a) - l.v * Math.cos(a);
    return { ...g, innerRatio: Math.round(clamp(along, 0.05, 1) * 100) / 100 };
  }
  if (g.type === "star" && id === "points") return { ...g, points: countFor(angleFromTop(l), POINTS_ANGLE) };
  if (g.type === "polygon" && id === "sides") return { ...g, sides: countFor(angleFromTop(l), 1) };
  // Соединительная угловая, как у Keynote: зелёная ручка — точка прохода, путь через неё пересчитает ядро.
  if (g.type === "line" && g.elbow?.via && id === "middle") return { ...g, elbow: { ...g.elbow, via: [Math.round(p.x), Math.round(p.y)] } };
  if (g.type === "line" && g.elbow && id === "middle") {
    const pts = elbowPoints(o.frame, g.elbow);
    const [a, b] = [pts[0], pts[pts.length - 1]];
    const t = g.elbow.vertical ? (p.y - a.y) / (b.y - a.y || 1) : (p.x - a.x) / (b.x - a.x || 1);
    return { ...g, elbow: { ...g.elbow, middle: Math.round(clamp(t, 0, 1) * 1000) / 1000 } };
  }
  if (g.type === "line" && id === "bend" && !g.elbow) {
    const bend = Math.round(bendFromPoint(o.frame, p));
    // Выпрямленная кривая остаётся соединительной прямой — ручка у неё не пропадает.
    const { bend: _old, ...straight } = g;
    return bend === 0 ? { ...straight, connector: true } : { ...g, bend };
  }
  if (g.type === "roundedRectangle" && id === "cornerRadius") {
    const f = o.frame;
    const x = (l.u + 1) * (f.width / 2);
    return { ...g, cornerRadius: Math.round(clamp(x, 0, Math.min(f.width, f.height) / 2)) };
  }
  return g;
}
