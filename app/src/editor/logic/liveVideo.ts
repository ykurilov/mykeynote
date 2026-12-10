// Чистая логика объекта «Видеотрансляция» (Keynote 14.5: маски, пропорции, масштаб, создание).
import type { Frame } from "../../bindings/Frame";
import type { LiveVideoMask } from "../../bindings/LiveVideoMask";
import type { LiveVideoObject } from "../../bindings/LiveVideoObject";
import type { Size } from "../../bindings/Size";
import type { SlideObject } from "../../bindings/SlideObject";

export const DEFAULT_LIVE_VIDEO_SOURCE_NAME = "Камера по умолчанию";
export const MIN_LIVE_VIDEO_SCALE = 1;
export const MAX_LIVE_VIDEO_SCALE = 4;
export const MAX_LIVE_VIDEO_CORNER_RADIUS = 500;

export interface LiveVideoMaskOption {
  value: LiveVideoMask;
  label: string;
  aspect: number | null;
}

/** Точные 6 пунктов выпадающего меню «Маска» из Keynote 14.5. */
export const LIVE_VIDEO_MASKS: readonly LiveVideoMaskOption[] = [
  { value: "ratio16x9", label: "16:9", aspect: 16 / 9 },
  { value: "ratio4x3", label: "4:3", aspect: 4 / 3 },
  { value: "ratio2x3", label: "2:3", aspect: 2 / 3 },
  { value: "square", label: "Квадрат", aspect: 1 },
  { value: "circle", label: "Круг", aspect: 1 },
  { value: "custom", label: "Настроить", aspect: null },
];

export function liveVideoMaskAspect(mask: LiveVideoMask): number | null {
  return LIVE_VIDEO_MASKS.find((m) => m.value === mask)?.aspect ?? null;
}

export function liveVideoMaskLabel(mask: LiveVideoMask): string {
  return LIVE_VIDEO_MASKS.find((m) => m.value === mask)?.label ?? "16:9";
}

export function clampLiveVideoScale(scale: number): number {
  if (!Number.isFinite(scale)) return 1;
  return Math.min(MAX_LIVE_VIDEO_SCALE, Math.max(MIN_LIVE_VIDEO_SCALE, scale));
}

export function clampLiveVideoCornerRadius(radius: number): number {
  if (!Number.isFinite(radius) || radius < 0) return 0;
  return Math.min(MAX_LIVE_VIDEO_CORNER_RADIUS, radius);
}

/** Подогнать рамку под новое соотношение маски с сохранением центра, вписывая в текущие габариты (как маска Keynote). */
export function resizeFrameForMask(frame: Frame, mask: LiveVideoMask): Frame {
  const ratio = liveVideoMaskAspect(mask);
  if (ratio === null || ratio <= 0) return frame;
  const cx = frame.x + frame.width / 2;
  const cy = frame.y + frame.height / 2;
  const curAspect = frame.width / Math.max(1, frame.height);
  let newW: number;
  let newH: number;
  if (curAspect > ratio) {
    // Сужаем по ширине, сохраняя высоту (16:9 → 4:3 / Квадрат / Круг / 2:3 — диаметр круга равен высоте).
    newH = Math.max(40, Math.round(frame.height));
    newW = Math.max(40, Math.round(newH * ratio));
  } else {
    // Сужаем по высоте, сохраняя ширину.
    newW = Math.max(40, Math.round(frame.width));
    newH = Math.max(40, Math.round(newW / ratio));
  }
  return {
    ...frame,
    x: Math.round(cx - newW / 2),
    y: Math.round(cy - newH / 2),
    width: newW,
    height: newH,
  };
}

/** Применить новую маску к объекту «Видеотрансляция»: обновляет маску, рамку и lockAspect. */
export function applyLiveVideoMask(obj: SlideObject, mask: LiveVideoMask): SlideObject {
  if (obj.content.type !== "liveVideo") return obj;
  return {
    ...obj,
    frame: resizeFrameForMask(obj.frame, mask),
    lockAspect: mask !== "custom",
    content: { ...obj.content, mask },
  };
}

/** Создать новый объект «Видеотрансляция» по центру слайда (16:9, как в Keynote 14.5). */
export function createLiveVideoObject(
  slide: Size,
  opts?: { deviceId?: string; sourceName?: string },
): SlideObject {
  const aspect = 16 / 9;
  const bw = slide.width * 0.673;
  const bh = slide.height * 0.673;
  const width = bw / bh > aspect ? Math.round(bh * aspect) : Math.round(bw);
  const height = bw / bh > aspect ? Math.round(bh) : Math.round(bw / aspect);
  const content: LiveVideoObject = {
    ...(opts?.deviceId ? { deviceId: opts.deviceId } : {}),
    ...(opts?.sourceName ? { sourceName: opts.sourceName } : {}),
    scale: 1,
    mask: "ratio16x9",
    cornerRadius: 0,
    description: "",
  };
  const id =
    typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
      ? `o-${crypto.randomUUID().slice(0, 8)}`
      : `o-${Math.random().toString(36).slice(2, 10)}`;
  return {
    id,
    frame: {
      x: Math.round((slide.width - width) / 2),
      y: Math.round((slide.height - height) / 2),
      width,
      height,
      rotation: 0,
    },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: true,
    content: { type: "liveVideo", ...content },
  };
}

/** Подпись источника для карточки и инспектора. */
export function liveVideoSourceTitle(lv: Pick<LiveVideoObject, "sourceName">): string {
  const t = lv.sourceName?.trim();
  return t ? t : DEFAULT_LIVE_VIDEO_SOURCE_NAME;
}
