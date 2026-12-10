// @vitest-environment happy-dom
// Флаг «Вставить в текущем стиле» живёт до события, а не по таймеру.
import { afterEach, describe, expect, it } from "vitest";
import { pasteMatchingStyle, takeMatchStyle } from "./matchStylePaste";

afterEach(() => void takeMatchStyle());

describe("флаг «в текущем стиле»", () => {
  it("достаётся одной вставке", () => {
    pasteMatchingStyle();
    expect(takeMatchStyle()).toBe(true);
    expect(takeMatchStyle()).toBe(false);
  });

  it("без пункта меню вставка обычная", () => {
    expect(takeMatchStyle()).toBe(false);
  });

  it("нажатие клавиши или щелчок снимают флаг, если вставки не было", () => {
    pasteMatchingStyle();
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "a" }));
    expect(takeMatchStyle()).toBe(false);
    pasteMatchingStyle();
    window.dispatchEvent(new Event("pointerdown"));
    expect(takeMatchStyle()).toBe(false);
  });

  it("сколько ни жди — флаг на месте до события", async () => {
    pasteMatchingStyle();
    await new Promise((r) => setTimeout(r, 600));
    expect(takeMatchStyle()).toBe(true);
  });

  it("старая подписка не снимает новый флаг", () => {
    pasteMatchingStyle();
    pasteMatchingStyle();
    expect(takeMatchStyle()).toBe(true);
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "a" }));
    pasteMatchingStyle();
    expect(takeMatchStyle()).toBe(true);
  });
});
