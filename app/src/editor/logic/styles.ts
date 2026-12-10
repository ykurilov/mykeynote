// Сетка стилей темы: какой набор подходит объекту и как стиль ложится на объект.
import type { ObjectStyle } from "../../bindings/ObjectStyle";
import type { SlideObject } from "../../bindings/SlideObject";
import type { Theme } from "../../bindings/Theme";
import type { TextContent } from "../../bindings/TextContent";
import { docColorCss } from "./docColor";
import { gradientCssStops } from "./gradientStops";
import { lineEnds, withLineEnds, type WithEnds } from "./lineEnds";
import { keynoteShadow } from "./shadow";

export type StyleKind = "shape" | "textBox" | "image" | "line";

/** Линия для инспектора, как у Keynote: прямая, кривая и открытый контур пера. */
export const isLineLike = (o: SlideObject) =>
  o.content.type === "shape" && (o.content.geometry.type === "line" || (o.content.geometry.type === "path" && !/z/i.test(o.content.geometry.d)));
const isLine = isLineLike;

/** Какую сетку показывать для выделения: фигуры, текстовые блоки или ничего. */
export function styleKind(objects: SlideObject[]): StyleKind | null {
  if (!objects.length) return null;
  // Заполнитель макета (заголовок, основной текст) в Keynote берёт стили фигуры.
  if (objects.every((o) => (o.content.type === "shape" && !isLine(o)) || (o.content.type === "text" && o.placeholder))) return "shape";
  if (objects.every((o) => o.content.type === "text")) return "textBox";
  if (objects.every((o) => o.content.type === "image" || o.content.type === "video" || o.content.type === "webVideo" || o.content.type === "liveVideo")) return "image";
  if (objects.every(isLine)) return "line";
  return null;
}

/** Чему ставится вид (заливка, обводка, стиль) из вкладки «Стиль»: у группы,
 *  как в Keynote, — всем объектам внутри неё; тень, отражение и непрозрачность
 *  остаются у самой группы. */
export function lookTargets(objects: SlideObject[]): SlideObject[] {
  return objects.flatMap((o) => (o.content.type === "group" ? lookTargets(o.content.objects) : [o]));
}

/** Сетка объекта, как у Keynote: стили темы, затем свои стили документа. Та же таблица — `Theme::style_grid` в ядре. */
export const stylesOf = (theme: Theme, kind: StyleKind): ObjectStyle[] => [...themeStyles(theme, kind), ...ownStyles(theme, kind)];

/** Стили темы в сетке. У линий и картинок это стили Keynote (у картинок — набор темы `themeImageStyles`,
 *  без него — «Простой белой»), пока документ их не переопределил или не удалил (`keynoteLineStyles`, `keynoteImageStyles`). */
export function themeStyles(theme: Theme, kind: StyleKind): ObjectStyle[] {
  if (kind === "shape") return theme.shapeStyles;
  if (kind === "textBox") return theme.textBoxStyles;
  if (kind === "line") return theme.keynoteLineStyles ?? builtinLineStyles(theme);
  return theme.keynoteImageStyles ?? (theme.themeImageStyles?.length ? theme.themeImageStyles : builtinImageStyles());
}

/** Свои стили документа — после стилей темы, перед «+». */
export function ownStyles(theme: Theme, kind: StyleKind): ObjectStyle[] {
  const own = kind === "shape" ? theme.ownShapeStyles : kind === "textBox" ? theme.ownTextBoxStyles : kind === "line" ? theme.lineStyles : theme.imageStyles;
  return own ?? [];
}

/** «Стили линии», как у Keynote: стили темы (`themeLineStyles`; у темы без своих — сплошные 1 пт шестью
 *  первыми цветами акцента, без них — цветом текста), затем свои стили документа (`theme.lineStyles`). */
export function lineStyles(theme: Theme): ObjectStyle[] {
  return stylesOf(theme, "line");
}

export function builtinLineStyles(theme: Theme): ObjectStyle[] {
  if (theme.themeLineStyles?.length) return theme.themeLineStyles;
  const { text, accents } = theme.palette;
  const colors = accents.length ? accents.slice(0, 6) : [text];
  return colors.map((color) => ({ fill: { type: "none" }, stroke: { color, width: 1, dash: "solid" } }));
}

/** Стиль линии для «Нового набора параметров стиля», как у Keynote: обводка, тень, отражение и концы. */
export function lineStyleOf(o: SlideObject): ObjectStyle | null {
  if (o.content.type !== "shape" || !isLine(o)) return null;
  const ends = lineEnds(o.content.geometry);
  return { fill: { type: "none" }, stroke: o.content.stroke, shadow: o.shadow, reflection: o.reflection, ...(ends ? { lineEnds: ends } : {}) };
}

/** «Стили изображений»: шесть стилей Keynote, затем свои стили документа (`theme.imageStyles`). */
export function imageStyles(theme: Theme): ObjectStyle[] {
  return stylesOf(theme, "image");
}

/** Стиль фигуры или текстового блока для «Нового набора параметров стиля»: заливка, обводка,
 *  тень, отражение и цвет текста. То же, что `SlideObject::style` в ядре. */
