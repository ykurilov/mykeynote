// Форматирование текста из инспектора и клавишами ⌘B/⌘I/⌘U.
// Идёт ввод и выделен кусок — правим кусок в поле ввода. Идёт ввод без
// выделения — весь текст поля. Ввода нет — весь текст выбранных объектов.
import type { CharStyle } from "../bindings/CharStyle";
import type { Theme } from "../bindings/Theme";
import type { ParagraphStyle } from "../bindings/ParagraphStyle";
import type { SlideObject } from "../bindings/SlideObject";
import type { TextContent } from "../bindings/TextContent";
import { selectedObjects, updateObjects } from "./actions";
import type { TextDirection } from "../bindings/TextDirection";
import { useDocument } from "../core/store";
import { reverseParagraphDirection } from "./logic/textDirection";
import { cachedTextDirection, loadTextDirections, textsWithoutDirection } from "./logic/textDirections";
import type { Capitalization } from "../bindings/Capitalization";
import type { TextScript } from "../bindings/TextScript";
import { capitalizationCss, charStyleCss, scriptMetrics } from "./logic/textHtml";
import {
  applyCharStyle,
  applyCharStyleName,
  applyParagraphStyle,
  shiftParagraphLevels,
} from "./logic/textStyle";
import { emptyShapeText } from "./logic/objects";
import { textEditing } from "./ui/textEditing";
import { useEditor } from "./editorState";
import { mapSelectedTableTexts } from "./logic/selectionTexts";

/** Применить правку к каждому тексту объекта (у таблицы — ко всем ячейкам). */
/** Правка текста выделения: у таблицы — только выбранные ячейки (без выбора — все), как в Keynote. */
export function mapSelectionTexts(o: SlideObject, f: (t: TextContent) => TextContent): SlideObject {
  return o.content.type === "table" ? mapSelectedTableTexts(o, useEditor.getState().activeCell, f) : mapObjectTexts(o, f);
}

export function mapObjectTexts(o: SlideObject, f: (t: TextContent) => TextContent): SlideObject {
  const c = o.content;
  if (c.type === "text") return { ...o, content: { ...c, text: f(c.text) } };
  if (c.type === "shape" && c.geometry.type !== "line") {
    const base = c.text ?? emptyShapeText();
    return { ...o, content: { ...c, text: f(base) } };
  }
  if (c.type === "table") return { ...o, content: { ...c, rows: c.rows.map((r) => ({ ...r, cells: r.cells.map((cell) => ({ ...cell, text: f(cell.text) })) })) } };
  return o;
}

const RANGE_WEIGHT = ["font-weight", "data-fw"];

function rangeWeight(weight: number | undefined) {
  if (weight === undefined) return;
  textEditing.styleRange((span) => {
    span.style.fontWeight = String(weight);
    span.dataset.fw = String(weight);
  }, RANGE_WEIGHT);
}

function rangeItalic(on: boolean) {
  textEditing.styleRange((span) => (span.style.fontStyle = on ? "italic" : "normal"), ["font-style"]);
}

function rangeSpacing(points: number, _patch: CharStyle) {
  const px = points * textEditing.scale();
  textEditing.styleRange((span) => (span.style.letterSpacing = `${px}px`), ["letter-spacing"]);
}

function rangeBaseline(points: number | undefined) {
  if (points === undefined) return;
  const px = points * textEditing.scale();
  textEditing.styleRange(
    (span) => {
      span.style.position = "relative";
      span.style.top = `${-px}px`;
      span.dataset.bl = String(points);
    },
    ["position", "top", "data-bl"],
  );
}

function rangeCaps(caps: Capitalization | undefined) {
  if (!caps) return;
  textEditing.styleRange(
    (span) => {
      for (const decl of capitalizationCss(caps)) {
        const [prop, value] = decl.split(": ");
        span.style.setProperty(prop, value);
      }
      span.dataset.caps = caps;
    },
    ["text-transform", "font-variant", "data-caps"],
  );
}

/** Поля шестерёнки «Дополнительные параметры текста» у выделенного куска: вид и data-атрибут, как у bodyToHtml. */
const GEAR_FIELDS: Record<string, { data: string; css: string[] }> = {
  script: { data: "data-script", css: ["position", "top"] },
  ligatures: { data: "data-lig", css: ["font-variant-ligatures"] },
  outline: { data: "data-ol", css: ["-webkit-text-stroke"] },
  textShadow: { data: "data-tsh", css: ["text-shadow"] },
  highlight: { data: "data-hl", css: ["background-color"] },
};

