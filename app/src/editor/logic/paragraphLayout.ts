// Раскладка абзацев поля ввода по тем же правилам, что вёрстка текста в
// mk-render (crates/render/src/text.rs, layout_text): отступы до и после
// абзаца, высота строки, отступы слева и справа, маркеры списков. Иначе текст
// при входе в ввод сдвигается относительно нарисованного на слайде.
import { cachedTextDirection } from "./textDirections";
import type { TextDirection } from "../../bindings/TextDirection";
import type { CharStyle } from "../../bindings/CharStyle";
import type { ParagraphStyle } from "../../bindings/ParagraphStyle";
import type { TextContent } from "../../bindings/TextContent";
import type { TextRun } from "../../bindings/TextRun";
import type { Theme } from "../../bindings/Theme";
import type { BulletPicture } from "../../bindings/BulletPicture";
import { BULLET_PICTURE_EM, bulletPictureUrl } from "./bulletPictures";
import { ListCounter } from "./listNumbering";
import { markTitleCaseMinors } from "./titleCaseField";
import { layoutColumns } from "./fieldColumns";
import { docColorCss } from "./docColor";
import { paragraphDecoration } from "./paragraphBorder";
import { lineBoxQuery } from "./lineBoxes";
import { scriptMetrics } from "./textHtml";
import { fontStack } from "./fontStack";
import { layoutLines } from "./fieldLines";
import type { LineBoxQuery } from "../../bindings/LineBoxQuery";
import type { Paragraph } from "../../bindings/Paragraph";
import { defaultTextIndent, resolveCharStyle, resolveParagraphStyle, type ResolvedCharStyle } from "./textStyle";


/** Как поле показывает абзац. Размеры — в пикселях экрана. */
export interface ParagraphBox {
  /** Свойства CSS абзаца (`<div>`). */
  style: Record<string, string>;
  /** Текст маркера списка; null — без маркера (у картинки — пустой). */
  marker: string | null;
  /** «Пункты‑картинки»: картинка маркера. */
  picture: BulletPicture | null;
  /**
   * Кегль абзаца, если он меньше кегля поля: строку держит самый мелкий
   * кусок, как в mk-render (у браузера строка не ниже кегля абзаца).
   */
  strutPx: number | null;
  /** Запрос строк абзаца у ядра: правило интервала и шрифт первого куска, с автоподбором `fit`. */
  lines: LineBoxQuery;
}

/** Стиль куска текста абзаца `para` по каскаду mk-model, со стилем символов темы. */
export function runStyle(theme: Theme, content: TextContent, run: TextRun, para?: ParagraphStyle): ResolvedCharStyle {
  const named = run.charStyleName ? theme.charStyles.find((c) => c.name === run.charStyleName)?.style : undefined;
  const merged: CharStyle = { ...defined(named ?? {}), ...defined(run.style) };
  return resolveCharStyle(theme, content, merged, para);
}

/** Свой стиль абзаца, отличный от стиля всего поля: шрифт абзаца тогда задаётся у самого абзаца. */
export function ownParagraphFont(content: TextContent, para: ParagraphStyle): boolean {
  return para.styleName != null && para.styleName !== content.paragraphStyle.styleName;
}

const defined = <T extends object>(o: T): Partial<T> =>
  Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined && v !== null)) as Partial<T>;

const px = (n: number) => `${Math.round(n * 1000) / 1000}px`;

/** Замер маркера в пикселях: ширина и высота середины строки над базовой линией. */
/** Ширина строки, середина шрифта над базовой линией и высота строки шрифта (подъём + спуск). */
export type MeasureMarker = (text: string, sizePx: number, font: string) => { advance: number; middle: number; height?: number } | null;

let markerCanvas: CanvasRenderingContext2D | null | undefined;
const markerCache = new Map<string, { advance: number; middle: number; height: number }>();

/** Замер браузером, как поле нарисует маркер: ширина — по строке страницы (холст
 *  в WebKit меряет иначе), середина — по раскладке строки страницы. Нет страницы — без замера. */
