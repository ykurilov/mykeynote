// Под лентой слайдов — свой системный материал боковой панели (как у Keynote):
// окно ставит его по ширине ленты, 0 — ленты нет.
import { invoke } from "@tauri-apps/api/core";
import { useEffect } from "react";
import { isPreview } from "../core/preview";

export function useNavigatorMaterial(width: number) {
  useEffect(() => {
    if (isPreview || typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return;
    void invoke("window_navigator_material", { width }).catch(() => {});
  }, [width]);
}
