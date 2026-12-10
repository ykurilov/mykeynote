// Кружок колодца цвета открывает системную панель «Цвета» (с «Непрозрачностью»),
// как в Keynote. Панель одна на приложение и правит последний колодец, который
// её открыл; серия правок из панели — один шаг отмены. Пока панель открыта для
// колодца, его кружок синий (как у Keynote): до закрытия панели или до другого колодца.
import { invoke } from "@tauri-apps/api/core";

import { seal } from "./actions";

const COLOR_PANEL_EVENT = "color-panel-change";
const COLOR_PANEL_CLOSED_EVENT = "color-panel-closed";
/** Пауза после последней правки из панели, после которой серия закрывается в один шаг отмены. */
const SEAL_AFTER_MS = 600;

type Pick = (hex: string) => void;

let active: Pick | null = null;
let endActive: (() => void) | null = null;
let listening = false;
let sealTimer: ReturnType<typeof setTimeout> | undefined;

async function listenOnce() {
  if (listening || typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) return;
  listening = true;
  const { getCurrentWebviewWindow } = await import("@tauri-apps/api/webviewWindow");
  await getCurrentWebviewWindow().listen<string>(COLOR_PANEL_EVENT, (e) => {
    if (!active) return;
    active(e.payload);
    clearTimeout(sealTimer);
    sealTimer = setTimeout(() => void seal(), SEAL_AFTER_MS);
  });
  await getCurrentWebviewWindow().listen(COLOR_PANEL_CLOSED_EVENT, () => colorPanelClosed());
}

/** Панель «Цвета» закрыли: колодец, который её открыл, больше не отмечен. */
export function colorPanelClosed() {
  const end = endActive;
  active = null;
  endActive = null;
  end?.();
}

/** Показать панель «Цвета» с цветом колодца; её выбор уходит в `onPick`. `place` — где открыть её впервые, `title` — заголовок панели (без него «Цвета»).
 * `onEnd` — панель больше не служит этому колодцу (закрыли или открыл другой). Возвращает «отцепить». */
export function attachColorPanel(hex: string, onPick: Pick, place?: { right: number; top: number }, title?: string, onEnd?: () => void): () => void {
  const previousEnd = endActive;
  active = onPick;
  endActive = onEnd ?? null;
  if (previousEnd !== endActive) previousEnd?.();
  void listenOnce();
  void invoke("window_color_panel_show", { color: hex, place: place ?? null, title: title ?? null }).catch(() => {});
  return () => {
    if (active !== onPick) return;
    active = null;
    endActive = null;
  };
}

/** ⇧⌘C, как у Keynote: открытую панель спрятать, спрятанную — показать снова тому же получателю;
 * если панели ещё не было или её закрыли — `open()` открывает её заново. */
export async function toggleColorPanel(open: () => void): Promise<void> {
  const handled = await invoke<boolean>("window_color_panel_toggle", { reopen: active !== null }).catch(() => false);
  if (!handled) open();
}
