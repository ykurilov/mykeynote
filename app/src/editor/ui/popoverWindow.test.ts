import { afterEach, describe, expect, it, vi } from "vitest";
import { pagePoint, popoverArea, popoverWindowsEnabled } from "./popoverWindow";

afterEach(() => vi.unstubAllGlobals());

const page = (extra: object = {}) =>
  vi.stubGlobal("window", {
    innerWidth: 1440,
    innerHeight: 900,
    screenX: 240,
    screenY: 64,
    screen: { availLeft: 0, availTop: 25, availWidth: 2240, availHeight: 1235 },
    ...extra,
  });

describe("всплывающие окна отдельными окнами системы", () => {
  it("вне программы окно остаётся внутри страницы", () => {
    page();
    expect(popoverWindowsEnabled()).toBe(false);
    expect(popoverArea()).toEqual({ left: 0, top: 0, right: 1440, bottom: 900 });
  });

  it("в программе окно может выйти за край окна программы — до края экрана", () => {
    page({ __TAURI_INTERNALS__: {} });
    expect(popoverWindowsEnabled()).toBe(true);
    // Окно программы стоит в (240, 64): экран левее и выше начала страницы.
    expect(popoverArea()).toEqual({ left: -240, top: -39, right: 2000, bottom: 1196 });
  });

  it("точка элемента страницы не сдвигается", () => {
    page();
    expect(pagePoint(null, 10, 20)).toEqual({ x: 10, y: 20 });
  });
});
