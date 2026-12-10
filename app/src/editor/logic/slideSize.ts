// Размер слайда в панели «Документ».
import type { Size } from "../../bindings/Size";

export const MIN_SLIDE_SIDE = 100;
export const MAX_SLIDE_SIDE = 10000;

/** «Свой размер слайда…»: целые точки; вне пределов — null (кнопка «OK» неактивна). */
export function customSlideSize(width: number, height: number): Size | null {
  const w = Math.round(width);
  const h = Math.round(height);
  const ok = (v: number) => Number.isFinite(v) && v >= MIN_SLIDE_SIDE && v <= MAX_SLIDE_SIDE;
  return ok(w) && ok(h) ? { width: w, height: h } : null;
}
