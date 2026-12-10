// Шлёт окну приложения, какие пункты меню серые и как подписан «Пропустить».
// Меню одно на все окна, поэтому окно в фокусе шлёт своё состояние заново.
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { useDocument } from "../core/store";
import { currentSlide, selectedObjects, selectedSlideIds } from "./actions";
import { authorNameLoaded, myAuthorColor } from "./commentActions";
import { useEditor } from "./editorState";
import { type CharMark, menuState } from "./logic/menuState";
import { selectionTexts } from "./logic/selectionTexts";
import { zoomOf } from "./logic/zoomView";
import { layoutChanged } from "./logic/layoutDrift";
import type { Slide } from "../bindings/Slide";
import type { Layout } from "../bindings/Layout";
import { commonCharValue, commonParagraphValue, resolveCharStyle } from "./logic/textStyle";
import { styleClipboard } from "./menuCommands";
import { selectedText } from "./findSync";
import { canRunTableCommand, tableTarget } from "./tableCommands";
import { tableFormatMenu } from "./logic/tableFormatMenu";
import { penNodeSelected, usePenMode } from "./penActions";
import { useLiveVideoPreview } from "./logic/liveVideoStream";
import { useAppSettings } from "../prefs/appSettings";
import { loadBackgroundRemoval, useImageMode } from "./imageActions";
import { textEditing } from "./ui/textEditing";
import type { TextScript } from "../bindings/TextScript";

// Слайд и макет в хранилище не меняются на месте: сравнение повторяется только после правки.
const driftCache = new WeakMap<Slide, { layout: Layout | undefined; changed: boolean }>();
function slideDiffersFromLayout(slide: Slide | undefined, layouts: Layout[] | undefined): boolean {
  if (!slide) return false;
  const layout = layouts?.find((l) => l.id === slide.layout);
  const hit = driftCache.get(slide);
  if (hit && hit.layout === layout) return hit.changed;
  const changed = layoutChanged(slide, layout);
  driftCache.set(slide, { layout, changed });
  return changed;
}

/** Поле ввода окна (не текст на слайде — тот отмечен `editing`). */
function isTextField(el: Element | null): boolean {
  if (!(el instanceof HTMLElement)) return false;
  if (el instanceof HTMLTextAreaElement || el.isContentEditable) return true;
  return el instanceof HTMLInputElement && !["checkbox", "radio", "button", "range", "color", "file"].includes(el.type);
}

