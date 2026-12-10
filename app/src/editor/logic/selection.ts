// Выбор объектов на слайде и слайдов в ленте.
import type { Frame } from "../../bindings/Frame";
import type { ObjectContent } from "../../bindings/ObjectContent";
import {
  curveHit,
  elbowHit,
  frameBounds,
  pointInFrame,
  rectsIntersect,
  type Point,
  type Rect,
} from "./geometry";

interface Hittable {
  id: string;
  frame: Frame;
  content?: ObjectContent;
}

function hits(o: Hittable, p: Point, tolerance: number): boolean {
  const g = o.content?.type === "shape" ? o.content.geometry : null;
  // Кривая ловится по самой линии: её середина уходит за рамку.
  // Угловая — по её отрезкам.
  if (g?.type === "line" && g.elbow) return elbowHit(o.frame, g.elbow, p, tolerance + 4);
  if (g?.type === "line" && g.bend !== undefined) return curveHit(o.frame, g.bend, p, tolerance + o.frame.height / 2);
  return pointInFrame(p, o.frame, tolerance);
}

/** Верхний объект под точкой. `tolerance` помогает попасть в тонкие линии. */
export function hitTest(
  objects: readonly Hittable[],
  p: Point,
  tolerance = 0,
): string | null {
  for (let i = objects.length - 1; i >= 0; i--) {
    if (hits(objects[i], p, tolerance)) return objects[i].id;
  }
  return null;
}

/** Объекты, которых коснулась рамка выбора (в порядке слоёв). */
export function objectsInMarquee(
  objects: readonly Hittable[],
  marquee: Rect,
): string[] {
  return objects
    .filter((o) => rectsIntersect(frameBounds(o.frame), marquee))
    .map((o) => o.id);
}

export interface SlideSelection {
  selected: string[];
  anchor: string | null;
}

/** Щелчок по миниатюре: обычный, с Shift (диапазон) или с Cmd (добавить/убрать). */
export function clickSlide(
  current: SlideSelection,
  clicked: string,
  order: readonly string[],
  mods: { shift?: boolean; toggle?: boolean },
): SlideSelection {
  if (mods.shift && current.anchor && order.includes(current.anchor)) {
    const a = order.indexOf(current.anchor);
    const b = order.indexOf(clicked);
    const [from, to] = a < b ? [a, b] : [b, a];
    return { selected: order.slice(from, to + 1), anchor: current.anchor };
  }
  if (mods.toggle) {
    const has = current.selected.includes(clicked);
    if (has && current.selected.length === 1) return current;
    const set = new Set(current.selected);
    if (has) set.delete(clicked);
    else set.add(clicked);
    return {
      selected: order.filter((id) => set.has(id)),
      anchor: has ? current.anchor : clicked,
    };
  }
  return { selected: [clicked], anchor: clicked };
}

/**
 * Щелчок без сдвига по объекту с текстом, который уже был единственным
 * выбранным, сразу начинает ввод с курсором в точке щелчка, как в Keynote.
 * Первый щелчок только выбирает; перетаскивание по-прежнему двигает объект.
 */
export function clickStartsTyping(
  selectedBefore: readonly string[],
  hit: string,
  click: { additive: boolean; moved: boolean; holdsText: boolean },
): boolean {
  return (
    click.holdsText &&
    !click.additive &&
    !click.moved &&
    selectedBefore.length === 1 &&
    selectedBefore[0] === hit
  );
}
