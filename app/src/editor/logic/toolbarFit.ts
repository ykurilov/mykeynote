// Ужатие панели инструментов, как у Keynote: когда кнопкам не хватает ширины
// окна, гибкие промежутки сжимаются до нуля, затем кнопки прячутся по очереди
// (порядок снят с Keynote), а справа встаёт » с меню спрятанных.

export interface ToolbarSlot {
  id: string;
  /** Ширина кнопки или постоянного промежутка, пт. */
  width: number;
  /** Очередь на скрытие: меньше — прячется раньше; нет — не прячется никогда. */
  hideRank?: number;
}

/** Кнопки, которые не помещаются в `available` пт; при любой спрятанной справа нужно место под ». */
export function hiddenToolbarSlots(slots: ToolbarSlot[], available: number, overflowWidth: number): string[] {
  let used = slots.reduce((sum, s) => sum + s.width, 0);
  if (used <= available) return [];
  used += overflowWidth;
  const queue = slots.filter((s) => s.hideRank !== undefined).sort((a, b) => a.hideRank! - b.hideRank!);
  const hidden: string[] = [];
  for (const s of queue) {
    if (used <= available) break;
    hidden.push(s.id);
    used -= s.width;
  }
  return hidden;
}
