// Окно в полноэкранном режиме macOS: строки заголовка нет, шапка поднимается, как у Keynote.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { isPreview } from "../core/preview";

/** Событие окна: сколько точек сверху закрывает системная полоса заголовка (`fullscreen_titlebar.rs`). */
const COVER_EVENT = "window-titlebar-cover";

/** Шапка в полном экране: полоса 12 над рядом кнопок 42 (замер Keynote). Те же числа — в editor.css (`.editor--fullscreen`). */
const FULLSCREEN_STRIP = 12;
const TOOLBAR_ROW = 42;
/** Где начинаются лента и холст в полном экране (см. editor.css). */
const NAV_TOP = { shown: FULLSCREEN_STRIP, hidden: 0 };
const TOOLBAR_H = { shown: FULLSCREEN_STRIP + TOOLBAR_ROW, hidden: 0 };

export type FullscreenBand = {
  /** На сколько опустить шапку: ряд кнопок встаёт сразу под строкой заголовка. */
  toolbarShift: number;
  /** Сколько сверху ленты и холста закрыто полосой — там их не рисуем. */
  navigatorClip: number;
  workspaceClip: number;
};

/**
 * Полоса сверху окна в полном экране, как у Keynote: меню выехало — строка
 * заголовка опускается под него, а шапка — под неё. Миниатюры и холст не
 * двигаются, полоса их закрывает. `cover` — сколько точек сверху закрыла система.
 */
export function fullscreenBand({ fullscreen, cover, toolbarHidden }: { fullscreen: boolean; cover: number; toolbarHidden: boolean }): FullscreenBand {
  if (!fullscreen || cover <= 0) return { toolbarShift: 0, navigatorClip: 0, workspaceClip: 0 };
  const key = toolbarHidden ? "hidden" : "shown";
  const toolbarShift = toolbarHidden ? 0 : Math.max(0, cover - FULLSCREEN_STRIP);
  const bottom = toolbarHidden ? cover : cover + TOOLBAR_ROW;
  return { toolbarShift, navigatorClip: Math.max(0, bottom - NAV_TOP[key]), workspaceClip: Math.max(0, bottom - TOOLBAR_H[key]) };
}

/**
 * Подписаться на полосу и сразу спросить текущее значение: окно шлёт только
 * перемены, а страницу могли перезагрузить, пока меню выехало.
 */
export async function subscribeCover(
  listen: (onCover: (cover: number) => void) => Promise<() => void>,
  askCurrent: () => Promise<unknown>,
  onCover: (cover: number) => void,
): Promise<() => void> {
  const unlisten = await listen(onCover);
  void askCurrent().catch(() => {});
  return unlisten;
}

/** Окно в полном экране и сколько точек сверху сейчас закрывает системная полоса заголовка. */
export function useWindowFullscreen(): { fullscreen: boolean; cover: number } {
  const [fullscreen, setFullscreen] = useState(false);
  const [cover, setCover] = useState(0);
  useEffect(() => {
    // Окно версий само в полноэкранном режиме, а окна документов в нём — обычные окна.
    if (isPreview || typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return;
    const win = getCurrentWindow();
    let alive = true;
    const unlisten: (() => void)[] = [];
    const keep = (u: () => void) => (alive ? unlisten.push(u) : u());
    const check = () => void win.isFullscreen().then((f) => alive && setFullscreen(f));
    void win.onResized(check).then(keep);
    void subscribeCover(
      (on) => getCurrentWebviewWindow().listen<number>(COVER_EVENT, (e) => on(Number(e.payload) || 0)),
      () => invoke("window_titlebar_cover"),
      (c) => alive && setCover(c),
    ).then(keep);
    check();
    return () => {
      alive = false;
      unlisten.forEach((u) => u());
    };
  }, []);
  return { fullscreen, cover };
}
