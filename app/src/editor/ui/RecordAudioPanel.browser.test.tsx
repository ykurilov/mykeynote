// Геометрия и состояния плавающей панели «Запись звука» в реальном браузере (замер Keynote 14):
// 312×150 пт в idle / записи / после остановки, ошибка не перекрывает кнопку записи.
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { act } from "react";

import "../../styles.css";
import "../editor.css";
import type { MicSession, StartMicOptions } from "../logic/audioRecorder";
import { RecordAudioPanel } from "./RecordAudioPanel";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLElement | null = null;

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  host?.remove();
  host = null;
});

function mountPanel(props: React.ComponentProps<typeof RecordAudioPanel>) {
  host = document.createElement("div");
  host.style.cssText = "position: relative; width: 640px; height: 360px; background: linear-gradient(90deg, #fdf351 0 50%, #020cf3 50% 100%);";
  document.body.append(host);
  root = createRoot(host);
  act(() => root!.render(<RecordAudioPanel {...props} />));
  return host;
}

test("панель «Запись звука»: размеры 312×150, запись, остановка и ошибка без наложения", async () => {
  const chunks: Float32Array[] = [];
  const sampleRate = 16000;
  for (let i = 0; i < 40; i++) {
    const amp = 0.25 + 0.5 * Math.abs(Math.sin(i * 0.45));
    chunks.push(new Float32Array(800).fill(amp));
  }
  const startMic = vi.fn(async (opts: StartMicOptions): Promise<MicSession> => {
    let acc = 0;
    for (const c of chunks) {
      acc += c.length;
      opts.onProgress?.(Math.round((acc / sampleRate) * 1000), c);
    }
    return {
      sampleRate,
      stop: async () => {
        const out = new Float32Array(acc);
        let pos = 0;
        for (const c of chunks) {
          out.set(c, pos);
          pos += c.length;
        }
        return out;
      },
    };
  });

  const el = mountPanel({ onClose: vi.fn(), startMic });
  const panel = el.querySelector<HTMLElement>(".rec-audio")!;
  const idleBox = panel.getBoundingClientRect();
  expect(Math.round(idleBox.width)).toBe(312);
  expect(Math.round(idleBox.height)).toBe(150);

  // Запись
  await act(async () => {
    el.querySelector<HTMLButtonElement>(".rec-audio__record-idle")!.click();
  });
  const recBox = panel.getBoundingClientRect();
  expect(Math.round(recBox.width)).toBe(312);
  expect(Math.round(recBox.height)).toBe(150);
  expect(el.querySelectorAll(".rec-audio__bar").length).toBeGreaterThan(10);
  const stopBtn = el.querySelector<HTMLElement>(".rec-audio__stop-btn")!;
  expect(Math.round(stopBtn.getBoundingClientRect().width)).toBe(32);

  // Остановка
  await act(async () => {
    stopBtn.click();
  });
  const doneBox = panel.getBoundingClientRect();
  expect(Math.round(doneBox.width)).toBe(312);
  expect(Math.round(doneBox.height)).toBe(150);
  const buttons = Array.from(el.querySelectorAll<HTMLButtonElement>(".rec-audio__controls button"));
  expect(buttons.length).toBe(3);
  const [leftRect, midRect, rightRect] = buttons.map((b) => b.getBoundingClientRect());
  expect(leftRect.right).toBeLessThan(midRect.left);
  expect(midRect.right).toBeLessThan(rightRect.left);

  // Окно «Правка записи» (как в Keynote 14: 634×294)
  await act(async () => {
    el.querySelector<HTMLButtonElement>(".rec-audio__edit-btn")!.click();
  });
  const editDialog = el.querySelector<HTMLElement>(".rec-edit")!;
  const editBox = editDialog.getBoundingClientRect();
  expect(Math.round(editBox.height)).toBe(294);
  expect(editDialog.querySelector(".rec-edit__title")?.textContent).toBe("Правка записи");
});

test("баннер ошибки доступа к микрофону не перекрывает кнопку записи", async () => {
  const startMic = vi.fn(async () => {
    const err = new Error("denied");
    err.name = "NotAllowedError";
    throw err;
  });
  const el = mountPanel({ onClose: vi.fn(), startMic });
  await act(async () => {
    el.querySelector<HTMLButtonElement>(".rec-audio__record-idle")!.click();
  });
  const btnRect = el.querySelector<HTMLElement>(".rec-audio__record-idle")!.getBoundingClientRect();
  const errRect = el.querySelector<HTMLElement>(".rec-audio__error")!.getBoundingClientRect();
  expect(errRect.top).toBeGreaterThanOrEqual(btnRect.bottom);
});
