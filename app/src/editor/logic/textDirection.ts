// «Изменить направление текста» Keynote. Направление абзаца — своё или по тексту; по тексту
// его решает ядро (textDirections.ts), своей формулы здесь нет.
import type { Paragraph } from "../../bindings/Paragraph";
import type { TextContent } from "../../bindings/TextContent";
import type { TextDirection } from "../../bindings/TextDirection";
import type { Theme } from "../../bindings/Theme";
import { resolveParagraphStyle } from "./textStyle";

export const reversedDirection = (d: TextDirection): TextDirection => (d === "rtl" ? "ltr" : "rtl");

/** Направление, которое показан первый абзац первого текста (своё или ответ ядра по тексту). */
export function firstParagraphDirection(texts: readonly TextContent[], theme: Theme, directionOfText: (text: string) => TextDirection): TextDirection {
  const content = texts[0];
  const p = content?.body.paragraphs[0];
  if (!content || !p) return "ltr";
  return resolveParagraphStyle(theme, content, p.style).direction ?? directionOfText(p.runs.map((r) => r.text).join(""));
}

/**
 * «Изменить направление текста» Keynote у абзацев `indices` (null — у всех); направление
 * абзаца без своего — `directionOfText` (ответ ядра): все получают
 * направление, обратное первому; у тех, чьё направление сменилось, выравнивание по левому и
 * правому краю меняется местами — точка ввода уходит на другую сторону. `to` — задать это
 * направление (⌃⌘← и ⌃⌘→ Keynote), а не обратное.
 */
export function reverseParagraphDirection(content: TextContent, theme: Theme, indices: number[] | null, directionOfText: (text: string) => TextDirection, to?: TextDirection): TextContent {
  const paragraphs = content.body.paragraphs;
  const chosen = (indices ?? paragraphs.map((_, i) => i)).filter((i) => i >= 0 && i < paragraphs.length);
  if (!chosen.length) return content;
  const shownDirection = (p: Paragraph) => resolveParagraphStyle(theme, content, p.style).direction ?? directionOfText(p.runs.map((r) => r.text).join(""));
  const next = to ?? reversedDirection(shownDirection(paragraphs[chosen[0]]));
  const set = new Set(chosen);
  return {
    ...content,
    body: {
      ...content.body,
      paragraphs: paragraphs.map((p, i) => {
        if (!set.has(i)) return p;
        const style = { ...p.style, direction: next };
        if (shownDirection(p) !== next) {
          const align = resolveParagraphStyle(theme, content, p.style).align;
          if (align === "left" || align === "right") style.align = align === "left" ? "right" : "left";
        }
        return { ...p, style };
      }),
    },
  };
}
