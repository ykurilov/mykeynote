// Вкладка «Изображение»: регулировки, файл, маска и Мгновенная альфа —
// чистые функции над объектом-картинкой (команды собирают вызывающие).
import type { AlphaCut } from "../../bindings/AlphaCut";
import type { Crop } from "../../bindings/Crop";
import type { Frame } from "../../bindings/Frame";
import type { ImageAdjustments } from "../../bindings/ImageAdjustments";
import type { ImageObject } from "../../bindings/ImageObject";
import type { MediaId } from "../../bindings/MediaId";
import type { MediaInfo } from "../../bindings/MediaInfo";
import type { SlideObject } from "../../bindings/SlideObject";

export const NEUTRAL_ADJUSTMENTS: ImageAdjustments = {
  exposure: 0,
  contrast: 0,
  saturation: 0,
  highlights: 0,
  shadows: 0,
  sharpness: 0,
  denoise: 0,
  temperature: 0,
  tint: 0,
  blackLevel: 0,
  whiteLevel: 1,
};

export const adjustmentsOf = (img: ImageObject): ImageAdjustments => ({ ...NEUTRAL_ADJUSTMENTS, ...img.adjustments });

const isNeutral = (a: ImageAdjustments) =>
  (Object.keys(NEUTRAL_ADJUSTMENTS) as (keyof ImageAdjustments)[]).every((k) => a[k] === NEUTRAL_ADJUSTMENTS[k]);

const withImage = (o: SlideObject, f: (img: ImageObject) => ImageObject): SlideObject =>
  o.content.type === "image" ? { ...o, content: { type: "image", ...f(o.content) } } : o;

/** Изменить часть регулировок; все нейтральные — поле убирается. */
export function withAdjustments(o: SlideObject, patch: Partial<ImageAdjustments>): SlideObject {
  return withImage(o, (img) => {
    const next = { ...adjustmentsOf(img), ...patch };
    return { ...img, adjustments: isNeutral(next) ? undefined : next };
  });
}

/** Регулировки целиком: «Улучшить», «Сбросить изображение». */
export function setAdjustments(o: SlideObject, a: ImageAdjustments | null): SlideObject {
  return withImage(o, (img) => ({ ...img, adjustments: a && !isNeutral(a) ? a : undefined }));
}

// ---------- Файл

export function formatFileSize(bytes: number): string {
  if (bytes < 1000) return `${bytes} байт`;
  if (bytes < 1_000_000) return `${Math.round(bytes / 1000)} КБ`;
  return `${(Math.round(bytes / 100_000) / 10).toString().replace(".", ",")} МБ`;
}

const EXT: Record<string, string> = { "image/png": "png", "image/jpeg": "jpeg", "image/gif": "gif", "image/webp": "webp", "image/svg+xml": "svg" };

/** Что показать в строке «Файл»: имя исходного файла или «Изображение.<тип>». */
export const fileLabel = (img: ImageObject, mime?: string) => img.fileName ?? `Изображение.${EXT[mime ?? ""] ?? "png"}`;

export const fileNameOf = (path: string) => path.split(/[\\/]/).pop() || path;

export const withFileName = (o: SlideObject, path: string) => withImage(o, (img) => ({ ...img, fileName: fileNameOf(path) }));

// ---------- Маска (обрезка)

export interface Rect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Где вся картинка в координатах рамки (без поворота): маска — сама рамка. */
export function maskImageRect(frame: Frame, crop: Crop | undefined): Rect {
  const c = crop ?? { left: 0, top: 0, right: 0, bottom: 0 };
  const width = frame.width / Math.max(0.01, 1 - c.left - c.right);
  const height = frame.height / Math.max(0.01, 1 - c.top - c.bottom);
  return { x: frame.x - c.left * width, y: frame.y - c.top * height, width, height };
}

const round = (v: number) => Math.round(v * 1e6) / 1e6;

/** Отрезок картинки по одной оси: больше маски — закрывает её, меньше — лежит внутри. */
function clampAlong(start: number, size: number, maskStart: number, maskSize: number): number {
  const a = maskStart + maskSize - size;
  return Math.min(Math.max(start, Math.min(a, maskStart)), Math.max(a, maskStart));
}

/** Обрезка по прямоугольнику картинки. Картинка не меньше вписанной в маску, как у Keynote:
 *  по одной оси может быть короче маски (тогда лежит внутри неё), по другой — касается краёв. */
export function cropForImageRect(frame: Frame, r: Rect): Crop {
  const k = Math.max(1, 1 / Math.max(r.width / frame.width, r.height / frame.height));
  const width = r.width * k;
  const height = r.height * k;
  const x = clampAlong(r.x, width, frame.x, frame.width);
  const y = clampAlong(r.y, height, frame.y, frame.height);
  const left = round((frame.x - x) / width);
  const top = round((frame.y - y) / height);
  return { left, top, right: round(1 - left - frame.width / width), bottom: round(1 - top - frame.height / height) };
}

