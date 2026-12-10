// Шаги по найденному в панели «Найти и заменить». Сам поиск — в ядре (doc_find).
import type { TextMatch } from "../bindings/TextMatch";

/** Следующее (`1`) или предыдущее (`-1`) найденное, по кругу; ничего не выбрано — первое или последнее. */
export function stepIndex(count: number, current: number | null, step: 1 | -1): number | null {
  if (count === 0) return null;
  if (current === null) return step === 1 ? 0 : count - 1;
  return (current + step + count) % count;
}

/** Первое найденное на текущем слайде или после него; дальше нет — с начала. */
export function firstFrom(matches: TextMatch[], slideOrder: string[], current: string | null): number | null {
  if (matches.length === 0) return null;
  const from = current ? slideOrder.indexOf(current) : 0;
  const i = matches.findIndex((m) => slideOrder.indexOf(m.slide) >= from);
  return i < 0 ? 0 : i;
}

export function sameMatch(a: TextMatch, b: TextMatch): boolean {
  return a.slide === b.slide && a.object === b.object && JSON.stringify(a.place) === JSON.stringify(b.place) && a.start === b.start;
}

/** То же найденное в новом списке (после правки документа) или `null`. */
export function keepCurrent(matches: TextMatch[], current: TextMatch | null): number | null {
  if (!current) return null;
  const i = matches.findIndex((m) => sameMatch(m, current));
  return i < 0 ? null : i;
}