export const measureMarkerInBrowser: MeasureMarker = (text, _sizePx, font) => {
  if (typeof document === "undefined" || !document.body) return null;
  const key = `${font}\u0000${text}`;
  const cached = markerCache.get(key);
  if (cached) return cached;
  if (markerCanvas === undefined) markerCanvas = document.createElement("canvas").getContext("2d");
  if (!markerCanvas) return null;
  markerCanvas.font = font;
  const m = markerCanvas.measureText(text);
  const span = document.createElement("span");
  span.style.cssText = "position:absolute;visibility:hidden;white-space:pre;left:0;top:0;";
  span.style.font = font;
  span.textContent = text;
  // Середина — там, куда строку ставит сама раскладка страницы: база строки высотой LINE лежит на
  // LINE/2 + середина ниже её верха. Холст даёт подъём и спуск шрифта без округления, а раскладка
  // их округляет — по холсту текст поля стоял до полупикселя выше или ниже текста слайда.
  const LINE = 1000;
  const line = document.createElement("div");
  line.style.cssText = "position:absolute;visibility:hidden;white-space:pre;left:0;top:0;";
  line.style.font = font;
  line.style.lineHeight = `${LINE}px`;
  const base = document.createElement("span");
  base.style.cssText = "display:inline-block;width:0;height:0;";
  line.append(text, base);
  document.body.append(span, line);
  const advance = span.getBoundingClientRect().width;
  const middle = base.getBoundingClientRect().top - line.getBoundingClientRect().top - LINE / 2;
  span.remove();
  line.remove();
  const result = { advance, middle, height: m.fontBoundingBoxAscent + m.fontBoundingBoxDescent };
  // Шрифт мог ещё не загрузиться: запоминаем только после загрузки шрифтов.
  if (document.fonts?.status === "loaded") markerCache.set(key, result);
  return result;
};

/**
 * Абзацы поля. `scale` — пикселей экрана на точку слайда, `fit` — уменьшение
 * кегля автоподбором (как `scale` в layout_text): уменьшает кегль, отступы до
 * и после и высоту строки в точках, но не отступы слева и справа.
 */
/**
 * Направление абзаца без своего: ответ ядра по тексту; пока ответа нет — `pending` (поле держит
 * прежнее направление абзаца, чтобы строка не прыгала до ответа).
 */
export type ShownDirection = (index: number, text: string) => TextDirection;
const byCore: ShownDirection = (_, text) => cachedTextDirection(text) ?? "ltr";

