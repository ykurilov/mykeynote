// Ползунок и степпер прямо в ячейке таблицы, как в Keynote: у выбранной
// ячейки с таким форматом значение меняют стрелками степпера или ползунком.
// Значение хранится числом в тексте ячейки; показ по формату — дело модели.
import type { TableCell } from "../../bindings/TableCell";
import type { TableObject } from "../../bindings/TableObject";
import { cellPlainText } from "./table";
import { updateCells, type CellRange } from "./tableLook";

export interface RangeControl {
  kind: "slider" | "stepper";
  min: number;
  max: number;
  step: number;
  /** Текущее значение ячейки в пределах [min, max]; пустая — min. */
  value: number;
}

/** Число из текста ячейки: «1 234,5», «1234.5», «−3», «40%» (как в модели). */
export function parseCellNumber(raw: string): number | null {
  const s = raw.replace(/[\s  ]/g, "").replace(/%+$/, "").replace(/−/g, "-").replace(/,/g, ".");
  if (!s || !/^[-+]?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?$/i.test(s)) return null;
  const v = Number(s);
  return Number.isFinite(v) ? v : null;
}

const clamp = (v: number, a: number, b: number) => Math.min(Math.max(v, Math.min(a, b)), Math.max(a, b));
// Без хвостов вроде 0.30000000000000004.
const tidy = (v: number) => Number(v.toFixed(10));

/** Ползунок или степпер ячейки; у других форматов — нет. */
export function rangeControl(cell: TableCell): RangeControl | null {
  const f = cell.format;
  if (!f || (f.type !== "slider" && f.type !== "stepper")) return null;
  const v = parseCellNumber(cellPlainText(cell));
  return { kind: f.type, min: f.min, max: f.max, step: f.step, value: clamp(v ?? f.min, f.min, f.max) };
}

/** Стрелка степпера: следующий шаг (от минимума) в сторону `dir`, не дальше краёв. */
export function steppedValue(c: RangeControl, dir: 1 | -1): number {
  const k = (c.value - c.min) / c.step;
  const onStep = Math.abs(k - Math.round(k)) < 1e-9;
  const next = onStep ? Math.round(k) + dir : dir > 0 ? Math.ceil(k) : Math.floor(k);
  return tidy(clamp(c.min + next * c.step, c.min, c.max));
}

/** Ползунок: доля пути от минимума к максимуму → значение на ближнем шаге. */
export function sliderValueAt(c: RangeControl, fraction: number): number {
  const raw = c.min + clamp(fraction, 0, 1) * (c.max - c.min);
  return tidy(clamp(c.min + Math.round((raw - c.min) / c.step) * c.step, c.min, c.max));
}

/** Новое число в ячейках диапазона; стиль первого куска текста сохраняется. */
export function withCellNumber(t: TableObject, r: CellRange, value: number): TableObject {
  const text = String(tidy(value));
  return updateCells(t, r, (c) => {
    const first = c.text.body.paragraphs[0];
    return { ...c, text: { ...c.text, body: { paragraphs: [{ runs: [{ text, style: first?.runs[0]?.style ?? {} }], style: first?.style ?? {}, level: 0 }] } } };
  });
}
