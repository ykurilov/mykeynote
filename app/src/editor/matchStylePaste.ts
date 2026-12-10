// «Вставить в текущем стиле» вне текста: системная вставка (paste:) приносит событие paste,
// а этот флаг говорит, что вставлять надо без своего оформления. Флаг живёт до первого события:
// его забирает вставка, а следующее нажатие клавиши или щелчок снимают (буфер пуст или окно
// не в фокусе — события вставки не будет, и флаг не должен достаться обычной вставке потом).
let matchStyleNext: AbortController | null = null;
export function pasteMatchingStyle() {
  matchStyleNext?.abort();
  const pending = new AbortController();
  matchStyleNext = pending;
  const drop = () => {
    if (matchStyleNext === pending) matchStyleNext = null;
    pending.abort();
  };
  for (const type of ["keydown", "pointerdown"]) window.addEventListener(type, drop, { capture: true, signal: pending.signal });
}

/** Забрать флаг «в текущем стиле» (только для одной вставки). */
export function takeMatchStyle(): boolean {
  const on = matchStyleNext !== null;
  matchStyleNext?.abort();
  matchStyleNext = null;
  return on;
}
