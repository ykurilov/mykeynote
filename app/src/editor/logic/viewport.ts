// Прокрутка холста при смене масштаба.

/**
 * Прокрутка после смены масштаба from → to, чтобы середина окна осталась на
 * той же точке слайда. Слайд меньше окна стоит по центру (margin: auto).
 */
export function keepCentre(scroll: number, viewport: number, slideSize: number, from: number, to: number): number {
  const offset = (scale: number) => Math.max(0, (viewport - slideSize * scale) / 2);
  const point = (scroll + viewport / 2 - offset(from)) / from;
  const max = Math.max(0, slideSize * to - viewport);
  return Math.min(max, Math.max(0, point * to + offset(to) - viewport / 2));
}

// Масштаб Keynote считается в точках: 100% — точка слайда на точку экрана,
// слайд 1920 шире окна; «По размеру окна» — отдельный пункт.

/** Список меню «Масштаб» и шаги ⌘> / ⌘<, как у Keynote. */
export const ZOOM_STEPS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4];

/** Во сколько точек окна ложится точка слайда при масштабе `zoom`. */
export function slideScale(zoom: number): number {
  return zoom;
}

/** Следующий шаг списка крупнее (dir 1) или мельче (dir −1) масштаба `shown`; на краю — тот же. */
export function zoomStep(shown: number, dir: 1 | -1): number {
  const eps = 1e-6;
  const next = dir > 0 ? ZOOM_STEPS.find((z) => z > shown + eps) : [...ZOOM_STEPS].reverse().find((z) => z < shown - eps);
  return next ?? shown;
}

// Слайд стоит ровно по пикселям экрана. Дробный край WebKit рисует по-разному
// у картинки слайда и у её коробки, и по краю просвечивает полоса во всю ширину.

const toDevicePixels = (v: number, dpr: number) => Math.round(v * dpr) / dpr;

/** Размер слайда на холсте при масштабе `scale`: целое число пикселей экрана плотности `dpr`. */
export function stageSize(slide: { width: number; height: number }, scale: number, dpr: number): { width: number; height: number } {
  return { width: toDevicePixels(slide.width * scale, dpr), height: toDevicePixels(slide.height * scale, dpr) };
}

/** Сдвиг в точках, который ставит край `edge` на ближайший пиксель экрана. */
export function pixelSnapShift(edge: number, dpr: number): number {
  return toDevicePixels(edge, dpr) - edge;
}

/**
 * Масштаб «По размеру окна» `fit`, уменьшенный до высоты слайда ровно в пиксели экрана. Картинку
 * ядра растягивают на округлённую коробку (stageSize), а поле ввода и рамки ставят по масштабу:
 * при дробной высоте строки поля вставали выше букв слайда (на 54 % — на 0,8 пикселя экрана).
 */
export function fitScaleOnDevicePixels(fit: number, slideHeight: number, dpr: number): number {
  const rows = slideHeight * dpr;
  return Math.max(1, Math.floor(fit * rows + 1e-9)) / rows;
}
