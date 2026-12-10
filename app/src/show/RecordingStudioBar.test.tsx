// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ShowRecording } from "../bindings/ShowRecording";
import type { AudioClip } from "../editor/logic/audioRecorder";
import type { ShowRequest, ShowState } from "./channel";
import { makeDeck } from "./navigation";
import { RecordingStudioBar, type RecordingStudioBarProps, type RecordingStudioDeps, type StudioPhase } from "./RecordingStudioBar";
import { build, shapeObject, slide } from "./testSlides";
import type { LiveVoiceRecorder } from "./voice";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const deck = makeDeck([
  slide("s0", { objects: [shapeObject("a")], builds: [build("a")] }),
  slide("s1"),
  slide("s2"),
]);

function makeState(slideIdx: number, step = 0): ShowState {
  return { position: { slide: slideIdx, step }, ended: false, startedAt: 0 };
}

function makeFakeVoice(clip: AudioClip | null): LiveVoiceRecorder & { mutedHistory: boolean[] } {
  let muted = false;
  const mutedHistory: boolean[] = [];
  return {
    mutedHistory,
    setMuted(v: boolean) {
      muted = v;
      mutedHistory.push(v);
    },
    isMuted: () => muted,
    stopClip: async () => clip,
    stop: async () => null,
  };
}

let root: Root | null = null;
function mount(props: RecordingStudioBarProps) {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(createElement(RecordingStudioBar, props)));
  return {
    rerender(nextProps: RecordingStudioBarProps) {
      act(() => root!.render(createElement(RecordingStudioBar, nextProps)));
    },
  };
}

const byLabel = (label: string) => document.querySelector(`[aria-label="${label}"]`) as HTMLElement | null;
const byText = (text: string) =>
  Array.from(document.querySelectorAll("button, h3, p, span")).find((el) => el.textContent?.trim() === text) as HTMLElement | undefined;
const setRangeValue = (input: HTMLInputElement, val: string) => {
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
  setter?.call(input, val);
  input.dispatchEvent(new Event("input", { bubbles: true }));
  input.dispatchEvent(new Event("change", { bubbles: true }));
};

