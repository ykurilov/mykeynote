// «Заголовок» и «Подпись» объекта — флажки внизу вкладки «Стиль», как в Keynote.
// Текст — стилем «Подпись» темы, 16 пт, по левому краю (замер Keynote s55); ядро рисует его над и под объектом.
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";
import type { TitlePosition } from "../../bindings/TitlePosition";
import { galleryCaptionPlaceholder } from "./gallery";
import { plainText } from "./objects";

// У текстовых заполнителей подписи по центру, даже у текста по левому краю (замер Keynote 14 k11).
function labelText(text: string, align: "left" | "center"): TextContent {
  const t = plainText("caption", text);
  t.paragraphStyle = { align };
  t.charStyle = { ...t.charStyle, fontSize: 16 };
  t.insets = { top: 4, right: 4, bottom: 6, left: 4 };
  return t;
}

const LABELED_PLACEHOLDERS = new Set(["title", "subtitle", "body"]);

function labelAlign(o: SlideObject): "left" | "center" {
  return o.content.type === "text" ? "center" : "left";
}

/** Флажки есть у фигур (кроме линий), картинок, фильмов и у заголовка и основного текста слайда
 *  (замер Keynote 14 k10, k11); у таблиц и аудио их нет. */
export function labelsApply(objects: SlideObject[]): boolean {
  return (
    objects.length > 0 &&
    objects.every(
      (o) =>
        o.content.type === "image" ||
        o.content.type === "video" ||
        o.content.type === "webVideo" ||
        o.content.type === "liveVideo" ||
        o.content.type === "gallery" ||
        (o.content.type === "text" && o.placeholder !== undefined && LABELED_PLACEHOLDERS.has(o.placeholder)) ||
        (o.content.type === "shape" && o.content.geometry.type !== "line"),
    )
  );
}

export function labelState(objects: SlideObject[], which: "title" | "caption"): boolean | "mixed" {
  const on = objects.filter((o) => o[which] !== undefined).length;
  return on === 0 ? false : on === objects.length ? true : "mixed";
}

export function withTitle(o: SlideObject, on: boolean): SlideObject {
  if (!on) return { ...o, title: undefined };
  return o.title ? o : { ...o, title: { text: labelText("Заголовок", labelAlign(o)), position: "top" } };
}

export function withTitlePosition(o: SlideObject, position: TitlePosition): SlideObject {
  return o.title ? { ...o, title: { ...o.title, position } } : o;
}

export function withCaption(o: SlideObject, on: boolean): SlideObject {
  if (!on) return { ...o, caption: undefined };
  if (o.caption) return o;
  // У галереи подпись по центру, 24 пт (замер Keynote 14.5).
  return { ...o, caption: o.content.type === "gallery" ? galleryCaptionPlaceholder() : labelText("Подпись", labelAlign(o)) };
}
