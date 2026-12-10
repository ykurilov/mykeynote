// Вкладка «Фильм» листа «Экспорт презентации» в реальном браузере (Chromium и WebKit):
// порядок полей как в Keynote 14.5, радиокнопки диапазона слайдов, «Дополнительные параметры»,
// включение «Экспортировать с прозрачным фоном» для Apple ProRes 4444 и HEVC, и сохранение без наложений.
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

describe("вкладка «Фильм» листа «Экспорт презентации»", () => {
  test("геометрия, поля, раскрытие дополнительных параметров и прозрачный фон для ProRes 4444", async () => {
    await page.viewport(900, 760);
    host = document.createElement("div");
    document.body.append(host);
    root = createRoot(host);

    let saved: ExportState | null = null;
    act(() =>
      root!.render(
        createElement(ExportSheet, {
          initial: initialExport("movie", { slideCount: 4, slideSize: { width: 1920, height: 1080 }, hasRecording: false }),
          onCancel: () => {},
          onSave: (s) => {
            saved = s;
          },
          onShare: async () => {},
        }),
      ),
    );

    const sheet = document.querySelector(".ex-sheet") as HTMLElement;
    expect(sheet).not.toBeNull();
    const sheetRect = sheet.getBoundingClientRect();
    expect(sheetRect.width).toBeCloseTo(712, 0);

    // Порядок строк как в Keynote 14.5: «Слайды» выше «Переходить к следующему слайду после».
    const slidesBox = document.querySelector("[aria-label='Слайды']")!.getBoundingClientRect();
    const slideDelayBox = document.querySelector("[aria-label='Переходить к следующему слайду после']")!.getBoundingClientRect();
    expect(slidesBox.top).toBeLessThan(slideDelayBox.top);

    // Активна вкладка «Фильм» и кнопки «Сохранить…» / «Отправить копию» активны.
    const movieTab = Array.from(document.querySelectorAll("[role='tab']")).find((el) => el.textContent?.trim() === "Фильм");
    expect(movieTab?.getAttribute("aria-selected")).toBe("true");
    const saveBtn = document.querySelector(".ex-btn--default") as HTMLButtonElement;
    expect(saveBtn.disabled).toBe(false);

    // Переключаем «Разрешение» на «Пользовательское» — появляются поля ширины и высоты.
    const resSelect = document.querySelector("[aria-label='Разрешение']") as HTMLSelectElement;
    act(() => {
      resSelect.value = "custom";
      resSelect.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(document.querySelector("[aria-label='Ширина фильма']")).not.toBeNull();
    expect(document.querySelector("[aria-label='Высота фильма']")).not.toBeNull();

    // Раскрываем «Дополнительные параметры»: H.264 блокирует HDR и прозрачный фон, HEVC открывает все 3 цветовых пространства.
    const disc = document.querySelector(".ex-movie__disclosure") as HTMLButtonElement;
    act(() => disc.click());
    const formatSelect = document.querySelector("[aria-label='Формат']") as HTMLSelectElement;
    const colorSpaceBtn = document.querySelector("[aria-label='Цветовое пространство']") as HTMLButtonElement;
    const alphaCheck = document.querySelector(".ex-movie__more input[type='checkbox']") as HTMLInputElement;
    expect(colorSpaceBtn).not.toBeNull();
    expect(colorSpaceBtn.disabled).toBe(true);
    expect(alphaCheck.disabled).toBe(true);

    // Поля задержек форматируются как в Keynote: «5,0» и «2,0».
    const slideDelayInput = document.querySelector("[aria-label='Переходить к следующему слайду после']") as HTMLInputElement;
    const buildDelayInput = document.querySelector("[aria-label='Переходить к следующей анимации после']") as HTMLInputElement;
    expect(slideDelayInput.value).toBe("5,0");
    expect(buildDelayInput.value).toBe("2,0");

    // На HEVC список «Цветовое пространство» содержит SDR, PQ (HDR), Dolby Vision 8.4 (HDR),
    // а выбор HDR отключает и блокирует «Экспортировать с прозрачным фоном».
    act(() => {
      formatSelect.value = "hevc";
      formatSelect.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(colorSpaceBtn.disabled).toBe(false);
    expect(alphaCheck.disabled).toBe(false);
    act(() => colorSpaceBtn.click());
    const hevcOpts = Array.from(document.querySelectorAll("[role='listbox'] [role='option']"));
    expect(hevcOpts.map((el) => el.textContent?.trim())).toEqual(["SDR", "PQ (HDR)", "Dolby Vision 8.4 (HDR)"]);
    act(() => (hevcOpts[2] as HTMLButtonElement).click());
    expect(alphaCheck.disabled).toBe(true);
    expect(alphaCheck.checked).toBe(false);

    // Переключение на ProRes 4444 сбрасывает Dolby Vision в SDR и снова разрешает прозрачный фон.
    act(() => {
      formatSelect.value = "proRes4444";
      formatSelect.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(alphaCheck.disabled).toBe(false);
    act(() => alphaCheck.click());
    expect(alphaCheck.checked).toBe(true);

    // Нижняя строка доп. параметров не наезжает на футер листа.
    const footerRect = document.querySelector(".ex-sheet__footer")!.getBoundingClientRect();
    const moreRect = document.querySelector(".ex-movie__more")!.getBoundingClientRect();
    expect(moreRect.bottom).toBeLessThanOrEqual(footerRect.top + 1);

    // «Сохранить…» отдаёт состояние с ProRes 4444 + SDR + transparentBackground.
    act(() => saveBtn.click());
    expect(saved).not.toBeNull();
    expect(saved!.movie.codec).toBe("proRes4444");
    expect(saved!.movie.colorSpace).toBe("sdr");
    expect(saved!.movie.transparentBackground).toBe(true);
  });

  test("во время активного экспорта показывается прогресс и кнопка «Отменить» вызывает отмену", async () => {
    await page.viewport(900, 760);
    host = document.createElement("div");
    document.body.append(host);
    root = createRoot(host);

    let cancelled = 0;
    act(() =>
      root!.render(
        createElement(ExportSheet, {
          initial: initialExport("movie", { slideCount: 2 }),
          exportProgress: 0.42,
          onCancel: () => {
            cancelled += 1;
          },
          onSave: () => {},
          onShare: async () => {},
        }),
      ),
    );

    const bar = document.querySelector("[role='progressbar']") as HTMLElement;
    expect(bar).not.toBeNull();
    expect(bar.getAttribute("aria-valuenow")).toBe("42");
    expect((document.querySelector(".ex-btn--default") as HTMLButtonElement).disabled).toBe(true);
    const cancelBtn = document.querySelector(".ex-btn--cancel") as HTMLButtonElement;
    expect(cancelBtn.disabled).toBe(false);
    act(() => cancelBtn.click());
    expect(cancelled).toBe(1);
  });
});
