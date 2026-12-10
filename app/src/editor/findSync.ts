// Окно презентации и панель «Найти и заменить»: показать найденное плашками, отдать панели
// выделенный текст, знать, открыта ли панель (для серых пунктов «Правка › Поиск»).
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { TextMatch } from "../bindings/TextMatch";
import { registerMenuHandler } from "../core/menu";
import { useDocument } from "../core/store";
import { seal, whenTextSaved } from "./actions";
import { useEditor } from "./editorState";
import { saveNotesView } from "./notesView";

const SHOW_EVENT = "find-show";
const OPEN_EVENT = "find-panel-open";

/** Выделенный текст в поле ввода окна или в тексте на слайде. */
export function selectedText(): string {
  const sel = window.getSelection();
  if (!sel || sel.isCollapsed) return "";
  const el = document.activeElement as HTMLElement | null;
  const inField = !!el && (el.isContentEditable || el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement);
  if (!inField) return "";
  if (el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement) return el.value.slice(el.selectionStart ?? 0, el.selectionEnd ?? 0);
  return sel.toString();
}

export interface FindShow {
  matches: TextMatch[];
  current: number | null;
}

/** Найденное панелью: плашки на холсте и переход на слайд текущего совпадения, как у Keynote. */
export async function showFound(found: FindShow): Promise<void> {
  const at = found.current === null ? null : found.matches[found.current];
  if (at && useEditor.getState().editing) {
    (document.activeElement as HTMLElement | null)?.blur();
    useEditor.setState({ editing: null });
    await whenTextSaved();
    await seal();
  }
  useEditor.setState({ findResults: found.matches.length ? found : null });
  if (at && useDocument.getState().currentSlide !== at.slide) useDocument.getState().selectSlide(at.slide);
  // Совпадение в заметках докладчика — Keynote открывает панель заметок под слайдом.
  if (at?.place.kind === "notes" && !useDocument.getState().documentPresentation?.view?.notesShown) await saveNotesView(true);
}

let listening = false;

export function startFindSync(): void {
  if (!("__TAURI_INTERNALS__" in window)) return;
  if (!listening) listenPanel();
  listening = true;
  registerMenuHandler("edit.findSelection", () => passSelection(false));
  registerMenuHandler("edit.useSelectionForReplace", () => passSelection(true));
  // «Перейти к выбранному»: прокрутить окно к выделению.
  registerMenuHandler("edit.jumpToSelection", () => {
    const sel = window.getSelection();
    const node = sel && sel.rangeCount ? sel.getRangeAt(0).startContainer : null;
    (node instanceof Element ? node : node?.parentElement)?.scrollIntoView({ block: "nearest", inline: "nearest" });
  });
}

function listenPanel() {
  const win = getCurrentWebviewWindow();
  void win.listen<FindShow>(SHOW_EVENT, (e) => void showFound(e.payload));
  void win.listen<boolean>(OPEN_EVENT, (e) => useEditor.setState(e.payload ? { findPanelOpen: true } : { findPanelOpen: false, findResults: null }));
  void invoke<boolean>("window_find_open").then((open) => useEditor.setState({ findPanelOpen: open })).catch(() => {});
}

/** «Найти выбранное» и «Использовать выбранное для замены»: выделенный текст — панели. */
function passSelection(replace: boolean) {
  const text = selectedText();
  if (text) void invoke("window_find_use", { text, replace }).catch(() => {});
}
