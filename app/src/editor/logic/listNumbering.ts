// Номера нумерованных списков, как у Keynote: 15 видов номера, многоуровневая
// нумерация и «Начать с» / «Продолжать с предыдущей». Зеркало
// crates/model/src/list_numbering.rs; общие случаи — listNumbering.cases.json.
import type { Bullet } from "../../bindings/Bullet";
import type { ListNumberFormat } from "../../bindings/ListNumberFormat";
import type { NumberKind } from "../../bindings/NumberKind";
import type { NumberWrap } from "../../bindings/NumberWrap";

const KINDS: NumberKind[] = ["decimal", "upperRoman", "lowerRoman", "upperAlpha", "lowerAlpha"];
const WRAPS: NumberWrap[] = ["dot", "parens", "paren"];

/** Все виды в порядке меню «Тип пункта» Keynote: 1. (1) 1) I. (I) I) i. … a). */
export const NUMBER_FORMATS: ListNumberFormat[] = KINDS.flatMap((kind) => WRAPS.map((wrap) => ({ kind, wrap })));

export const DEFAULT_NUMBER_FORMAT: ListNumberFormat = { kind: "decimal", wrap: "dot" };

export type NumberedBullet = Extract<Bullet, { type: "numbered" }>;

/** Нумерация с номером 1 и видом «1.», как «Цифры» у Keynote. */
export function numberedBullet(): NumberedBullet {
  return { type: "numbered", start: 1, format: DEFAULT_NUMBER_FORMAT, tiered: false, restart: false };
}

/** «Число» по умолчанию у Keynote: у римских цифр 36 пт, у остальных 0 (ListNumberFormat::default_bullet_indent). */
export function defaultNumberIndent(format: ListNumberFormat): number {
  return format.kind === "upperRoman" || format.kind === "lowerRoman" ? 36 : 0;
}

/** Номер `n` в этом виде: «3.», «(iii)», «C)». */
export function numberLabel(format: ListNumberFormat, n: number): string {
  const body = numberText(format.kind, n);
  return format.wrap === "dot" ? `${body}.` : format.wrap === "parens" ? `(${body})` : `${body})`;
}

/** Номер без скобок и точки, как в поле «Начать с:» Keynote: «3», «III», «c». */
export function numberText(kind: NumberKind, n: number): string {
  if (n === 0) return "0";
  switch (kind) {
    case "decimal":
      return String(n);
    case "upperRoman":
      return roman(n);
    case "lowerRoman":
      return roman(n).toLowerCase();
    case "upperAlpha":
      return alpha(n);
    case "lowerAlpha":
      return alpha(n).toLowerCase();
  }
}

const ROMAN: [number, string][] = [[1000, "M"], [900, "CM"], [500, "D"], [400, "CD"], [100, "C"], [90, "XC"], [50, "L"], [40, "XL"], [10, "X"], [9, "IX"], [5, "V"], [4, "IV"], [1, "I"]];

function roman(n: number): string {
  let out = "";
  for (const [value, digits] of ROMAN) {
    while (n >= value) {
      out += digits;
      n -= value;
    }
  }
  return out;
}

/** A…Z, затем AA…ZZ, AAA…: буква повторяется, как в PowerPoint. */
function alpha(n: number): string {
  return String.fromCharCode(65 + ((n - 1) % 26)).repeat(Math.floor((n - 1) / 26) + 1);
}

/** Обратно из поля «Начать с:»: цифры — всегда, иначе в виде списка («III», «c», «AA»). Не разобрать — undefined. */
export function parseNumberText(kind: NumberKind, raw: string): number | undefined {
  const t = raw.trim().toUpperCase();
  if (/^\d+$/.test(t)) return Number(t);
  if ((kind === "upperRoman" || kind === "lowerRoman") && /^[MDCLXVI]+$/.test(t)) {
    let n = 0;
    let rest = t;
    for (const [value, digits] of ROMAN) {
      while (rest.startsWith(digits)) {
        n += value;
        rest = rest.slice(digits.length);
      }
    }
    return n;
  }
  if ((kind === "upperAlpha" || kind === "lowerAlpha") && /^([A-Z])\1*$/.test(t)) return (t.length - 1) * 26 + (t.charCodeAt(0) - 64);
  return undefined;
}

/** Счёт номеров по абзацам текста сверху вниз. */
export class ListCounter {
  private counters = new Array<number>(10).fill(0);
  /** Маркер предыдущего номера на каждом уровне текущего списка. */
  private last = new Array<Bullet | null>(10).fill(null);
  /** Идёт ли нумерованный список: абзац без нумерации его прерывает. */
  private inList = false;

  /** Маркер абзаца уровня `level` (0..9): символ, номер или ничего. */
  label(bullet: Bullet, level: number): string | null {
    const lvl = Math.min(Math.max(level, 0), this.counters.length - 1);
    if (bullet.type !== "numbered") {
      this.counters.fill(0);
      this.last.fill(null);
      this.inList = false;
      return bullet.type === "char" ? bullet.char : null;
    }
    const format = bullet.format ?? DEFAULT_NUMBER_FORMAT;
    // Глубже текущего уровня счёт начинается заново, выше — продолжается.
    this.counters.fill(0, lvl + 1);
    this.last.fill(null, lvl + 1);
    // «Начать с:» на несколько абзацев подряд (стиль на весь текст) — один список,
    // как выделение в Keynote: заново считает только первый из одинаковых.
    const sameRestart = bullet.restart && sameNumbering(this.last[lvl], bullet);
    const continues = this.inList && (!bullet.restart || sameRestart) && this.counters[lvl] > 0;
    this.counters[lvl] = continues ? this.counters[lvl] + 1 : bullet.start;
    this.last[lvl] = bullet;
    this.inList = true;
    const own = numberLabel(format, this.counters[lvl]);
    if (!bullet.tiered) return own;
    return this.counters.slice(0, lvl).map((n) => numberLabel(format, Math.max(n, 1))).join("") + own;
  }
}

function sameNumbering(a: Bullet | null, b: NumberedBullet): boolean {
  if (a?.type !== "numbered") return false;
  const fa = a.format ?? DEFAULT_NUMBER_FORMAT;
  const fb = b.format ?? DEFAULT_NUMBER_FORMAT;
  return a.start === b.start && a.tiered === b.tiered && a.restart === b.restart && fa.kind === fb.kind && fa.wrap === fb.wrap;
}
