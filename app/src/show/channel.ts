// Связь окна показа и окна докладчика (события Tauri между окнами).
import { emit, listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { MediaRepeat } from "../bindings/MediaRepeat";
import type { Slide, SlideId } from "../core/types";
import type { LocalCommand } from "./keys";
import type { NavAction as Move, ShowPosition } from "./navigation";

/** Состояние видео/аудио на текущем слайде показа — для синхронизации окна докладчика. */
export interface ShowMediaSync {
  slide: number;
  objectId: string;
  kind: "video" | "audio";
  media: string;
  playing: boolean;
  hasPlayed: boolean;
  currentTimeS: number;
  /** Время снимка (мс с эпохи) для компенсации задержки доставки события. */
  updatedAt: number;
  trimStartMs: number;
  trimEndMs?: number;
  repeat: MediaRepeat;
  direction: 1 | -1;
}

export interface ShowState {
  position: ShowPosition | null;
  /** Id слайда на экране: номер в `position` — по колоде показа, у окна докладчика он может быть другим. */
  slideId?: SlideId | null;
  ended: boolean;
  /** Когда начался показ (мс с эпохи) — для таймера докладчика. */
  startedAt: number;
  /** Идёт переход или анимация — индикатор готовности красный. */
  busy?: boolean;
  /** Пауза: чёрный, белый экран или замерший слайд. */
  paused?: "black" | "white" | "freeze" | null;
  /** Состояние видео и аудио на текущем слайде (и сквозного аудио). */
  media?: ShowMediaSync[];
}

/** Что докладчик просит у окна показа: ход показа, прыжок на шаг/слайд или пауза, указатель, номер слайда. */
export type ShowRequest =
  | Move
  | { jump: ShowPosition; slideId?: SlideId }
  | Extract<LocalCommand, { pause: unknown } | "resume" | "pointer" | "slideNumber">;

const STATE = "show-state";
const NAV = "show-nav";
const HELLO = "show-hello";

export const publishState = (s: ShowState) => emit(STATE, s);
export const onState = (f: (s: ShowState) => void): Promise<UnlistenFn> => listen<ShowState>(STATE, (e) => f(e.payload));
export const sendNav = (a: ShowRequest) => emit(NAV, a);
export const onNav = (f: (a: ShowRequest) => void): Promise<UnlistenFn> => listen<ShowRequest>(NAV, (e) => f(e.payload));
/** Докладчик открылся и просит текущее состояние. */
export const sayHello = () => emit(HELLO, null);
export const onHello = (f: () => void): Promise<UnlistenFn> => listen(HELLO, () => f());

/** Клавиша докладчика нажата в окне показа (R, U, D, ⌘+, ⌘−, «-»): выполнить в окне докладчика. */
export type PresenterRequest = "resetTimer" | "navigator" | "notesUp" | "notesDown" | "fontUp" | "fontDown";
const PRESENTER = "show-presenter";
export const sendPresenter = (r: PresenterRequest) => emit(PRESENTER, r);
export const onPresenter = (f: (r: PresenterRequest) => void): Promise<UnlistenFn> => listen<PresenterRequest>(PRESENTER, (e) => f(e.payload));

/** Текущий слайд, каким его заморозило окно показа: докладчик, открытый посреди показа, берёт его, а не живой документ. */
export interface FrozenSlide {
  slide: Slide;
  svg: string;
  /** Id слайдов, что шли перед ним в показе: удалённый из документа встаёт за ними. */
  before: SlideId[];
}
const FROZEN = "show-frozen";
export const publishFrozen = (f: FrozenSlide) => emit(FROZEN, f);
export const onFrozen = (f: (s: FrozenSlide) => void): Promise<UnlistenFn> => listen<FrozenSlide>(FROZEN, (e) => f(e.payload));
