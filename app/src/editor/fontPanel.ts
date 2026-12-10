// «Формат → Шрифт → Показать шрифты» (⌘T): системная панель шрифтов macOS.
// Окно говорит панели шрифт выделения, а выбор в панели приходит правкой
// стиля символов — только с изменёнными полями.
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import type { CharStyle } from "../bindings/CharStyle";
import { useDocument } from "../core/store";
import { objectText, selectedObjects } from "./actions";
import { useEditor } from "./editorState";
import { type FontFace, selectionFace } from "./logic/fontFace";
import { formatChar } from "./textFormat";

const FONT_PANEL_EVENT = "font-panel-change";

function currentFace(): FontFace {
  const theme = useDocument.getState().presentation?.theme;
  const text = selectedObjects().map(objectText).find(Boolean);
  return theme && text ? selectionFace(theme, text) : {};
}

export function showFontPanel() {
  void invoke("window_font_panel_show", { face: currentFace() }).catch(() => {});
}

/** Выбор в панели — в выделение; смена выделения — в панель. */
export function startFontPanelSync(): void {
  void getCurrentWebviewWindow().listen<CharStyle>(FONT_PANEL_EVENT, (e) => {
    if (selectedObjects().some(objectText)) formatChar(e.payload);
  });
  let last = "";
  const send = () => {
    if (!document.hasFocus()) return;
    const face = currentFace();
    const key = JSON.stringify(face);
    if (key === last) return;
    last = key;
    void invoke("window_font_panel_select", { face }).catch(() => {});
  };
  useDocument.subscribe(send);
  useEditor.subscribe(send);
}
