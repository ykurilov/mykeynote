// «Сортировать по возрастанию / убыванию», как в Keynote: строки тела (без
// заголовков и итогов) едут целиком по значению в столбце; числа раньше
// текста, текст по правилам языка документа без учёта регистра (по-русски «ё» рядом с «е»),
// пустые всегда в конце; формулы — по результату (значения считает ядро). Ячейки,
// объединённые по вертикали в теле, сортировать не дают. Так же — в модели.
import type { TableObject } from "../../bindings/TableObject";
import { parseCellNumber } from "./cellControls";
import { shiftTableFormulas } from "./formulaRefs";
import { cellPlainText } from "./table";
import { cellPlaces } from "./tableLook";

/** Сравнение текста по правилам языка, как в Keynote; регистр не важен. Модель сравнивает так же (ICU). */
const collators = new Map<string, Intl.Collator>();
function collator(language: string): Intl.Collator {
  let c = collators.get(language);
  if (!c) collators.set(language, (c = new Intl.Collator(language, { sensitivity: "accent" })));
  return c;
}

function body(t: TableObject): { start: number; end: number } | null {
  const start = Math.min(t.headerRows, t.rows.length);
  const end = Math.max(start, t.rows.length - t.footerRows);
  const tall = cellPlaces(t).some((p) => p.rowEnd - p.row > 1 && p.row < end && p.rowEnd > start);
  return tall ? null : { start, end };
}

export const canSortRows = (t: TableObject) => body(t) !== null;

type Key = { rank: 0; n: number } | { rank: 1; s: string } | { rank: 2 };

function keyOf(t: TableObject, row: number, col: number, values?: string[][] | null): Key {
  const p = cellPlaces(t).find((q) => q.row === row && col >= q.col && col < q.colEnd);
  const text = p ? (values?.[row]?.[p.col] ?? cellPlainText(p.cell)).trim() : "";
  if (!text) return { rank: 2 };
  const n = parseCellNumber(text);
  return n !== null ? { rank: 0, n } : { rank: 1, s: text };
}

function order(a: Key, b: Key, descending: boolean, text: Intl.Collator): number {
  if (a.rank === 2 || b.rank === 2) return a.rank === b.rank ? 0 : a.rank === 2 ? 1 : -1;
  const o =
    a.rank === 0 && b.rank === 0 ? a.n - b.n : a.rank === 1 && b.rank === 1 ? text.compare(a.s, b.s) : a.rank - b.rank;
  return descending ? -o : o;
}

/** Строки тела по столбцу `col`; `values` — значения ячеек из ядра (`[строка][столбец]`,
 *  посчитаны до сортировки), без них формулы сортируются по тексту; `language` — язык документа
 *  («Язык и регион…»). Сортировать нельзя — та же таблица. */
export function sortRows(t: TableObject, col: number, descending: boolean, values?: string[][] | null, language = "ru"): TableObject {
  const b = body(t);
  if (!b || col < 0 || col >= t.columns.length) return t;
  const keyed = t.rows.slice(b.start, b.end).map((r, i) => ({ r, from: b.start + i, k: keyOf(t, b.start + i, col, values) }));
  const text = collator(language);
  keyed.sort((x, y) => order(x.k, y.k, descending, text));
  const moved = t.rows.map((_, i) => i);
  keyed.forEach((x, i) => (moved[x.from] = b.start + i));
  const sorted = { ...t, rows: [...t.rows.slice(0, b.start), ...keyed.map((x) => x.r), ...t.rows.slice(b.end)] };
  return shiftTableFormulas(sorted, { kind: "rows", moved });
}
