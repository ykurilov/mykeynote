// Края картинок слайда на целых пикселях экрана, как в Keynote (замер k76): иначе край,
// попавший между пикселями, сглаживается в светлый волосок шириной в пиксель.
import { useLayoutEffect, type RefObject } from "react";

/** Отрезок `start–end` (точки слайда) с краями на ближайших пикселях экрана.
 *  Экранная координата = (`offset` + точка·`scale`) CSS-px, пиксель экрана = CSS-px·`dpr`. */
export function snapSpanToDevicePixels(start: number, end: number, scale: number, offset: number, dpr: number): [number, number] {
  if (scale <= 0 || dpr <= 0) return [start, end];
  const snap = (v: number) => {
    const device = (offset + v * scale) * dpr;
    const rounded = Math.round(device);
    return Math.abs(device - rounded) < 1e-6 ? v : (rounded / dpr - offset) / scale;
  };
  return [snap(start), snap(end)];
}

/** Ставит края картинок `<image>` внутри `svg` на пиксели экрана. Повернутые и наклонённые не трогает,
 *  как и картинки-образцы (плитка заливки, маска, обрезка): у плитки сдвиг ширины даёт швы.
 *  Исходные x, y, width, height хранит в data-атрибутах: повторный вызов считает от них, а не от сдвинутых.
 *  Сначала читает положения всех картинок, потом пишет: чтение после записи заставляет браузер пересчитывать раскладку. */
export function snapImagesToDevicePixels(svg: SVGSVGElement, dpr: number): void {
  const found: { image: SVGImageElement; m: DOMMatrix }[] = [];
  for (const image of svg.querySelectorAll("image")) {
    if (image.closest("pattern, defs, clipPath, mask, symbol, marker")) continue;
    const m = image.getScreenCTM();
    if (m && m.b === 0 && m.c === 0) found.push({ image, m });
  }
  for (const { image, m } of found) {
    const d = image.dataset;
    if (d.mkX === undefined) {
      d.mkX = image.getAttribute("x") ?? "0";
      d.mkY = image.getAttribute("y") ?? "0";
      d.mkW = image.getAttribute("width") ?? "0";
      d.mkH = image.getAttribute("height") ?? "0";
    }
    const [x, y, w, h] = [d.mkX, d.mkY, d.mkW, d.mkH].map(Number);
    if (!(w > 0 && h > 0)) continue;
    let [x1, x2] = snapSpanToDevicePixels(x, x + w, m.a, m.e, dpr);
    let [y1, y2] = snapSpanToDevicePixels(y, y + h, m.d, m.f, dpr);
    // Картинка меньше пикселя экрана схлопнулась бы в ноль и пропала — её оставляем как есть.
    if (x2 - x1 <= 0 || y2 - y1 <= 0) [x1, x2, y1, y2] = [x, x + w, y, y + h];
    image.setAttribute("x", String(x1));
    image.setAttribute("y", String(y1));
    image.setAttribute("width", String(x2 - x1));
    image.setAttribute("height", String(y2 - y1));
  }
}

/** Держит края картинок слайда на пикселях экрана: при новой картинке, смене размера коробки, окна и экрана. */
export function useImagesOnDevicePixels(box: RefObject<HTMLElement | null>, svg: string | undefined): void {
  useLayoutEffect(() => {
    const el = box.current;
    if (!el || !svg) return;
    const update = () => {
      const picture = el.querySelector("svg");
      if (picture) snapImagesToDevicePixels(picture, window.devicePixelRatio || 1);
    };
    update();
    const resize = new ResizeObserver(update);
    resize.observe(el);
    // Коробка того же размера могла сдвинуться на долю пикселя: окно поменяло размер или ушло на другой экран.
    window.addEventListener("resize", update);
    return () => {
      resize.disconnect();
      window.removeEventListener("resize", update);
    };
  }, [box, svg]);
}
