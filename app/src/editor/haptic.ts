// Щелчок трекпада с Force Touch при прилипании к направляющей, как у Keynote: узор «выравнивание» macOS.
import { invoke } from "@tauri-apps/api/core";

export function hapticAlignment() {
  if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return;
  void invoke("window_haptic_alignment").catch(() => {});
}
