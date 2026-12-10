// «Вид › Структура» Keynote 14.5: Return, Tab и ⇧Tab в строке колонки.
// Return на заголовке — новый слайд за этим, в пункте — разрез пункта по курсору.
// Tab на заголовке делает слайд пунктом предыдущего, в пункте — уровень глубже;
// ⇧Tab в пункте — уровень выше, с верхнего уровня — новый слайд. Перестройку делает ядро одной командой.
import { useDocument } from "../core/store";
import { commitObjectText, goToSlide } from "./actions";
import { useEditor } from "./editorState";
import { outlineSlides, withSplitParagraph, type OutlineLine } from "./logic/outline";
import type { TextContent } from "../bindings/TextContent";
import type { OutlineItemDrag } from "./logic/outline";

/** Строка, в которую ставится курсор после действия. `paragraph` -1 — заголовок. */
export interface OutlineFocus {
  slide: string;
  paragraph: number;
  caret: "start" | "end";
}

const MAX_LEVEL = 8;
const doc = () => useDocument.getState();

function bodyOf(slide: string): { object: string; text: TextContent } | null {
  const s = doc().presentation?.slides.find((x) => x.id === slide);
  for (const o of s?.objects ?? []) {
    if (o.placeholder !== "body") continue;
    if (o.content.type === "text") return { object: o.id, text: o.content.text };
    if (o.content.type === "shape" && o.content.text) return { object: o.id, text: o.content.text };
  }
  return null;
}

function stay(slide: string) {
  if (doc().currentSlide !== slide) doc().selectSlide(slide);
  useEditor.setState({ focus: "navigator", selectedSlides: [slide], slideAnchor: slide, selectedObjects: [] });
}

/** Return в строке `line` с курсором на символе `caret`. */
export async function outlineReturn(line: OutlineLine, caret: number): Promise<OutlineFocus | null> {
  const p = doc().presentation;
  if (!p) return null;
  if (line.paragraph < 0) {
    // Как «Добавить слайд»: макет текущего, после титульного — «Заголовок и пункты».
    const index = p.slides.findIndex((s) => s.id === line.slide);
    const layout = p.slides[index]?.layout;
    const result = await doc().execute({ type: "insertSlide", index: index + 1, layout: layout && layout !== "title" ? layout : "title-body" });
    const created = result?.createdSlides[0];
    if (!created) return null;
    goToSlide(created);
    stay(created);
    return { slide: created, paragraph: -1, caret: "start" };
  }
  const body = bodyOf(line.slide);
  if (!body || !line.object) return null;
  await commitObjectText(body.object, withSplitParagraph(body.text, line.paragraph, caret), true);
  return { slide: line.slide, paragraph: line.paragraph + 1, caret: "start" };
}

/** Tab (`shift` false) или ⇧Tab в строке `line`. null — ничего не изменилось. */
export async function outlineTab(line: OutlineLine, shift: boolean): Promise<OutlineFocus | null> {
  const p = doc().presentation;
  if (!p) return null;
  const index = p.slides.findIndex((s) => s.id === line.slide);
  if (line.paragraph < 0) {
    if (shift || index < 1) return null;
    const prev = p.slides[index - 1].id;
    const before = outlineSlides([p.slides[index - 1]])[0].items.length;
    const result = await doc().execute({ type: "demoteSlide", slide: line.slide });
    if (!result) return null;
    stay(prev);
    return { slide: prev, paragraph: before, caret: "end" };
  }
  const body = bodyOf(line.slide);
  const paragraphs = body?.text.body.paragraphs ?? [];
  const level = paragraphs[line.paragraph]?.level ?? 0;
  if (!shift) {
    const above = paragraphs[line.paragraph - 1];
    if (!above || level > above.level || level >= MAX_LEVEL) return null;
    const result = await doc().execute({ type: "demoteItem", slide: line.slide, paragraph: line.paragraph });
    return result ? { slide: line.slide, paragraph: line.paragraph, caret: "end" } : null;
  }
  const result = await doc().execute({ type: "promoteItem", slide: line.slide, paragraph: line.paragraph });
  if (!result) return null;
  const created = result.createdSlides[0];
  if (!created) return { slide: line.slide, paragraph: line.paragraph, caret: "end" };
  goToSlide(created);
  stay(created);
  return { slide: created, paragraph: -1, caret: "end" };
}

/** Перетаскивание слайда за строку заголовка: одна команда moveSlides. */
export async function outlineMoveSlide(slide: string, toIndex: number) {
  const p = doc().presentation;
  if (!p || p.slides.findIndex((s) => s.id === slide) === toIndex) return;
  await doc().execute({ type: "moveSlides", slides: [slide], toIndex });
  stay(slide);
}

/**
 * Перетаскивание пункта с подпунктами за точку: одна команда moveItems; на своём месте и уровне — ничего.
 * `asSlide` — бросок левее верхнего уровня: пункт становится новым слайдом за `toSlide`.
 * Возвращает слайд, где теперь пункт (новый — при `asSlide`), или null, если документ не изменился.
 */
export async function outlineMoveItem(slide: string, item: OutlineItemDrag, toSlide: string, before: number, level: number, asSlide = false): Promise<string | null> {
  const inPlace = toSlide === slide && (before === item.paragraph || before === item.paragraph + item.count);
  if (!asSlide && inPlace && level === item.level) return toSlide;
  const result = await doc().execute({ type: "moveItems", slide, paragraph: item.paragraph, toSlide, before, level, ...(asSlide ? { asSlide } : {}) });
  if (!result) return null;
  const created = asSlide ? result.createdSlides[0] : undefined;
  if (created) goToSlide(created);
  stay(created ?? toSlide);
  return created ?? toSlide;
}
