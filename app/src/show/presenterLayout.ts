// Что видно в окне докладчика («Параметры экрана», как в Keynote).
// Это настройка приложения, а не документа: хранится в localStorage.

import { clampNavWidth, NAV_DEFAULT_WIDTH } from "./presenterSplit";

export interface PresenterLayout {
  current: boolean;
  next: boolean;
  notes: boolean;
  clock: boolean;
  timer: boolean;
  /** «Сигнал готовности продолжить»: красная полоса, пока идёт анимация, зелёная — можно дальше. */
  ready: boolean;
  timerMode: "elapsed" | "remaining";
  /** Длительность для «Осталось», минуты. */
  timerMinutes: number;
  navigator: boolean;
  /** Размер шрифта заметок, множитель (⌘+ / ⌘−). */
  notesScale: number;
  /** Ширина навигатора «В окне», точки; запоминается, как у Keynote. */
  navWidth?: number;
  /** «Инвертировать цвета» заметок: тёмный текст на светлом. */
  notesInverted: boolean;
  /** «Показать анимации и видео»: видео на текущем слайде идёт вместе с показом. */
  motion: boolean;
  /** «Всегда показывать видеотрансляцию» (флажок Keynote; своей видеотрансляции у нас нет). */
  videoFeed: boolean;
  /** Места блоков, расставленные вручную в «Настройке экрана докладчика»; null — «Автоматический макет». */
  boxes: PresenterBoxes | null;
}