export function shapeStyleOf(o: SlideObject): ObjectStyle | null {
  const c = o.content;
  if (c.type === "text") return { fill: c.fill, stroke: c.stroke, shadow: o.shadow, reflection: o.reflection, textColor: c.text.charStyle.color };
  if (c.type !== "shape" || isLine(o)) return null;
  return { fill: c.fill, stroke: c.stroke, shadow: o.shadow, reflection: o.reflection, textColor: c.text?.charStyle.color };
}

/** Вид объекта как стиль его сетки. */
export function gridStyleOf(o: SlideObject, kind: StyleKind): ObjectStyle | null {
  return kind === "image" ? imageStyleOf(o) : kind === "line" ? lineStyleOf(o) : shapeStyleOf(o);
}

/** Стиль картинки или фильма для «Нового набора параметров стиля»: обводка, тень и отражение. */
export function imageStyleOf(o: SlideObject): ObjectStyle | null {
  if (o.content.type !== "image" && o.content.type !== "video" && o.content.type !== "webVideo" && o.content.type !== "liveVideo") return null;
  return { fill: { type: "none" }, stroke: o.content.stroke, shadow: o.shadow, reflection: o.reflection };
}

/** Шесть «Стилей изображений» «Простой белой» Keynote 14.5 с его числами: без стиля, отражение 50 %,
 *  тень вниз (размытие 20, сдвиг 10, 70 %, угол 270°), чёрная обводка 2 пт, белая 2 пт с тенью
 *  (4, 2, 70 %, 300°), белые поля с выгнутой тенью вместо «Официальной рамки». Заливки нет — картинку
 *  стиль не закрашивает. Та же таблица — `builtin_image_styles` в ядре. */
export function builtinImageStyles(): ObjectStyle[] {
  const none = { type: "none" } as const;
  const line = (color: string, width: number) => ({ color, width, dash: "solid" as const });
  return [
    { fill: none },
    { fill: none, reflection: { opacity: 0.5 } },
    { fill: none, shadow: { color: "#000000b3", offsetX: 0, offsetY: 10, blur: 20 } },
    { fill: none, stroke: line("#000000", 2) },
    { fill: none, stroke: line("#ffffff", 2), shadow: { color: "#000000b3", offsetX: 1, offsetY: 1.732051, blur: 4 } },
    { fill: none, stroke: line("#ffffff", 12), shadow: keynoteShadow("curved") },
  ];
}

/** Шесть «Стилей фильма» для «Видеотрансляции» по замеру Keynote 14.5:
 *  верхний ряд: обычная, тонкая чёрная рамка 1 пт, мягкая тень вниз;
 *  нижний ряд: отражение, серая рамка с белым зазором, белая рамка + изогнутая тень.
 *  Та же таблица — `builtin_live_video_styles` в ядре. */
export function builtinLiveVideoStyles(): ObjectStyle[] {
  const none = { type: "none" } as const;
  const line = (color: string, width: number) => ({ color, width, dash: "solid" as const });
  return [
    { fill: none },
    { fill: none, stroke: line("#000000", 1) },
    { fill: none, shadow: { color: "#00000073", offsetX: 0, offsetY: 10, blur: 18 } },
    { fill: none, reflection: { opacity: 0.45 } },
    { fill: none, stroke: line("#8c8c8c", 1) },
    { fill: none, stroke: line("#ffffff", 8), shadow: keynoteShadow("curved") },
  ];
}

function withTextColor(text: TextContent, color: string): TextContent {
  return {
    ...text,
    charStyle: { ...text.charStyle, color },
    body: {
      ...text.body,
      paragraphs: text.body.paragraphs.map((p) => ({ ...p, runs: p.runs.map((r) => ({ ...r, style: { ...r.style, color: undefined } })) })),
    },
  };
}

/** То же, что `SlideObject::apply_style` в ядре: заливка, обводка, тень, отражение, цвет текста. */
export function applyObjectStyle(o: SlideObject, style: ObjectStyle): SlideObject {
  let next: SlideObject;
  if (o.content.type === "text") {
    const text = style.textColor ? withTextColor(o.content.text, style.textColor) : o.content.text;
    next = { ...o, content: { ...o.content, text, fill: style.fill, stroke: style.stroke } };
  } else if (o.content.type === "shape") {
    const c = o.content;
    const ends = style.lineEnds && isLine(o) ? { geometry: withLineEnds(c.geometry as WithEnds, ...style.lineEnds) } : {};
    const body = isLine(o) ? { ...(style.stroke ? { stroke: style.stroke } : {}), ...ends } : { fill: style.fill, stroke: style.stroke };
    const text = style.textColor && c.text ? { text: withTextColor(c.text, style.textColor) } : {};
    next = { ...o, content: { ...c, ...body, ...text } };
  } else if (o.content.type === "image" || o.content.type === "video" || o.content.type === "webVideo" || o.content.type === "liveVideo") {
    next = { ...o, content: { ...o.content, stroke: style.stroke } };
  } else return o;
  return { ...next, shadow: style.shadow, reflection: style.reflection };
}

/** Заливка стиля как CSS-фон миниатюры. */
export function fillCss(style: ObjectStyle): string {
  const f = style.fill;
  if (f.type === "solid") return docColorCss(f.color);
  if (f.type === "radialGradient") return `radial-gradient(farthest-corner, ${gradientCssStops(f.stops)})`;
  if (f.type === "linearGradient") return `linear-gradient(${f.angle}deg, ${gradientCssStops(f.stops)})`;
  return "transparent";
}
