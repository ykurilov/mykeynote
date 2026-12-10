import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { clickTurnsSlide, createHoverChrome } from "./hoverChrome";

describe("полоска окна показа при наведении", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("появляется при движении курсора и прячется, когда курсор замер", () => {
    const seen: boolean[] = [];
    const chrome = createHoverChrome((v) => seen.push(v), 2500);
    chrome.move();
    expect(seen).toEqual([true]);
    vi.advanceTimersByTime(2000);
    chrome.move();
    vi.advanceTimersByTime(2000);
    expect(seen).toEqual([true]);
    vi.advanceTimersByTime(600);
    expect(seen).toEqual([true, false]);
  });

  it("прячется сразу, когда курсор ушёл из окна, и не мигает после", () => {
    const seen: boolean[] = [];
    const chrome = createHoverChrome((v) => seen.push(v), 2500);
    chrome.move();
    chrome.leave();
    vi.advanceTimersByTime(5000);
    expect(seen).toEqual([true, false]);
  });
});

describe("щелчок по окну показа", () => {
  const strip = { closest: (sel: string) => (sel === ".show-strip" ? {} : null) } as unknown as Element;
  const slide = { closest: () => null } as unknown as Element;

  it("по полоске слайды не листает, по слайду листает", () => {
    expect(clickTurnsSlide(0, strip)).toBe(false);
    expect(clickTurnsSlide(0, slide)).toBe(true);
  });

  it("правая кнопка не листает вперёд", () => {
    expect(clickTurnsSlide(2, slide)).toBe(false);
  });
});
