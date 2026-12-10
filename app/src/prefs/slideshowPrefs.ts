// «Настройки › Слайд‑шоу» из настроек программы (windows/slideshow_prefs.rs):
// одни на все окна, правка в окне настроек или от агента (preferences) приходит всем событием.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface SlideshowPrefs {
  /** «Изменять масштаб слайдов по размеру экрана». Выключено — на полном экране слайд в своём размере. */
  scaleSlidesToFit: boolean;
  /** «Применить к анимациям размывание движения». У Keynote по умолчанию выключено. */
  motionBlur: boolean;
  /** «Показывать окно экрана докладчика в других приложениях». У Keynote выключено: окно не видно захвату экрана. */
  presenterVisibleToOtherApps: boolean;
  /** «Завершить презентацию после последнего слайда». У Keynote включено, у нас выключено по требованию автора. */
  exitAfterLastSlide: boolean;
}

export const DEFAULT_SLIDESHOW_PREFS: SlideshowPrefs = { scaleSlidesToFit: true, motionBlur: false, presenterVisibleToOtherApps: false, exitAfterLastSlide: false };

/** Из ответа программы: неизвестное и не того вида — по умолчанию. */
export function normalizeSlideshowPrefs(v: unknown): SlideshowPrefs {
  const o = (v && typeof v === "object" ? v : {}) as Record<string, unknown>;
  const flag = (k: keyof SlideshowPrefs) => (typeof o[k] === "boolean" ? (o[k] as boolean) : DEFAULT_SLIDESHOW_PREFS[k]);
  return { scaleSlidesToFit: flag("scaleSlidesToFit"), motionBlur: flag("motionBlur"), presenterVisibleToOtherApps: flag("presenterVisibleToOtherApps"), exitAfterLastSlide: flag("exitAfterLastSlide") };
}

/** Текущие настройки и каждая их правка; возвращает отписку. */
export async function watchSlideshowPrefs(apply: (prefs: SlideshowPrefs) => void): Promise<UnlistenFn> {
  const unlisten = await listen("slideshow-prefs-changed", (e) => apply(normalizeSlideshowPrefs(e.payload))).catch(() => () => {});
  await invoke("window_slideshow_prefs_get")
    .then((p) => apply(normalizeSlideshowPrefs(p)))
    .catch(() => {});
  return unlisten;
}

export function saveSlideshowPrefs(prefs: SlideshowPrefs): Promise<SlideshowPrefs> {
  return invoke("window_slideshow_prefs_set", { prefs }).then(normalizeSlideshowPrefs);
}
