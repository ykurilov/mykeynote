// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { MicSession, StartMicOptions } from "../logic/audioRecorder";
import { RecordAudioPanel } from "./RecordAudioPanel";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
const mount = (el: React.ReactElement) => {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(el));
  return host;
};

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

function fakeMic(chunks: Float32Array[], sampleRate = 16000) {
  const stopSpy = vi.fn(async () => {
    let total = 0;
    for (const c of chunks) total += c.length;
    const out = new Float32Array(total);
    let pos = 0;
    for (const c of chunks) {
      out.set(c, pos);
      pos += c.length;
    }
    return out;
  });
  const startMic = vi.fn(async (opts: StartMicOptions): Promise<MicSession> => {
    let acc = 0;
    for (const c of chunks) {
      acc += c.length;
      opts.onProgress?.(Math.round((acc / sampleRate) * 1000), c);
    }
    return { sampleRate, stop: stopSpy };
  });
  return { startMic, stopSpy };
}

describe("RecordAudioPanel", () => {
  it("показывает исходное состояние как в Keynote 14 (заголовок, закрыть, красная кнопка)", () => {
    const onClose = vi.fn();
    mount(createElement(RecordAudioPanel, { onClose }));

    expect(document.querySelector(".rec-audio__title")?.textContent).toBe("Запись звука");
    expect(document.querySelector(".rec-audio__record-idle")).not.toBeNull();
    expect(document.querySelector(".rec-audio__edit-btn")).toBeNull();
    expect(document.body.textContent).not.toContain("Вставить");
    expect(document.body.textContent).not.toContain("Прослушать");
  });

  it("проходит цикл: запись → остановка → «Правка» → «Вставить» WAV", async () => {
    const onClose = vi.fn();
    const onInsertBytes = vi.fn(async () => true);
    const { startMic, stopSpy } = fakeMic([new Float32Array(16000).fill(0.4)], 16000); // ровно 1 секунда

    mount(createElement(RecordAudioPanel, { onClose, startMic, onInsertBytes }));

    // 1. Начать запись
    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__record-idle")!.click();
    });
    expect(startMic).toHaveBeenCalledTimes(1);
    expect(document.querySelector(".rec-audio__title")?.textContent).toBe("Запись звука — 00:01");
    expect(document.querySelector(".rec-audio__stop-btn")).not.toBeNull();

    // 2. Остановить запись
    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__stop-btn")!.click();
    });
    expect(stopSpy).toHaveBeenCalledTimes(1);
    expect(document.querySelector(".rec-audio__edit-btn")?.textContent).toBe("Правка");
    expect(document.body.textContent).toContain("Прослушать");
    expect(document.body.textContent).toContain("Вставить");

    // 3. Войти в «Правка» (модальное окно «Правка записи») и вернуться по «Готово»
    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__edit-btn")!.click();
    });
    expect(document.querySelector(".rec-edit__title")?.textContent).toBe("Правка записи");
    expect(document.querySelector('button[aria-label="Обрезать"]')).not.toBeNull();
    expect(document.querySelector('button[aria-label="Удалить"]')).not.toBeNull();
    expect(document.body.textContent).toContain("Прослушать");
    expect(document.body.textContent).toContain("Готово");

    const doneBtn = Array.from(document.querySelectorAll<HTMLButtonElement>("button")).find(
      (b) => b.textContent === "Готово",
    )!;
    await act(async () => {
      doneBtn.click();
    });
    expect(document.querySelector(".rec-audio__edit-btn")?.textContent).toBe("Правка");

    // 4. Вставить запись
    const insertBtn = Array.from(document.querySelectorAll<HTMLButtonElement>("button")).find(
      (b) => b.textContent === "Вставить",
    )!;
    await act(async () => {
      insertBtn.click();
    });
    expect(onInsertBytes).toHaveBeenCalledTimes(1);
    const [wavBytes, fileName] = onInsertBytes.mock.calls[0] as unknown as [Uint8Array, string];
    expect(fileName).toBe("Аудиозапись.wav");
    // Проверяем RIFF/WAVE заголовок и длину 1 секунды 16 kHz mono 16-bit PCM (44 + 32000)
    expect(String.fromCharCode(...wavBytes.slice(0, 4))).toBe("RIFF");
    expect(String.fromCharCode(...wavBytes.slice(8, 12))).toBe("WAVE");
    expect(wavBytes.byteLength).toBe(44 + 16000 * 2);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("показывает понятную ошибку при отказе доступа к микрофону", async () => {
    const onClose = vi.fn();
    const startMic = vi.fn(async () => {
      const err = new Error("denied");
      err.name = "NotAllowedError";
      throw err;
    });
    mount(createElement(RecordAudioPanel, { onClose, startMic }));

    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__record-idle")!.click();
    });
    expect(document.querySelector(".rec-audio__error")?.textContent).toContain("Нет доступа к микрофону");
    expect(document.querySelector(".rec-audio__record-idle")).not.toBeNull();
  });

  it("закрывается по Esc и освобождает микрофон", async () => {
    const onClose = vi.fn();
    const { startMic, stopSpy } = fakeMic([new Float32Array(8000).fill(0.2)], 16000);
    mount(createElement(RecordAudioPanel, { onClose, startMic }));

    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__record-idle")!.click();
    });
    await act(async () => {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    expect(stopSpy).toHaveBeenCalledTimes(1);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("не допускает утечки микрофона при закрытии во время ожидания getUserMedia и блокирует повторный клик", async () => {
    const onClose = vi.fn();
    const stopSpy = vi.fn(async () => new Float32Array(0));
    let resolveMic!: (s: MicSession) => void;
    const startMic = vi.fn(
      () =>
        new Promise<MicSession>((res) => {
          resolveMic = res;
        }),
    );

    mount(createElement(RecordAudioPanel, { onClose, startMic }));
    const recBtn = document.querySelector<HTMLButtonElement>(".rec-audio__record-idle")!;

    // Двойной щелчок, пока getUserMedia ещё не ответил — вторая сессия не создаётся
    await act(async () => {
      recBtn.click();
      recBtn.click();
    });
    expect(startMic).toHaveBeenCalledTimes(1);

    // Закрываем панель до ответа getUserMedia
    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__close")!.click();
    });
    expect(onClose).toHaveBeenCalledTimes(1);

    // Когда микрофон наконец открылся — сессия сразу останавливается
    await act(async () => {
      resolveMic({ sampleRate: 16000, stop: stopSpy });
      await Promise.resolve();
    });
    expect(stopSpy).toHaveBeenCalledTimes(1);
  });

  it("автоматически останавливает запись при достижении предела длительности", async () => {
    const onClose = vi.fn();
    const onInsertBytes = vi.fn(async () => true);
    // 2 секунды при пределе 1 секунда (1000 мс)
    const { startMic, stopSpy } = fakeMic(
      [new Float32Array(12000).fill(0.3), new Float32Array(12000).fill(0.3)],
      16000,
    );
    mount(createElement(RecordAudioPanel, { onClose, startMic, onInsertBytes, maxRecordMs: 1000 }));

    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__record-idle")!.click();
    });
    expect(stopSpy).toHaveBeenCalledTimes(1);
    expect(document.querySelector(".rec-audio__error")?.textContent).toContain("Достигнут предел длительности записи");
    // Перешли в состояние recorded, клип сохранён и обрезан до предела (1 с = 16000 сэмплов)
    const insertBtn = Array.from(document.querySelectorAll<HTMLButtonElement>("button")).find(
      (b) => b.textContent === "Вставить",
    )!;
    expect(insertBtn).toBeDefined();
    await act(async () => {
      insertBtn.click();
    });
    const [wavBytes] = onInsertBytes.mock.calls[0] as unknown as [Uint8Array, string];
    expect(wavBytes.byteLength).toBe(44 + 16000 * 2);
  });

  it("при дозаписи с другой частотой дискретизации пересэмплирует и не теряет прежнюю запись", async () => {
    const onClose = vi.fn();
    const onInsertBytes = vi.fn(async () => true);
    let call = 0;
    const startMic = vi.fn(async (opts: StartMicOptions): Promise<MicSession> => {
      call++;
      if (call === 1) {
        // 1 секунда на 16 кГц
        const c = new Float32Array(16000).fill(0.2);
        opts.onProgress?.(1000, c);
        return { sampleRate: 16000, stop: async () => c };
      }
      // Дозапись: 1 секунда на 8 кГц (другая частота!)
      const c2 = new Float32Array(8000).fill(0.5);
      opts.onProgress?.(1000, c2);
      return { sampleRate: 8000, stop: async () => c2 };
    });

    mount(createElement(RecordAudioPanel, { onClose, startMic, onInsertBytes }));

    // Первая запись (1 с, 16 кГц)
    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__record-idle")!.click();
    });
    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__stop-btn")!.click();
    });

    // Вторая запись (дозапись с конца: 1 с, 8 кГц → пересэмплируется в 16 кГц и склеится в 2 с!)
    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__record-small")!.click();
    });
    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__stop-btn")!.click();
    });

    const insertBtn = Array.from(document.querySelectorAll<HTMLButtonElement>("button")).find(
      (b) => b.textContent === "Вставить",
    )!;
    await act(async () => {
      insertBtn.click();
    });
    const [wavBytes] = onInsertBytes.mock.calls[0] as unknown as [Uint8Array, string];
    // Итог: ровно 2 секунды на 16 кГц (44 + 32000 * 2 байт), прежняя запись сохранена!
    expect(wavBytes.byteLength).toBe(44 + 32000 * 2);
  });

  it("при ошибке остановки/склейки не остаётся в состоянии recording и показывает ошибку", async () => {
    const onClose = vi.fn();
    const startMic = vi.fn(async (): Promise<MicSession> => ({
      sampleRate: 16000,
      stop: async () => {
        throw new Error("недостаточно памяти");
      },
    }));
    mount(createElement(RecordAudioPanel, { onClose, startMic }));

    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__record-idle")!.click();
    });
    expect(document.querySelector(".rec-audio__stop-btn")).not.toBeNull();

    await act(async () => {
      document.querySelector<HTMLButtonElement>(".rec-audio__stop-btn")!.click();
    });
    expect(document.querySelector(".rec-audio__stop-btn")).toBeNull();
    expect(document.querySelector(".rec-audio__record-idle")).not.toBeNull();
    expect(document.querySelector(".rec-audio__error")?.textContent).toContain("Не удалось завершить запись");
  });
});
