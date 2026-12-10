// Кнопка «Направление абзаца» и сочетания ⌃⌘← / ⌃⌘→ есть, только когда среди языков системы
// есть язык справа налево — как у Keynote. Список языков окно читает один раз при запуске
// (writing_direction.rs); Keynote тоже показывает их только после перезапуска.
import { invoke } from "@tauri-apps/api/core";
import { useSyncExternalStore } from "react";

let rightToLeft = false;
const listeners = new Set<() => void>();

/** Узнать у окна языки системы. Вне приложения (браузер, тесты) — нет языка справа налево. */
export async function loadWritingDirection(): Promise<void> {
  if (!("__TAURI_INTERNALS__" in window)) return;
  setRightToLeftLanguages(await invoke<boolean>("window_right_to_left_languages"));
}

export function setRightToLeftLanguages(on: boolean) {
  rightToLeft = on;
  for (const l of listeners) l();
}

export const rightToLeftLanguages = () => rightToLeft;

export function useRightToLeftLanguages(): boolean {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => rightToLeft,
  );
}
