// Линия выравнивания, как у Keynote (замеры k77, k78): жёлтая, 1 пт, ровно в два пикселя экрана.
import type { Guide } from "../logic/snapping";

/** Точка экрана на сетке в полпикселя: линия в 1 пт на Retina ложится ровно в два пикселя и не размывается. */
export const crisp = (v: number) => Math.round(v * 2) / 2;

export function GuideLine({ guide, scale }: { guide: Guide; scale: number }) {
  const [p, a, b] = [guide.position, guide.from, guide.to].map((v) => crisp(v * scale));
  return guide.orientation === "vertical" ? <line className="guide" x1={p} x2={p} y1={a} y2={b} /> : <line className="guide" y1={p} y2={p} x1={a} x2={b} />;
}
