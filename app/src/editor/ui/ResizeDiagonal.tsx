// Пунктирная диагональ при изменении размера углом с сохранением пропорций, как у Keynote (замер k78):
// круглые точки 3 пт через 10 пт (точки экрана) через неподвижный и тянущий углы. За каждым углом
// линия идёт ещё на 200 пт и плавно гаснет до нуля. Точки отсчитаны от неподвижного угла: на нём стоит точка.
import { useId } from "react";

import type { Point } from "../logic/geometry";

const DOT_STEP = 10;
const BEYOND_CORNER = 20 * DOT_STEP;

/** `from` — неподвижный угол, `to` — угол под ручкой, оба в пунктах слайда; `scale` — точки экрана на пункт. */
export function ResizeDiagonal({ from, to, scale }: { from: Point; to: Point; scale: number }) {
  // Ссылка url(#…) надёжна только с простым id: двоеточия и кавычки из useId убираем.
  const id = `resize-diagonal-${useId().replace(/[^\w-]/g, "")}`;
  const [ax, ay, bx, by] = [from.x * scale, from.y * scale, to.x * scale, to.y * scale];
  const length = Math.hypot(bx - ax, by - ay);
  if (length === 0) return null;
  const [ux, uy] = [(bx - ax) / length, (by - ay) / length];
  const [x1, y1, x2, y2] = [ax - ux * BEYOND_CORNER, ay - uy * BEYOND_CORNER, bx + ux * BEYOND_CORNER, by + uy * BEYOND_CORNER];
  const fade = BEYOND_CORNER / (length + 2 * BEYOND_CORNER);
  return (
    <g className="resize-diagonal">
      <defs>
        <linearGradient id={id} gradientUnits="userSpaceOnUse" x1={x1} y1={y1} x2={x2} y2={y2}>
          <stop offset={0} stopOpacity={0} />
          <stop offset={fade} stopOpacity={1} />
          <stop offset={1 - fade} stopOpacity={1} />
          <stop offset={1} stopOpacity={0} />
        </linearGradient>
      </defs>
      <line x1={x1} y1={y1} x2={x2} y2={y2} stroke={`url(#${id})`} strokeWidth={3} strokeLinecap="round" strokeDasharray={`0 ${DOT_STEP}`} />
    </g>
  );
}
