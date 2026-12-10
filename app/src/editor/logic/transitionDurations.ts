// Длительность нового перехода: у Keynote 14 своя у каждого эффекта (замер K100).
// Таблица общая с ядром (`TransitionEffect::keynote_default_ms`), Rust-тест сверяет их.
import type { TransitionEffect } from "../../bindings/TransitionEffect";
import transitionDurations from "./fixtures/transitionDurations.json";

export function defaultTransitionMs(kind: TransitionEffect["type"]): number {
  return (transitionDurations as Record<string, number>)[kind] ?? 1000;
}
