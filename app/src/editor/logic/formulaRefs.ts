// Ссылки формул едут за ячейками, как в Keynote: вставили строку — ссылки ниже
// неё сдвигаются, диапазон через неё растёт; удалили — диапазон сжимается, а
// ссылка на саму удалённую строку становится «#REF!» (формула — «Ошибка»).
// Сортировка переставляет строки — ссылка смотрит на ту же ячейку. Перенос строк (столбцов) —
// тоже; диапазон при этом меняется, как если бы строки удалили и вставили на новом месте
// (уехал весь диапазон — едет за ним). Так же — в модели
// (crates/model/src/table/formula_refs.rs), общие случаи — fixtures/formulaShiftCases.json.
import type { RefShift } from "../../bindings/RefShift";
import type { TableObject } from "../../bindings/TableObject";
import { markShift } from "./tableRefShifts";

const BROKEN = "#REF!";

/** Что случилось с таблицей; `rows` — строки переставлены: `moved[старая] = новая`. */
export type { RefShift };

export type Ref = { colFixed: boolean; col: number; rowFixed: boolean; row: number };
export type Piece = string | Ref;

const REF = /^(\$?)([A-Za-z]{1,3})(\$?)(\d+)$/;

function parseRef(word: string): Ref | null {
  const m = REF.exec(word);
  if (!m) return null;
  const row = Number(m[4]);
  if (row < 1) return null;
  const col = [...m[2].toUpperCase()].reduce((n, ch) => n * 26 + ch.charCodeAt(0) - 64, 0) - 1;
  return { colFixed: m[1] === "$", col, rowFixed: m[3] === "$", row: row - 1 };
}

export function columnLetters(col: number): string {
  let s = "";
  for (let c = col; ; c = Math.floor(c / 26) - 1) {
    s = String.fromCharCode(65 + (c % 26)) + s;
    if (c < 26) return s;
  }
}

export const writeRef = (r: Ref) => `${r.colFixed ? "$" : ""}${columnLetters(r.col)}${r.rowFixed ? "$" : ""}${r.row + 1}`;

const isWordChar = (c: string) => /[\p{L}\p{N}_.$]/u.test(c);

/** Текст формулы кусками: ссылки отдельно, остальное (строки в кавычках, имена) как есть. */
export function formulaPieces(src: string): Piece[] {
  const s = [...src];
  const out: Piece[] = [];
  let text = "";
  let i = 0;
  while (i < s.length) {
    const c = s[i];
    if (c === '"' || c === "«") {
      const close = c === '"' ? '"' : "»";
      text += c;
      i++;
      while (i < s.length) {
        text += s[i];
        i++;
        if (s[i - 1] === close) break;
      }
      continue;
    }
    const wordStart = /[\p{L}_]/u.test(c) || (c === "$" && /[A-Za-z]/.test(s[i + 1] ?? ""));
    if (!wordStart) {
      text += c;
      i++;
      continue;
    }
    const start = i++;
    while (i < s.length && isWordChar(s[i])) i++;
    const word = s.slice(start, i).join("");
    // «Таблица 2::B1» и «Цены::A1:B3» — ячейки другой таблицы: правка этой их не двигает.
    if (text.endsWith("::")) {
      text += word;
      if (s[i] === ":") {
        let end = i + 1;
        while (end < s.length && /[A-Za-z0-9$]/.test(s[end])) end++;
        if (parseRef(s.slice(i + 1, end).join(""))) {
          text += s.slice(i, end).join("");
          i = end;
        }
      }
      continue;
    }
    // «Q1 Sales::B2», «Итого A1::C3»: слово-ссылка внутри имени таблицы — часть имени.
    let j = i;
    while (j < s.length && /[\p{L}\p{N} \u00a0_.$]/u.test(s[j])) j++;
    if (s[j] === ":" && s[j + 1] === ":") {
      text += word;
      continue;
    }
    const ref = s[i] === "(" ? null : parseRef(word);
    if (ref) {
      out.push(text, ref);
      text = "";
    } else text += word;
  }
  out.push(text);
  return out;
}

function line(x: number, at: number, insert: boolean): number | null {
  if (x < at) return x;
  if (insert) return x + 1;
  return x === at ? null : x - 1;
}

function span(a: number, b: number, at: number, insert: boolean): [number, number] | null {
  if (insert) return [a + (a >= at ? 1 : 0), b + (b >= at ? 1 : 0)];
  const lo = Math.min(a, b);
  const hi = Math.max(a, b);
  if (lo === at && hi === at) return null;
  const lo2 = lo - (lo > at ? 1 : 0);
  const hi2 = hi - (hi >= at ? 1 : 0);
  return a <= b ? [lo2, hi2] : [hi2, lo2];
}

/** Куда встанет строка (столбец) `x`, когда `count` строк с `from` переносят на место перед `to`. */
export function movedLine(x: number, from: number, count: number, to: number): number {
  const end = from + count;
  if (to >= from && to <= end) return x;
  if (x >= from && x < end) return to > end ? x + to - end : x + to - from;
  if (to > end && x >= end && x < to) return x - count;
  if (to < from && x >= to && x < from) return x + count;
  return x;
}

type Move = { from: number; count: number; to: number };

/** Края диапазона после переноса: весь в переносимых — едет за ними; иначе переносимые
 *  уходят из него, как при удалении, и встают, как при вставке. */
