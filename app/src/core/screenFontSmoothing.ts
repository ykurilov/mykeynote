// Сколько точек экрана приходится на точку слайда: по нему стиль окна утолщает
// буквы ядра, как сглаживание шрифтов macOS (styles.css, .mk-smooth).
import { useLayoutEffect, type RefObject } from "react";

/** Точек экрана на точку слайда у картинки `svg` в коробке шириной `boxWidth` (CSS-пикселей, с учётом масштаба). */
export function devicePixelsPerSlidePoint(boxWidth: number, slideWidth: number, devicePixelRatio: number): number {
  return slideWidth > 0 ? (boxWidth / slideWidth) * devicePixelRatio : 0;
}

/** Держит `--mk-dppu` на коробке картинки слайда: при смене размера, картинки и экрана. */
export function useScreenFontSmoothing(box: RefObject<HTMLElement | null>, svg: string | undefined): void {
  useLayoutEffect(() => {
    const el = box.current;
    if (!el || !svg) return;
    const update = () => {
      const picture = el.querySelector("svg");
      const slideWidth = picture?.viewBox.baseVal?.width ?? 0;
      const dppu = devicePixelsPerSlidePoint(el.getBoundingClientRect().width, slideWidth, window.devicePixelRatio || 1);
      if (dppu > 0) el.style.setProperty("--mk-dppu", String(dppu));
    };
    update();
    const resize = new ResizeObserver(update);
    resize.observe(el);
    // Окно перешло на экран с другой плотностью точек.
    let screen = window.matchMedia(`(resolution: ${window.devicePixelRatio || 1}dppx)`);
    const onScreen = () => {
      screen.removeEventListener("change", onScreen);
      screen = window.matchMedia(`(resolution: ${window.devicePixelRatio || 1}dppx)`);
      screen.addEventListener("change", onScreen);
      update();
    };
    screen.addEventListener("change", onScreen);
    return () => {
      resize.disconnect();
      screen.removeEventListener("change", onScreen);
    };
  }, [box, svg]);
}
