// Щипок двумя пальцами на трекпаде меняет масштаб холста, как в Keynote:
// плавно (без ступеней списка «Масштаб»), в пределах 10%–400%.
import { MAX_ZOOM, MIN_ZOOM } from "./viewMenu";

/** Масштаб после щипка: `from` — масштаб в начале щипка, `scale` — во сколько раз раздвинули пальцы с начала. */
export function pinchZoom(from: number, scale: number): number {
  if (!Number.isFinite(scale) || scale <= 0) return from;
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, from * scale));
}

/** Во сколько раз меняет масштаб щипок, пришедший колёсиком с ⌃ (так его шлют Chromium и новые WebKit). */
export function wheelPinchScale(deltaY: number): number {
  return Math.exp(-deltaY / 100);
}
