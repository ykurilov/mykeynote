// Куда ведёт щелчок, «назад», номер слайда и клавиши. Чистые функции.
import type { ObjectLink } from "../bindings/ObjectLink";
import type { ShowSettings } from "../bindings/ShowSettings";
import type { Transition } from "../bindings/Transition";
import type { Slide } from "../core/types";
import { buildSchedule, type SlideSchedule } from "./schedule";

export interface ShowDeck {
  slides: Slide[];
  schedules: SlideSchedule[];
  /** «Настройки слайд-шоу» и «Тип презентации» документа. */
  settings: ShowSettings;
}

export const DEFAULT_SHOW_SETTINGS: ShowSettings = { autoplayOnOpen: false, loopShow: false, kind: { type: "normal" }, soundtrack: { mode: "off", volume: 1, tracks: [] } };

/** Позиция показа: индекс в полном списке слайдов и сколько шагов сыграно. */
export interface ShowPosition {
  slide: number;
  step: number;
}

export type ShowMove =
  | { kind: "build"; to: ShowPosition; step: number }
  | { kind: "slide"; to: ShowPosition; transition?: Transition }
  | { kind: "jump"; to: ShowPosition }
  | { kind: "end" }
  | { kind: "none" };

export function makeDeck(slides: Slide[], settings: ShowSettings = DEFAULT_SHOW_SETTINGS): ShowDeck {
  return { slides, schedules: slides.map(buildSchedule), settings };
}

const shown = (deck: ShowDeck, i: number) => i >= 0 && i < deck.slides.length && !deck.slides[i].skipped;

function nextShown(deck: ShowDeck, from: number): number | null {
  for (let i = from; i < deck.slides.length; i++) if (shown(deck, i)) return i;
  return null;
}

function prevShown(deck: ShowDeck, from: number): number | null {
  for (let i = from; i >= 0; i--) if (shown(deck, i)) return i;
  return null;
}

/** Первая позиция показа начиная со слайда `from` (пропущенные минуются). */
export function startAt(deck: ShowDeck, from: number): ShowPosition | null {
  const i = nextShown(deck, Math.max(0, from)) ?? prevShown(deck, from);
  return i === null ? null : { slide: i, step: 0 };
}

export function next(deck: ShowDeck, pos: ShowPosition): ShowMove {
  const steps = deck.schedules[pos.slide]?.steps.length ?? 0;
  if (pos.step < steps) return { kind: "build", to: { slide: pos.slide, step: pos.step + 1 }, step: pos.step };
  const j = slideAfter(deck, pos.slide);
  if (j === null) return { kind: "end" };
  return { kind: "slide", to: { slide: j, step: 0 }, transition: deck.slides[pos.slide].transition };
}

/** Куда уводит переход слайда `from` (по полному списку): следующий показываемый,
 *  у последнего — первый при повторе показа; `null` — уходить некуда. */
export function slideAfterLeaving(slides: Slide[], from: number, loopShow: boolean): number | null {
  const j = slideAfter({ slides, schedules: [], settings: { ...DEFAULT_SHOW_SETTINGS, loopShow } }, from);
  return j === from ? null : j;
}

/** Уголок перехода на миниатюре, как у Keynote (K92): у показываемого слайда с переходом — и у последнего без повтора. */
export function hasTransitionBadge(slides: Slide[], i: number): boolean {
  return !!slides[i]?.transition && !slides[i].skipped;
}

/** Слайд после `from`; в конце показа — первый показываемый, если включён повтор. */
function slideAfter(deck: ShowDeck, from: number): number | null {
  return nextShown(deck, from + 1) ?? (deck.settings.loopShow ? nextShown(deck, 0) : null);
}

export function prev(deck: ShowDeck, pos: ShowPosition): ShowMove {
  const resting = deck.schedules[pos.slide]?.steps[0]?.auto ? 1 : 0;
  if (pos.step > resting) return { kind: "jump", to: { slide: pos.slide, step: pos.step - 1 } };
  const k = prevShown(deck, pos.slide - 1);
  if (k === null) return { kind: "none" };
  return { kind: "jump", to: { slide: k, step: deck.schedules[k].steps.length } };
}

/** Номер слайда (с 1, по полному списку). Пропущенный — к следующему показываемому. */
export function goToNumber(deck: ShowDeck, n: number): ShowMove {
  const index = Math.min(Math.max(n - 1, 0), deck.slides.length - 1);
  const to = startAt(deck, index);
  return to ? { kind: "jump", to } : { kind: "none" };
}

export function firstMove(deck: ShowDeck): ShowMove {
  return goToNumber(deck, 1);
}

export function lastMove(deck: ShowDeck): ShowMove {
  const k = prevShown(deck, deck.slides.length - 1);
  return k === null ? { kind: "none" } : { kind: "jump", to: { slide: k, step: 0 } };
}

