// Расчёты меню «Вид», как у Keynote: следующая вкладка инспектора и масштаб,
// при котором выбранное (или всё содержимое слайда) занимает окно.
import type { InspectorTab } from "../editorState";
import type { Rect } from "./geometry";

const TABS: InspectorTab[] = ["format", "animate", "document"];

/** ⌃` / ⌃⇧`: соседняя вкладка по кругу; скрытый инспектор открывается на ней. */
export function nextInspectorTab(current: InspectorTab | null, dir: 1 | -1): InspectorTab {
  if (!current) return dir > 0 ? TABS[0] : TABS[TABS.length - 1];
  return TABS[(TABS.indexOf(current) + dir + TABS.length) % TABS.length];
}

/** Масштаб Keynote лежит в этих пределах (10%–400%). */
export const MIN_ZOOM = 0.1;
export const MAX_ZOOM = 4;

/** Масштаб, при котором `rect` слайда целиком входит в окно `host`. */
export function zoomToRect(rect: Rect, host: { width: number; height: number }): number {
  const w = Math.max(rect.width, 1);
  const h = Math.max(rect.height, 1);
  const z = Math.min(host.width / w, host.height / h);
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, z));
}

/** Прокрутка, при которой середина `rect` (в точках слайда) стоит посреди окна. Слайд меньше окна — по центру. */
export function scrollToCentre(rect: Rect, scale: number, viewport: { width: number; height: number }, slide: { width: number; height: number }): { left: number; top: number } {
  const axis = (start: number, length: number, view: number, size: number) => {
    const max = Math.max(0, size * scale - view);
    return Math.min(max, Math.max(0, (start + length / 2) * scale - view / 2));
  };
  return { left: axis(rect.x, rect.width, viewport.width, slide.width), top: axis(rect.y, rect.height, viewport.height, slide.height) };
}
