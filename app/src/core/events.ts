// События ядра: любое изменение (из окна, от агента, из импорта) приходит сюда.
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { WorkspaceEvent } from "./types";

export const WORKSPACE_EVENT = "workspace-event";

export function onWorkspaceEvent(handler: (event: WorkspaceEvent) => void): Promise<UnlistenFn> {
  return listen<WorkspaceEvent>(WORKSPACE_EVENT, (e) => handler(e.payload));
}

/** Окна перерисовывают таблицы: пришли котировки для АКЦИЯ (см. `quotes.rs`). */
export const FORMULA_DATA_EVENT = "formula-data";

export function onFormulaData(handler: () => void): Promise<UnlistenFn> {
  return listen(FORMULA_DATA_EVENT, () => handler());
}
