import { describe, expect, it } from "vitest";
import { DEFAULT_SLIDESHOW_PREFS, normalizeSlideshowPrefs } from "./slideshowPrefs";

describe("настройки показа из программы", () => {
  it("по умолчанию показ после последнего слайда сам не закрывается", () => {
    expect(DEFAULT_SLIDESHOW_PREFS.exitAfterLastSlide).toBe(false);
  });

  it("по умолчанию слайды вписаны в экран, как у Keynote", () => {
    expect(DEFAULT_SLIDESHOW_PREFS.scaleSlidesToFit).toBe(true);
  });

  it("по умолчанию размывания движения нет, как у Keynote", () => {
    expect(DEFAULT_SLIDESHOW_PREFS.motionBlur).toBe(false);
    expect(normalizeSlideshowPrefs({ motionBlur: true }).motionBlur).toBe(true);
    expect(DEFAULT_SLIDESHOW_PREFS.presenterVisibleToOtherApps).toBe(false);
    expect(normalizeSlideshowPrefs({ presenterVisibleToOtherApps: true }).presenterVisibleToOtherApps).toBe(true);
  });

  it("неизвестное и не того вида — по умолчанию", () => {
    expect(normalizeSlideshowPrefs(null)).toEqual(DEFAULT_SLIDESHOW_PREFS);
    expect(normalizeSlideshowPrefs({ exitAfterLastSlide: "yes", nope: 1 })).toEqual(DEFAULT_SLIDESHOW_PREFS);
    expect(normalizeSlideshowPrefs({ exitAfterLastSlide: true })).toEqual({ scaleSlidesToFit: true, motionBlur: false, presenterVisibleToOtherApps: false, exitAfterLastSlide: true });
    expect(normalizeSlideshowPrefs({ scaleSlidesToFit: false }).scaleSlidesToFit).toBe(false);
  });
});