/** Блок экрана докладчика: доли ширины и высоты экрана. */
export interface PresenterBox {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type PresenterBoxKey = "current" | "next" | "notes";
export type PresenterBoxes = Record<PresenterBoxKey, PresenterBox>;

export const DEFAULT_LAYOUT: PresenterLayout = {
  current: true,
  next: true,
  notes: false,
  clock: true,
  timer: false,
  ready: true,
  timerMode: "elapsed",
  timerMinutes: 0,
  navigator: false,
  notesScale: 1,
  notesInverted: false,
  motion: true,
  videoFeed: false,
  boxes: null,
};

/**
 * Экран докладчика «В окне» у Keynote 14.5 (замер 04.12): навигатор открыт, вверху только таймер
 * с точкой готовности, заметки всегда видны, часов и инверсии нет. Свой набор, своя память.
 */
export const WINDOW_LAYOUT: PresenterLayout = { ...DEFAULT_LAYOUT, navWidth: NAV_DEFAULT_WIDTH, notes: true, timer: true, navigator: true, clock: false, ready: false };

const KEY = "mykeynote.presenterLayout";
const WINDOW_KEY = "mykeynote.presenterWindowLayout";
const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
const NOTES_SCALE_MIN = 0.5;
const NOTES_SCALE_MAX = 3;

/** Кегль заметок «В окне» при множителе 1: у Keynote 14.5 около 12 pt (замеры 04.12 и 05.12). */
export const WINDOW_NOTES_BASE_PX = 12;

/** Размеры шрифта заметок «В окне» у Keynote 14.5 по кнопкам «A» (замер 05.12): ниже 0,8 не уменьшается. */
export const WINDOW_NOTES_SCALES = [0.8, 1, 1.5, 2, 2.5, 3];

/** Следующий размер шрифта заметок после «A» или «A» (⌘− / ⌘+). */
export function nextNotesScale(scale: number, direction: 1 | -1, inWindow = false): number {
  if (inWindow) {
    const steps = direction > 0 ? WINDOW_NOTES_SCALES : [...WINDOW_NOTES_SCALES].reverse();
    return steps.find((v) => (direction > 0 ? v > scale + 1e-6 : v < scale - 1e-6)) ?? steps[steps.length - 1];
  }
  return clamp(Math.round((scale + direction * 0.1) * 10) / 10, NOTES_SCALE_MIN, NOTES_SCALE_MAX);
}

export function parseLayout(raw: string | null, inWindow = false): PresenterLayout {
  let saved: Record<string, unknown> = {};
  try {
    const v: unknown = raw ? JSON.parse(raw) : {};
    if (v && typeof v === "object") saved = v as Record<string, unknown>;
  } catch {
    saved = {};
  }
  const out = { ...(inWindow ? WINDOW_LAYOUT : DEFAULT_LAYOUT) };
  const keys = inWindow ? (["current", "next", "navigator", "motion"] as const) : (["current", "next", "notes", "clock", "timer", "ready", "navigator", "notesInverted", "motion", "videoFeed"] as const);
  for (const k of keys) {
    if (typeof saved[k] === "boolean") out[k] = saved[k];
  }
  if (inWindow) return { ...out, navWidth: clampNavWidth(typeof saved.navWidth === "number" ? saved.navWidth : NAV_DEFAULT_WIDTH), notesScale: typeof saved.notesScale === "number" && Number.isFinite(saved.notesScale) ? clamp(saved.notesScale, WINDOW_NOTES_SCALES[0], NOTES_SCALE_MAX) : 1 };
  if (saved.timerMode === "elapsed" || saved.timerMode === "remaining") out.timerMode = saved.timerMode;
  if (typeof saved.timerMinutes === "number" && saved.timerMinutes >= 0) out.timerMinutes = clamp(Math.round(saved.timerMinutes), 0, 999);
  if (typeof saved.notesScale === "number" && Number.isFinite(saved.notesScale)) out.notesScale = clamp(saved.notesScale, NOTES_SCALE_MIN, NOTES_SCALE_MAX);
  out.boxes = parseBoxes(saved.boxes);
  return out;
}

export function loadLayout(inWindow = false): PresenterLayout {
  try {
    return parseLayout(localStorage.getItem(inWindow ? WINDOW_KEY : KEY), inWindow);
  } catch {
    return { ...(inWindow ? WINDOW_LAYOUT : DEFAULT_LAYOUT) };
  }
}

export function saveLayout(l: PresenterLayout, inWindow = false): void {
  try {
    localStorage.setItem(inWindow ? WINDOW_KEY : KEY, JSON.stringify(l));
  } catch {
    // нет хранилища — настройка живёт до конца показа
  }
}

const BOX_KEYS: PresenterBoxKey[] = ["current", "next", "notes"];

function parseBoxes(v: unknown): PresenterBoxes | null {
  if (!v || typeof v !== "object") return null;
  const out = {} as PresenterBoxes;
  for (const k of BOX_KEYS) {
    const b = (v as Record<string, unknown>)[k] as Record<string, unknown> | undefined;
    const n = (x: unknown) => typeof x === "number" && Number.isFinite(x);
    if (!b || !n(b.x) || !n(b.y) || !n(b.w) || !n(b.h)) return null;
    out[k] = fitBox({ x: b.x as number, y: b.y as number, w: b.w as number, h: b.h as number });
  }
  return out;
}

/** Блок не меньше 8 % экрана и целиком на экране. */
export function fitBox(b: PresenterBox): PresenterBox {
  const w = clamp(b.w, 0.08, 1);
  const h = clamp(b.h, 0.08, 1);
  return { x: clamp(b.x, 0, 1 - w), y: clamp(b.y, 0, 1 - h), w, h };
}

/**
 * «Автоматический макет» полноэкранного докладчика Keynote 14.5 (замеры 05.12, экран 16:9, доли экрана):
 * без заметок текущий слайд слева на 54,6 % ширины, следующий справа на 38,5 %, по одной средней линии;
 * с заметками они поднимаются, а заметки во всю ширину до низа экрана; без одного из слайдов заметки
 * встают на его половину. Слайд встаёт в блок по своим сторонам.
 */
export function autoBoxes(l: Pick<PresenterLayout, "current" | "next" | "notes">): PresenterBoxes {
  if (!l.notes) {
    // Блок выше слайда на 17 % его высоты сверху и снизу; слайд — по ширине блока, посередине.
    if (l.current && l.next) return { current: { x: 0.0248, y: 0.2168, w: 0.546, h: 0.731 }, next: { x: 0.5907, y: 0.3236, w: 0.385, h: 0.5159 }, notes: NOTES_WIDE };
    // Один слайд — посередине (замера нет, по аналогии).
    return { current: ONE_SLIDE, next: ONE_SLIDE, notes: NOTES_WIDE };
  }
  // Блоки шире слайдов (рамки в правке раскладки, замер 05.12); слайд — по высоте блока, посередине.
  if (l.current && l.next) return { current: { x: 0.0277, y: 0.1972, w: 0.508, h: 0.4457 }, next: { x: 0.5616, y: 0.223, w: 0.4058, h: 0.394 }, notes: { x: 0.028, y: 0.669, w: 0.944, h: 0.331 } };
  if (l.current) return { current: { x: 0.028, y: 0.324, w: 0.451, h: 0.45 }, next: ONE_SLIDE, notes: { x: 0.507, y: 0.157, w: 0.465, h: 0.783 } };
  if (l.next) return { current: ONE_SLIDE, next: { x: 0.52, y: 0.324, w: 0.45, h: 0.45 }, notes: { x: 0.028, y: 0.16, w: 0.465, h: 0.78 } };
  return { current: ONE_SLIDE, next: ONE_SLIDE, notes: NOTES_WIDE };
}

const ONE_SLIDE: PresenterBox = { x: 0.14, y: 0.2, w: 0.72, h: 0.72 };
const NOTES_WIDE: PresenterBox = { x: 0.028, y: 0.16, w: 0.944, h: 0.78 };
