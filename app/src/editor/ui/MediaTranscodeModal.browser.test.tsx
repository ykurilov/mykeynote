// Проверка листа прогресса перекодирования медиафайлов в реальном браузере:
// геометрия по замеру Keynote 14.5 (325 × 138 pt), полоса прогресса и кнопка «Отменить».
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";

import "../../styles.css";
import "../editor.css";
import { MediaTranscodeModal } from "./MediaTranscodeModal";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLElement | null = null;

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  host?.remove();
  host = null;
});

test("лист прогресса перекодирования совпадает по размерам с Keynote 14.5 и реагирует на отмену", async () => {
  await page.viewport(720, 420);
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);

  const onCancel = vi.fn();
  act(() => {
    root!.render(
      <MediaTranscodeModal
        title="Преобразование «media1.mov» в H.264…"
        progress={0.1}
        cancelling={false}
        onCancel={onCancel}
      />,
    );
  });

  const dialog = host.querySelector<HTMLElement>(".mt-sheet")!;
  const rect = dialog.getBoundingClientRect();
  expect(rect.width).toBeGreaterThanOrEqual(324);
  expect(rect.width).toBeLessThanOrEqual(326);
  expect(rect.height).toBeGreaterThanOrEqual(137);
  expect(rect.height).toBeLessThanOrEqual(140);
  expect(rect.right).toBeLessThanOrEqual(window.innerWidth);
  expect(rect.bottom).toBeLessThanOrEqual(window.innerHeight);

  const track = host.querySelector<HTMLElement>(".mt-sheet__track")!;
  const trackRect = track.getBoundingClientRect();
  expect(trackRect.width).toBeGreaterThanOrEqual(284);
  expect(trackRect.width).toBeLessThanOrEqual(286);
  expect(trackRect.height).toBeGreaterThanOrEqual(5.5);
  expect(trackRect.height).toBeLessThanOrEqual(6.5);

  const fill = host.querySelector<HTMLElement>(".mt-sheet__fill")!;
  const fillRatio = fill.getBoundingClientRect().width / trackRect.width;
  expect(fillRatio).toBeGreaterThan(0.08);
  expect(fillRatio).toBeLessThan(0.12);

  const btn = host.querySelector<HTMLButtonElement>("button")!;
  const btnRect = btn.getBoundingClientRect();
  expect(btnRect.width).toBeGreaterThanOrEqual(84);
  expect(btnRect.height).toBeGreaterThanOrEqual(21);
  expect(btnRect.height).toBeLessThanOrEqual(23);
  act(() => btn.click());
  expect(onCancel).toHaveBeenCalledTimes(1);

  act(() => {
    root!.render(
      <MediaTranscodeModal
        title="Преобразование «media1.mov» в H.264…"
        progress={0.1}
        cancelling={true}
        onCancel={onCancel}
      />,
    );
  });
  expect(host.querySelector<HTMLButtonElement>("button")!.disabled).toBe(true);
  expect(host.querySelector<HTMLButtonElement>("button")!.textContent).toBe("Отмена…");
});
