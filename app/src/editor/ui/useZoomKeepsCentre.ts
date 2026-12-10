// Смена масштаба держит на месте середину видимой части слайда, как Keynote.
import { useLayoutEffect, useRef, type RefObject } from "react";

import type { Rect } from "../logic/geometry";
import { scrollToCentre } from "../logic/viewMenu";
import { keepCentre } from "../logic/viewport";

/**
 * Держит середину холста при смене `scale`; вернувшийся обработчик вешается на onScroll холста.
 * Прокрутку помним сами: когда слайд уменьшился, браузер подрезает scrollLeft под новый размер
 * раньше, чем мы его прочтём, и середина уезжает.
 */
/** Видимая часть холста: без полей, которые он оставляет под линейками (холст прокручивается под ними). */
export function canvasViewport(el: HTMLElement): { width: number; height: number } {
  const css = getComputedStyle(el);
  const pad = (a: string, b: string) => (parseFloat(css.getPropertyValue(a)) || 0) + (parseFloat(css.getPropertyValue(b)) || 0);
  return { width: el.clientWidth - pad("padding-left", "padding-right"), height: el.clientHeight - pad("padding-top", "padding-bottom") };
}

export function useZoomKeepsCentre(
  hostRef: RefObject<HTMLElement | null>,
  scale: number,
  size: { width: number; height: number },
  /** Часть слайда, которую поставить посреди окна при следующей смене масштаба или `nonce`. */
  centreOn?: RefObject<Rect | null>,
  nonce = 0,
) {
  const shownScale = useRef(scale);
  const scrolled = useRef({ left: 0, top: 0 });
  useLayoutEffect(() => {
    const el = hostRef.current;
    const prev = shownScale.current;
    shownScale.current = scale;
    const target = centreOn?.current;
    if (el && target && centreOn) {
      centreOn.current = null;
      const at = scrollToCentre(target, scale, canvasViewport(el), size);
      el.scrollLeft = at.left;
      el.scrollTop = at.top;
      scrolled.current = { left: el.scrollLeft, top: el.scrollTop };
      return;
    }
    if (!el || prev === scale) return;
    const view = canvasViewport(el);
    const left = keepCentre(scrolled.current.left, view.width, size.width, prev, scale);
    const top = keepCentre(scrolled.current.top, view.height, size.height, prev, scale);
    el.scrollLeft = left;
    el.scrollTop = top;
    scrolled.current = { left, top };
  }, [scale, nonce]);
  return (e: { currentTarget: HTMLElement }) => {
    scrolled.current = { left: e.currentTarget.scrollLeft, top: e.currentTarget.scrollTop };
  };
}
