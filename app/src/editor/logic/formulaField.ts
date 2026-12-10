// Строка редактора формул, как в Keynote: формула без «=», ссылки на ячейки —
// «таблетки» (диапазон — одна), умножение и деление — знаками × и ÷. Ссылка на
// другую таблицу слайда («Цены::B1») — тоже таблетка, с именем таблицы. Функция —
// белая плашка «ИМЯ ▾», её скобки — края плашки: «fn» — имя со скобкой, «end» — «)».
import { columnLetters, formulaPieces, writeRef, type Ref } from "./formulaRefs";
import type { CellRange } from "./tableLook";

/** `table` — имя другой таблицы слайда, как в списке имён (у ссылок своей таблицы его нет). */
export type FormulaPart =
  | { kind: "text"; text: string }
  | { kind: "ref"; text: string; range: CellRange; table?: string }
  | { kind: "fn"; text: string; name: string }
  | { kind: "end"; text: ")" };

/** Заменить знаки вне строк в кавычках. */
function outsideQuotes(src: string, swap: Record<string, string>): string {
  let out = "";
  let close: string | null = null;
  for (const c of src) {
    if (close) {
      if (c === close) close = null;
      out += c;
    } else {
      if (c === '"') close = '"';
      else if (c === "«") close = "»";
      out += close ? c : (swap[c] ?? c);
    }
  }
  return out;
}

const SHOWN: Record<string, string> = { "*": "×", "/": "÷" };
const WRITTEN: Record<string, string> = { "×": "*", "÷": "/" };

const rangeOf = (a: Ref, b: Ref): CellRange => ({
  row: Math.min(a.row, b.row),
  col: Math.min(a.col, b.col),
  rowEnd: Math.max(a.row, b.row),
  colEnd: Math.max(a.col, b.col),
});

const CELL_OR_RANGE = /^\$?[A-Za-z]{1,3}\$?\d+(?::\$?[A-Za-z]{1,3}\$?\d+)?/;
const WORD = /[\p{L}\p{N}_.$]/u;

/** Ссылки «Имя::B1» и «Имя::A1:B3» на таблицы из `names` вне кавычек: где стоят и чья.
 *  Регистр имени не важен, длинное имя проверяется раньше («Таблица 12» — не «Таблица 1»), как в ядре. */
function otherTableRefs(body: string, names: string[]): { from: number; to: number; table: string }[] {
  const byLength = [...names].filter(Boolean).sort((a, b) => b.length - a.length);
  const out: { from: number; to: number; table: string }[] = [];
  let close: string | null = null;
  for (let i = 0; i < body.length; i++) {
    const c = body[i];
    if (close) {
      if (c === close) close = null;
      continue;
    }
    if (c === '"' || c === "«") {
      close = c === '"' ? '"' : "»";
      continue;
    }
    if (i > 0 && WORD.test(body[i - 1])) continue;
    for (const name of byLength) {
      const head = i + name.length;
      if (body.slice(i, head).toLowerCase() !== name.toLowerCase() || body.slice(head, head + 2) !== "::") continue;
      const m = CELL_OR_RANGE.exec(body.slice(head + 2));
      if (!m) continue;
      out.push({ from: i, to: head + 2 + m[0].length, table: name });
      i = head + 1 + m[0].length;
      break;
    }
  }
  return out;
}

/** Формула (без «=») кусками для строки редактора; `names` — имена таблиц слайда. */
export function formulaParts(body: string, names: string[] = []): FormulaPart[] {
  const out: FormulaPart[] = [];
  let at = 0;
  for (const r of otherTableRefs(body, names)) {
    out.push(...ownTableParts(body.slice(at, r.from)));
    const text = body.slice(r.from, r.to);
    const [cell] = ownTableParts(text.slice(text.lastIndexOf("::") + 2));
    if (cell?.kind === "ref") out.push({ kind: "ref", text, range: cell.range, table: r.table });
    at = r.to;
  }
  out.push(...ownTableParts(body.slice(at)));
  return withCalls(out);
}

/** Имя функции прямо перед «(». */
const CALL_NAME = /[\p{L}_][\p{L}\p{N}_.]*$/u;

