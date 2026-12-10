// Набор без выделения, как в Keynote (замеры 30.11): первая же буква уходит в заголовок
// слайда — нового или старого; если в заголовке свой текст, набор его заменяет.
import type { SlideObject } from "../../bindings/SlideObject";

/** Id заголовка, куда пойдёт набор без выделения; null — некуда. */
export function typingTarget(objects: readonly SlideObject[]): string | null {
  const title = objects.find((o) => o.placeholder === "title" && o.content.type === "text");
  return title && !title.locked ? title.id : null;
}
