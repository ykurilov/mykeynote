// «Вид › Световой стол» Keynote 14.5: сетка миниатюр вместо ленты и слайда.
// Вид хранится в документе (в историю отмены не встаёт); прежний вид — лента
// или «Только слайд» — остаётся записан, к нему возвращает двойной щелчок.
import type { ViewSettings } from "../../bindings/ViewSettings";

/** Замер Keynote 14.5, точки окна: ширина миниатюры при 100 %, поля и промежуток сетки. */
export const LIGHT_TABLE = {
  thumbWidth: 180,
  scaleMin: 0.5,
  scaleMax: 2,
  padTop: 35,
  /** Меньше этого промежутка Keynote столбец не добавляет (кадры: больше 24,4, не больше 28,3). */
  minGap: 26,
  /** Под миниатюрой — номер: от низа миниатюры до низа строки. */
  label: 36,
  /** Замер Keynote 14.5 при 50, 100 и 200 %: шаг рядов — высота миниатюры + 46,5 пт (36 + 10,5). */
  rowGap: 10.5,
} as const;

export const lightTableOn = (view: ViewSettings | undefined): boolean => view?.lightTable ?? false;
export const lightTableScaleOf = (view: ViewSettings | undefined): number => view?.lightTableScale ?? 1;
export const skippedHiddenOf = (view: ViewSettings | undefined): boolean => view?.skippedHidden ?? false;

export const clampLightTableScale = (s: number): number => Math.min(LIGHT_TABLE.scaleMax, Math.max(LIGHT_TABLE.scaleMin, s));

/** Ползунок размера, как в Keynote, логарифмический: 50 % слева, 100 % посередине, 200 % справа.
 * Положение — от -100 до 100 (сотые доли log2 масштаба). */
export const lightTableSliderPosition = (scale: number): number => Math.round(Math.log2(clampLightTableScale(scale)) * 100);
/** Масштаб по положению ползунка — с точностью до процента. */
export const lightTableScaleAt = (position: number): number => Math.round(2 ** (position / 100) * 100) / 100;

export interface LightTablePatch {
  on?: boolean;
  scale?: number;
  skippedHidden?: boolean;
  /** Выход со светового стола в ленту (false) или «Только слайд» (true). */
  navigatorHidden?: boolean;
}

/** Вид с изменённым световым столом; исходные значения не пишутся. */
export function withLightTable(view: ViewSettings, patch: LightTablePatch): ViewSettings {
  const { lightTable: _on, lightTableScale: _s, skippedHidden: _h, outline: _outline, ...rest } = view;
  const on = patch.on ?? lightTableOn(view);
  // Со структурой стол не бывает вместе: включённый её выключает, «Навигатор» уводит из неё.
  const outline = !on && patch.navigatorHidden !== false && (view.outline ?? false);
  const scale = patch.scale === undefined ? lightTableScaleOf(view) : clampLightTableScale(patch.scale);
  const skippedHidden = patch.skippedHidden ?? skippedHiddenOf(view);
  return {
    ...rest,
    ...(patch.navigatorHidden === undefined ? {} : { navigatorHidden: patch.navigatorHidden }),
    ...(on ? { lightTable: true } : {}),
    ...(outline ? { outline: true } : {}),
    ...(scale !== 1 ? { lightTableScale: scale } : {}),
    ...(skippedHidden ? { skippedHidden: true } : {}),
  };
}

export interface LightTableGrid {
  /** Свободная ширина поровну между промежутками и полями, как в Keynote. */
  gap: number;
  padLeft: number;
  thumbW: number;
  thumbH: number;
  cols: number;
  stepX: number;
  stepY: number;
}

/** Сетка при данной ширине области (точки) и пропорции слайда. */
export function lightTableGrid(areaWidth: number, scale: number, aspect: number): LightTableGrid {
  const thumbW = Math.round(LIGHT_TABLE.thumbWidth * scale);
  const thumbH = Math.round(thumbW / aspect);
  // Замер Keynote 14.5 при 50, 100 и 200 % в окне 1970 пт: 16, 9 и 5 столбцов, промежуток 31, 35
  // и 28 — столбцов сколько войдёт с промежутком не меньше 26, свободная ширина делится поровну
  // на промежутки и два поля; поля — остаток пополам.
  const cols = Math.max(1, Math.floor((areaWidth - LIGHT_TABLE.minGap) / (thumbW + LIGHT_TABLE.minGap)));
  const gap = Math.max(0, Math.round((areaWidth - cols * thumbW) / (cols + 1)));
  const stepX = thumbW + gap;
  const padLeft = Math.max(0, (areaWidth - cols * stepX + gap) / 2);
  return { gap, padLeft, thumbW, thumbH, cols, stepX, stepY: thumbH + LIGHT_TABLE.label + LIGHT_TABLE.rowGap };
}

/**
 * Место броска в сетке без перетаскиваемых миниатюр: клетка под мышью,
 * правая половина клетки — после неё. `x`, `y` — от левого верхнего угла содержимого.
 */
export function lightTableDropIndex(grid: LightTableGrid, x: number, y: number, count: number): number {
  const row = Math.max(0, Math.floor((y - LIGHT_TABLE.padTop + LIGHT_TABLE.rowGap / 2) / grid.stepY));
  const fromLeft = Math.max(0, x - grid.padLeft + grid.gap / 2);
  const cell = Math.floor(fromLeft / grid.stepX);
  const after = fromLeft - cell * grid.stepX > grid.stepX / 2 ? 1 : 0;
  const col = Math.min(grid.cols, cell + after);
  return Math.max(0, Math.min(count, row * grid.cols + col));
}

/**
 * Куда ведёт стрелка на световом столе: ← → — соседний слайд (у края — никуда),
 * ↑ ↓ — тот же столбец на ряд выше или ниже (за краем сетки — никуда). `order` — видимые слайды.
 */
export function lightTableArrowStep(order: string[], current: string | null, key: string, cols: number): string | null {
  const i = current ? order.indexOf(current) : -1;
  if (i < 0) return order[0] ?? null;
  const delta = key === "ArrowLeft" ? -1 : key === "ArrowRight" ? 1 : key === "ArrowUp" ? -Math.max(1, cols) : key === "ArrowDown" ? Math.max(1, cols) : 0;
  const next = order[i + delta];
  return delta && next ? next : null;
}
