// Акцент системы (Настройки → Оформление). CSS `AccentColor` в окне не
// меняется, пока оно открыто, поэтому цвет присылает окно (accent.rs) —
// при запуске и при каждой смене акцента. Стили берут `--system-accent`.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export const ACCENT_EVENT = "system-accent";

export type SystemAccent = { light: string; dark: string };

export function applySystemAccent(accent: SystemAccent | null, root: HTMLElement = document.documentElement): void {
  if (!accent) return;
  root.style.setProperty("--system-accent-light", accent.light);
  root.style.setProperty("--system-accent-dark", accent.dark);
}

/** Следить за акцентом системы. Вне приложения (браузер, тесты) — тихо ничего. */
export async function startSystemAccent(): Promise<void> {
  if (!("__TAURI_INTERNALS__" in window)) return;
  await listen<SystemAccent>(ACCENT_EVENT, (e) => applySystemAccent(e.payload));
  applySystemAccent(await invoke<SystemAccent | null>("window_system_accent"));
}
