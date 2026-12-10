// Действия всплывающих окон «Стили абзацев» (карточка вверху вкладки «Текст») и «Стили символов»
// (раздел «Шрифт»). Выбор стиля и «Очистить замену» — правка текста; остальное меняет стили темы
// командами setParagraphStyles / setCharStyles, ссылки на старое имя переносит ядро.
// В поле ввода правка касается абзацев под курсором или выделением, как у Keynote.
import type { Command } from "../bindings/Command";
import type { TextContent } from "../bindings/TextContent";
import type { Theme } from "../bindings/Theme";
import { currentSlide, execute, objectText, selectedObjects, updateObjects } from "./actions";
import { useDocument } from "../core/store";
import {
  addCharStyle,
  addParagraphStyle,
  charLookOf,
  clearParagraphOverride,
  deleteCharStyle,
  deleteParagraphStyle,
  freeCharStyleName,
  freeParagraphStyleName,
  paragraphLookOf,
  redefineCharStyle,
  redefineParagraphStyle,
  renameCharStyle,
  renameParagraphStyle,
  useParagraphStyle,
} from "./logic/paragraphStyleEdits";
import { applyCharStyleName } from "./logic/textStyle";
import { formatCharStyleName, mapSelectionTexts } from "./textFormat";
import { textEditing } from "./ui/textEditing";

const theme = (): Theme | undefined => useDocument.getState().presentation?.theme;

/** Абзацы, которых касается правка: в поле ввода — под курсором или выделением, иначе весь текст. */
const editedParagraphs = (): number[] | undefined => (textEditing.active() ? (textEditing.selectedParagraphIndices() ?? undefined) : undefined);

function editTexts(f: (c: TextContent) => TextContent, label: string) {
  if (textEditing.active()) {
    textEditing.applyContent(f);
    return;
  }
  void updateObjects((o) => mapSelectionTexts(o, f), { label });
}

/** Первый выбранный текст: из поля ввода, если идёт ввод. */
function sourceText(): TextContent | undefined {
  const o = selectedObjects().find((x) => objectText(x));
  return o ? objectText(o) : undefined;
}

/** Стили темы меняются, выбранные тексты берут стиль — одним шагом отмены (в поле ввода — шаг темы и правка поля). */
async function setStylesAndUse(label: string, command: Command, use: (c: TextContent) => TextContent) {
  if (textEditing.active()) {
    await execute(command);
    textEditing.applyContent(use);
    return;
  }
  const slide = currentSlide();
  const objects = selectedObjects()
    .filter((o) => objectText(o))
    .map((o) => mapSelectionTexts(o, use));
  if (!slide) return;
  await execute({ type: "batch", label, commands: [command, ...(objects.length ? [{ type: "updateObjects" as const, slide: slide.id, objects }] : [])] });
}

// ---------- Стили абзацев

export function chooseParagraphStyle(name: string) {
  const only = editedParagraphs();
  editTexts((c) => useParagraphStyle(c, name, only), "Стиль абзаца");
}

export function clearParagraphStyleOverride() {
  const only = editedParagraphs();
  editTexts((c) => clearParagraphOverride(c, only), "очистку замены");
}

/** «+»: шрифт и абзац выбранного текста — новым стилем под стилем `base`, текст на него ссылается. Возвращает имя. */
export function newParagraphStyleFromSelection(base: string): string | undefined {
  const t = theme();
  const text = sourceText();
  if (!t || !text) return;
  const only = editedParagraphs();
  const name = freeParagraphStyleName(t, base);
  const styles = addParagraphStyle(t, name, paragraphLookOf(t, text, only), base);
  void setStylesAndUse("Новый стиль абзаца", { type: "setParagraphStyles", styles }, (c) => useParagraphStyle(c, name, only));
  return name;
}

/** «Обновить» / «Заново определить из выбранного». */
export function redefineParagraphStyleFromSelection(name: string) {
  const t = theme();
  const text = sourceText();
  if (!t || !text) return;
  const only = editedParagraphs();
  const styles = redefineParagraphStyle(t, name, paragraphLookOf(t, text, only));
  void setStylesAndUse("Заново определить стиль абзаца", { type: "setParagraphStyles", styles }, (c) => useParagraphStyle(c, name, only));
}

export function renameParagraphStyleTo(from: string, to: string) {
  const t = theme();
  if (!t) return;
  const { styles, renames } = renameParagraphStyle(t, from, to);
  void execute({ type: "setParagraphStyles", styles, renames });
}

export function deleteParagraphStyleReplacing(name: string, replaceWith: string | null) {
  const t = theme();
  if (!t) return;
  const { styles, renames } = deleteParagraphStyle(t, name, replaceWith);
  void execute({ type: "setParagraphStyles", styles, renames });
}

// ---------- Стили символов

/** Стиль символов темы для выделенного куска или всего текста (null — «Нет»). */
export function chooseCharStyle(name: string | null) {
  const t = theme();
  if (t) formatCharStyleName(name, t);
}

/** Стили символов темы меняются, выбранный кусок (в поле ввода) или весь текст берёт стиль `name`. */
async function setCharStylesAndUse(label: string, command: Command & { type: "setCharStyles" }, name: string, t: Theme) {
  const next: Theme = { ...t, charStyles: command.styles };
  if (textEditing.active()) {
    await execute(command);
    formatCharStyleName(name, next);
    return;
  }
  await setStylesAndUse(label, command, (c) => applyCharStyleName(c, name, next));
}

/** «Очистить замену»: куски остаются в своём стиле символов без своих правок шрифта. */
export function clearCharStyleOverride() {
  editTexts(
    (c) => ({ ...c, body: { paragraphs: c.body.paragraphs.map((p) => ({ ...p, runs: p.runs.map((r) => (r.charStyleName ? { ...r, style: {} } : r)) })) } }),
    "очистку замены",
  );
}

export function newCharStyleFromSelection(base: string): string | undefined {
  const t = theme();
  const text = sourceText();
  if (!t || !text) return;
  const name = freeCharStyleName(t, base);
  const styles = addCharStyle(t, name, charLookOf(t, text, editedParagraphs()), base);
  void setCharStylesAndUse("Новый стиль символов", { type: "setCharStyles", styles }, name, t);
  return name;
}

export function redefineCharStyleFromSelection(name: string) {
  const t = theme();
  const text = sourceText();
  if (!t || !text) return;
  const styles = redefineCharStyle(t, name, charLookOf(t, text, editedParagraphs()));
  void setCharStylesAndUse("Заново определить стиль символов", { type: "setCharStyles", styles }, name, t);
}

export function renameCharStyleTo(from: string, to: string) {
  const t = theme();
  if (!t) return;
  const { styles, renames } = renameCharStyle(t, from, to);
  void execute({ type: "setCharStyles", styles, renames });
}

export function deleteCharStyleReplacing(name: string, replaceWith: string | null) {
  const t = theme();
  if (!t) return;
  const { styles, renames } = deleteCharStyle(t, name, replaceWith);
  void execute({ type: "setCharStyles", styles, renames });
}
