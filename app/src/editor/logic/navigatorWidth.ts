// Ширина ленты слайдов. В Keynote её тянут за правый край, миниатюры
// растут вместе с лентой, а утянутая далеко влево лента прячется.
// Ширина и спрятанность хранятся в документе (вид окна), как у Keynote.
import type { ViewSettings } from "../../bindings/ViewSettings";

/** Ширина ленты в точках окна; линия края стоит в последней точке. Исходная — наименьшая. */
export const NAVIGATOR_WIDTH = { min: 140, max: 302 } as const;

/** Слева номер слайда с отступами, справа поле до края ленты. */
const THUMB_INSET = 50;
/** Утянул уже этого — лента прячется («Только слайд»). */
const HIDE_BELOW = NAVIGATOR_WIDTH.min / 2;

export function clampNavigatorWidth(width: number): number {
  return Math.round(Math.min(NAVIGATOR_WIDTH.max, Math.max(NAVIGATOR_WIDTH.min, width)));
}

/** Ширина ленты, записанная в документе (нет записи — исходная). */
export function navigatorWidthOf(view: ViewSettings | undefined): number {
  return clampNavigatorWidth(view?.navigatorWidth ?? NAVIGATOR_WIDTH.min);
}

/** Куда пришла лента, когда край утянули на `dx` от ширины `startWidth`. */
export function dragNavigator(startWidth: number, dx: number): { width: number; hidden: boolean } {
  const raw = startWidth + dx;
  return raw < HIDE_BELOW ? { width: startWidth, hidden: true } : { width: clampNavigatorWidth(raw), hidden: false };
}

/** Вид для записи в документ; исходная ширина не пишется. */
export function navigatorView(width: number, hidden: boolean): ViewSettings {
  const w = clampNavigatorWidth(width);
  return w === NAVIGATOR_WIDTH.min ? { navigatorHidden: hidden } : { navigatorWidth: w, navigatorHidden: hidden };
}

/** Размер миниатюры при данной ширине ленты; aspect — ширина слайда к высоте. */
export function navigatorThumb(navigatorWidth: number, aspect: number): { width: number; height: number } {
  const width = navigatorWidth - THUMB_INSET;
  return { width, height: Math.round(width / aspect) };
}
