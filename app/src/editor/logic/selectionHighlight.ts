// Выделение текста в поле, как у Keynote: заливка по строкам без просветов между ними и синий «¶»
// в конце каждого выделенного абзаца. Пока фокус в поле — голубая заливка (knQ29-active), когда
// фокус ушёл в инспектор — серая (knQ25-sel).
import type { Rect } from "./geometry";

/** Цвет заливки выделения у Keynote, пока фокус в поле. */
export const ACTIVE_SELECTION_COLOR = "#bad6fb";
/** Цвет заливки выделения у Keynote, когда фокус в инспекторе. */
export const INACTIVE_SELECTION_COLOR = "#dcdcdc";
/** Цвет знака «¶» выделенного конца абзаца у Keynote. */
export const PILCROW_COLOR = "#4986e4";

/** Знак «¶» по кеглю строки: отступ от текста, подъём низа над базовой линией и кегль знака — доли
 *  кегля строки; ширина знака — доля его кегля (knQ25-sel: кегль 80 px — 5, 15, знак 11×17 px). */
export const PILCROW = { gap: 0.06, rise: 0.19, size: 0.3, width: 0.46 };

/** Куски одной строки (по вертикали перекрываются больше чем наполовину) — в один прямоугольник. */
export function joinLines(pieces: Rect[]): Rect[] {
  const sorted = pieces.filter((r) => r.width > 0 || r.height > 0).sort((a, b) => a.y - b.y || a.x - b.x);
  const lines: Rect[] = [];
  for (const r of sorted) {
    const last = lines[lines.length - 1];
    const overlap = last ? Math.min(last.y + last.height, r.y + r.height) - Math.max(last.y, r.y) : 0;
    if (last && overlap > Math.min(last.height, r.height) / 2) {
      const x = Math.min(last.x, r.x);
      const y = Math.min(last.y, r.y);
      lines[lines.length - 1] = { x, y, width: Math.max(last.x + last.width, r.x + r.width) - x, height: Math.max(last.y + last.height, r.y + r.height) - y };
    } else lines.push({ ...r });
  }
  return lines;
}

/**
 * Заливка по прямоугольникам кусков текста: куски одной строки сливаются в один,
 * соседние строки смыкаются (интервал между ними тоже залит, как у Keynote).
 */
export function selectionLines(pieces: Rect[]): Rect[] {
  const lines = joinLines(pieces);
  for (let i = 1; i < lines.length; i++) {
    const above = lines[i - 1];
    const gap = lines[i].y - (above.y + above.height);
    if (gap > 0) lines[i] = { ...lines[i], y: lines[i].y - gap, height: lines[i].height + gap };
  }
  return lines;
}

export interface LineSlot {
  top: number;
  bottom: number;
}

/**
 * Полосы строк абзаца на всю высоту строки, как у Keynote (knS-ed-sel: полоса слова — весь шаг
 * строки, от верха строки до верха следующей; у последней строки — вместе с «После абзаца»).
 * `contentTop` — верх строк абзаца (без «Перед абзацем»), `bottom` — низ абзаца с «После абзаца»,
 * `lines` — буквы строк (joinLines), сверху вниз. Верх строки — верх её букв, поднятый на столько же,
 * на сколько буквы первой строки ниже верха абзаца.
 */
export function paragraphLineSlots(contentTop: number, bottom: number, lines: Rect[]): LineSlot[] {
  if (!lines.length) return [];
  const lift = Math.max(0, lines[0].y - contentTop);
  const tops = lines.map((l, i) => (i === 0 ? contentTop : l.y - lift));
  return lines.map((l, i) => {
    const last = i === lines.length - 1;
    const next = tops[i + 1];
    // Следующая строка выше (перенос в другую колонку) — низ по своим буквам.
    const own = l.y + l.height + lift;
    return { top: tops[i], bottom: last ? Math.max(bottom, own) : next > tops[i] ? next : own };
  });
}

/** Кусок выделения — на всю высоту своей строки (строка, которой принадлежит середина куска). */
export function pieceOnSlot(piece: Rect, lines: Rect[], slots: LineSlot[]): Rect {
  const middle = piece.y + piece.height / 2;
  const i = lines.findIndex((l) => middle >= l.y && middle <= l.y + l.height);
  if (i < 0) return piece;
  return { ...piece, y: slots[i].top, height: slots[i].bottom - slots[i].top };
}
