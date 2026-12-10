// «Формат › Фигуры и линии › Сбросить манипуляторы текста и объекта» (замер Keynote 14 k11, k12):
// фигура остаётся того же вида, но становится простым контуром без зелёных ручек.
import type { SlideObject } from "../../bindings/SlideObject";
import { ellipsePoints, pathFromShape, shapeFromPaths, type PenPath } from "./penPath";
import { shapeSvgPath } from "./shapePath";

/** Точки контура фигуры в пунктах слайда (без поворота) — для правки точек и для сброса ручек. */
export function shapePenPaths(o: SlideObject): PenPath[] {
  if (o.content.type !== "shape") return [];
  const g = o.content.geometry;
  const f = o.frame;
  if (g.type === "path") return pathFromShape(f, g.d);
  if (g.type === "ellipse") return ellipsePoints({ ...f, rotation: 0 });
  return pathFromShape({ x: f.x, y: f.y, width: 1, height: 1, rotation: 0 }, shapeSvgPath(g, f.width, f.height));
}

/** Пункт доступен у незакреплённых фигур; у линий — нет. */
export function canResetHandles(objects: readonly SlideObject[]): boolean {
  return objects.length > 0 && objects.every((o) => !o.locked && o.content.type === "shape" && o.content.geometry?.type !== "line");
}

/** Фигура с ручками — контуром в той же рамке (текст фигуры раскладывается по рамке и не сдвигается);
 *  контур и прочее — как были. */
export function withHandlesReset(o: SlideObject): SlideObject {
  if (o.content.type !== "shape") return o;
  const g = o.content.geometry;
  if (g.type === "path" || g.type === "line") return o;
  const shape = shapeFromPaths(shapePenPaths(o), o.frame.rotation, o.frame, { ...o.frame, rotation: 0 });
  if (!shape) return o;
  return { ...o, frame: shape.frame, content: { ...o.content, geometry: { type: "path", d: shape.d, ...(g.type === "roundedRectangle" ? { fromRoundedRectangle: true } : {}) } } };
}
