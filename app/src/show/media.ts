// Чистая логика воспроизведения видео и аудио во время показа:
// какие медиа играют на каком шаге слайда, перенос «Играть на нескольких слайдах»
// и шаг цикла с учётом обрезки и повтора. Без DOM.
import type { Frame } from "../bindings/Frame";
import type { MediaRepeat } from "../bindings/MediaRepeat";
import type { ObjectId, Slide } from "../core/types";
import { isMediaPlaybackEffect, type ClickStep, type SlideSchedule } from "./schedule";

export interface SlideMediaSpec {
  objectId: ObjectId;
  kind: "video" | "audio";
  media: string;
  frame: Frame;
  opacity: number;
  flipHorizontal: boolean;
  flipVertical: boolean;
  volume: number;
  playAcrossSlides: boolean;
  repeat: MediaRepeat;
  trimStartMs: number;
  trimEndMs?: number;
  durationMs?: number;
  strokeWidth?: number;
}

export type MediaPlayState = "idle" | "playing" | "stopped";

export interface MediaStepAction {
  objectId: ObjectId;
  action: "start" | "stop";
  delayMs: number;
}

export interface ActiveMediaTrack {
  /** Ключ дорожки (например `${originSlide}:${objectId}`). */
  key: string;
  objectId: ObjectId;
  kind: "video" | "audio";
  media: string;
  originSlide: number;
  playAcrossSlides: boolean;
  currentTimeS: number;
  direction: 1 | -1;
  playing: boolean;
}

export interface SlideMediaTransition {
  /** Ключи аудиодорожек с «Играть на нескольких слайдах», которые продолжают звучать. */
  keepAudioKeys: Set<string>;
  /** Для видео нового слайда (objectId) — стартовая точка, переданная с предыдущего слайда. */
  videoHandoff: Map<ObjectId, { currentTimeS: number; direction: 1 | -1 }>;
}

export type PlaybackStep =
  | { kind: "continue" }
  | { kind: "stop"; seekS: number }
  | { kind: "loop"; seekS: number; direction: 1 }
  | { kind: "reverse"; direction: -1 }
  | { kind: "forward"; seekS: number; direction: 1 };

/** Отступ <video> внутрь на половину толщины обводки, чтобы рамка стиля не перекрывалась при воспроизведении. */
export function videoStrokeInset(width: number, height: number, strokeWidth?: number): number {
  if (!strokeWidth || strokeWidth <= 0) return 0;
  return Math.min(Math.min(width, height) / 4, strokeWidth / 2);
}

export function extractSlideMedia(slide: Slide): SlideMediaSpec[] {
  const out: SlideMediaSpec[] = [];
  for (const obj of slide.objects) {
    const c = obj.content;
    if (c.type !== "video" && c.type !== "audio") continue;
    out.push({
      objectId: obj.id,
      kind: c.type,
      media: c.media,
      frame: obj.frame,
      opacity: obj.opacity,
      flipHorizontal: obj.flipHorizontal,
      flipVertical: obj.flipVertical,
      volume: Math.max(0, Math.min(1, c.volume)),
      playAcrossSlides: c.playAcrossSlides,
      repeat: c.repeat,
      trimStartMs: c.trimStartMs,
      trimEndMs: c.trimEndMs,
      durationMs: c.durationMs,
      strokeWidth: c.type === "video" ? c.stroke?.width : undefined,
    });
  }
  return out;
}

export function hasExplicitMediaStart(slide: Slide, objectId: ObjectId): boolean {
  return slide.builds.some(
    (b) => b.object === objectId && (b.effect.type === "startMovie" || b.effect.type === "startAudio"),
  );
}