function movedSpan(a: number, b: number, m: Move): [number, number] {
  let lo = Math.min(a, b);
  let hi = Math.max(a, b);
  if (lo >= m.from && hi < m.from + m.count) [lo, hi] = [movedLine(lo, m.from, m.count, m.to), movedLine(hi, m.from, m.count, m.to)];
  else {
    for (let i = 0; i < m.count; i++) [lo, hi] = span(lo, hi, m.from, false) ?? [lo, hi];
    const gap = m.to > m.from ? m.to - m.count : m.to;
    for (let i = 0; i < m.count; i++) [lo, hi] = span(lo, hi, gap, true) ?? [lo, hi];
  }
  return a <= b ? [lo, hi] : [hi, lo];
}

function shiftOne(r: Ref, shift: RefShift): Ref | null {
  if (shift.kind === "rows") return { ...r, row: shift.moved[r.row] ?? r.row };
  if (shift.kind === "moveRows") return { ...r, row: movedLine(r.row, shift.from, shift.count, shift.to) };
  if (shift.kind === "moveColumns") return { ...r, col: movedLine(r.col, shift.from, shift.count, shift.to) };
  const onRows = shift.kind === "insertRow" || shift.kind === "deleteRow";
  const insert = shift.kind === "insertRow" || shift.kind === "insertColumn";
  const x = line(onRows ? r.row : r.col, shift.at, insert);
  if (x === null) return null;
  return onRows ? { ...r, row: x } : { ...r, col: x };
}

function shiftRange(a: Ref, b: Ref, shift: RefShift): [Ref, Ref] | null {
  // Диапазон после сортировки — те же строки: в нём те же ячейки в другом порядке.
  if (shift.kind === "rows") return [a, b];
  if (shift.kind === "moveRows") {
    const [x, y] = movedSpan(a.row, b.row, shift);
    return [{ ...a, row: x }, { ...b, row: y }];
  }
  if (shift.kind === "moveColumns") {
    const [x, y] = movedSpan(a.col, b.col, shift);
    return [{ ...a, col: x }, { ...b, col: y }];
  }
  const onRows = shift.kind === "insertRow" || shift.kind === "deleteRow";
  const insert = shift.kind === "insertRow" || shift.kind === "insertColumn";
  const s = onRows ? span(a.row, b.row, shift.at, insert) : span(a.col, b.col, shift.at, insert);
  if (!s) return null;
  return onRows ? [{ ...a, row: s[0] }, { ...b, row: s[1] }] : [{ ...a, col: s[0] }, { ...b, col: s[1] }];
}

/** Формула `src` после правки таблицы. */
export function shiftReferences(src: string, shift: RefShift): string {
  const ps = formulaPieces(src);
  let out = "";
  for (let i = 0; i < ps.length; i++) {
    const p = ps[i];
    if (typeof p === "string") {
      out += p;
      continue;
    }
    const next = ps[i + 2];
    if (typeof ps[i + 1] === "string" && (ps[i + 1] as string).trim() === ":" && next && typeof next !== "string") {
      const r = shiftRange(p, next, shift);
      out += r ? `${writeRef(r[0])}:${writeRef(r[1])}` : BROKEN;
      i += 2;
      continue;
    }
    const r = shiftOne(p, shift);
    out += r ? writeRef(r) : BROKEN;
  }
  return out;
}

/** Таблица, где формулы всех ячеек переписаны после правки. */
export function shiftTableFormulas(t: TableObject, shift: RefShift): TableObject {
  let changed = false;
  const rows = t.rows.map((row) => {
    let rowChanged = false;
    const cells = row.cells.map((cell) => {
      const paragraphs = cell.text.body.paragraphs;
      const raw = paragraphs.map((p) => p.runs.map((r) => r.text).join("")).join("\n");
      if (!raw.startsWith("=")) return cell;
      const next = shiftReferences(raw, shift);
      if (next === raw || !paragraphs[0]?.runs[0]) return cell;
      rowChanged = true;
      // Формула — один кусок текста: его вид остаётся, лишние куски уходят.
      const first = paragraphs[0];
      return { ...cell, text: { ...cell.text, body: { ...cell.text.body, paragraphs: [{ ...first, runs: [{ ...first.runs[0], text: next }] }] } } };
    });
    if (!rowChanged) return row;
    changed = true;
    return { ...row, cells };
  });
  // Метка — для ссылок на эту таблицу из других таблиц слайда (tableRefShifts.ts).
  return markShift(changed ? { ...t, rows } : t, shift);
}

/** Формула, перенесённая на `rows` строк и `cols` столбцов (автозаполнение): ссылки без «$»
 *  едут вместе с ней, с «$» стоят; ушедшая за начало таблицы — «#REF!». */
export function moveReferences(src: string, rows: number, cols: number): string {
  const move = (r: Ref): Ref | null => {
    const next = { ...r, row: r.rowFixed ? r.row : r.row + rows, col: r.colFixed ? r.col : r.col + cols };
    return next.row < 0 || next.col < 0 ? null : next;
  };
  return formulaPieces(src)
    .map((p) => {
      if (typeof p === "string") return p;
      const r = move(p);
      return r ? writeRef(r) : BROKEN;
    })
    .join("");
}
