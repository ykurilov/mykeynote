// Запись показа, как «Записать слайд-шоу» в Keynote: ход показа по времени
// (голос пишется рядом) и его проигрывание. Чистые функции.
import type { RecordingEvent } from "../bindings/RecordingEvent";
import type { ShowRecording } from "../bindings/ShowRecording";
import type { SlideId } from "../core/types";
import { next, type ShowDeck, type ShowPosition } from "./navigation";

/** Запомнить, что на экране с момента `atMs`; повтор того же не пишется. */
export function recordPosition(events: RecordingEvent[], atMs: number, slide: SlideId, step: number): RecordingEvent[] {
  const last = events[events.length - 1];
  if (last && last.slide === slide && last.step === step) return events;
  const event = { atMs, slide, step };
  if (last && last.atMs >= atMs) return [...events.slice(0, -1), event];
  return [...events, event];
}

/** Готовая запись: длина не короче последнего события; голос — медиафайл документа. */
export function finishRecording(events: RecordingEvent[], durationMs: number, audio?: string): ShowRecording {
  const last = events[events.length - 1]?.atMs ?? 0;
  const rec: ShowRecording = { durationMs: Math.max(Math.round(durationMs), last), events };
  if (audio) rec.audio = audio;
  return rec;
}

/** Что на экране в момент `ms` записи. */
export function eventAt(rec: ShowRecording, ms: number): RecordingEvent | null {
  let found: RecordingEvent | null = null;
  for (const e of rec.events) {
    if (e.atMs > ms) break;
    found = e;
  }
  return found;
}

/** Момент следующей смены после `ms`; `null` — смен больше нет. */
export function nextEventAfter(rec: ShowRecording, ms: number): number | null {
  return rec.events.find((e) => e.atMs > ms)?.atMs ?? null;
}

/** Ограничить позицию прокрутки в пределах `[0, durationMs]`. */
export function clampScrubMs(ms: number, durationMs: number): number {
  if (!Number.isFinite(ms) || durationMs <= 0) return 0;
  return Math.max(0, Math.min(Math.round(durationMs), Math.round(ms)));
}

/** Позиция показа `{ slide, step }` в момент `ms` записи (или `null`, если слайд удалён). */
export function positionAt(rec: ShowRecording, deck: ShowDeck, ms: number): ShowPosition | null {
  const ev = eventAt(rec, ms) ?? rec.events[0] ?? null;
  if (!ev) return null;
  const slide = deck.slides.findIndex((s) => s.id === ev.slide);
  if (slide < 0) return null;
  const steps = deck.schedules[slide]?.steps.length ?? 0;
  return { slide, step: Math.max(0, Math.min(ev.step, steps)) };
}

/** Отметка смены слайда на полосе прокрутки записи. */
export interface RecordingSlideMarker {
  atMs: number;
  slideIndex: number;
  slideId: SlideId;
}

/** Список моментов, когда на записи открывается новый слайд (для насечек на полосе прокрутки). */
export function slideMarkers(rec: ShowRecording, deck: ShowDeck): RecordingSlideMarker[] {
  const out: RecordingSlideMarker[] = [];
  let prevSlide: SlideId | null = null;
  for (const ev of rec.events) {
    if (ev.slide === prevSlide) continue;
    prevSlide = ev.slide;
    const slideIndex = deck.slides.findIndex((s) => s.id === ev.slide);
    if (slideIndex >= 0) out.push({ atMs: ev.atMs, slideIndex, slideId: ev.slide });
  }
  return out;
}

/** Оставить события до момента `atMs` включительно (для перезаписи с выбранного места). */
export function truncateEventsAt(events: readonly RecordingEvent[], atMs: number): RecordingEvent[] {
  const cut = Math.max(0, Math.round(atMs));
  if (cut === 0) return [];
  return events.filter((e) => e.atMs <= cut).map((e) => ({ ...e }));
}

/**
 * Перезаписать запись начиная с `fromMs` (как «Записать с выбранного места» в Keynote 14):
 * - всё до `fromMs` сохраняется;
 * - всё после `fromMs` заменяется новыми событиями `recordedEvents` (с временами `>= fromMs`);
 * - при `fromMs === 0` или отсутствии базы создаётся запись с нуля.
 */
export function spliceRecording(
  base: ShowRecording | null,
  fromMs: number,
  recordedEvents: readonly RecordingEvent[],
  totalDurationMs: number,
  audio?: string,
): ShowRecording {
  const cut = Math.max(0, Math.round(fromMs));
  let merged = base && cut > 0 ? truncateEventsAt(base.events, cut) : [];
  for (const ev of recordedEvents) {
    const at = Math.max(cut, Math.round(ev.atMs));
    merged = recordPosition(merged, at, ev.slide, ev.step);
  }
  return finishRecording(merged, Math.max(Math.round(totalDurationMs), cut), audio);
}

/** Формат времени записи на панели управления: `00:00` (или `1:02:03` свыше часа). */
export function formatRecordingTime(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(totalSec / 3600);
  const m = Math.floor((totalSec % 3600) / 60);
  const s = totalSec % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

export type PlaybackMove = { kind: "next" } | { kind: "jump"; to: ShowPosition } | { kind: "none" };

/**
 * Как дойти до события записи из текущей позиции: обычный шаг вперёд — с его
 * анимацией и переходом, остальное — сразу. Слайда больше нет — пропустить.
 */
export function playbackMove(deck: ShowDeck, from: ShowPosition, to: RecordingEvent): PlaybackMove {
  const slide = deck.slides.findIndex((s) => s.id === to.slide);
  if (slide < 0) return { kind: "none" };
  const steps = deck.schedules[slide]?.steps.length ?? 0;
  const target = { slide, step: Math.min(to.step, steps) };
  if (target.slide === from.slide && target.step === from.step) return { kind: "none" };
  const step = next(deck, from);
  if ((step.kind === "build" || step.kind === "slide") && step.to.slide === target.slide && step.to.step === target.step) return { kind: "next" };
  return { kind: "jump", to: target };
}
