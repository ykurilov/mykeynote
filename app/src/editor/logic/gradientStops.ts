// Точки «Сложной заливки градиентом»: добавить, убрать, сдвинуть. Чистые функции.
import type { GradientStop } from "../../bindings/GradientStop";
import { docColorCss } from "./docColor";

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));
const byOffset = (a: GradientStop, b: GradientStop) => a.offset - b.offset;

function channels(hex: string): number[] {
  const h = hex.replace("#", "");
  const a = h.length === 8 ? parseInt(h.slice(6, 8), 16) : 255;
  return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16), a];
}

function toHex(c: number[]): string {
  const hex = (v: number) => Math.round(v).toString(16).padStart(2, "0");
  return `#${hex(c[0])}${hex(c[1])}${hex(c[2])}${c[3] >= 255 ? "" : hex(c[3])}`;
}

/** Доля смеси в отрезке по маркеру середины `m`: в маркере — ровно половина (как подсказка цвета в CSS). */
function eased(k: number, m: number | undefined): number {
  if (m === undefined || Math.abs(m - 0.5) < 1e-3 || k <= 0 || k >= 1) return k;
  return k ** (Math.log(0.5) / Math.log(clampMid(m)));
}

const clampMid = (m: number) => Math.min(0.99, Math.max(0.01, m));

/** Цвет градиента в точке `offset` (0..1). */
export function colorAt(stops: GradientStop[], offset: number): string {
  const sorted = [...stops].sort(byOffset);
  const t = clamp01(offset);
  const right = sorted.findIndex((s) => s.offset >= t);
  if (right <= 0) return sorted[right === 0 ? 0 : sorted.length - 1].color;
  const [a, b] = [sorted[right - 1], sorted[right]];
  const k = eased(b.offset === a.offset ? 0 : (t - a.offset) / (b.offset - a.offset), a.midpoint);
  const [ca, cb] = [channels(a.color), channels(b.color)];
  return toHex(ca.map((v, i) => v + (cb[i] - v) * k));
}

/** Новая точка в месте щелчка — цветом градиента в этом месте; маркер разрезанного отрезка — снова посередине. */
export function addStop(stops: GradientStop[], offset: number): GradientStop[] {
  const t = clamp01(offset);
  const added = { offset: t, color: colorAt(stops, t) };
  const sorted = [...stops].sort(byOffset);
  const left = sorted.filter((s) => s.offset <= t).pop();
  const reset = sorted.map((s) => (s === left && s.midpoint !== undefined ? { ...s, midpoint: 0.5 } : s));
  return [...reset, added].sort(byOffset);
}

/** Сдвинуть маркер середины после точки `index` (доля отрезка). */
export function moveMidpoint(stops: GradientStop[], index: number, midpoint: number): GradientStop[] {
  return stops.map((s, i) => (i === index ? { ...s, midpoint: clampMid(midpoint) } : s));
}

/** «Обратить»: точки и маркеры середины — зеркально. */
export function reverseStops(stops: GradientStop[]): GradientStop[] {
  const sorted = [...stops].sort(byOffset);
  const n = sorted.length;
  return sorted
    .map((_, i) => {
      const { midpoint: _dropped, ...plain } = sorted[n - 1 - i];
      const mirrored = i < n - 1 ? sorted[n - 2 - i].midpoint : undefined;
      return mirrored === undefined ? { ...plain, offset: 1 - plain.offset } : { ...plain, offset: 1 - plain.offset, midpoint: Math.round((1 - mirrored) * 1e6) / 1e6 };
    });
}

/** Точки для CSS-градиента: середина — подсказкой цвета между точками. */
export function gradientCssStops(stops: GradientStop[]): string {
  const sorted = [...stops].sort(byOffset);
  const pct = (v: number) => `${Math.round(v * 1e5) / 1e3}%`;
  return sorted
    .flatMap((s, i) => {
      const out = [`${docColorCss(s.color)} ${pct(s.offset)}`];
      const next = sorted[i + 1];
      if (next && s.midpoint !== undefined && Math.abs(s.midpoint - 0.5) >= 1e-3) out.push(pct(s.offset + clampMid(s.midpoint) * (next.offset - s.offset)));
      return out;
    })
    .join(", ");
}

/** Убрать точку; две последние не убираются. */
export function removeStop(stops: GradientStop[], index: number): GradientStop[] {
  return stops.length <= 2 ? stops : stops.filter((_, i) => i !== index);
}

/** Сдвинуть точку в пределах 0..1. */
export function moveStop(stops: GradientStop[], index: number, offset: number): GradientStop[] {
  return stops.map((s, i) => (i === index ? { ...s, offset: clamp01(offset) } : s)).sort(byOffset);
}
