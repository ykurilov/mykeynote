// Пункты «Правки» и «Вида», как у Keynote: вставка в текущем стиле, очистка ячеек,
// выбор родительского объекта, вкладки инспектора, навигатор, панель инструментов, масштаб до выбранного.
import { invoke } from "@tauri-apps/api/core";

import { registerMenuHandler } from "../core/menu";
import { currentSlide, hasInternalClipboard, selectedObjects, seal, updateObjects } from "./actions";
import { pasteMatchingStyle, takeMatchStyle } from "./matchStylePaste";
import { cellEditingDone } from "./cellActions";
import { setMyAuthorColor, stepComment, toggleComments } from "./commentActions";
import { clearSlideGuides, toggleGuides, toggleLayoutGuides } from "./guideActions";
import { AUTHOR_COLORS } from "./logic/comments";
import { attachColorPanel, toggleColorPanel } from "./colorPanel";
import { useEditor } from "./editorState";
import { selectionRange } from "./logic/cellSelection";
import { clearedCell } from "./logic/cellStyle";
import { frameBounds, unionRects } from "./logic/geometry";
import { updateCells } from "./logic/tableLook";
import { nextInspectorTab } from "./logic/viewMenu";
import { saveLightTable, showNavigator, showSlideView } from "./lightTableView";
import { showOutline } from "./outlineView";
import { toggleNotes } from "./notesView";
import { useAppSettings } from "../prefs/appSettings";
import { toggleObjectList } from "./objectListView";
import { textEditing } from "./ui/textEditing";
import { setCustomizing } from "./toolbarStore";

const ed = () => useEditor.getState();

/** Ввод текста закончить: поле само сохраняет текст, когда теряет фокус. */
function leaveText() {
  (document.activeElement as HTMLElement | null)?.blur();
  useEditor.setState({ editing: null });
}

/** «Очистить все»: у выбранных ячеек ни текста, ни своего вида. */
export async function clearAllCells() {
  const cur = ed().activeCell;
  const table = cur && selectedObjects().find((o) => o.id === cur.object);
  if (!cur || table?.content.type !== "table") return;
  const { type: _t, ...t } = table.content;
  const range = selectionRange(t, cur);
  await updateObjects((o) => ({ ...o, content: { type: "table", ...updateCells(t, range, clearedCell) } }), { ids: [cur.object], label: "очистку" });
  await seal();
}

/** ⌘↩: из текста — объект, из ввода в ячейке — ячейка, из ячеек — вся таблица. */
function selectParent() {
  const e = ed().editing;
  if (e?.kind === "cell") return cellEditingDone(e.object, e.row, e.col);
  if (e?.kind === "text") {
    leaveText();
    return ed().selectObjects([e.object]);
  }
  const cell = ed().activeCell;
  if (cell) useEditor.setState({ activeCell: null, selectedObjects: [cell.object], cellRulesOpen: false });
}

function deselectAll() {
  if (ed().editing) leaveText();
  ed().selectObjects([]);
}

/** Масштаб, при котором эта часть слайда займёт окно (считает холст: он знает размер окна). */
function zoomTo(rects: { x: number; y: number; width: number; height: number }[]) {
  const rect = unionRects(rects);
  if (!rect) return;
  useEditor.setState({ zoomTarget: { rect, nonce: (ed().zoomTarget?.nonce ?? 0) + 1 } });
}

/** ⇧⌘C: панель «Цвета», как у Keynote. Цвет идёт в выделенный текст при вводе, иначе — в заливку выбранных фигур и надписей. */
function showColors() {
  if (ed().editing?.kind === "text") {
    attachColorPanel("#000000", (c) => textEditing.exec("foreColor", c));
    return;
  }
  const filled = selectedObjects().filter((o) => !o.locked && (o.content.type === "shape" || o.content.type === "text"));
  const first = filled.map((o) => ("fill" in o.content ? o.content.fill : undefined)).find((f) => f?.type === "solid");
  const ids = filled.map((o) => o.id);
  attachColorPanel(first?.type === "solid" ? first.color : "#ffffff", (color) => {
    if (!ids.length) return;
    void updateObjects((o) => (o.content.type === "shape" || o.content.type === "text" ? { ...o, content: { ...o.content, fill: { type: "solid", color } } } : o), { ids, coalesceKey: "color-panel", label: "Цвет" });
  });
}

/** «Вставить» системным действием, как «Правка › Вставить»: в событии приходит и чужой буфер. */
export const pasteFromClipboard = () => {
  takeMatchStyle();
  return invoke("window_text_action", { action: "paste:" }).then(() => undefined);
};

