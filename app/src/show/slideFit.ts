// «Настройки › Слайд‑шоу › Изменять масштаб слайдов по размеру экрана», как у Keynote 14.5 (замер):
// выключено — на полном экране слайд в своём размере (1 pt слайда = 1 pt экрана) по центру на чёрном,
// а слайд больше экрана всё равно вписан. Показ в окне всегда вписывает слайд в окно.
const FIT = "calc(100vh * var(--slide-aspect))";

/** Стиль кадра показа: пока настройки показа не пришли (null), кадр скрыт — иначе при снятом флажке
 *  первый кадр мелькнул бы вписанным. */
export function slideFrameStyle(o: { scaleSlidesToFit: boolean | null; windowed: boolean; slideWidth: number }): { width: string; visibility?: "hidden" } {
  const width = slideFrameWidth({ ...o, scaleSlidesToFit: o.scaleSlidesToFit ?? true });
  return o.scaleSlidesToFit === null ? { width, visibility: "hidden" } : { width };
}

/** Ширина кадра показа (CSS): высота следует из пропорций слайда. */
export function slideFrameWidth({ scaleSlidesToFit, windowed, slideWidth }: { scaleSlidesToFit: boolean; windowed: boolean; slideWidth: number }): string {
  if (scaleSlidesToFit || windowed || !(slideWidth > 0)) return `min(100vw, ${FIT})`;
  return `min(${slideWidth}px, 100vw, ${FIT})`;
}
