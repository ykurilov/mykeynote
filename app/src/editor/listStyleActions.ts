// Действия всплывающего окна «Стили списков» (инспектор › Текст › «Пункты и списки»).
// Выбор стиля и «Очистить замену» — правка текста, как formatParagraph; остальное меняет
// стили темы командой setListStyles, ссылки абзацев переносит ядро.
import type { Command } from "../bindings/Command";
import type { TextContent } from "../bindings/TextContent";
import { currentSlide, execute, objectText, selectedObjects, updateObjects } from "./actions";
import { useDocument } from "../core/store";
import {
  addListStyle,
  clearListOverride,
  deleteListStyle,
  freeListStyleName,
  listFieldsOf,
  redefineListStyle,
  renameListStyle,
  useListStyle,
} from "./logic/listStyleEdits";
import { mapSelectionTexts } from "./textFormat";
import { textEditing } from "./ui/textEditing";

function editTexts(f: (c: TextContent) => TextContent, label: string) {
  if (textEditing.active()) {
    textEditing.applyContent(f);
    return;
  }
  void updateObjects((o) => mapSelectionTexts(o, f), { label });
}

export function chooseListStyle(name: string) {
  editTexts((c) => useListStyle(c, name), "Стиль списка");
}

export function clearListStyleOverride() {
  editTexts(clearListOverride, "очистку замены");
}

/** Стили темы меняются, выбранные тексты ссылаются на `name` — одним шагом отмены. */
async function setStylesAndUse(label: string, styles: (text: TextContent) => Command & { type: "setListStyles" }, name: (text: TextContent) => string) {
  const slide = currentSlide();
  const texts = selectedObjects().filter((o) => objectText(o));
  const first = texts[0] ? objectText(texts[0]) : undefined;
  if (!slide || !first) return;
  const n = name(first);
  const objects = texts.map((o) => mapSelectionTexts(o, (c) => useListStyle(c, n)));
  await execute({ type: "batch", label, commands: [styles(first), { type: "updateObjects", slide: slide.id, objects }] });
}

const theme = () => useDocument.getState().presentation?.theme;

/** «+»: список выбранного текста — новым стилем под стилем `base`, текст на него ссылается. */
export function newListStyleFromSelection(base: string) {
  const t = theme();
  if (!t) return;
  const name = freeListStyleName(t, base);
  void setStylesAndUse("Новый стиль списка", (text) => ({ type: "setListStyles", styles: addListStyle(t, name, listFieldsOf(t, text), base) }), () => name);
}

/** «Обновить» / «Заново определить из выбранного». */
export function redefineListStyleFromSelection(name: string) {
  const t = theme();
  if (!t) return;
  void setStylesAndUse("Заново определить стиль списка", (text) => ({ type: "setListStyles", styles: redefineListStyle(t, name, listFieldsOf(t, text)) }), () => name);
}

export function renameListStyleTo(from: string, to: string) {
  const t = theme();
  if (!t) return;
  const { styles, renames } = renameListStyle(t, from, to);
  void execute({ type: "batch", label: "переименование стиля", commands: [{ type: "setListStyles", styles, renames }] });
}

export function deleteListStyleReplacing(name: string, replaceWith: string) {
  const t = theme();
  if (!t) return;
  const { styles, renames } = deleteListStyle(t, name, replaceWith);
  void execute({ type: "batch", label: "удаление стиля", commands: [{ type: "setListStyles", styles, renames }] });
}