/** Есть что вставить: свой буфер или системный. Вне приложения (тесты) — свой. */
export async function clipboardHasContent(): Promise<boolean> {
  if (hasInternalClipboard()) return true;
  return invoke<boolean>("window_clipboard_has_content").catch(() => false);
}

/** «Вставить в текущем стиле»: в тексте — системная вставка без оформления; в ячейках — только текст
 *  буфера, оформление остаётся у ячеек, как в Keynote; вне текста — обычная вставка. */
export function pasteMatchStyleAction(): Promise<void> {
  if (!ed().editing) pasteMatchingStyle();
  return invoke("window_text_action", { action: ed().editing ? "pasteAsPlainText:" : "paste:" }).then(() => undefined);
}

export function registerEditViewMenu(): void {
  // Вставка без своего оформления — системным действием поля ввода; вне текста — обычная вставка.
  registerMenuHandler("edit.pasteMatchStyle", () => pasteMatchStyleAction());
  // «Вырезать» и «Скопировать» — свои пункты, чтобы серели без выбора, как у Keynote; действие то же
  // системное: поле ввода или окно получает cut:/copy: и событие буфера.
  registerMenuHandler("edit.cut", () => invoke("window_text_action", { action: "cut:" }).then(() => undefined));
  registerMenuHandler("edit.copy", () => invoke("window_text_action", { action: "copy:" }).then(() => undefined));
  registerMenuHandler("edit.clearAll", () => clearAllCells());
  registerMenuHandler("edit.selectParent", () => selectParent());
  registerMenuHandler("edit.deselectAll", () => deselectAll());

  registerMenuHandler("view.inspectorFormat", () => ed().set({ inspector: "format" }));
  registerMenuHandler("view.inspectorAnimate", () => ed().set({ inspector: "animate" }));
  registerMenuHandler("view.inspectorDocument", () => ed().set({ inspector: "document" }));
  registerMenuHandler("view.inspectorNext", () => ed().set({ inspector: nextInspectorTab(ed().inspector, 1) }));
  registerMenuHandler("view.inspectorPrevious", () => ed().set({ inspector: nextInspectorTab(ed().inspector, -1) }));
  registerMenuHandler("view.comments", () => toggleComments().then(() => undefined));
  registerMenuHandler("view.nextComment", () => stepComment(1));
  registerMenuHandler("view.previousComment", () => stepComment(-1));
  for (const { color } of AUTHOR_COLORS) registerMenuHandler(`view.authorColor.${color}`, () => setMyAuthorColor(color));
  registerMenuHandler("view.inspectorToggle", () => ed().set({ inspector: ed().inspector ? null : "format" }));
  registerMenuHandler("view.navigator", () => showNavigator());
  registerMenuHandler("view.slideOnly", () => showSlideView(true).then(() => undefined));
  registerMenuHandler("view.lightTable", () => saveLightTable({ on: true }).then(() => undefined));
  registerMenuHandler("view.outline", () => showOutline());
  registerMenuHandler("view.showColors", () => void toggleColorPanel(showColors));
  registerMenuHandler("file.changeTheme", () => ed().set({ themeChooserOpen: true }));
  registerMenuHandler("file.browseVersions", () => ed().set({ versionsOpen: true }));
  registerMenuHandler("view.toolbar", () => ed().set({ toolbarHidden: !ed().toolbarHidden }));
  // Как у Keynote: спрятанная панель на время настройки показывается.
  registerMenuHandler("view.rulers", () => useAppSettings.getState().update({ rulersShown: !useAppSettings.getState().rulersShown }));
  registerMenuHandler("view.guides", () => toggleGuides().then(() => undefined));
  registerMenuHandler("view.layoutGuides", () => toggleLayoutGuides().then(() => undefined));
  registerMenuHandler("view.clearGuides", () => clearSlideGuides().then(() => undefined));
  registerMenuHandler("view.notes", () => toggleNotes().then(() => undefined));
  registerMenuHandler("view.objectList", () => toggleObjectList().then(() => undefined));
  registerMenuHandler("view.liveVideoPreview", async () => {
    const { useLiveVideoPreview } = await import("./logic/liveVideoStream");
    useLiveVideoPreview.getState().toggle();
  });
  registerMenuHandler("view.customizeToolbar", () => setCustomizing(true));
  registerMenuHandler("view.zoomSelection", () => zoomTo(selectedObjects().map((o) => frameBounds(o.frame))));
  registerMenuHandler("view.zoomContent", () => zoomTo((currentSlide()?.objects ?? []).map((o) => frameBounds(o.frame))));
}