/** Масштаб картинки в маске, как у ползунка Keynote: 1 — картинка вписана в маску. */
export function imageScaleInMask(frame: Frame, crop: Crop | undefined): number {
  const r = maskImageRect(frame, crop);
  return Math.max(r.width / frame.width, r.height / frame.height);
}

/** Крайний масштаб ползунка маски (замер Keynote k41: шкала прямая, от вписанной до втрое большей). */
export const MAX_MASK_SCALE = 3;

/** Масштаб картинки внутри маски (ползунок режима маски) — от центра маски; меньше вписанной нельзя. */
export function scaleImageInMask(frame: Frame, crop: Crop | undefined, scale: number): Crop {
  const r = maskImageRect(frame, crop);
  const cx = frame.x + frame.width / 2;
  const cy = frame.y + frame.height / 2;
  const k = Math.max(1, scale) / imageScaleInMask(frame, crop);
  return cropForImageRect(frame, { x: cx - (cx - r.x) * k, y: cy - (cy - r.y) * k, width: r.width * k, height: r.height * k });
}

/** Обрезка, при которой картинка с размером `pixelSize` заполняет маску w×h по центру. */
export function coverCrop(w: number, h: number, pixelSize: [number, number] | undefined): Crop | undefined {
  if (!pixelSize || !pixelSize[0] || !pixelSize[1]) return undefined;
  const mask = w / h;
  const pic = pixelSize[0] / pixelSize[1];
  if (Math.abs(mask - pic) < 1e-6) return undefined;
  if (pic > mask) {
    const side = round((1 - mask / pic) / 2);
    return { left: side, top: 0, right: side, bottom: 0 };
  }
  const side = round((1 - pic / mask) / 2);
  return { left: 0, top: side, right: 0, bottom: side };
}

/** «Заменить»: новая картинка в той же рамке (маске) и с тем же стилем;
 *  Мгновенная альфа относилась к цветам прежнего файла и сбрасывается. */
export function replacedImage(o: SlideObject, info: MediaInfo, path?: string): SlideObject {
  return withImage(o, (img) => ({
    ...img,
    media: info.id,
    fileName: path ? fileNameOf(path) : undefined,
    crop: coverCrop(o.frame.width, o.frame.height, info.pixelSize),
    alphaCuts: undefined,
    originalMedia: undefined,
  }));
}

// ---------- «Удалить фон»

/** Вырез ставится вместо файла; исходный помнится для «Сбросить фон»
 *  (при повторном удалении — самый первый). Мгновенная альфа остаётся. */
export const withBackgroundRemoved = (o: SlideObject, cut: MediaId): SlideObject =>
  withImage(o, (img) => ({ ...img, media: cut, originalMedia: img.originalMedia ?? img.media }));

/** «Сбросить фон»: вернуть исходный файл. Фон не удалялся — объект тот же. */
export function withBackgroundRestored(o: SlideObject): SlideObject {
  if (o.content.type !== "image" || !o.content.originalMedia) return o;
  return withImage(o, ({ originalMedia, ...img }) => ({ ...img, media: originalMedia! }));
}

// ---------- Мгновенная альфа

/** Точка в рамке объекта (без поворота, от левого верхнего угла рамки) →
 *  доли исходной картинки: с учётом маски и отражения. */
export function alphaCutAt(o: SlideObject, local: { x: number; y: number }): { x: number; y: number } {
  const img = o.content.type === "image" ? o.content : null;
  const { width: w, height: h } = o.frame;
  const lx = o.flipHorizontal ? w - local.x : local.x;
  const ly = o.flipVertical ? h - local.y : local.y;
  const r = maskImageRect({ ...o.frame, x: 0, y: 0 }, img?.crop);
  const clamp = (v: number) => round(Math.min(1, Math.max(0, v)));
  return { x: clamp((lx - r.x) / r.width), y: clamp((ly - r.y) / r.height) };
}

/** Допуск по длине протяжки мышью в точках экрана: щелчок — 10 %. */
export const toleranceForDrag = (distance: number) => Math.min(1, 0.1 + Math.max(0, distance) / 250);

export const withAlphaCut = (o: SlideObject, cut: AlphaCut) => withImage(o, (img) => ({ ...img, alphaCuts: [...(img.alphaCuts ?? []), cut] }));

/** Заменить последний щелчок (пока тянут мышью — допуск растёт). */
export const withLastAlphaCut = (o: SlideObject, cut: AlphaCut) =>
  withImage(o, (img) => ({ ...img, alphaCuts: [...(img.alphaCuts ?? []).slice(0, -1), cut] }));

export const withoutAlpha = (o: SlideObject) => withImage(o, (img) => ({ ...img, alphaCuts: undefined }));
