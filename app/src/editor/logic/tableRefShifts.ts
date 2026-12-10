// Ссылки «Имя::B2» из других таблиц слайда едут за ячейками, как в Keynote, когда в той
// таблице вставили, удалили или переставили строки (столбцы). Правка таблицы помечает её
// копию: что сдвинулось. Перед отправкой в ядро метка превращается в команду
// `shiftTableReferences` в той же пачке — один шаг отмены. Метка — символ: в ядро она
// не уходит, а копии таблицы через «...» её сохраняют.
import type { Command } from "../../bindings/Command";
import type { RefShift } from "../../bindings/RefShift";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TableObject } from "../../bindings/TableObject";

const SHIFTS = Symbol("tableRefShifts");

/** Сдвиги одной правки; `sent` — команда уже ушла (копию той же правки второй раз не двигаем). */
type Mark = { shifts: RefShift[]; sent: boolean };
type Marked = { [SHIFTS]?: Mark };

/** Таблица `t` после ещё одного сдвига (к прежним, если правка не отправлена). */
export function markShift(t: TableObject, shift: RefShift): TableObject {
  const prev = (t as Marked)[SHIFTS];
  const shifts = prev && !prev.sent ? [...prev.shifts, shift] : [shift];
  return { ...t, [SHIFTS]: { shifts, sent: false } } as TableObject;
}

/** Копия таблицы без пометки сдвигов: для новой таблицы, на которую никто не ссылается. */
export function withoutShiftMark(t: TableObject): TableObject {
  if (!(t as Marked)[SHIFTS]) return t;
  const { [SHIFTS]: _, ...clean } = t as TableObject & Marked;
  return clean as TableObject;
}

function shiftCommands(slide: string, objects: SlideObject[], marks: Mark[]): Command[] {
  const out: Command[] = [];
  for (const o of objects) {
    if (o.content.type === "group") out.push(...shiftCommands(slide, o.content.objects, marks));
    if (o.content.type !== "table") continue;
    const mark = (o.content as Marked)[SHIFTS];
    if (!mark || mark.sent || marks.includes(mark)) continue;
    marks.push(mark);
    out.push({ type: "shiftTableReferences", slide, table: o.id, shifts: mark.shifts });
  }
  return out;
}

/** Команды с правками таблиц, где сдвинулись строки или столбцы: за каждой — сдвиг ссылок. */
function expand(c: Command, marks: Mark[]): Command[] {
  if (c.type === "updateObjects") return [c, ...shiftCommands(c.slide, c.objects, marks)];
  if (c.type === "batch" || c.type === "editLayout") {
    const commands = c.commands.flatMap((x) => expand(x, marks));
    return [commands.length === c.commands.length && commands.every((x, i) => x === c.commands[i]) ? c : { ...c, commands }];
  }
  return [c];
}

/** Подпись «Отменить …» для правки без своей подписи — по тому, что случилось с таблицей. */
function shiftLabel(marks: Mark[]): string {
  const kinds = new Set(marks.flatMap((m) => m.shifts.map((s) => s.kind)));
  if (kinds.size !== 1) return "изменение таблицы";
  const LABELS: Record<RefShift["kind"], string> = {
    insertRow: "добавление строки",
    deleteRow: "удаление строки",
    insertColumn: "добавление столбца",
    deleteColumn: "удаление столбца",
    rows: "сортировку",
    moveRows: "перемещение строк",
    moveColumns: "перемещение столбцов",
  };
  return LABELS[[...kinds][0]];
}

/**
 * Команда для ядра: со сдвигом ссылок на таблицы, которые правка пометила. `sent` зовут,
 * когда ядро команду приняло: та же копия таблицы, посланная снова, ссылки второй раз не
 * двигает, а не дошедшая до ядра правка (ошибка, неприменимо к макету) — двинет при повторе.
 */
export function withTableShifts(c: Command): { command: Command; sent: () => void } {
  const marks: Mark[] = [];
  const out = expand(c, marks);
  const sent = () => marks.forEach((m) => (m.sent = true));
  return { command: out.length === 1 ? out[0] : { type: "batch", label: shiftLabel(marks), commands: out }, sent };
}
