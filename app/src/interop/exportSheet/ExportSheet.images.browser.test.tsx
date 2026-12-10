// Вкладка «Изображения» листа «Экспорт презентации» в реальном браузере: строки на местах
// замера Keynote 14.5 (k46/k47) и «Сохранить…» с выбранными параметрами.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, test } from "vitest";
import { page } from "vitest/browser";

import { ExportSheet } from "./ExportSheet";
import { initialExport, type ExportState } from "./logic";
import "../../password/password.css";
import "./exportSheet.css";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLDivElement | null = null;

afterEach(() => {
  act(() => root?.unmount());
  host?.remove();
  root = null;
  host = null;
});

const box = (el: Element | null) => el!.getBoundingClientRect();
const middle = (r: DOMRect) => r.top + r.height / 2;

// Подставляет vitest.browser.config.ts: система, на которой запущены тесты.
declare const __HOST_IS_MACOS__: boolean;

describe("вкладка «Изображения» листа «Экспорт презентации»", () => {
  test("строки как у Keynote и сохранение диапазона, стадий и формата", async () => {
    await page.viewport(900, 760);
    host = document.createElement("div");
    document.body.append(host);
    root = createRoot(host);
    let saved: ExportState | null = null;
    act(() =>
      root!.render(
        createElement(ExportSheet, {
          initial: initialExport("images", { slideCount: 3 }),
          onCancel: () => {},
          onSave: (s) => {
            saved = s;
          },
          onShare: async () => {},
        }),
      ),
    );

    const radios = document.querySelectorAll<HTMLInputElement>("input[name='ex-images-slides']");
    // Пиксели Keynote меряются с системным шрифтом macOS; на Linux его нет, другой шрифт сдвигает строки, поэтому там пропуск.
    if (__HOST_IS_MACOS__) {
      const sheet = box(document.querySelector(".ex-sheet"));
      expect(sheet.width).toBeCloseTo(636, 0);
      const tabs = box(document.querySelector(".ex-tabs"));
      const all = box(radios[0]);
      const range = box(radios[1]);
      const stages = box(document.querySelector(".ex-images__stages input"));
      const format = box(document.querySelector("[aria-label='Формат']")!.closest(".ex-popup"));
      // Ось контролов — 211 пт от края листа; шаги строк 49 / 21 / 33 / 31 пт и меню 233 пт (k46/k47, вкладки→«Все» по k48).
      expect(all.left - sheet.left).toBeCloseTo(212, -0.5);
      expect(format.left - sheet.left).toBeCloseTo(211, -0.5);
      expect(format.width).toBeCloseTo(233, 0);
      expect(middle(all) - middle(tabs)).toBeCloseTo(49, -0.5);
      expect(middle(range) - middle(all)).toBeCloseTo(21, -0.5);
      // Поля «С … по …»: левый край первого — 269 пт от края листа, второго — 349 (k48).
      const fields = document.querySelectorAll(".ex-images .ex-movie__num");
      expect(box(fields[0]).left - sheet.left).toBeCloseTo(269, -0.5);
      expect(box(fields[1]).left - sheet.left).toBeCloseTo(349, -0.5);
      expect(middle(stages) - middle(range)).toBeCloseTo(33, -0.5);
      expect(middle(format) - middle(stages)).toBeCloseTo(31, -0.5);
    }
    expect(radios[0].checked).toBe(true);
    expect((document.querySelector("[aria-label='С какого слайда']") as HTMLInputElement).disabled).toBe(true);

    await act(async () => radios[1].click());
    const to = document.querySelector("[aria-label='По какой слайд']") as HTMLInputElement;
    expect(to.disabled).toBe(false);
    await act(async () => (document.querySelector(".ex-images__stages input") as HTMLInputElement).click());
    const select = document.querySelector("[aria-label='Формат']") as HTMLSelectElement;
    expect(select.value).toBe("jpegHigh");
    await act(async () => {
      select.value = "png";
      select.dispatchEvent(new Event("change", { bubbles: true }));
    });
    await act(async () => (document.querySelector(".ex-btn--default") as HTMLButtonElement).click());
    expect(saved!.tab).toBe("images");
    expect(saved!.images).toEqual({ slideScope: "range", fromSlide: 1, toSlide: 3, eachBuildStage: true, format: "png" });
  });
});