/** Индекс внутри куска, у которого уже свой индекс (повторный выбор в меню): кегль в процентах
 *  и сдвиг относительно внешнего куска, чтобы уменьшение и подъём не складывались. */
function scriptInside(span: HTMLElement, script: TextScript, ownSize: boolean, scale: number) {
  // Внешние куски с индексом ровно из того же текста новый индекс заменяет, а не вкладывается в них:
  // иначе браузер (команда кегля снимает кегль с внешних кусков) складывает сдвиги неверно.
  for (
    let a = span.parentElement?.closest<HTMLElement>("[data-script]");
    a && a.textContent === span.textContent;
    a = a.parentElement?.closest<HTMLElement>("[data-script]")
  ) {
    const [part] = scriptMetrics(a.dataset.script as TextScript | undefined);
    a.removeAttribute("data-script");
    if (a.style.fontSize.endsWith("%")) a.style.removeProperty("font-size");
    else if (a.style.fontSize.endsWith("px")) a.style.fontSize = `${Math.round((parseFloat(a.style.fontSize) / part) * 100) / 100}px`;
    const shift = Number(a.dataset.bl ?? 0) * scale;
    if (shift) a.style.top = `${Math.round(-shift * 100) / 100}px`;
    else {
      a.style.removeProperty("position");
      a.style.removeProperty("top");
    }
  }
  const outer = span.parentElement?.closest<HTMLElement>("[data-script]");
  const [outerPart, outerRise] = scriptMetrics((outer?.dataset.script as TextScript | undefined) ?? "none");
  const [part, rise] = scriptMetrics(script);
  // Индексы внутри выделения сняты (data-script, сдвиг), их кегль в процентах — тоже.
  for (const inner of Array.from(span.querySelectorAll<HTMLElement>("*"))) if (inner.style.fontSize.endsWith("%")) inner.style.removeProperty("font-size");
  if (!ownSize) {
    if (part === outerPart) span.style.removeProperty("font-size");
    else span.style.fontSize = `${Math.round((part / outerPart) * 1e4) / 100}%`;
  }
  const shift = Number(span.dataset.bl ?? 0) * scale;
  if (rise === outerRise && !shift) {
    span.style.removeProperty("position");
    span.style.removeProperty("top");
  } else {
    span.style.position = "relative";
    span.style.top = `calc(${Math.round((-(rise - outerRise) / part) * 1e4) / 1e4}em - ${Math.round(shift * 100) / 100}px)`;
  }
}

function rangeGear(key: keyof CharStyle, value: unknown) {
  const field = GEAR_FIELDS[key];
  const scale = textEditing.scale();
  textEditing.styleRange(
    (span) => {
      const own = span.style.fontSize.endsWith("px") ? parseFloat(span.style.fontSize) / scale : undefined;
      const patch: CharStyle = { [key]: value };
      if (key === "script" && own !== undefined) patch.fontSize = own / scriptMetrics(span.dataset.script as CharStyle["script"])[0];
      const holder = document.createElement("span");
      holder.setAttribute("style", charStyleCss(patch, scale));
      for (let i = 0; i < holder.style.length; i++) {
        const prop = holder.style.item(i);
        span.style.setProperty(prop, holder.style.getPropertyValue(prop));
      }
      if (key === "script") scriptInside(span, value as TextScript, own !== undefined, scale);
      if (value != null) span.setAttribute(field.data, typeof value === "object" ? JSON.stringify(value) : String(value));
    },
    [...field.css, field.data],
  );
}

/** Стиль символов темы для выделенного куска (null — «Нет»). */
export function formatCharStyleName(name: string | null, theme: Theme) {
  if (textEditing.active() && textEditing.hasRange()) {
    const named = name ? theme.charStyles.find((c) => c.name === name)?.style : undefined;
    textEditing.styleRange(
      (span) => {
        span.dataset.cs = name ?? "";
        if (named) {
          // Вид стиля в поле: так же, как в bodyToHtml.
          const css = charStyleCss(named, textEditing.scale()).split("; ").filter(Boolean);
          for (const decl of css) {
            const [prop, ...rest] = decl.split(": ");
            span.style.setProperty(prop, rest.join(": "));
          }
        }
      },
      [
        "data-cs",
        "data-fw",
        "data-bl",
        "data-caps",
        "font-weight",
        "font-style",
        "text-decoration",
        "color",
        "letter-spacing",
        "position",
        "top",
        "text-transform",
        "font-variant",
      ],
    );
    return;
  }
  if (textEditing.active()) {
    textEditing.applyContent((c) => applyCharStyleName(c, name, theme));
    return;
  }
  void updateObjects((o) => mapSelectionTexts(o, (t) => applyCharStyleName(t, name, theme)), {
    label: "Стиль символов",
  });
}