describe("RecordingStudioBar — студия записи показа", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    act(() => root?.unmount());
    root = null;
    document.body.innerHTML = "";
    vi.useRealTimers();
  });

  it("обратный отсчёт 3-2-1, запись с переключением слайдов, живое отключение микрофона и сохранение", async () => {
    let clockMs = 1000;
    const navCalls: ShowRequest[] = [];
    const savedCalls: Array<{ rec: ShowRecording; hasVoice: boolean }> = [];
    const voice = makeFakeVoice({ sampleRate: 1000, samples: new Float32Array([0.3, 0.4, 0.5]) });
    let capturedOnLevel: ((lvl: number) => void) | undefined;
    const phases: StudioPhase[] = [];

    const deps: RecordingStudioDeps = {
      now: () => clockMs,
      countdownStepMs: 1000,
      startMicMonitor: async () => null,
      startVoice: async (opts) => {
        capturedOnLevel = opts?.onLevel;
        return voice;
      },
      loadVoice: async () => null,
      decodeVoiceClip: async () => null,
      sendNav: async (req) => {
        navCalls.push(req);
      },
      saveRecording: async (_doc, rec, v) => {
        const out = v ? { ...rec, audio: "m-rec-1" } : rec;
        savedCalls.push({ rec: out, hasVoice: Boolean(v) });
        return out;
      },
      clearRecording: async () => {},
    };

    const baseProps: RecordingStudioBarProps = {
      doc: "d1",
      deck,
      state: makeState(0, 0),
      recording: null,
      onPhaseChange: (p) => phases.push(p),
      onExit: () => {},
      deps,
    };
    const { rerender } = mount(baseProps);

    // В пустом состоянии предпросмотр, «В начало» и «Очистить запись» недоступны.
    expect((byLabel("Перейти в начало записи") as HTMLButtonElement).disabled).toBe(true);
    expect((byLabel("Предпросмотр записи") as HTMLButtonElement).disabled).toBe(true);
    expect((byLabel("Очистить запись") as HTMLButtonElement).disabled).toBe(true);

    // Нажимаем «Начать запись» → идёт отсчёт 3 → 2 → 1.
    act(() => byLabel("Начать запись")!.click());
    expect(byLabel("Запись начнётся через 3")).not.toBeNull();

    await act(async () => {
      vi.advanceTimersByTime(1000);
    });
    expect(byLabel("Запись начнётся через 2")).not.toBeNull();

    await act(async () => {
      vi.advanceTimersByTime(1000);
    });
    expect(byLabel("Запись начнётся через 1")).not.toBeNull();

    // Конец отсчёта → начинается живая запись.
    await act(async () => {
      vi.advanceTimersByTime(1000);
    });
    expect(byLabel("Остановить запись")).not.toBeNull();
    expect(navCalls).toContainEqual({ jump: { slide: 0, step: 0 }, slideId: "s0" });

    // Индикатор уровня реагирует на микрофон; клавиша M отключает микрофон без остановки записи.
    act(() => {
      capturedOnLevel?.(0.75);
    });
    expect(document.querySelector('[role="meter"]')?.getAttribute("aria-valuenow")).toBe("75");

    act(() => {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "m", bubbles: true }));
    });
    expect(voice.isMuted()).toBe(true);
    expect(document.querySelector('[role="meter"]')?.getAttribute("aria-valuenow")).toBe("0");

    // Переходим на следующий шаг и следующий слайд во время записи.
    clockMs += 1500;
    rerender({ ...baseProps, state: makeState(0, 1) });
    clockMs += 2000;
    rerender({ ...baseProps, state: makeState(1, 0) });
    clockMs += 500;

    // Останавливаем запись → сохраняются тайминги и WAV-голос.
    await act(async () => {
      byLabel("Остановить запись")!.click();
    });

    expect(savedCalls).toHaveLength(1);
    expect(savedCalls[0].hasVoice).toBe(true);
    expect(savedCalls[0].rec).toEqual({
      durationMs: 4000,
      audio: "m-rec-1",
      events: [
        { atMs: 0, slide: "s0", step: 0 },
        { atMs: 1500, slide: "s0", step: 1 },
        { atMs: 3500, slide: "s1", step: 0 },
      ],
    });
    expect(document.querySelector('[data-testid="rec-total-time"]')?.textContent).toBe("00:04");
    expect((byLabel("Перейти в начало записи") as HTMLButtonElement).disabled).toBe(false);
    expect((byLabel("Предпросмотр записи") as HTMLButtonElement).disabled).toBe(false);
    expect((byLabel("Очистить запись") as HTMLButtonElement).disabled).toBe(false);
    expect(phases).toContain("countdown");
    expect(phases).toContain("recording");
  });

  it("Esc во время обратного отсчёта отменяет старт, не трогая существующую запись", async () => {
    const existing: ShowRecording = {
      durationMs: 5000,
      events: [
        { atMs: 0, slide: "s0", step: 0 },
        { atMs: 2500, slide: "s1", step: 0 },
      ],
    };
    const saveSpy = vi.fn();
    const exitSpy = vi.fn();

    mount({
      doc: "d1",
      deck,
      state: makeState(0, 0),
      recording: existing,
      onExit: exitSpy,
      deps: {
        startMicMonitor: async () => null,
        startVoice: async () => null,
        sendNav: async () => {},
        saveRecording: saveSpy,
        clearRecording: async () => {},
      },
    });

    act(() => byLabel("Начать запись")!.click());
    // Открывается диалог подтверждения перезаписи (текст как в Keynote 14.5).
    expect(byText("Вы действительно хотите выполнить перезапись от текущей точки?")).toBeTruthy();
    act(() => byText("Записать")!.click());
    expect(byLabel("Запись начнётся через 3")).not.toBeNull();

    // Нажимаем Esc — отсчёт отменён, студия не закрыта, запись не затронута.
    act(() => {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    expect(document.querySelector(".rec-studio__countdown")).toBeNull();
    expect(exitSpy).not.toHaveBeenCalled();
    expect(saveSpy).not.toHaveBeenCalled();
  });

  it("прокрутка, перезапись с выбранного места со склейкой голоса и «Очистить»", async () => {
    let clockMs = 0;
    const navCalls: ShowRequest[] = [];
    const existing: ShowRecording = {
      durationMs: 6000,
      audio: "m-old",
      events: [
        { atMs: 0, slide: "s0", step: 0 },
        { atMs: 2000, slide: "s1", step: 0 },
        { atMs: 4500, slide: "s2", step: 0 },
      ],
    };
    // Базовый голос 6000 сэмплов @ 1000 Гц (6 сек), новый — 2000 сэмплов @ 1000 Гц (2 сек).
    const baseClip: AudioClip = { sampleRate: 1000, samples: new Float32Array(6000).fill(0.2) };
    const newClip: AudioClip = { sampleRate: 1000, samples: new Float32Array(2000).fill(0.8) };
    let savedRecording: ShowRecording | null = null;
    let savedVoiceBytes: Uint8Array | null = null;
    const clearSpy = vi.fn(async () => {});

    const deps: RecordingStudioDeps = {
      now: () => clockMs,
      countdownStepMs: 500,
      startMicMonitor: async () => null,
      startVoice: async () => makeFakeVoice(newClip),
      loadVoice: async () => null,
      decodeVoiceClip: async () => baseClip,
      sendNav: async (req) => {
        navCalls.push(req);
      },
      saveRecording: async (_doc, rec, v) => {
        savedVoiceBytes = v?.bytes ?? null;
        savedRecording = v ? { ...rec, audio: "m-spliced" } : rec;
        return savedRecording;
      },
      clearRecording: clearSpy,
    };

    const baseProps: RecordingStudioBarProps = {
      doc: "d1",
      deck,
      state: makeState(0, 0),
      recording: existing,
      onExit: () => {},
      deps,
    };
    const { rerender } = mount(baseProps);

    // Прокручиваем полосу на 3000 мс (слайд s1) → показ прыгает на слайд 1.
    const scrubber = byLabel("Позиция записи") as HTMLInputElement;
    act(() => setRangeValue(scrubber, "3000"));
    expect(document.querySelector('[data-testid="rec-current-time"]')?.textContent).toBe("00:03");
    expect(navCalls[navCalls.length - 1]).toEqual({ jump: { slide: 1, step: 0 }, slideId: "s1" });

    // Нажимаем «Перезаписать с текущей позиции» → диалог перезаписи как в Keynote 14.5.
    act(() => byLabel("Перезаписать с текущей позиции")!.click());
    expect(byText("Вы действительно хотите выполнить перезапись от текущей точки?")).toBeTruthy();
    act(() => byText("Записать")!.click());

    // Проходит отсчёт 3-2-1 (3 × 500 мс).
    await act(async () => {
      vi.advanceTimersByTime(1500);
    });
    // На записи переходим на s2 через 1500 мс (в 4500 мс) и завершаем в 5000 мс.
    clockMs += 1500;
    rerender({ ...baseProps, state: makeState(2, 0) });
    clockMs += 500;

    await act(async () => {
      byLabel("Остановить запись")!.click();
    });

    // События до 3000 мс сохранены (s0 @ 0, s1 @ 2000), после 3000 мс — новые (s2 @ 4500, итог 5000 мс).
    expect(savedRecording).toEqual({
      durationMs: 5000,
      audio: "m-spliced",
      events: [
        { atMs: 0, slide: "s0", step: 0 },
        { atMs: 2000, slide: "s1", step: 0 },
        { atMs: 4500, slide: "s2", step: 0 },
      ],
    });
    // Склеенный WAV: 3000 прежних + 2000 новых сэмплов = 5000 сэмплов * 2 байта + 44 байта заголовка.
    expect(savedVoiceBytes).not.toBeNull();
    expect(savedVoiceBytes!.length).toBe(44 + 5000 * 2);

    // Проверяем кнопку «Перейти в начало записи» (|<): возвращает бегунок в 00:00 и на первый слайд.
    act(() => byLabel("Перейти в начало записи")!.click());
    expect(document.querySelector('[data-testid="rec-current-time"]')?.textContent).toBe("00:00");
    expect(navCalls[navCalls.length - 1]).toEqual({ jump: { slide: 0, step: 0 }, slideId: "s0" });

    // Проверяем предпросмотр записи с позиции 00:00 (листает слайды по сохранённым таймингам и останавливается в конце).
    act(() => setRangeValue(scrubber, "0"));
    await act(async () => {
      byLabel("Предпросмотр записи")!.click();
    });
    expect(byLabel("Пауза")).not.toBeNull();
    await act(async () => {
      clockMs += 2050;
      vi.advanceTimersByTime(2050);
    });
    expect(navCalls[navCalls.length - 1]).toEqual({ jump: { slide: 1, step: 0 }, slideId: "s1" });
    await act(async () => {
      byLabel("Пауза")!.click();
    });
    expect(byLabel("Предпросмотр записи")).not.toBeNull();

    // Проверяем «Очистить».
    act(() => (document.querySelector(".rec-studio__clear-btn") as HTMLButtonElement).click());
    expect(byText("Вы действительно хотите очистить запись?")).toBeTruthy();
    await act(async () => {
      (document.querySelector(".rec-studio__modal .rec-studio__btn--primary") as HTMLButtonElement).click();
    });
    expect(clearSpy).toHaveBeenCalledWith("d1");
    expect(document.querySelector('[data-testid="rec-total-time"]')?.textContent).toBe("00:00");
  });

  it("гонка отмены 3-2-1 во время ожидания микрофона и повторный старт не подменяют запуск устаревшим fromMs", async () => {
    let clockMs = 0;
    const existing: ShowRecording = {
      durationMs: 6000,
      events: [
        { atMs: 0, slide: "s0", step: 0 },
        { atMs: 3000, slide: "s1", step: 0 },
      ],
    };
    let resolveFirstMic!: (v: LiveVoiceRecorder | null) => void;
    const firstStopSpy = vi.fn(async () => null);
    const firstVoice: LiveVoiceRecorder = {
      setMuted: () => {},
      isMuted: () => false,
      stopClip: firstStopSpy,
      stop: async () => null,
    };
    const secondVoice = makeFakeVoice({ sampleRate: 1000, samples: new Float32Array([0.5, 0.5]) });
    let voiceCalls = 0;
    let saved: ShowRecording | null = null;

    mount({
      doc: "d1",
      deck,
      state: makeState(0, 0),
      recording: existing,
      onExit: () => {},
      deps: {
        now: () => clockMs,
        countdownStepMs: 500,
        startMicMonitor: async () => null,
        startVoice: () => {
          voiceCalls += 1;
          if (voiceCalls === 1) {
            return new Promise((res) => {
              resolveFirstMic = res;
            });
          }
          return Promise.resolve(secondVoice);
        },
        decodeVoiceClip: async () => null,
        sendNav: async () => {},
        saveRecording: async (_d, r) => {
          saved = r;
          return r;
        },
        clearRecording: async () => {},
      },
    });

    // Запуск #1 с 3000 мс: доводим отсчёт до await startVoice (зависает на разрешении микрофона).
    const scrubber = byLabel("Позиция записи") as HTMLInputElement;
    act(() => setRangeValue(scrubber, "3000"));
    act(() => byLabel("Перезаписать с текущей позиции")!.click());
    act(() => byText("Записать")!.click());
    await act(async () => {
      vi.advanceTimersByTime(1500);
    });
    expect(voiceCalls).toBe(1);

    // Отменяем первый запуск по Esc, перематываем на 0 и сразу жмём «Записать» (запуск #2 с 0 мс).
    act(() => {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    act(() => setRangeValue(scrubber, "0"));
    act(() => byLabel("Начать запись")!.click());
    act(() => byText("Записать")!.click());
    expect(byLabel("Запись начнётся через 3")).not.toBeNull();

    // Теперь приходит запоздалый ответ микрофона от запуска #1!
    // Он обязан закрыть свой микрофон и НЕ должен переключить студию на запись со старым fromMs=3000.
    await act(async () => {
      resolveFirstMic(firstVoice);
      await Promise.resolve();
    });
    expect(firstStopSpy).toHaveBeenCalledTimes(1);
    expect(byLabel("Запись начнётся через 3")).not.toBeNull();

    // Доводим отсчёт запуска #2 до старта и завершаем через 1000 мс — сохраняется свежая запись с 0 мс.
    await act(async () => {
      vi.advanceTimersByTime(1500);
    });
    clockMs += 1000;
    await act(async () => {
      byLabel("Остановить запись")!.click();
    });
    expect(saved).toEqual({
      durationMs: 1000,
      events: [{ atMs: 0, slide: "s0", step: 0 }],
    });
  });

  it("если прежний голос не декодировался при перезаписи с середины — показывает предупреждение; закрытие окна сохраняет активную запись", async () => {
    let clockMs = 0;
    const existing: ShowRecording = {
      durationMs: 5000,
      audio: "m-broken",
      events: [
        { atMs: 0, slide: "s0", step: 0 },
        { atMs: 2000, slide: "s1", step: 0 },
      ],
    };
    let triggerClose: (() => void) | null = null;
    const exitSpy = vi.fn();
    let savedCount = 0;

    mount({
      doc: "d1",
      deck,
      state: makeState(1, 0),
      recording: existing,
      onExit: exitSpy,
      deps: {
        now: () => clockMs,
        countdownStepMs: 500,
        startMicMonitor: async () => null,
        startVoice: async () => makeFakeVoice({ sampleRate: 1000, samples: new Float32Array([0.6, 0.7]) }),
        decodeVoiceClip: async () => null, // имитация сбоя декодирования прежнего голоса
        sendNav: async () => {},
        saveRecording: async (_d, r) => {
          savedCount += 1;
          return r;
        },
        clearRecording: async () => {},
        onCloseRequested: (fn) => {
          triggerClose = fn;
          return () => {
            triggerClose = null;
          };
        },
      },
    });

    const scrubber = byLabel("Позиция записи") as HTMLInputElement;
    act(() => setRangeValue(scrubber, "2500"));
    act(() => byLabel("Перезаписать с текущей позиции")!.click());
    act(() => byText("Записать")!.click());
    await act(async () => {
      vi.advanceTimersByTime(1500);
    });
    clockMs += 1200;

    // Пользователь нажимает закрытие окна во время активной записи → запись сохраняется до закрытия,
    // и появляется предупреждение о том, что прежний голос не декодировался.
    await act(async () => {
      triggerClose?.();
    });
    expect(savedCount).toBe(1);
    expect(exitSpy).toHaveBeenCalledTimes(1);
    expect(document.body.textContent).toContain("Не удалось загрузить прежний голос");
  });

  it("подписка на закрытие окна ровно одна без переподписок, подтверждает ackClose и игнорирует повторный крестик/Esc во время сохранения", async () => {
    let clockMs = 0;
    let triggerClose: (() => void) | null = null;
    const subscribeSpy = vi.fn((fn: () => void) => {
      triggerClose = fn;
      return () => {
        triggerClose = null;
      };
    });
    const ackSpy = vi.fn(async () => {});
    const exitSpy = vi.fn();
    let resolveSave!: (r: ShowRecording) => void;
    let pendingRec: ShowRecording | null = null;

    const { rerender } = mount({
      doc: "d1",
      deck,
      state: makeState(0, 0),
      recording: null,
      onExit: exitSpy,
      deps: {
        now: () => clockMs,
        countdownStepMs: 300,
        startMicMonitor: async () => null,
        startVoice: async () => makeFakeVoice({ sampleRate: 1000, samples: new Float32Array([0.4, 0.5]) }),
        sendNav: async () => {},
        saveRecording: async (_d, r) => {
          pendingRec = r;
          return new Promise<ShowRecording>((res) => {
            resolveSave = res;
          });
        },
        clearRecording: async () => {},
        onCloseRequested: subscribeSpy,
        ackClose: ackSpy,
      },
    });

    // Перерендер с новым onExit и переходом в запись не переподписывает слушатель.
    const nextExitSpy = vi.fn();
    rerender({
      doc: "d1",
      deck,
      state: makeState(0, 0),
      recording: null,
      onExit: nextExitSpy,
      deps: {
        now: () => clockMs,
        countdownStepMs: 300,
        startMicMonitor: async () => null,
        startVoice: async () => makeFakeVoice({ sampleRate: 1000, samples: new Float32Array([0.4, 0.5]) }),
        sendNav: async () => {},
        saveRecording: async (_d, r) => {
          pendingRec = r;
          return new Promise<ShowRecording>((res) => {
            resolveSave = res;
          });
        },
        clearRecording: async () => {},
        onCloseRequested: subscribeSpy,
        ackClose: ackSpy,
      },
    });

    act(() => byLabel("Начать запись")!.click());
    await act(async () => {
      vi.advanceTimersByTime(900);
    });
    clockMs += 1000;
    expect(subscribeSpy).toHaveBeenCalledTimes(1);

    // Первый крестик запускает сохранение и подтверждает приём в Rust.
    act(() => {
      triggerClose?.();
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(ackSpy).toHaveBeenCalledTimes(1);
    expect(nextExitSpy).not.toHaveBeenCalled();

    // Повторный крестик и Esc посреди сохранения игнорируются — окно не закрывается до await сохранения.
    act(() => {
      triggerClose?.();
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(nextExitSpy).not.toHaveBeenCalled();
    expect(exitSpy).not.toHaveBeenCalled();

    // После окончания сохранения вызывается актуальный onExit ровно один раз.
    await act(async () => {
      resolveSave(pendingRec!);
      await Promise.resolve();
    });
    expect(nextExitSpy).toHaveBeenCalledTimes(1);
    expect(exitSpy).not.toHaveBeenCalled();
  });

  it("если сохранение при закрытии окна упало — ошибка пишется в лог, а окно всё равно закрывается", async () => {
    let clockMs = 0;
    let triggerClose: (() => void) | null = null;
    const exitSpy = vi.fn();
    const ackSpy = vi.fn(async () => {});
    const errSpy = vi.spyOn(console, "error").mockImplementation(() => {});

    try {
      mount({
        doc: "d1",
        deck,
        state: makeState(0, 0),
        recording: null,
        onExit: exitSpy,
        deps: {
          now: () => clockMs,
          countdownStepMs: 300,
          startMicMonitor: async () => null,
          startVoice: async () => makeFakeVoice({ sampleRate: 1000, samples: new Float32Array([0.2, 0.3]) }),
          sendNav: async () => {},
          saveRecording: async () => {
            throw new Error("диск переполнен");
          },
          clearRecording: async () => {},
          onCloseRequested: (fn) => {
            triggerClose = fn;
            return () => {
              triggerClose = null;
            };
          },
          ackClose: ackSpy,
        },
      });

      act(() => byLabel("Начать запись")!.click());
      await act(async () => {
        vi.advanceTimersByTime(900);
      });
      clockMs += 800;

      await act(async () => {
        triggerClose?.();
      });

      expect(ackSpy).toHaveBeenCalledTimes(1);
      expect(errSpy).toHaveBeenCalled();
      expect(exitSpy).toHaveBeenCalledTimes(1);
    } finally {
      errSpy.mockRestore();
    }
  });
});
