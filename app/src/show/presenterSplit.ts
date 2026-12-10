// Разделитель между слайдами и заметками на экране докладчика «В окне», как у Keynote 14.5
// (замеры 06.12, окно 1600×1000, слайды 16:9). Размер — высота слайда в точках; подпись над слайдом
// 23 точки, под слайдом до разделителя 20. Keynote не запоминает размер между показами.

/** Слайд при открытии показа. */
export const DEFAULT_SLIDE_HEIGHT = 236;
/** Меньше слайд не становится. */
export const MIN_SLIDE_HEIGHT = 84;
/** Больше слайд не становится, даже если места по ширине хватает. */
export const MAX_SLIDE_HEIGHT = 357;

const CAPTION = 23;
const BELOW = 20;
/** Свободное место по ширине у двух слайдов не меньше 48 точек (поля 20 и промежуток 8), у одного — поля по 20. */
const FREE_TWO = 48;
const FREE_ONE = 40;

export interface SlidesRow {
  /** Ширина части окна справа от навигатора; 0 — ещё не измерена. */
  width: number;
  aspect: number;
  count: 1 | 2;
}

/** Высота области слайдов с подписью — от панели окна до разделителя. */
export const slidesAreaHeight = (slide: number) => slide + CAPTION + BELOW;

export function maxSlideHeight(row: SlidesRow): number {
  if (!(row.width > 0) || !(row.aspect > 0)) return MAX_SLIDE_HEIGHT;
  const byWidth = row.count === 2 ? (row.width - FREE_TWO) / 2 / row.aspect : (row.width - FREE_ONE) / row.aspect;
  return Math.max(MIN_SLIDE_HEIGHT, Math.min(MAX_SLIDE_HEIGHT, Math.floor(byWidth)));
}

/** Слайд в пределах; окно сузилось — слайд сжимается и сам обратно не растёт, как у Keynote. */
export const fitSlideHeight = (slide: number, row: SlidesRow) => Math.min(maxSlideHeight(row), Math.max(MIN_SLIDE_HEIGHT, Math.round(slide)));

/**
 * Разделитель сдвинут на dy от места, где его взяли. Выше середины между пределом и верхом слайды
 * прячутся (как снятые «Текущий слайд» и «Следующий слайд»), размер остаётся прежним.
 */
export function dragSlideHeight(start: number, dy: number, row: SlidesRow): { height: number; collapsed: boolean } {
  const area = slidesAreaHeight(start) + dy;
  if (area < slidesAreaHeight(MIN_SLIDE_HEIGHT) / 2) return { height: start, collapsed: true };
  return { height: fitSlideHeight(start + dy, row), collapsed: false };
}

// Линия навигатора (замеры Keynote 14.5, 06.12): навигатор от 178 до 302 точек; линия левее 89
// (меньше половины от 178) прячет его, как кнопка «Скрыть навигатор», ширина остаётся прежней.
// Keynote запоминает ширину между показами.
export const NAV_DEFAULT_WIDTH = 178;
export const NAV_MIN_WIDTH = 178;
export const NAV_MAX_WIDTH = 302;
const NAV_COLLAPSE_BELOW = 89;

export const clampNavWidth = (w: number) => (Number.isFinite(w) ? Math.min(NAV_MAX_WIDTH, Math.max(NAV_MIN_WIDTH, Math.round(w))) : NAV_DEFAULT_WIDTH);

export function dragNavWidth(start: number, dx: number): { width: number; collapsed: boolean } {
  const raw = start + dx;
  if (raw < NAV_COLLAPSE_BELOW) return { width: start, collapsed: true };
  return { width: clampNavWidth(raw), collapsed: false };
}