/** Текст кусков — на имена функций со скобкой («fn») и их закрывающие скобки («end»);
 *  скобки без имени и всё в кавычках — текст. Пара скобок может обнимать ссылки. */
function withCalls(parts: FormulaPart[]): FormulaPart[] {
  const out: FormulaPart[] = [];
  const open: ("fn" | "group")[] = [];
  const text = (t: string) => {
    if (!t) return;
    const prev = out[out.length - 1];
    if (prev?.kind === "text") prev.text += t;
    else out.push({ kind: "text", text: t });
  };
  // Строка в кавычках может тянуться через несколько текстовых кусков.
  let close: string | null = null;
  for (const p of parts) {
    if (p.kind !== "text") {
      out.push(p);
      continue;
    }
    let from = 0;
    const t = p.text;
    for (let i = 0; i < t.length; i++) {
      const c = t[i];
      if (close) {
        if (c === close) close = null;
      } else if (c === '"' || c === "«") close = c === '"' ? '"' : "»";
      else if (c === "(") {
        const name = CALL_NAME.exec(t.slice(from, i))?.[0];
        if (name) {
          text(t.slice(from, i - name.length));
          out.push({ kind: "fn", text: `${name}(`, name });
          from = i + 1;
        }
        open.push(name ? "fn" : "group");
      } else if (c === ")" && open.pop() === "fn") {
        text(t.slice(from, i));
        out.push({ kind: "end", text: ")" });
        from = i + 1;
      }
    }
    text(t.slice(from));
  }
  return out;
}

/** Куски формулы, где ссылки — только на свою таблицу. */
function ownTableParts(body: string): FormulaPart[] {
  const ps = formulaPieces(body);
  const out: FormulaPart[] = [];
  // Кавычки могут разрезаться ссылкой только снаружи: в строке ссылок нет.
  const text = (t: string) => {
    if (!t) return;
    const shown = outsideQuotes(t, SHOWN);
    const prev = out[out.length - 1];
    if (prev?.kind === "text") prev.text += shown;
    else out.push({ kind: "text", text: shown });
  };
  for (let i = 0; i < ps.length; i++) {
    const p = ps[i];
    if (typeof p === "string") {
      text(p);
      continue;
    }
    const next = ps[i + 2];
    if (typeof ps[i + 1] === "string" && ps[i + 1] === ":" && next && typeof next !== "string") {
      out.push({ kind: "ref", text: `${writeRef(p)}:${writeRef(next)}`, range: rangeOf(p, next) });
      i += 2;
    } else out.push({ kind: "ref", text: writeRef(p), range: rangeOf(p, p) });
  }
  return out;
}

/** Текст строки редактора — снова формула (без «=»). */
export function fieldToFormula(field: string): string {
  return outsideQuotes(field, WRITTEN);
}

/** «B1»: буквы столбца и номер строки. */
export function cellName(row: number, col: number): string {
  return `${columnLetters(col)}${row + 1}`;
}

/** Цвета ссылок, как у Keynote (замер кадра): по кругу в порядке ссылок в формуле.
 *  `strong` — обводка ячеек и таблетка у курсора, `light` — остальные таблетки. */
export const REF_COLORS = [
  { strong: "rgb(106, 142, 230)", light: "rgb(207, 219, 243)" },
  { strong: "rgb(207, 148, 95)", light: "rgb(250, 228, 207)" },
  { strong: "rgb(189, 103, 211)", light: "rgb(239, 211, 246)" },
  { strong: "rgb(181, 115, 115)", light: "rgb(247, 213, 210)" },
  { strong: "rgb(157, 200, 112)", light: "rgb(211, 234, 189)" },
  { strong: "rgb(164, 143, 223)", light: "rgb(221, 211, 249)" },
] as const;

export const refColor = (i: number) => REF_COLORS[i % REF_COLORS.length];

/** Какая по счёту ссылка кончается ровно у курсора `caret` (она у Keynote сплошная); нет — −1. */
export function refAtCaret(parts: FormulaPart[], caret: number): number {
  let at = 0;
  let k = 0;
  for (const p of parts) {
    at += p.text.length;
    if (p.kind === "ref") {
      if (at === caret) return k;
      k++;
    }
  }
  return -1;
}
