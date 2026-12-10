// Ручки динамического фона по виду, как в панели Keynote «Слайд» → «Динамический».
// Значения по умолчанию те же, что рисует рендер (crates/render/src/dynamic.rs).
import type { DynamicFill } from "./dynamicBackground";

export type KnobKey = "scale" | "speed" | "motion" | "height" | "peaks" | "amplitude" | "wavelength" | "complexity" | "frequency" | "pattern";

export interface DynamicKnob {
  key: KnobKey;
  label: string;
  min: number;
  max: number;
  fallback: number;
}

const knob = (key: KnobKey, label: string, min: number, max: number, fallback: number): DynamicKnob => ({ key, label, min, max, fallback });
const SPEED = knob("speed", "Скорость", 0, 100, 45);

/** Ручки вида в порядке панели Keynote. У гор с «Движением» оно заменяет «Скорость». */
export function dynamicKnobs(fill: DynamicFill): DynamicKnob[] {
  switch (fill.style) {
    case "blur":
      return [knob("scale", "Масштаб", 1, 4, 1), SPEED];
    case "mountains": {
      const lead = fill.motion === undefined ? SPEED : knob("motion", "Движение", -100, 100, -100);
      return [lead, knob("height", "Высота", 0, 10, 3), knob("peaks", "Пики", 0, 10, 1.5)];
    }
    case "waves":
      return [SPEED, knob("amplitude", "Амплитуда", 0, 10, 2), knob("wavelength", "Длина волны", 0, 10, 4)];
    case "flow":
      return [SPEED, knob("complexity", "Сложность", 0, 10, 3), knob("frequency", "Частота", 0, 10, 2)];
    case "drops":
      return [SPEED, knob("complexity", "Сложность", 0, 10, 4), knob("pattern", "Узор", 0, 10, 5)];
  }
}

const find = (fill: DynamicFill, key: KnobKey) => dynamicKnobs(fill).find((k) => k.key === key);

export function knobValue(fill: DynamicFill, key: KnobKey): number {
  return fill[key] ?? find(fill, key)?.fallback ?? 0;
}

/** Новое значение ручки: в пределах ползунка, до сотых. «Движение» задаёт и скорость. */
export function withKnob(fill: DynamicFill, key: KnobKey, value: number): DynamicFill {
  const k = find(fill, key);
  if (!k) return fill;
  const v = Math.round(Math.min(k.max, Math.max(k.min, value)) * 100) / 100;
  return key === "motion" ? { ...fill, motion: v, speed: Math.abs(v) } : { ...fill, [key]: v };
}

/** Страница «Свои»: сколько ячеек у Keynote под сохранённые фоны. */
export const CUSTOM_BACKGROUND_SLOTS = 5;

/** «+» на странице «Свои»: текущий фон в начало, без повторов, не больше ячеек. */
export function addCustomBackground(saved: DynamicFill[], fill: DynamicFill): DynamicFill[] {
  const same = JSON.stringify(fill);
  return [fill, ...saved.filter((f) => JSON.stringify(f) !== same)].slice(0, CUSTOM_BACKGROUND_SLOTS);
}

const CUSTOM_KEY = "mykeynote.customDynamicBackgrounds";

export function customBackgrounds(): DynamicFill[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(CUSTOM_KEY) ?? "[]");
    return Array.isArray(saved)
      ? saved.filter((f): f is DynamicFill => typeof f === "object" && f !== null && (f as DynamicFill).type === "dynamic" && Array.isArray((f as DynamicFill).stops)).slice(0, CUSTOM_BACKGROUND_SLOTS)
      : [];
  } catch {
    return [];
  }
}

export function rememberCustomBackground(fill: DynamicFill): DynamicFill[] {
  const next = addCustomBackground(customBackgrounds(), fill);
  try {
    localStorage.setItem(CUSTOM_KEY, JSON.stringify(next));
  } catch {
    // Нет хранилища — свой фон живёт до закрытия окна.
  }
  return next;
}
