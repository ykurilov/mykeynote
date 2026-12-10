// Кнопки «Подогнать» вкладки «Таблица»: высота строк и ширина столбцов по тексту ячеек.
// Мерить текст умеет только Rust, поэтому мерка передаётся снаружи.
import type { TableCell } from "../../bindings/TableCell";
import type { TableObject } from "../../bindings/TableObject";
import type { TextContent } from "../../bindings/TextContent";
import { cellPlaces } from "./tableLook";

/** Высота текста при ширине `width` (без полей ячейки). */
export type MeasureText = (content: TextContent, width: number) => Promise<number>;

const MIN_HEIGHT = 20;
const MIN_WIDTH = 20;
const MAX_WIDTH = 2000;

const plain = (c: TableCell) => c.text.body.paragraphs.some((p) => p.runs.some((r) => r.text.trim() !== ""));

/** Высота строки по самой высокой ячейке; объединённые по высоте ячейки не считаются. */
export async function fitRowHeights(t: TableObject, rows: number[], measure: MeasureText): Promise<TableObject> {
  const heights = new Map<number, number>();
  const places = cellPlaces(t);
  for (const r of rows) {
    let h = MIN_HEIGHT;
    for (const p of places) {
      if (p.row !== r || p.rowEnd - p.row > 1) continue;
      const width = t.columns.slice(p.col, p.colEnd).reduce((a, w) => a + w, 0);
      const ins = p.cell.text.insets;
      const inner = Math.max(1, width - ins.left - ins.right);
      // Пустая ячейка — по высоте одной строки её шрифта.
      const text = plain(p.cell) ? p.cell.text : { ...p.cell.text, body: { paragraphs: [{ runs: [{ text: "X", style: {} }], style: {}, level: 0 }] } };
      h = Math.max(h, Math.ceil((await measure(text, inner)) + ins.top + ins.bottom));
    }
    heights.set(r, h);
  }
  return { ...t, rows: t.rows.map((row, i) => (heights.has(i) ? { ...row, height: heights.get(i)! } : row)) };
}

/** Самая узкая ширина, при которой текст не переносится сильнее, чем в одну длинную строку. */
async function naturalWidth(text: TextContent, measure: MeasureText): Promise<number> {
  const target = await measure(text, MAX_WIDTH);
  let lo = 1;
  let hi = MAX_WIDTH;
  while (hi - lo > 1) {
    const mid = Math.floor((lo + hi) / 2);
    if ((await measure(text, mid)) <= target + 0.5) hi = mid;
    else lo = mid;
  }
  return hi;
}

/** Ширина столбца по самому широкому тексту; объединённые по ширине ячейки не считаются. */
export async function fitColumnWidths(t: TableObject, cols: number[], measure: MeasureText): Promise<TableObject> {
  const widths = new Map<number, number>();
  const places = cellPlaces(t);
  for (const c of cols) {
    let w = MIN_WIDTH;
    for (const p of places) {
      if (p.col !== c || p.colEnd - p.col > 1 || !plain(p.cell)) continue;
      const ins = p.cell.text.insets;
      w = Math.max(w, Math.ceil((await naturalWidth(p.cell.text, measure)) + ins.left + ins.right));
    }
    widths.set(c, w);
  }
  return { ...t, columns: t.columns.map((w, i) => widths.get(i) ?? w) };
}

/** Как в Keynote, текст не вылезает из ячейки: строка дорастает до своего самого высокого
 *  текста и не сжимается ниже заданной высоты. Объединённой по высоте ячейке недостающее
 *  добавляется последней закрытой строке. Всё помещается — та же таблица. */
export async function growRowsToText(t: TableObject, measure: MeasureText, only?: { row: number; col: number }): Promise<TableObject> {
  const heights = t.rows.map((r) => r.height);
  const covers = (p: { row: number; rowEnd: number; col: number; colEnd: number }) =>
    !only || (only.row >= p.row && only.row < p.rowEnd && only.col >= p.col && only.col < p.colEnd);
  const places = cellPlaces(t)
    .filter((p) => plain(p.cell) && covers(p))
    .sort((a, b) => a.rowEnd - a.row - (b.rowEnd - b.row) || a.rowEnd - b.rowEnd);
  for (const p of places) {
    const width = t.columns.slice(p.col, p.colEnd).reduce((a, w) => a + w, 0);
    const ins = p.cell.text.insets;
    const need = Math.ceil((await measure(p.cell.text, Math.max(1, width - ins.left - ins.right))) + ins.top + ins.bottom);
    const have = heights.slice(p.row, p.rowEnd).reduce((a, h) => a + h, 0);
    if (need > have) heights[p.rowEnd - 1] += need - have;
  }
  if (heights.every((h, i) => h === t.rows[i].height)) return t;
  return { ...t, rows: t.rows.map((row, i) => (heights[i] === row.height ? row : { ...row, height: heights[i] })) };
}
