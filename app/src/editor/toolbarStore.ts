// Набор панели инструментов из настроек программы (windows/toolbar_setup.rs):
// один на все окна, правка в одном окне или от агента приходит всем событием.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { create } from "zustand";

import { DEFAULT_TOOLBAR, normalizeToolbar, type ToolbarSetup } from "./logic/toolbarSet";

interface ToolbarStore {
  setup: ToolbarSetup;
  /** Открыто окно «Настроить панель инструментов…». */
  customizing: boolean;
}

export const useToolbarSetup = create<ToolbarStore>(() => ({ setup: DEFAULT_TOOLBAR, customizing: false }));

export function startToolbarSync(): void {
  void invoke("window_toolbar_get")
    .then((s) => useToolbarSetup.setState({ setup: normalizeToolbar(s) }))
    .catch(() => {});
  void listen("toolbar-changed", (e) => useToolbarSetup.setState({ setup: normalizeToolbar(e.payload) })).catch(() => {});
}

/** Записать набор в настройки; окно меняется сразу, остальные — по событию. */
export function saveToolbarSetup(setup: ToolbarSetup): void {
  useToolbarSetup.setState({ setup });
  void invoke("window_toolbar_set", { setup }).catch((e) => console.error("Набор панели:", e));
}

export function setCustomizing(customizing: boolean): void {
  useToolbarSetup.setState({ customizing });
}
