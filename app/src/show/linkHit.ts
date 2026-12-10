// Щелчок в показе: ссылка объекта под указателем (верхнего видимого), как в Keynote.
import type { ObjectLink } from "../bindings/ObjectLink";
import type { SlideObject } from "../bindings/SlideObject";
import { pointInGroupSpace } from "../editor/logic/arrange";
import type { Point } from "../editor/logic/geometry";
import { hitTest } from "../editor/logic/selection";

/** Ссылка верхнего объекта под точкой слайда; `hidden` — объекты, которые ещё не появились или уже ушли. */
export function linkAt(objects: readonly SlideObject[], p: Point, hidden: ReadonlySet<string>): ObjectLink | null {
  const id = hitTest(objects.filter((o) => !hidden.has(o.id)), p);
  const top = objects.find((o) => o.id === id);
  if (!top) return null;
  if (top.content.type === "group") {
    const inner = linkAt(top.content.objects, pointInGroupSpace(p, top), hidden);
    if (inner) return inner;
  }
  return top.link ?? null;
}
