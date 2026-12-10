import type { Guide } from "./snapping";

const same = (a: Guide, b: Guide) =>
  a.orientation === b.orientation && a.position === b.position && a.from === b.from && a.to === b.to && !a.spacing === !b.spacing && !a.size === !b.size;

/** Щелчок трекпада нужен в миг прилипания: на этом шаге появилась направляющая, которой не было на прошлом. */
export function snappedAnew(prev: Guide[], next: Guide[]): boolean {
  return next.some((g) => !prev.some((p) => same(p, g)));
}
