// Автозаполнение, как в Keynote: жёлтую точку на нижней или правой кромке
// выбранных ячеек тянут вниз или вправо, и ячейки дальше заполняются по ряду.
// Замер Keynote 14.5 (30.11), из одной ячейки: число и дата копируются, текст с
// числом на конце растёт на единицу, дни недели и месяцы идут по кругу (месяцы —
// строчными), формула едет со ссылками без «$». Из нескольких ячеек (по справке
// Apple, не замерено): числа и номера в тексте — тем же шагом, остальное повторяется
// по кругу. Вид ячейки едет вместе с текстом. Так же — в модели
// (crates/model/src/table/autofill.rs), общие случаи — fixtures/tableAutofillCases.json.
import type { TableCell } from "../../bindings/TableCell";
import type { TableObject } from "../../bindings/TableObject";
import { parseCellNumber } from "./cellControls";
import { moveReferences } from "./formulaRefs";
import { cellPlainText, updateCell } from "./table";
import { cellPlaces, type CellRange } from "./tableLook";

export type AutofillDirection = "down" | "right";

/** Списки, по которым идёт ряд; ряд пишет их слова так, как они здесь. */
const LISTS: string[][] = [
  ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"],
  ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"],
  ["январь", "февраль", "март", "апрель", "май", "июнь", "июль", "август", "сентябрь", "октябрь", "ноябрь", "декабрь"],
  ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
  ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
  ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
];

const mod = (a: number, n: number) => ((a % n) + n) % n;

/** Шаг ряда из значений: одно — `single`, несколько — средний, если ряд ровный; иначе null. */
function stepOf(v: number[], single: number): number | null {
  if (v.length === 1) return single;
  const step = (v[v.length - 1] - v[0]) / (v.length - 1);
  return v.every((x, i) => Math.abs(x - (v[0] + step * i)) < 1e-9) ? step : null;
}

/** Текст `k`-й новой ячейки (с единицы) после исходных `src`; null — повторять исходные по кругу. */
function seriesText(src: string[], k: number): string | null {
  if (src.some((s) => s === "" || s.startsWith("="))) return null;
  const dates = src.map((s) => /^(\d{2})\.(\d{2})\.(\d{4})$/u.exec(s.trim()));
  if (dates.every((m) => m)) {
    const days = dates.map((m) => Date.UTC(Number(m![3]), Number(m![2]) - 1, Number(m![1])) / 86_400_000);
    const step = stepOf(days, 0);
    if (step === null || step === 0 || !Number.isInteger(step)) return null;
    const d = new Date((days[days.length - 1] + step * k) * 86_400_000);
    const two = (v: number) => String(v).padStart(2, "0");
    return `${two(d.getUTCDate())}.${two(d.getUTCMonth() + 1)}.${d.getUTCFullYear()}`;
  }
  const numbers = src.map(parseCellNumber);
  if (numbers.every((n) => n !== null)) {
    const step = stepOf(numbers as number[], 0);
    if (step === null || step === 0) return null;
    const value = (numbers[numbers.length - 1] as number) + step * k;
    // Дальше 15 знаков числа неточны — ряд не продолжаем; запись без «e», как в модели.
    if (Math.abs(value) >= 1e15) return null;
    const text = value.toFixed(10).replace(/\.?0+$/u, "");
    return src.some((s) => s.includes(",")) ? text.replace(".", ",") : text;
  }
  const tails = src.map((s) => /^(.*\D)(\d+)$/su.exec(s));
  if (tails.every((m) => m && m[1] === tails[0]![1])) {
    const step = stepOf(tails.map((m) => Number(m![2])), 1);
    if (step === null || !Number.isInteger(step)) return null;
    const last = tails[tails.length - 1]![2];
    const n = Number(last) + step * k;
    if (n < 0) return null;
    return tails[0]![1] + String(n).padStart(last.startsWith("0") ? last.length : 0, "0");
  }
  for (const list of LISTS) {
    const at = src.map((s) => list.findIndex((w) => w.toLocaleLowerCase("ru") === s.trim().toLocaleLowerCase("ru")));
    if (at.some((i) => i < 0)) continue;
    const step = stepOf(at, 1);
    if (step === null || !Number.isInteger(step)) return null;
    return list[mod(at[at.length - 1] + step * k, list.length)];
  }
  return null;
}

function withText(cell: TableCell, text: string): TableCell {
  const first = cell.text.body.paragraphs[0];
  const run = first?.runs[0];
  return {
    ...cell,
    colSpan: 1,
    rowSpan: 1,
    text: {
      ...cell.text,
      body: { paragraphs: [{ runs: [{ text, style: run?.style ?? {} }], style: first?.style ?? {}, level: first?.level ?? 0 }] },
    },
  };
}

/** Таблица после протяжки точки из `from` на `count` строк вниз или столбцов вправо
 *  (за край таблицы — нет). Объединённые ячейки по пути — та же таблица. */
export function autofill(t: TableObject, from: CellRange, dir: AutofillDirection, count: number): TableObject {
  const down = dir === "down";
  const limit = down ? t.rows.length - 1 - from.rowEnd : t.columns.length - 1 - from.colEnd;
  const n = Math.min(count, limit);
  if (n <= 0) return t;
  const area = down ? { ...from, rowEnd: from.rowEnd + n } : { ...from, colEnd: from.colEnd + n };
  const places = cellPlaces(t);
  const touched = places.filter((p) => p.row <= area.rowEnd && p.rowEnd > area.row && p.col <= area.colEnd && p.colEnd > area.col);
  if (touched.some((p) => p.rowEnd - p.row > 1 || p.colEnd - p.col > 1)) return t;
  const at = (row: number, col: number) => places.find((p) => p.row === row && p.col === col)!.cell;

  let out = t;
  const lines = down ? [from.col, from.colEnd] : [from.row, from.rowEnd];
  const len = down ? from.rowEnd - from.row + 1 : from.colEnd - from.col + 1;
  for (let line = lines[0]; line <= lines[1]; line++) {
    const cellOf = (i: number) => (down ? at(from.row + i, line) : at(line, from.col + i));
    const src = Array.from({ length: len }, (_, i) => cellPlainText(cellOf(i)));
    for (let k = 1; k <= n; k++) {
      const j = len - 1 + k;
      const i = j % len;
      const series = seriesText(src, k);
      const source = cellOf(series === null ? i : len - 1);
      const text = series ?? (src[i].startsWith("=") ? moveReferences(src[i], down ? j - i : 0, down ? 0 : j - i) : src[i]);
      const row = down ? from.row + j : line;
      const col = down ? line : from.col + j;
      out = updateCell(out, row, col, () => withText(source, text));
    }
  }
  return out;
}

/** Сколько строк или столбцов заполнит точка, отпущенная над клеткой `over`. */
export function autofillTarget(from: CellRange, dir: AutofillDirection, over: { row: number; col: number }): { dir: AutofillDirection; count: number } {
  return { dir, count: Math.max(0, dir === "down" ? over.row - from.rowEnd : over.col - from.colEnd) };
}
