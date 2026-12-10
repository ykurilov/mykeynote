// Этап B — показ, режим докладчика, переходы и появление объектов.
// Папка принадлежит этапу B.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ask } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";

import { errorMessage } from "../core/errors";
import { registerMenuHandler } from "../core/menu";
import { useDocument } from "../core/store";
import { useAppSettings } from "../prefs/appSettings";
import type { SlideId } from "../core/types";
import { selectLastShownSlide, type ShowEndedAt } from "./endedAt";

export { ShowWindow } from "./ShowWindow";
export { ShortcutsWindow } from "./ShortcutsWindow";

/** «Опробовать слайд-шоу» и «Настроить экран докладчика…»: только экран докладчика. */
export type Rehearsal = "rehearse" | "customize";

/** «Записать слайд-шоу…» и «Воспроизвести запись слайд-шоу». */
export type RecordingMode = "record" | "play";

/**
 * Идёт ли показ «В окне» этого документа: его окно стоит за окном показа,
 * и панель инструментов бледнеет, как у Keynote.
 */
export function useBehindWindowedShow(): boolean {
  const [behind, setBehind] = useState(false);
  useEffect(() => {
    const label = getCurrentWindow().label;
    let off: (() => void) | undefined;
    let gone = false;
    listen<string>("show-running-in-window", (e) => setBehind(e.payload === label))
      .then((un) => (gone ? un() : (off = un)))
      .catch((e) => console.error(e));
    return () => {
      gone = true;
      off?.();
    };
  }, []);
  return behind;
}

/**
 * Начать показ с указанного слайда (или с первого); `rehearse` — вместо показа
 * только докладчик; `recording` — записать показ или проиграть запись; `inWindow` — этот показ
 * в окне, не меняя режим «Воспроизведение › В окне» (кнопка «Воспроизвести в окне», как у Keynote).
 */
export async function startSlideshow(from?: SlideId, rehearse?: Rehearsal, recording?: RecordingMode, inWindow?: boolean): Promise<void> {
  const { doc, presentation } = useDocument.getState();
  if (!doc) return;
  const size = presentation?.slideSize;
  const aspect = size && size.height > 0 ? size.width / size.height : null;
  try {
    await invoke("show_start", { doc, slide: from ?? null, title: null, aspect, rehearse: rehearse ?? null, recording: recording ?? null, windowed: inWindow ?? null, presenter: useAppSettings.getState().presenterInFullscreen });
  } catch (e) {
    useDocument.setState({ error: `Не удалось начать показ: ${errorMessage(e)}` });
  }
}

export function registerShowMenu(): void {
  const current = () => useDocument.getState().currentSlide ?? undefined;
  registerMenuHandler("play.start", () => startSlideshow(current()));
  registerMenuHandler("play.rehearse", () => startSlideshow(current(), "rehearse"));
  registerMenuHandler("play.customizePresenter", () => startSlideshow(current(), "customize"));
  registerMenuHandler("play.recording", () => startSlideshow(undefined, undefined, "play"));
  registerMenuHandler("play.record", () => void recordSlideshow());
  registerMenuHandler("play.clearRecording", () => void clearRecording());
  syncRecordingMenu();
  // Показ кончился: документ встаёт на последний показанный слайд, как у Keynote 14.5.
  // Окно документа проявляется, когда уже нарисовало этот слайд: второй кадр после выбора уже на экране.
  listen<ShowEndedAt>("show-ended-at", (e) => {
    if (!selectLastShownSlide(e.payload)) return;
    requestAnimationFrame(() => requestAnimationFrame(() => void invoke("show_window_painted").catch((err) => console.error(err))));
  }).catch((e) => console.error(e));
}

const firstSlide = () => useDocument.getState().presentation?.slides[0]?.id;

/**
 * Как в Keynote 14: открывает студию записи с первого слайда.
 * Если запись уже есть, она загружается в студию для предпросмотра,
 * прокрутки, очистки или перезаписи с выбранного места.
 */
export async function recordSlideshow(): Promise<void> {
  await startSlideshow(firstSlide(), undefined, "record");
}

/** «Очистить запись…»: убрать голос и тайминги (отменяется). */
export async function clearRecording(): Promise<void> {
  const state = useDocument.getState();
  if (!state.presentation?.recording) return;
  const sure = await ask("Удалить запись слайд-шоу вместе с голосом?", { title: "Очистить запись", okLabel: "Очистить", cancelLabel: "Отменить", kind: "warning" });
  if (sure) await state.execute({ type: "setRecording", recording: null });
}

/** Пункты записи в меню — по документу в фокусе. */
function syncRecordingMenu(): void {
  const hasRecording = () => Boolean(useDocument.getState().presentation?.recording);
  let last: boolean | null = null;
  const send = (force = false) => {
    const has = hasRecording();
    if (!force && has === last) return;
    last = has;
    void invoke("show_menu_state", { hasRecording: has }).catch(() => {});
  };
  useDocument.subscribe(() => document.hasFocus() && send());
  void getCurrentWindow().onFocusChanged(({ payload }) => payload && send(true));
  if (document.hasFocus()) send(true);
}
