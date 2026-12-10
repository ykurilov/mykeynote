// Размер столбцов и строк, как в Keynote: протяжка границы на линейках таблицы
// и «Формат › Таблица › Выровнять высоту строк / ширину столбцов».
import type { TableObject } from "../../bindings/TableObject";

/** Меньше столбец или строку протяжкой не сделать, точки слайда. */
export const MIN_CELL_SIZE = 8;

const clamp = (v: number) => Math.max(MIN_CELL_SIZE, Math.round(v * 100) / 100);

/** Столбец `col` шириной `start + delta`. */
export function resizedColumn(t: TableObject, col: number, start: number, delta: number): TableObject {
  const w = clamp(start + delta);
  return { ...t, columns: t.columns.map((c, i) => (i === col ? w : c)) };
}

/** Строка `row` высотой `start + delta`. */
export function resizedRow(t: TableObject, row: number, start: number, delta: number): TableObject {
  const h = clamp(start + delta);
  return { ...t, rows: t.rows.map((r, i) => (i === row ? { ...r, height: h } : r)) };
}

const even = (sizes: number[], picked: number[]) => {
  const set = new Set(picked.filter((i) => i >= 0 && i < sizes.length));
  if (set.size < 2) return sizes;
  const total = [...set].reduce((a, i) => a + sizes[i], 0);
  const each = Math.round((total / set.size) * 100) / 100;
  return sizes.map((s, i) => (set.has(i) ? each : s));
};

/** Выбранные строки делят свою общую высоту поровну. */
export function distributeRows(t: TableObject, rows: number[]): TableObject {
  const heights = even(t.rows.map((r) => r.height), rows);
  return { ...t, rows: t.rows.map((r, i) => (r.height === heights[i] ? r : { ...r, height: heights[i] })) };
}

/** Выбранные столбцы делят свою общую ширину поровну. */
export function distributeColumns(t: TableObject, cols: number[]): TableObject {
  return { ...t, columns: even(t.columns, cols) };
}
