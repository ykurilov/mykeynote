import type { SlideObject } from "../../../../bindings/SlideObject";

/**
 * Как у Keynote 14.5: «Буквица» есть только у одной фигуры с текстом — не у заполнителей, текстового блока и таблицы.
 * Если буквица у заполнителя или блока уже стоит (старый документ, агент), секция видна, чтобы её можно было снять.
 */
export function dropCapShown(objects: readonly SlideObject[]): boolean {
  if (objects.length !== 1) return false;
  const c = objects[0].content;
  if (c.type === "shape") return true;
  if (c.type !== "text") return false;
  const on = (lines: number | undefined) => (lines ?? 0) > 0;
  return on(c.text.paragraphStyle.dropCapLines) || c.text.body.paragraphs.some((p) => on(p.style.dropCapLines));
}
