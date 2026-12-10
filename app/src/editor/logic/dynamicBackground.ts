// Динамический фон слайда: правки из панели «Слайд» → «Динамический».
// Угол хранится как в Keynote (против часовой, 0° — вправо).
import type { Fill } from "../../bindings/Fill";

export type DynamicFill = Extract<Fill, { type: "dynamic" }>;

/** Пределы ползунков панели Keynote (замер положения ручек). */
export const DYNAMIC_LIMITS = {
  scale: { min: 1, max: 4 },
  speed: { min: 0, max: 100 },
} as const;

const clamp = (v: number, min: number, max: number) => Math.min(max, Math.max(min, v));
const hundredths = (v: number) => Math.round(v * 100) / 100;

export const withDynamicAngle = (fill: DynamicFill, angle: number): DynamicFill => ({
  ...fill,
  angle: Math.round((((angle % 360) + 360) % 360) * 10) / 10,
});

export const withDynamicScale = (fill: DynamicFill, scale: number): DynamicFill => ({
  ...fill,
  scale: hundredths(clamp(scale, DYNAMIC_LIMITS.scale.min, DYNAMIC_LIMITS.scale.max)),
});

export const withDynamicSpeed = (fill: DynamicFill, speed: number): DynamicFill => ({
  ...fill,
  speed: hundredths(clamp(speed, DYNAMIC_LIMITS.speed.min, DYNAMIC_LIMITS.speed.max)),
});

export const withDynamicColor = (fill: DynamicFill, index: number, color: string): DynamicFill => ({
  ...fill,
  stops: fill.stops.map((s, i) => (i === index ? { ...s, color } : s)),
});

/** Фон сделан из этого образца: тот же вид и те же цвета (угол, масштаб, скорость — свои). */
export function isSamePreset(fill: Fill | undefined, preset: DynamicFill): boolean {
  if (fill?.type !== "dynamic" || fill.style !== preset.style || fill.stops.length !== preset.stops.length) return false;
  return fill.stops.every((s, i) => s.color.toLowerCase() === preset.stops[i].color.toLowerCase());
}