export function currentMenuState() {
  const doc = useDocument.getState();
  const ed = useEditor.getState();
  const slide = currentSlide();
  const objects = selectedObjects();
  const theme = doc.presentation?.theme;
  const texts = selectionTexts(objects, ed.activeCell);
  const align = theme && texts.length ? commonParagraphValue(theme, texts, "align") : undefined;
  const marks: CharMark[] = ["bold", "italic", "underline", "strikethrough"];
  const chars = theme && texts.length
    ? Object.fromEntries(marks.map((k) => [k, texts.every((t) => commonCharValue(theme, t, k) === true)]))
    : undefined;
  const common = <K extends "script" | "ligatures" | "capitalization">(k: K) => {
    const values = texts.map((t) => commonCharValue(theme!, t, k));
    return values.every((v) => v === values[0]) ? values[0] : "mixed";
  };
  // Пока идёт ввод, индекс — у выделенного куска, как у Keynote (а не у всего текста объекта).
  const gear = theme && texts.length ? { script: (textEditing.rangeScript(resolveCharStyle(theme, texts[0]).script) as TextScript | "mixed" | undefined) ?? common("script"), ligatures: common("ligatures"), caps: common("capitalization") } : undefined;
  return menuState({
    draft: !doc.summary?.path || doc.summary.draft,
    package: doc.summary?.package ?? false,
    slides: doc.presentation?.slides ?? [],
    current: doc.currentSlide,
    selectedSlides: selectedSlideIds(),
    objects,
    backgroundRemoval: useImageMode.getState().backgroundRemoval,
    builds: slide?.builds ?? [],
    typing: ed.editing !== null,
    layoutMode: doc.layoutMode,
    styleCopied: styleClipboard.hasStyle(),
    cellStyleCopied: styleClipboard.hasCellStyle(),
    textStyleCopied: styleClipboard.hasTextStyle(),
    cellSelected: Boolean(ed.activeCell && objects.some((o) => o.id === ed.activeCell?.object)),
    animationCopied: styleClipboard.hasAnimation(),
    align,
    chars,
    gear,
    view: { inspector: ed.inspector, navigatorHidden: doc.documentPresentation?.view?.navigatorHidden ?? false, lightTable: doc.documentPresentation?.view?.lightTable ?? false, outline: doc.documentPresentation?.view?.outline ?? false, toolbarHidden: ed.toolbarHidden, fit: zoomOf(doc.documentPresentation?.view) === "fit", actualSize: zoomOf(doc.documentPresentation?.view) === 1, autoCenter: ed.autoCenter, notesShown: doc.documentPresentation?.view?.notesShown ?? false,
    objectListShown: doc.documentPresentation?.view?.objectListShown ?? false, commentsHidden: doc.documentPresentation?.view?.commentsHidden ?? false, guidesHidden: doc.documentPresentation?.view?.guidesHidden ?? false, layoutGuidesShown: doc.documentPresentation?.view?.layoutGuidesShown ?? false, liveVideoPreview: useLiveVideoPreview.getState().enabled, rulersShown: useAppSettings.getState().rulersShown },
    slideHasObjects: (slide?.objects.length ?? 0) > 0,
    hasSlideGuides: (slide?.guides?.length ?? 0) > 0,
    hasComments: doc.presentation?.slides.some((s) => (s.comments?.length ?? 0) > 0) ?? false,
    authorColor: myAuthorColor(),
    navigatorFocus: ed.focus === "navigator",
    fieldFocused: isTextField(document.activeElement),
    canUndo: doc.summary?.history.canUndo ?? false,
    canRedo: doc.summary?.history.canRedo ?? false,
    undoTitle: doc.summary?.history.undoTitle,
    redoTitle: doc.summary?.history.redoTitle,
    findPanelOpen: ed.findPanelOpen,
    textSelected: selectedText() !== "",
    table: (() => {
      const t = tableTarget();
      return { merge: canRunTableCommand("merge", t), unmerge: canRunTableCommand("unmerge", t), toText: canRunTableCommand("toText", t), distributeRows: canRunTableCommand("distributeRows", t), distributeColumns: canRunTableCommand("distributeColumns", t) };
    })(),
    tableMenu: (() => {
      const t = tableTarget();
      return tableFormatMenu(t, (cmd) => canRunTableCommand(cmd, t));
    })(),
    penNodeSelected: penNodeSelected(),
    slideDiffersFromLayout: slideDiffersFromLayout(slide ?? undefined, theme?.layouts),
  });
}

export function startMenuStateSync(): void {
  let last = "";
  const send = (force = false) => {
    if (!force && !document.hasFocus()) return;
    const state = currentMenuState();
    const key = JSON.stringify(state);
    if (!force && key === last) return;
    last = key;
    void invoke("window_menu_state", { enabled: state.enabled, titles: state.titles, checked: state.checked }).catch(() => {});
  };
  useDocument.subscribe(() => send());
  useEditor.subscribe(() => send());
  usePenMode.subscribe(() => send());
  useLiveVideoPreview.subscribe(() => send());
  useAppSettings.subscribe((s, prev) => {
    if (s.rulersShown !== prev.rulersShown) send();
  });
  useImageMode.subscribe(() => send());
  void loadBackgroundRemoval();
  void authorNameLoaded().then(() => send(true));
  styleClipboard.onChange(() => send());
  document.addEventListener("focusin", () => send());
  document.addEventListener("selectionchange", () => send());
  document.addEventListener("focusout", () => setTimeout(() => send(), 0));
  // Щелчок по пункту с галочкой сам переключает её в AppKit — сразу ставим её по выделению.
  void getCurrentWebviewWindow().listen("menu", () => setTimeout(() => send(true), 0));
  void getCurrentWindow().onFocusChanged(({ payload }) => payload && send(true));
  if (document.hasFocus()) send(true);
}
