// Перестановка слайдов в ленте перетаскиванием.

/** Место вставки: перед первой миниатюрой, чья середина ниже мыши. */
export function insertionIndex(
  itemMids: readonly number[],
  pointerY: number,
): number {
  const i = itemMids.findIndex((mid) => pointerY < mid);
  return i < 0 ? itemMids.length : i;
}

/**
 * Индекс для команды moveSlides (позиция в списке без перемещаемых).
 * `insertAt` — место вставки в исходной ленте. null — порядок не меняется.
 */
export function moveSlidesTarget(
  order: readonly string[],
  moving: readonly string[],
  insertAt: number,
): number | null {
  const set = new Set(moving);
  const toIndex = order.slice(0, insertAt).filter((id) => !set.has(id)).length;
  const rest = order.filter((id) => !set.has(id));
  const movingInOrder = order.filter((id) => set.has(id));
  const next = [
    ...rest.slice(0, toIndex),
    ...movingInOrder,
    ...rest.slice(toIndex),
  ];
  return next.every((id, i) => id === order[i]) ? null : toIndex;
}

/**
 * Номера слайдов в навигаторе, как у Keynote: у пропущенного слайда номера нет (null),
 * остальные нумеруются подряд с 1.
 */
export function navigatorSlideNumbers(
  slides: readonly { skipped: boolean }[],
): (number | null)[] {
  let n = 0;
  return slides.map((s) => (s.skipped ? null : ++n));
}
