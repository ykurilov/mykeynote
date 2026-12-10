// Табличка цветов под образцом колодца — как у Keynote (замер снимка Keynote 14:
// окно 249 × 126 пт, поля 11, ячейка 37 × 20, промежуток 1, цвета ячеек — числа оттуда).

export const PALETTE: readonly (readonly string[])[] = [
  ["#73bff9", "#98faea", "#a4f76a", "#fdf171", "#f19b91", "#f19ac8"],
  ["#479ff8", "#6be3cf", "#81d653", "#f9db57", "#ed6e57", "#eb539f"],
  ["#3274b5", "#4ca98f", "#54ae32", "#f2b13d", "#da3b26", "#c23175"],
  ["#1e4c7c", "#2d6a65", "#306f1d", "#e2792e", "#a62b17", "#8a2052"],
  ["#ffffff", "#d5d5d5", "#929292", "#5e5e5e", "#000000"],
];

export const PALETTE_SIZE = { width: 249, height: 126 } as const;

/** Окно ниже колодца на столько (до верха таблички, без стрелки). */
const GAP_BELOW_WELL = 14;
/** Отступ таблички от края окна, если не помещается. */
const WINDOW_MARGIN = 8;

/** Ряд и столбец текущего цвета в табличке или `null`. */
export function paletteIndex(value: string): [number, number] | null {
  const v = value.toLowerCase();
  const hex = v.length === 9 && v.endsWith("ff") ? v.slice(0, 7) : v;
  for (let r = 0; r < PALETTE.length; r++) {
    const c = PALETTE[r].indexOf(hex);
    if (c >= 0) return [r, c];
  }
  return null;
}

/** Где показать табличку: по центру колодца, но в пределах окна; `arrowX` — от левого края таблички. */
export function palettePlacement(well: { left: number; right: number; bottom: number }, windowWidth: number, areaLeft = 0) {
  const centre = (well.left + well.right) / 2;
  const max = windowWidth - WINDOW_MARGIN - PALETTE_SIZE.width;
  const left = Math.max(areaLeft + WINDOW_MARGIN, Math.min(centre - PALETTE_SIZE.width / 2, max));
  return { left, top: well.bottom + GAP_BELOW_WELL, arrowX: centre - left };
}

/** Панель «Цвета» при первом открытии, как у Keynote (замер Mac): правый край на 63 пт левее инспектора, верх на 205 пт ниже верха колодца. */
const PANEL_LEFT_OF_INSPECTOR = 63;
const PANEL_BELOW_WELL_TOP = 205;

/** Где открыть панель «Цвета» впервые; координаты окна в точках. */
export function colorPanelPlace(well: { top: number }, inspectorLeft: number) {
  return { right: inspectorLeft - PANEL_LEFT_OF_INSPECTOR, top: well.top + PANEL_BELOW_WELL_TOP };
}
