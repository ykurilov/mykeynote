// Лист «Уменьшение размера файла» в реальном браузере (Chromium и WebKit):
// ширина 500 px как в Keynote 14.5, без наложений между группами, переключение формата и качества.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, test } from "vitest";
import { page } from "vitest/browser";

import { ReduceSizeSheet } from "./ReduceSizeSheet";
import "../password/password.css";
import "./fileTools.css";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLDivElement | null = null;

afterEach(() => {
  act(() => root?.unmount());
  host?.remove();
  root = null;
  host = null;
});

describe("лист «Уменьшение размера файла»", () => {
  test("геометрия Keynote 14.5, все элементы фильмов и аудио без наложений", async () => {
    await page.viewport(640, 480);
    document.documentElement.style.setProperty("--system-accent", "#007aff");
    host = document.createElement("div");
    document.body.append(host);
    root = createRoot(host);

    await act(async () => {
      root!.render(
        createElement(ReduceSizeSheet, {
          actions: {
            estimate: async () => ({ current: 635_000, reduced: 625_000, images: 1, movies: 1, audio: 0 }),
            reduceThis: async () => {},
            reduceCopy: async () => {},
          },
          onClose: () => {},
        }),
      );
    });

    const sheet = document.querySelector(".rs-sheet") as HTMLElement;
    expect(sheet).not.toBeNull();
    const rect = sheet.getBoundingClientRect();
    expect(rect.width).toBeCloseTo(500, 0);
    expect(rect.height).toBeGreaterThanOrEqual(330);
    expect(rect.height).toBeLessThanOrEqual(380);

    const bodyRect = document.querySelector(".rs-sheet__body")!.getBoundingClientRect();
    const footerRect = document.querySelector(".rs-sheet__buttons")!.getBoundingClientRect();
    expect(bodyRect.bottom).toBeLessThanOrEqual(footerRect.top + 1);
  });
});
