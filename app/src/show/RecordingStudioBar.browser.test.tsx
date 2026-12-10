// Геометрия и интерактивность студии записи показа в реальном браузере (Chromium и WebKit):
// панель записи, обратный отсчёт 3-2-1, полоса прокрутки с отметками слайдов,
// кнопка отключения микрофона, индикатор уровня и диалог перезаписи без наложений.
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, test } from "vitest";
import { page } from "vitest/browser";

import type { ShowRecording } from "../bindings/ShowRecording";
import { makeDeck } from "./navigation";
import { RecordingStudioBar } from "./RecordingStudioBar";
import { slide } from "./testSlides";
import "./show.css";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const deck = makeDeck([slide("s0"), slide("s1"), slide("s2")]);

const sampleRec: ShowRecording = {
  durationMs: 12_000,
  events: [
    { atMs: 0, slide: "s0", step: 0 },
    { atMs: 4_000, slide: "s1", step: 0 },
    { atMs: 9_000, slide: "s2", step: 0 },
  ],
};

let root: Root | null = null;
let host: HTMLElement | null = null;

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  host?.remove();
  host = null;
});

describe("студия записи показа в браузере", () => {
  test("панель записи, полоса прокрутки, отключение микрофона, диалог перезаписи и обратный отсчёт без наложений", async () => {
    await page.viewport(1024, 640);
    host = document.createElement("div");
    document.body.append(host);
    root = createRoot(host);
    act(() =>
      root!.render(
        <div className="presenter" style={{ position: "fixed", inset: 0 }}>
          <header className="presenter__toolbar" />
          <div className="presenter__body" style={{ flex: 1 }} />
          <RecordingStudioBar
            doc="d-browser"
            deck={deck}
            state={{ position: { slide: 0, step: 0 }, ended: false, startedAt: 0 }}
            recording={sampleRec}
            onExit={() => {}}
            deps={{
              countdownStepMs: 800,
              startMicMonitor: async () => null,
              startVoice: async () => null,
              loadVoice: async () => null,
              decodeVoiceClip: async () => null,
              sendNav: async () => {},
              saveRecording: async (_d, r) => r,
              clearRecording: async () => {},
            }}
          />
        </div>,
      ),
    );

    const bar = document.querySelector(".rec-studio__bar") as HTMLElement;
    expect(bar).not.toBeNull();
    const barRect = bar.getBoundingClientRect();
    expect(barRect.height).toBeCloseTo(56, 0);
    expect(barRect.width).toBeGreaterThanOrEqual(1000);

    // Порядок слева направо как в Keynote 14.5: звук (пилюля+микрофон) → капсула |< ▶ ● → таймлайн → корзина.
    const audio = document.querySelector(".rec-studio__audio")!.getBoundingClientRect();
    const transport = document.querySelector(".rec-studio__transport")!.getBoundingClientRect();
    const timeline = document.querySelector(".rec-studio__timeline")!.getBoundingClientRect();
    const clearBtn = document.querySelector(".rec-studio__clear-btn")!.getBoundingClientRect();
    expect(audio.right).toBeLessThan(transport.left);
    expect(transport.right).toBeLessThan(timeline.left);
    expect(timeline.right).toBeLessThan(clearBtn.left);
    expect(clearBtn.right).toBeLessThanOrEqual(barRect.right + 1);

    // 3 отметки слайдов на полосе прокрутки.
    expect(document.querySelectorAll(".rec-studio__marker").length).toBe(3);

    // Кнопка отключения микрофона переключает состояние и приглушает индикатор.
    const muteBtn = document.querySelector("[aria-label='Отключить микрофон']") as HTMLButtonElement;
    act(() => muteBtn.click());
    expect(document.querySelector("[aria-label='Включить микрофон']")).not.toBeNull();
    expect(document.querySelector(".rec-studio__meter--muted")).not.toBeNull();

    // Клик по кнопке записи поверх существующей записи открывает диалог перезаписи по центру.
    const recBtn = document.querySelector(".rec-studio__rec-btn") as HTMLButtonElement;
    act(() => recBtn.click());
    const modal = document.querySelector(".rec-studio__modal") as HTMLElement;
    expect(modal).not.toBeNull();
    const mRect = modal.getBoundingClientRect();
    expect(Math.abs(mRect.left + mRect.width / 2 - 512)).toBeLessThan(8);

    // Подтверждаем → появляется оверлей обратного отсчёта «3 2 1 ●» с активной «3» по центру экрана.
    const confirmBtn = document.querySelector(".rec-studio__btn--primary") as HTMLButtonElement;
    act(() => confirmBtn.click());
    const activeNum = document.querySelector(".rec-studio__countdown-num--active") as HTMLElement;
    expect(activeNum?.textContent).toBe("3");
    const row = document.querySelector(".rec-studio__countdown-row")!.getBoundingClientRect();
    expect(Math.abs(row.left + row.width / 2 - 512)).toBeLessThan(8);

    // Esc отменяет отсчёт.
    act(() => {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    expect(document.querySelector(".rec-studio__countdown")).toBeNull();
  });
});
