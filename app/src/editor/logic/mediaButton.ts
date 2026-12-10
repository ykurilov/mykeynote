// Кнопка выбора картинки в правом нижнем углу заполнителя-картинки, как в Keynote:
// только пока в нём образец темы. Свою картинку или видео Keynote 14.5 показывает без значка.
import type { SlideObject } from "../../bindings/SlideObject";

export function showsMediaButton(o: SlideObject): boolean {
  return o.placeholder === "media" && o.content.type === "shape";
}
