// Группы слайдов в навигаторе: слайд правее предыдущего — его «ребёнок».
// Сдвиг не больше чем на шаг правее предыдущего слайда (ядро подравнивает так же).

export const MAX_SLIDE_INDENT = 5;

interface GroupSlide {
  id: string;
  indent: number;
  collapsed: boolean;
}

/** Под слайдом есть группа: следующий слайд сдвинут правее. */
export function hasGroup(slides: GroupSlide[], i: number): boolean {
  return (slides[i + 1]?.indent ?? 0) > slides[i].indent;
}

/** Слайды, спрятанные в свёрнутых группах. */
export function groupHidden(slides: GroupSlide[]): Set<string> {
  const hidden = new Set<string>();
  let foldAt: number | null = null;
  for (const s of slides) {
    if (foldAt !== null && s.indent > foldAt) {
      hidden.add(s.id);
      continue;
    }
    foldAt = s.collapsed ? s.indent : null;
  }
  return hidden;
}

/** Новый сдвиг выбранных слайдов (Tab — `1`, Shift+Tab — `-1`); их группы едут следом. */
export function indentChanges(slides: GroupSlide[], selected: Set<string>, delta: 1 | -1): { slide: string; indent: number }[] {
  const out: { slide: string; indent: number }[] = [];
  let prev: number | null = null;
  let carry: { base: number; shift: number } | null = null;
  for (const s of slides) {
    let target = s.indent;
    const moving = selected.has(s.id);
    if (moving) target = s.indent + delta;
    else if (carry && s.indent > carry.base) target = s.indent + carry.shift;
    else carry = null;
    const max = prev === null ? 0 : Math.min(MAX_SLIDE_INDENT, prev + 1);
    target = Math.max(0, Math.min(max, target));
    if (moving) carry = { base: s.indent, shift: target - s.indent };
    if (target !== s.indent) out.push({ slide: s.id, indent: target });
    prev = target;
  }
  return out;
}

// ---------- Перетаскивание в ленте (замер Keynote 14.5)

/** Сдвиг мыши вбок на один уровень вложения, pt. */
export const DRAG_LEVEL_STEP = 12;

/** Уровень под мышью: исходный плюс целое вниз от сдвига на шаг — вправо от 12 pt, влево сразу. */
export function dragLevel(startLevel: number, dx: number): number {
  return startLevel + Math.floor(dx / DRAG_LEVEL_STEP);
}

/** Подпись отмены перетаскивания, как «Отменить перемещение слайда» в Keynote. */
export function slideDropLabel(count: number): string {
  return count === 1 ? "перемещение слайда" : "перемещение слайдов";
}

/**
 * Что едет при перетаскивании: выбранные слайды и спрятанные в их свёрнутых группах.
 * Дети раскрытой группы остаются на месте, как в Keynote.
 */
export function draggedSlides(slides: GroupSlide[], ids: readonly string[]): string[] {
  const picked = new Set(ids);
  const hidden = groupHidden(slides);
  const out: string[] = [];
  let carrying = false;
  for (const s of slides) {
    if (picked.has(s.id)) {
      out.push(s.id);
      carrying = true;
    } else if (carrying && hidden.has(s.id)) out.push(s.id);
    else carrying = false;
  }
  return out;
}

/** Уровни, доступные на месте `insertAt` исходной ленты: не правее чем на шаг от слайда над местом. */
export function dropLevels(slides: GroupSlide[], dragged: readonly string[], insertAt: number): { min: number; max: number } {
  const moving = new Set(draggedSlides(slides, dragged));
  const above = slides.slice(0, insertAt).filter((s) => !moving.has(s.id)).at(-1);
  return { min: 0, max: above ? Math.min(MAX_SLIDE_INDENT, above.indent + 1) : 0 };
}

/** Подравнивание, как в ядре: первый без сдвига, дальше — не больше чем на шаг правее предыдущего. */
function leveled(indents: number[]): number[] {
  const out: number[] = [];
  for (const n of indents) out.push(Math.max(0, Math.min(n, out.length ? Math.min(MAX_SLIDE_INDENT, out[out.length - 1] + 1) : 0)));
  return out;
}

export interface SlideDropPlan {
  /** Индекс для команды moveSlides; null — порядок не меняется. */
  toIndex: number | null;
  /** Слайды для moveSlides: выбранные и их свёрнутые группы. */
  moving: string[];
  order: string[];
  /** Сдвиги сверху вниз — только те, что ядро не подравняет само после предыдущих. */
  indents: { slide: string; indent: number }[];
}

/**
 * Бросок выбранных слайдов (`dragged`) на место `insertAt` исходной ленты с уровнем `level`.
 * Каждый выбранный встаёт на этот уровень, свёрнутые дети едут следом со своим сдвигом.
 */
export function slideDrop(slides: GroupSlide[], dragged: readonly string[], insertAt: number, level: number): SlideDropPlan {
  const moving = draggedSlides(slides, dragged);
  const set = new Set(moving);
  const { min, max } = dropLevels(slides, dragged, insertAt);
  const top = Math.max(min, Math.min(max, level));
  const roots = new Set(dragged);
  const wanted = new Map<string, number>();
  let shift = 0;
  for (const s of slides) {
    if (!set.has(s.id)) continue;
    if (roots.has(s.id)) shift = top - s.indent;
    wanted.set(s.id, s.indent + shift);
  }
  const next = [
    ...slides.slice(0, insertAt).filter((s) => !set.has(s.id)),
    ...slides.filter((s) => set.has(s.id)),
    ...slides.slice(insertAt).filter((s) => !set.has(s.id)),
  ];
  const order = next.map((s) => s.id);
  const toIndex = order.every((id, i) => id === slides[i].id) ? null : slides.slice(0, insertAt).filter((s) => !set.has(s.id)).length;
  // Как ядро выполнит пачку: перенос, затем сдвиги сверху вниз, после каждого — подравнивание.
  const final = leveled(next.map((s) => wanted.get(s.id) ?? s.indent));
  let current = leveled(next.map((s) => s.indent));
  const indents: { slide: string; indent: number }[] = [];
  next.forEach((s, i) => {
    if (current[i] === final[i]) return;
    indents.push({ slide: s.id, indent: final[i] });
    current[i] = final[i];
    current = leveled(current);
  });
  return { toIndex, moving, order, indents };
}
