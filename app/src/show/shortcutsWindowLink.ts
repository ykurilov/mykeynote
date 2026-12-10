// Связь показа в окне с отдельным окном «Сочетания клавиш» (см. ShortcutsWindow).
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

/** Клавиша, переданная из окна справки окну показа. */
export type ForwardedKey = Pick<KeyboardEvent, "key" | "code" | "shiftKey" | "metaKey" | "altKey" | "ctrlKey">;
export const FORWARD_KEY_EVENT = "show-forward-key";

/** ? в показе в окне: открыть окно «Сочетания клавиш» или закрыть открытое, как у Keynote 14.5. */
export const toggleShortcutsWindow = () => invoke("show_shortcuts_toggle").catch((e) => console.error(e));

/** Окно показа или докладчика: клавиши из справки приходят как нажатые в нём самом. */
export function listenForwardedKeys() {
  return getCurrentWebviewWindow().listen<ForwardedKey>(FORWARD_KEY_EVENT, ({ payload }) => {
    document.body.dispatchEvent(new KeyboardEvent("keydown", { ...payload, bubbles: true, cancelable: true }));
  });
}
