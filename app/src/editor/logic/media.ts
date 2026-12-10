// Чистая логика видео и аудио на слайдах: форматы, создание объектов,
// URL медиапротокола, форматирование/разбор таймкодов и обрезки.
import type { MediaInfo } from "../../bindings/MediaInfo";
import type { Size } from "../../bindings/Size";
import type { SlideObject } from "../../bindings/SlideObject";
import type { Point } from "./geometry";
import { newObjectId } from "./objects";

/** Форматы картинок, поддерживаемые редактором (HEIC, AVIF, BMP, JP2, TIFF, PDF переводятся при вставке). */
export const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg", "gif", "webp", "svg", "tif", "tiff", "bmp", "heic", "heif", "avif", "jp2", "pdf"];
/** Видеоформаты, поддерживаемые редактором (несовместимые перекодируются в H.264 на macOS). */
export const VIDEO_EXTENSIONS = ["mp4", "mov", "m4v", "3gp", "mpg", "mpeg"] as const;
/** Аудиоформаты, поддерживаемые редактором (CAF/FLAC/AIFF перекодируются в M4A на macOS). */
export const AUDIO_EXTENSIONS = ["mp3", "m4a", "aac", "wav", "aif", "aiff", "caf", "flac"] as const;

export const ALL_MEDIA_EXTENSIONS = [...IMAGE_EXTENSIONS, ...VIDEO_EXTENSIONS, ...AUDIO_EXTENSIONS];

export type MediaKind = "image" | "video" | "audio" | "unsupported";

export function fileExtension(path: string): string {
  const base = path.split(/[\\/]/).pop() ?? "";
  const dot = base.lastIndexOf(".");
  return dot > 0 ? base.slice(dot + 1).toLowerCase() : "";
}

export function fileBaseName(path: string): string | undefined {
  const name = path.split(/[\\/]/).pop();
  return name || undefined;
}

export function classifyMediaPath(path: string): MediaKind {
  const ext = fileExtension(path);
  if (IMAGE_EXTENSIONS.includes(ext)) return "image";
  if ((VIDEO_EXTENSIONS as readonly string[]).includes(ext)) return "video";
  if ((AUDIO_EXTENSIONS as readonly string[]).includes(ext)) return "audio";
  return "unsupported";
}

export function mediaSrcUrl(doc: string, mediaId: string): string {
  return `mkmedia://localhost/${encodeURIComponent(doc)}/${encodeURIComponent(mediaId)}`;
}

/** Сторона круглого значка аудио на слайде, как в Keynote 14 (~6,6 % ширины слайда: 127 пт на 1920 пт). */
export function audioBadgeSide(slide: Size): number {
  return Math.max(36, Math.round(slide.width * 0.066));
}

export function fitVideoFrame(slide: Size, pixelSize?: [number, number], at?: Point): SlideObject["frame"] {
  const [pw, ph] = pixelSize && pixelSize[0] > 0 && pixelSize[1] > 0 ? pixelSize : [1280, 720];
  const scale = Math.min(1, slide.width / pw, slide.height / ph);
  const width = Math.round(pw * scale);
  const height = Math.round(ph * scale);
  const c = at ?? { x: slide.width / 2, y: slide.height / 2 };
  return {
    x: Math.round(c.x - width / 2),
    y: Math.round(c.y - height / 2),
    width,
    height,
    rotation: 0,
  };
}

export function newVideoObject(info: MediaInfo, slide: Size, poster?: MediaInfo, filePath?: string, at?: Point): SlideObject {
  return {
    id: newObjectId(),
    frame: fitVideoFrame(slide, info.pixelSize, at),
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: true,
    content: {
      type: "video",
      media: info.id,
      ...(poster ? { poster: poster.id } : {}),
      posterTimeMs: 0,
      ...(info.durationMs !== undefined ? { durationMs: info.durationMs } : {}),
      volume: 1,
      playAcrossSlides: false,
      repeat: "none",
      trimStartMs: 0,
      ...(filePath && fileBaseName(filePath) ? { fileName: fileBaseName(filePath) } : {}),
      description: "",
    },
  };
}