export function paragraphBoxes(content: TextContent, theme: Theme, scale: number, fit = 1, measure?: MeasureMarker, shownDirection: ShownDirection = byCore): ParagraphBox[] {
  const paragraphs = content.body.paragraphs;
  const listCounter = new ListCounter();
  const t = scale * fit;
  const borders = paragraphs.map((p) => resolveParagraphStyle(theme, content, p.style).border);

  return paragraphs.map((p, index) => {
    const ps = resolveParagraphStyle(theme, content, p.style);
    const level = Math.min(Math.max(p.level, 0), 9);
    const runs = p.runs.length ? p.runs : [{ text: "", style: {} }];
    const first = runStyle(theme, content, runs[0], p.style);
    const paraFont = resolveCharStyle(theme, content, {}, p.style);
    const baseSize = first.fontSize * fit;

    // Маркер: символ или номер (вид номера, «Начать с», многоуровневый), как в mk-render;
    // у «Пунктов‑картинок» — картинка, номера после неё считаются заново.
    const label = listCounter.label(ps.bullet, level);
    const picture = ps.bullet.type === "image" ? ps.bullet.picture : null;
    const marker = picture ? "" : label;

    const style: Record<string, string> = {};
    // Как у Keynote и mk-render: «Перед абзацем» у первого абзаца объекта не ставится.
    style["padding-top"] = px(index === 0 ? 0 : ps.spaceBefore * t);
    // Отступ после последнего абзаца не входит в высоту текста (mk-render).
    style["padding-bottom"] = px(index === paragraphs.length - 1 ? 0 : ps.spaceAfter * t);
    // Высота строк и база — по ядру (fieldLines.layoutLines), не правилом CSS.

    const left = level * ps.indentPerLevel + ps.leftIndent;
    style["margin-left"] = px(left * scale);
    style["margin-right"] = px(ps.rightIndent * scale);
    if (picture) {
      // Как в mk-render: квадрат со стороной «Размер» × высота строки шрифта, середина — на середине
      // шрифта над базовой линией; текст первой строки — не раньше конца картинки.
      const markerX = left + (ps.bulletIndent ?? 0);
      const sizePx = first.fontSize * t;
      const weight = first.bold && first.fontWeight < 600 ? 700 : first.fontWeight;
      const m = measure?.("H", sizePx, `${first.italic ? "italic" : "normal"} ${weight} ${sizePx}px ${fontStack(first.fontFamily)}`);
      const side = ps.bulletSize * (m?.height ?? sizePx * BULLET_PICTURE_EM);
      const middle = m?.middle ?? sizePx * 0.37;
      const indent = (ps.textIndent ?? defaultTextIndent(baseSize)) * scale;
      style["padding-left"] = px((markerX - left) * scale + indent);
      style["text-indent"] = "0px";
      style["--marker-w"] = px(Math.max(indent, side));
      style["--marker-back"] = px(indent);
      style["--marker-box"] = px(side);
      style["--marker-shift"] = px(ps.bulletShift * t + middle - side / 2);
    } else if (marker !== null) {
      const markerX = left + (ps.bulletIndent ?? 0);
      // Как в mk-render: маркер растёт вокруг своей середины, первая строка — не раньше
      // конца маркера, следующие — на отступе текста.
      const markerSize = first.fontSize * ps.bulletSize * t;
      const weight = first.bold && first.fontWeight < 600 ? 700 : first.fontWeight;
      const italic = first.italic ? "italic" : "normal";
      const m = measure?.(marker, markerSize, `${italic} ${weight} ${markerSize}px ${fontStack(first.fontFamily)}`);
      const indent = (ps.textIndent ?? defaultTextIndent(baseSize)) * scale;
      const drop = m && ps.bulletSize > 0 ? m.middle * (1 - 1 / ps.bulletSize) : 0;
      style["padding-left"] = px((markerX - left) * scale + indent);
      style["text-indent"] = "0px";
      style["--marker-w"] = px(Math.max(indent, m?.advance ?? 0));
      style["--marker-back"] = px(indent);
      style["--marker-size"] = px(markerSize);
      style["--marker-shift"] = px(ps.bulletShift * t - drop);
      style["--marker-weight"] = String(weight);
      style["--marker-style"] = italic;
      style["--marker-color"] = ps.bulletColor ?? first.color;
      style["--marker-font"] = fontStack(first.fontFamily);
    } else {
      const firstX = Math.max(0, left + ps.firstLineIndent);
      style["padding-left"] = "0px";
      style["text-indent"] = px((firstX - left) * scale);
    }

    // Абзац в своём стиле абзаца: шрифт стиля у самого абзаца, куски без своих полей его наследуют.
    if (ownParagraphFont(content, p.style)) {
      style["font-family"] = fontStack(paraFont.fontFamily);
      style["font-weight"] = String(paraFont.bold && paraFont.fontWeight < 600 ? 700 : paraFont.fontWeight);
      style["font-style"] = paraFont.italic ? "italic" : "normal";
      style["color"] = docColorCss(paraFont.color);
      style["letter-spacing"] = px(paraFont.letterSpacing * t);
      style["font-size"] = px(paraFont.fontSize * t);
    }
    const sizes = runs.filter((r, i) => i === 0 || r.text.length > 0).map((r) => runStyle(theme, content, r, p.style).fontSize);
    const smallest = Math.min(...sizes);
    const strutPx = smallest < paraFont.fontSize ? smallest * t : null;
    if (strutPx !== null) style["font-size"] = px(strutPx);
    // Справа налево (своё направление или по тексту — ответ ядра, как в mk-render) — всё от
    // правого края: отступы, маркер и его место; выравнивание остаётся по своему краю.
    const rtl = (ps.direction ?? shownDirection(index, runs.map((r) => r.text).join(""))) === "rtl";
    style["direction"] = rtl ? "rtl" : "ltr";
    style["--marker-side"] = rtl ? "right" : "left";
    style["padding-right"] = "0px";
    if (rtl) {
      [style["margin-left"], style["margin-right"]] = [style["margin-right"], style["margin-left"]];
      [style["padding-left"], style["padding-right"]] = [style["padding-right"], style["padding-left"]];
    }
    // Линии и фон абзаца — поверх уже набранных отступов сверху и снизу.
    Object.assign(
      style,
      paragraphDecoration(ps.border, ps.background, borders[index - 1] ?? null, borders[index + 1] ?? null, t, {
        spaceTop: parseFloat(style["padding-top"]),
        spaceBottom: parseFloat(style["padding-bottom"]),
        indentLeft: parseFloat(style["margin-left"]),
        indentRight: parseFloat(style["margin-right"]),
        paddingLeft: parseFloat(style["padding-left"]),
        paddingRight: parseFloat(style["padding-right"]),
        insetLeft: content.insets.left * scale,
        insetRight: content.insets.right * scale,
      }),
    );
    return { style, marker, picture, strutPx, lines: paragraphLineQuery(theme, content, p, fit) };
  });
}

