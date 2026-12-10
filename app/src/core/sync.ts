// Чистые правила синхронизации окна с ядром (без Tauri — легко тестировать).
import type { ChangeSummary } from "../bindings/ChangeSummary";
import type { Presentation, SlideId } from "./types";

/** Какие слайды перерисовать после изменения. Без сводки — все. */
export function slidesToRender(change: ChangeSummary | null, next: Presentation): SlideId[] {
  if (!change || change.documentChanged) return next.slides.map((s) => s.id);
  const present = new Set(next.slides.map((s) => s.id));
  return change.changedSlides.filter((id) => present.has(id));
}

/**
 * Текущий слайд после изменения: тот же, если он остался; иначе соседний
 * с его прежним местом; null — если слайдов нет.
 */
export function keepCurrentSlide(current: SlideId | null, previousOrder: SlideId[], next: Presentation): SlideId | null {
  const ids = next.slides.map((s) => s.id);
  if (ids.length === 0) return null;
  if (current && ids.includes(current)) return current;
  const oldIndex = current ? previousOrder.indexOf(current) : -1;
  const index = oldIndex < 0 ? 0 : Math.min(oldIndex, ids.length - 1);
  return ids[index];
}

/** Убрать картинки слайдов, которых больше нет. */
export function pruneSvgs(svgs: Record<string, string>, next: Presentation): Record<string, string> {
  const present = new Set(next.slides.map((s) => s.id));
  return Object.fromEntries(Object.entries(svgs).filter(([id]) => present.has(id)));
}

/** Какой слайд выбрать после шага отмены или повтора, как Keynote 14.5:
 *  вернувшиеся слайды — первый из них; выбранный исчез — при отмене слайд перед ним, при повторе следующий. */
export function slideAfterHistory(kind: "undo" | "redo", current: SlideId | null, before: SlideId[], after: SlideId[]): SlideId | null {
  if (after.length === 0) return null;
  const old = new Set(before);
  const added = after.find((id) => !old.has(id));
  if (added) return added;
  if (current && after.includes(current)) return current;
  const index = current ? before.indexOf(current) : -1;
  if (index < 0) return after[0];
  const kept = new Set(after);
  const previous = before.slice(0, index).reverse().find((id) => kept.has(id));
  const next = before.slice(index + 1).find((id) => kept.has(id));
  return (kind === "undo" ? previous ?? next : next ?? previous) ?? after[0];
}
