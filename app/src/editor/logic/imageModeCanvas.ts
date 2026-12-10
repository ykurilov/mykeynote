// Геометрия режимов картинки на холсте («Редактировать маску», «Мгновенная
// альфа»), как в Keynote: картинку двигают и тянут за углы внутри маски,
// рамку маски тянут, не сдвигая картинку. Всё — в точках слайда; прямоугольник
// картинки — в системе рамки без поворота (как `maskImageRect`).
import type { Crop } from "../../bindings/Crop";
import type { Frame } from "../../bindings/Frame";
import { center, resizeFrame, rotatePoint, toLocal, type Handle, type Point } from "./geometry";
import { cropForImageRect, maskImageRect, type Rect } from "./imageEdit";

export type ImageCorner = "nw" | "ne" | "sw" | "se";

/** Точка слайда → точка в рамке без поворота, от её левого верхнего угла. */
export function pointInObject(frame: Frame, p: Point): Point {
  const l = toLocal(p, frame);
  return { x: l.x - frame.x, y: l.y - frame.y };
}

/** Точка слайда для отражённого объекта: отражение отменяется в системе
 *  рамки, чтобы маску и картинку считать как у неотражённого. */
export function unflipPoint(frame: Frame, flipH: boolean, flipV: boolean, p: Point): Point {
  if (!flipH && !flipV) return p;
  const c = center(frame);
  const l = toLocal(p, frame);
  return rotatePoint({ x: flipH ? 2 * c.x - l.x : l.x, y: flipV ? 2 * c.y - l.y : l.y }, c, frame.rotation);
}

/** Картинку внутри маски потянули от `from` к `to`. */
export function movedImageRect(frame: Frame, crop: Crop | undefined, from: Point, to: Point): Rect {
  const a = toLocal(from, frame);
  const b = toLocal(to, frame);
  const r = maskImageRect(frame, crop);
  return { ...r, x: r.x + b.x - a.x, y: r.y + b.y - a.y };
}

/** Угол картинки тянут в точку `p`: противоположный угол на месте,
 *  пропорции сохраняются, картинка не меньше вписанной в маску (как ползунок Keynote). */
export function resizedImageRect(frame: Frame, crop: Crop | undefined, corner: ImageCorner, p: Point): Rect {
  const r = maskImageRect(frame, crop);
  const q = toLocal(p, frame);
  const west = corner.includes("w");
  const north = corner.includes("n");
  const fixed = { x: west ? r.x + r.width : r.x, y: north ? r.y + r.height : r.y };
  const grow = Math.max(Math.abs(q.x - fixed.x) / r.width, Math.abs(q.y - fixed.y) / r.height);
  const k = Math.max(grow, Math.min(frame.width / r.width, frame.height / r.height));
  const width = r.width * k;
  const height = r.height * k;
  return { x: west ? fixed.x - width : fixed.x, y: north ? fixed.y - height : fixed.y, width, height };
}

/** Ручку рамки маски тянут: картинка остаётся на месте, меняется видимая
 *  часть; маска не выходит за картинку. */
export function maskResized(frame: Frame, crop: Crop | undefined, handle: Handle, p: Point): { frame: Frame; crop: Crop } {
  const r = maskImageRect(frame, crop);
  const f = resizeFrame(frame, handle, p, { minSize: 8 });
  const x0 = Math.max(f.x, r.x);
  const y0 = Math.max(f.y, r.y);
  const x1 = Math.min(f.x + f.width, r.x + r.width);
  const y1 = Math.min(f.y + f.height, r.y + r.height);
  const next = { ...f, x: x0, y: y0, width: x1 - x0, height: y1 - y0 };
  return { frame: next, crop: cropForImageRect(next, r) };
}
