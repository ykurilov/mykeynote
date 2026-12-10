// Плитка «Стилей изображений», как у Keynote 14.5: в пропорциях рамки картинки на слайде, в ней
// та часть картинки, что видна в рамке (рамка маски); фигура маски не рисуется.
import type { ImageObject } from "../../bindings/ImageObject";

const px = (v: number) => `${+v.toFixed(2)}px`;

/** Рамка плитки у Keynote (замер kis5 06.12): 57×45,5 пт. */
const TILE_W = 57;
const TILE_H = 45.5;

export type ThumbBox = { width: number; height: number };

/** Размер плитки по пропорциям рамки (`ratio` — ширина к высоте): широкая и квадратная вписаны
 *  в 57×45,5 целиком, вертикальная заполняет всю рамку (обрезка по центру). */
export function pictureThumbBox(ratio: number): ThumbBox {
  const r = ratio > 0 && Number.isFinite(ratio) ? ratio : 1;
  if (r < 1) return { width: TILE_W, height: TILE_H };
  const width = Math.min(TILE_W, TILE_H * r);
  return { width: +width.toFixed(1), height: +(width / r).toFixed(1) };
}

/** Фон плитки `box`; видимая часть картинки заполняет плитку и стоит по центру. */
export function maskedPicture(image: ImageObject, url: string, box: ThumbBox, ratio: number): { background: string } {
  const c = image.crop ?? { left: 0, right: 0, top: 0, bottom: 0 };
  const fw = Math.max(0.001, 1 - c.left - c.right);
  const fh = Math.max(0.001, 1 - c.top - c.bottom);
  const r = ratio > 0 && Number.isFinite(ratio) ? ratio : 1;
  const regionW = Math.max(box.width, box.height * r);
  const regionH = regionW / r;
  const imageW = regionW / fw;
  const imageH = regionH / fh;
  const x = -c.left * imageW - (regionW - box.width) / 2;
  const y = -c.top * imageH - (regionH - box.height) / 2;
  return { background: `${px(x)} ${px(y)} / ${px(imageW)} ${px(imageH)} no-repeat url("${url}")` };
}