export function formatChar(patch: CharStyle) {
  if (textEditing.active()) {
    if (textEditing.hasRange()) {
      for (const [k, v] of Object.entries(patch)) {
        if (k === "bold") {
          if (!("fontWeight" in patch)) rangeWeight(v ? 700 : 400);
        } else if (k === "italic") rangeItalic(v as boolean);
        else if (k === "underline") textEditing.exec("underline");
        else if (k === "strikethrough") textEditing.exec("strikeThrough");
        else if (k === "color") textEditing.exec("foreColor", v as string);
        else if (k === "fontFamily") textEditing.exec("fontName", v as string);
        else if (k === "fontSize") textEditing.setFontSize(v as number);
        else if (k === "fontWeight") rangeWeight(v as number | undefined);
        else if (k === "letterSpacing") rangeSpacing(v as number, patch);
        else if (k === "baselineShift") rangeBaseline(v as number | undefined);
        else if (k === "capitalization") rangeCaps(v as Capitalization | undefined);
        else if (k in GEAR_FIELDS) rangeGear(k as keyof CharStyle, v);
      }
      return;
    }
    textEditing.applyContent((c) => applyCharStyle(c, patch));
    return;
  }
  void updateObjects((o) => mapSelectionTexts(o, (t) => applyCharStyle(t, patch)), { label: charStyleLabel(patch) });
}

/** Шаг истории, как у Keynote: «Отменить жирный шрифт», прочее — «изменение формата текста». */
const charStyleLabel = (patch: CharStyle) => (Object.keys(patch).length === 1 && "bold" in patch ? "жирный шрифт" : "изменение формата текста");

export function formatParagraph(patch: ParagraphStyle) {
  if (textEditing.active()) {
    const keys = Object.keys(patch);
    if (keys.length === 1 && patch.align) textEditing.setAlign(patch.align);
    else textEditing.applyContent((c) => applyParagraphStyle(c, patch));
    return;
  }
  void updateObjects((o) => mapSelectionTexts(o, (t) => applyParagraphStyle(t, patch)), { label: "изменение формата абзаца" });
}

/** «Увеличить/Уменьшить отступ»: в поле ввода — у выделенных абзацев, иначе у всего текста объектов. */
export function shiftLevel(delta: number) {
  if (textEditing.active()) {
    textEditing.changeLevel(delta);
    return;
  }
  void updateObjects((o) => mapSelectionTexts(o, (t) => shiftParagraphLevels(t, delta)), {
    label: delta > 0 ? "увеличение отступа" : "уменьшение отступа",
  });
}

/**
 * «Изменить направление текста» (`to` не задано) или ⌃⌘←/⌃⌘→: в поле ввода — у абзацев под
 * курсором или выделением, иначе у всего текста выбранных объектов, как у Keynote.
 */
export async function reverseTextDirection(to?: TextDirection) {
  const theme = useDocument.getState().presentation?.theme;
  if (!theme) return;
  // Направление абзацев без своего — ответ ядра; команда ждёт его, если в памяти нет.
  // Правка ложится одним шагом отмены: одна правка поля или одна команда объектов после ответа.
  const texts: TextContent[] = [];
  const inField = textEditing.active();
  const field = textEditing.content();
  if (inField && field) texts.push(field);
  else for (const o of selectedObjects()) mapSelectionTexts(o, (t) => (texts.push(t), t));
  await loadTextDirections(texts.flatMap((c) => textsWithoutDirection(c, theme)));
  const byText = (text: string) => cachedTextDirection(text) ?? "ltr";
  // Поле закрыли, пока ждали ядро: команда относилась к нему — объект целиком не трогаем.
  if (inField !== textEditing.active()) return;
  if (inField) {
    const at = textEditing.selectedParagraphIndices();
    textEditing.applyContent((c) => reverseParagraphDirection(c, theme, at, byText, to));
    return;
  }
  await updateObjects((o) => mapSelectionTexts(o, (t) => reverseParagraphDirection(t, theme, null, byText, to)), {
    label: "изменение направления текста",
  });
}

/** Поля всего текста: вертикальное выравнивание, отступы, подгонка. */
export function formatContent(
  patch: Partial<
    Pick<TextContent, "verticalAlign" | "autofit" | "insets" | "role" | "columns" | "columnGap">
  >,
) {
  if (textEditing.active()) {
    textEditing.applyContent((c) => ({ ...c, ...patch }));
    return;
  }
  void updateObjects((o) => mapSelectionTexts(o, (t) => ({ ...t, ...patch })), { label: "изменение формата текста" });
}