/** Запрос строк абзаца у ядра: правило интервала и шрифт первого куска, с автоподбором `fit`. */
export function paragraphLineQuery(theme: Theme, content: TextContent, p: Paragraph, fit = 1): LineBoxQuery {
  return runLineQuery(theme, content, p, p.runs[0] ?? { text: "", style: {} }, fit);
}

function runLineQuery(theme: Theme, content: TextContent, p: Paragraph, run: TextRun | null, fit: number, size?: number): LineBoxQuery {
  const ps = resolveParagraphStyle(theme, content, p.style);
  const style = run ? runStyle(theme, content, run, p.style) : resolveCharStyle(theme, content, {}, p.style);
  const shown = (size ?? style.fontSize) * fit * scriptMetrics(style.script)[0];
  const value = ps.lineSpacingRule === "multiple" ? ps.lineSpacing : ps.lineSpacing * fit;
  return lineBoxQuery({ ...style, fontSize: shown }, ps.lineSpacingRule, value);
}

/**
 * Запросы строк поля: каждый кусок и шрифт абзаца (опора строки, в том числе кеглем самого
 * мелкого куска). Вход в поле ждёт ответы, чтобы текст не прыгнул.
 */
export function fieldLineQueries(content: TextContent, theme: Theme, fit = 1): LineBoxQuery[] {
  return content.body.paragraphs.flatMap((p) => {
    const runs = p.runs.length ? p.runs : [{ text: "", style: {} }];
    const sizes = runs.map((r) => runStyle(theme, content, r, p.style).fontSize);
    return [...runs.map((r) => runLineQuery(theme, content, p, r, fit)), runLineQuery(theme, content, p, null, fit), runLineQuery(theme, content, p, null, fit, Math.min(...sizes))];
  });
}


export { fontStack } from "./fontStack";

/** Применить раскладку к абзацам поля (`<div>` по порядку). */
export function layoutField(field: HTMLElement, content: TextContent, theme: Theme, scale: number, fit = 1, doc: string | null = null, hideOverflow = false) {
  const divs = Array.from(field.children).filter((el) => el.tagName === "DIV") as HTMLElement[];
  // Ответа ядра ещё нет (абзац только что набран) — прежнее направление абзаца; ответ придёт
  // пачкой, и поле разложится заново (onTextDirections).
  const shown: ShownDirection = (i, text) => cachedTextDirection(text) ?? (divs[i]?.style.direction === "rtl" ? "rtl" : "ltr");
  const boxes = paragraphBoxes(content, theme, scale, fit, measureMarkerInBrowser, shown);
  divs.forEach((div, i) => {
    const box = boxes[Math.min(i, boxes.length - 1)];
    if (!box) return;
    for (const [k, v] of Object.entries(box.style)) div.style.setProperty(k, v);
    if (box.strutPx === null) div.style.removeProperty("font-size");
    if (box.marker === null) div.removeAttribute("data-marker");
    else div.setAttribute("data-marker", box.marker);
    if (box.picture) {
      div.setAttribute("data-marker-picture", "");
      div.style.setProperty("--marker-picture", `url("${bulletPictureUrl(box.picture, doc)}")`);
    } else {
      div.removeAttribute("data-marker-picture");
      div.style.removeProperty("--marker-picture");
    }
    // Высота строк, база и верхняя строка — по ядру (fieldLines); поправку колонок раскладка колонок ставит заново.
    div.style.removeProperty("--first-line-height");
    layoutLines(div, box.lines, scale, i === 0, measureMarkerInBrowser);
  });
  layoutColumns(field, content, hideOverflow);
  markTitleCaseMinors(field, resolveCharStyle(theme, content).capitalization);
}