/**
 * Через сколько мс перейти дальше самому. Автоматический переход слайда —
 * по его задержке; «Автовоспроизведение» — по общим задержкам сборки и перехода.
 */
export function autoAdvanceDelay(deck: ShowDeck, pos: ShowPosition): number | null {
  const kind = deck.settings.kind;
  const selfPlaying = kind.type === "selfPlaying" ? kind : null;
  if (pos.step < (deck.schedules[pos.slide]?.steps.length ?? 0)) return selfPlaying ? selfPlaying.buildDelayMs : null;
  const j = slideAfter(deck, pos.slide);
  if (j === null) return null;
  const trigger = deck.slides[pos.slide].transition?.trigger;
  if (trigger?.type === "automatic") return trigger.delayMs;
  return selfPlaying ? selfPlaying.transitionDelayMs : null;
}

/** «Только ссылки»: щелчок, стрелки и номер слайда не листают; выйти из показа можно всегда. */
export function isActionAllowed(deck: ShowDeck, action: NavAction): boolean {
  return action === "end" || deck.settings.kind.type !== "linksOnly";
}

/** Через сколько мс бездействия показ начнётся сначала; `null` — не перезапускать. */
export function idleRestartMs(settings: ShowSettings): number | null {
  const s = settings.restartAfterIdleS;
  return s && s > 0 ? s * 1000 : null;
}

export type KeyAction = "next" | "prev" | "end" | "first" | "last" | { goTo: number } | null;

/** Ход показа как в Keynote: кроме щелчка — к слайду целиком, без анимации, назад по истории. */
export type NavAction = Exclude<KeyAction, null> | "nextSlide" | "prevSlide" | "skipNext" | "back";


/** К следующему показываемому слайду, минуя оставшиеся анимации текущего; с переходом текущего. */
export function nextSlideMove(deck: ShowDeck, pos: ShowPosition): ShowMove {
  const j = slideAfter(deck, pos.slide);
  if (j === null) return { kind: "end" };
  return { kind: "slide", to: { slide: j, step: 0 }, transition: deck.slides[pos.slide].transition };
}

/** К началу текущего слайда, если анимации уже шли; иначе к началу предыдущего. */
export function prevSlideMove(deck: ShowDeck, pos: ShowPosition): ShowMove {
  const resting = deck.schedules[pos.slide]?.steps[0]?.auto ? 1 : 0;
  if (pos.step > resting) return { kind: "jump", to: { slide: pos.slide, step: 0 } };
  const k = prevShown(deck, pos.slide - 1);
  return k === null ? { kind: "none" } : { kind: "jump", to: { slide: k, step: 0 } };
}

/** Тот же шаг, что и щелчок, но сразу — без анимации и перехода. */
export function skipMove(deck: ShowDeck, pos: ShowPosition): ShowMove {
  const m = next(deck, pos);
  return m.kind === "build" || m.kind === "slide" ? { kind: "jump", to: m.to } : m;
}

/** Запомнить показанный слайд; повтор подряд не добавляется. */
export function visitSlide<T>(history: T[], slide: T): T[] {
  return history[history.length - 1] === slide ? history : [...history, slide].slice(-200);
}

/** Z: назад к прошлому просмотренному слайду. */
export function backInHistory<T>(history: T[]): { slide: T | null; history: T[] } {
  if (history.length < 2) return { slide: null, history };
  const rest = history.slice(0, -1);
  return { slide: rest[rest.length - 1], history: rest };
}

/**
 * Щелчок по объекту со ссылкой. «Последний просмотренный слайд» — «back»: его ведёт история показа.
 * Ссылка на конкретный слайд открывает его, даже пропущенный: так в Keynote делают скрытые слайды.
 */
export function linkMove(deck: ShowDeck, pos: ShowPosition, link: ObjectLink): ShowMove | "back" {
  switch (link.type) {
    case "nextSlide":
      return nextSlideMove(deck, pos);
    case "previousSlide": {
      const k = prevShown(deck, pos.slide - 1);
      return k === null ? { kind: "none" } : { kind: "jump", to: { slide: k, step: 0 } };
    }
    case "firstSlide":
      return firstMove(deck);
    case "lastSlide":
      return lastMove(deck);
    case "lastViewedSlide":
      return "back";
    case "slide": {
      const i = deck.slides.findIndex((s) => s.id === link.slide);
      return i < 0 ? { kind: "none" } : { kind: "jump", to: { slide: i, step: 0 } };
    }
    case "endShow":
      return { kind: "end" };
    case "webPage":
    case "email":
    case "phone":
      // Сайт, письмо и звонок открывает система, слайд остаётся.
      return { kind: "none" };
  }
}