export function newAudioObject(info: MediaInfo, slide: Size, filePath?: string, at?: Point): SlideObject {
  const side = audioBadgeSide(slide);
  const c = at ?? { x: slide.width / 2, y: slide.height / 2 };
  return {
    id: newObjectId(),
    frame: {
      x: Math.round(c.x - side / 2),
      y: Math.round(c.y - side / 2),
      width: side,
      height: side,
      rotation: 0,
    },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: false,
    content: {
      type: "audio",
      media: info.id,
      ...(info.durationMs !== undefined ? { durationMs: info.durationMs } : {}),
      volume: 1,
      playAcrossSlides: false,
      repeat: "none",
      trimStartMs: 0,
      ...(filePath && fileBaseName(filePath) ? { fileName: fileBaseName(filePath) } : {}),
      description: "",
    },
  };
}

/** Таймкод, как в Keynote («Обрезка» и «Заставка»): `00:00:03,975`. */
export function formatMediaTime(ms: number): string {
  const clamped = Math.max(0, Math.round(Number.isFinite(ms) ? ms : 0));
  const hours = Math.floor(clamped / 3_600_000);
  const minutes = Math.floor((clamped % 3_600_000) / 60_000);
  const seconds = Math.floor((clamped % 60_000) / 1000);
  const millis = clamped % 1000;
  const p2 = (n: number) => String(n).padStart(2, "0");
  const p3 = (n: number) => String(n).padStart(3, "0");
  return `${p2(hours)}:${p2(minutes)}:${p2(seconds)},${p3(millis)}`;
}

/** Короткое время для мини-плеера: `0:04` или `1:02:15`. */
export function formatShortTime(ms: number): string {
  const totalSec = Math.max(0, Math.floor((Number.isFinite(ms) ? ms : 0) / 1000));
  const h = Math.floor(totalSec / 3600);
  const m = Math.floor((totalSec % 3600) / 60);
  const s = totalSec % 60;
  const p2 = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${p2(m)}:${p2(s)}` : `${m}:${p2(s)}`;
}

/** Разбор таймкода `HH:MM:SS,mmm`, `MM:SS.mmm`, `SS,mmm` или секунд → миллисекунды. */
export function parseMediaTime(raw: string): number | null {
  const s = raw.trim().replace(",", ".");
  if (!s) return null;
  const parts = s.split(":");
  if (parts.length > 3) return null;
  const sec = Number(parts[parts.length - 1]);
  if (!Number.isFinite(sec) || sec < 0) return null;
  let total = sec;
  if (parts.length >= 2) {
    const min = Number(parts[parts.length - 2]);
    if (!Number.isInteger(min) || min < 0) return null;
    total += min * 60;
  }
  if (parts.length === 3) {
    const hr = Number(parts[0]);
    if (!Number.isInteger(hr) || hr < 0) return null;
    total += hr * 3600;
  }
  return Math.round(total * 1000);
}

/** Действующий отрезок воспроизведения в секундах с учётом обрезки. */
export function effectiveTrimSeconds(durationMs: number | undefined, trimStartMs: number, trimEndMs: number | undefined): { startS: number; endS: number | null } {
  const startMs = Math.max(0, trimStartMs);
  const rawEnd = trimEndMs ?? durationMs;
  if (rawEnd === undefined) return { startS: startMs / 1000, endS: null };
  const clampedEnd = Math.max(startMs, rawEnd);
  return { startS: startMs / 1000, endS: clampedEnd / 1000 };
}

export function mediaFileLabel(fileName: string | undefined, mime: string | undefined, kind: "video" | "audio"): string {
  if (fileName) return fileName;
  const ext = mime?.split("/")[1]?.replace("quicktime", "mov").replace("x-m4v", "m4v").replace("mpeg", "mp3").replace("mp4", kind === "video" ? "mp4" : "m4a");
  return `${kind === "video" ? "Фильм" : "Аудио"}${ext ? `.${ext}` : ""}`;
}