/** Состояние каждого видео/аудио на слайде после того, как сыграно `stepsDone` шагов. */
export function mediaStateAfter(slide: Slide, schedule: SlideSchedule, stepsDone: number): Map<ObjectId, MediaPlayState> {
  const mediaList = extractSlideMedia(slide);
  const states = new Map<ObjectId, MediaPlayState>();

  for (const m of mediaList) {
    states.set(m.objectId, "idle");
  }

  for (const step of schedule.steps.slice(0, stepsDone)) {
    const ordered = [...step.animations].sort((x, y) => x.startMs + x.durationMs - (y.startMs + y.durationMs));
    for (const a of ordered) {
      const id = a.target.object;
      if (!states.has(id)) continue;
      if (a.effect.type === "startMovie" || a.effect.type === "startAudio") {
        states.set(id, "playing");
      } else if (a.effect.type === "stopMovie" || a.effect.type === "stopAudio") {
        states.set(id, "stopped");
      } else if (!isMediaPlaybackEffect(a.effect) && a.phase === "out") {
        states.set(id, "stopped");
      }
    }
  }

  return states;
}

/** Действия запуска/остановки медиа, которые происходят на конкретном шаге `step`. */
export function mediaEventsInStep(slide: Slide, step: ClickStep): MediaStepAction[] {
  const specs = new Map(extractSlideMedia(slide).map((m) => [m.objectId, m]));
  const actions: MediaStepAction[] = [];
  for (const a of step.animations) {
    const spec = specs.get(a.target.object);
    if (!spec) continue;
    if (a.effect.type === "startMovie" || a.effect.type === "startAudio") {
      actions.push({ objectId: spec.objectId, action: "start", delayMs: Math.max(0, a.startMs) });
    } else if (a.effect.type === "stopMovie" || a.effect.type === "stopAudio") {
      actions.push({ objectId: spec.objectId, action: "stop", delayMs: Math.max(0, a.startMs) });
    } else if (!isMediaPlaybackEffect(a.effect) && a.phase === "out") {
      actions.push({ objectId: spec.objectId, action: "stop", delayMs: Math.max(0, a.startMs) });
    }
  }
  return actions.sort((x, y) => x.delayMs - y.delayMs);
}

/**
 * Перенос медиа при смене слайда (`fromSlide` → `toSlide`):
 * - аудио с `playAcrossSlides` продолжает звучать, пока показ движется вперёд (и слайд дальше исходного);
 * - видео с `playAcrossSlides` бесшовно передаёт позицию `currentTimeS` на видео с тем же `media` на следующем слайде.
 */
export function planSlideMediaTransition(
  fromSlide: number | null,
  toSlide: number,
  nextSlide: Slide,
  active: readonly ActiveMediaTrack[],
): SlideMediaTransition {
  const keepAudioKeys = new Set<string>();
  const videoHandoff = new Map<ObjectId, { currentTimeS: number; direction: 1 | -1 }>();
  if (fromSlide === null) return { keepAudioKeys, videoHandoff };

  const forward = toSlide > fromSlide;
  const nextMedia = extractSlideMedia(nextSlide);

  for (const track of active) {
    if (!track.playAcrossSlides || !track.playing) continue;
    if (track.kind === "audio") {
      if (toSlide > track.originSlide && forward) {
        keepAudioKeys.add(track.key);
      }
    } else if (track.kind === "video" && forward) {
      const target = nextMedia.find((m) => m.kind === "video" && m.media === track.media && !videoHandoff.has(m.objectId));
      if (target) {
        videoHandoff.set(target.objectId, { currentTimeS: track.currentTimeS, direction: track.direction });
      }
    }
  }

  return { keepAudioKeys, videoHandoff };
}

/** Что делать плееру при достижении границы обрезки с учётом режима повтора. */
export function nextPlaybackAction(
  currentS: number,
  startS: number,
  endS: number | null,
  repeat: MediaRepeat,
  direction: 1 | -1,
  ended = false,
): PlaybackStep {
  if (direction === 1 && (ended || (endS !== null && currentS >= endS - 0.03))) {
    if (repeat === "loop") return { kind: "loop", seekS: startS, direction: 1 };
    if (repeat === "loopBackAndForth") return { kind: "reverse", direction: -1 };
    return { kind: "stop", seekS: endS ?? currentS };
  }
  if (direction === -1 && currentS <= startS + 0.01) {
    if (repeat === "loopBackAndForth") return { kind: "forward", seekS: startS, direction: 1 };
    return { kind: "stop", seekS: startS };
  }
  return { kind: "continue" };
}
