// Тень объекта как у Keynote: вид, «Угол» и «Сдвиг», «Непрозрачность» — прозрачность цвета тени.
import type { Shadow } from "../../bindings/Shadow";

export type ShadowKindName = "none" | "drop" | "contact" | "curved";

/** Тень, какой её ставит Keynote при выборе вида (замер Keynote; те же числа в Rust `Shadow::keynote`). */
export function keynoteShadow(kind: Exclude<ShadowKindName, "none">): Shadow {
  switch (kind) {
    case "drop":
      return { color: "#00000080", offsetX: 0, offsetY: 2, blur: 5 };
    case "contact":
      return { color: "#000000bf", offsetX: 0, offsetY: 0, blur: 28, kind: { type: "contact", perspective: 10 } };
    case "curved":
      return { color: "#000000ff", offsetX: 0, offsetY: 1, blur: 0, kind: { type: "curved", curve: -0.12 } };
  }
}

export function shadowKindOf(s: Shadow | undefined | null): ShadowKindName {
  return s ? (s.kind?.type ?? "drop") : "none";
}

const round = (v: number, digits = 2) => Math.round(v * 10 ** digits) / 10 ** digits;

/** «Угол» в градусах Keynote: 0 — вправо, 90 — вверх, 270 — вниз. */
export function shadowAngle(s: Shadow): number {
  if (s.offsetX === 0 && s.offsetY === 0) return 270;
  return round(((Math.atan2(-s.offsetY, s.offsetX) * 180) / Math.PI + 360) % 360);
}

/** «Сдвиг» — длина сдвига тени в пт. */
export function shadowDistance(s: Shadow): number {
  return round(Math.hypot(s.offsetX, s.offsetY));
}

export function withPolar(s: Shadow, angle: number, distance: number): Shadow {
  const a = (angle * Math.PI) / 180;
  return { ...s, offsetX: round(distance * Math.cos(a), 6) + 0, offsetY: round(-distance * Math.sin(a), 6) + 0 };
}

/** «Непрозрачность» в процентах — прозрачность цвета тени. */
export function shadowOpacity(s: Shadow): number {
  const a = s.color.length === 9 ? parseInt(s.color.slice(7, 9), 16) : 255;
  return Math.round((a / 255) * 100);
}

const alphaHex = (percent: number) =>
  Math.round((Math.min(100, Math.max(0, percent)) / 100) * 255)
    .toString(16)
    .padStart(2, "0");

export function withShadowOpacity(s: Shadow, percent: number): Shadow {
  return { ...s, color: s.color.slice(0, 7) + alphaHex(percent) };
}

/** Новый цвет тени (#rrggbb) с прежней непрозрачностью. */
export function withShadowColor(s: Shadow, rgb: string): Shadow {
  return { ...s, color: rgb.slice(0, 7) + alphaHex(shadowOpacity(s)) };
}
