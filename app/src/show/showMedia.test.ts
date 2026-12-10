// @vitest-environment happy-dom
// Плеер видео и аудио в окне показа: уничтожение дорожек, AbortError без утечки слушателя,
// сохранение остатка задержки при паузе B/W/F, preload metadata/auto, точная обрезка и повтор (loop / loopBackAndForth).
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import type { Build } from "../bindings/Build";
import type { Slide, SlideObject } from "../core/types";
import { buildSchedule } from "./schedule";
import { ShowMediaPlayer } from "./showMedia";

function videoObj(id: string, overrides: Partial<Extract<SlideObject["content"], { type: "video" }>> = {}): SlideObject {
  return {
    id,
    frame: { x: 100, y: 100, width: 640, height: 360, rotation: 0 },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: true,
    content: {
      type: "video",
      media: `m-${id}`,
      posterTimeMs: 0,
      volume: 0.8,
      playAcrossSlides: false,
      repeat: "none",
      trimStartMs: 0,
      description: "",
      ...overrides,
    },
  };
}

const autoStartBuild = (object: string): Build => ({
  id: `auto-${object}`,
  object,
  phase: "in",
  effect: { type: "startMovie" },
  durationMs: 0,
  trigger: { type: "afterPrevious", delayMs: 0 },
  delivery: "allAtOnce",
});

function makeSlide(id: string, objects: SlideObject[], builds: Build[] = []): Slide {
  return {
    id,
    background: { type: "solid", color: "#000000" },
    objects,
    builds,
    skipped: false,
    notes: { paragraphs: [] },
  } as unknown as Slide;
}

const SLIDE_SIZE = { width: 1920, height: 1080 };

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("ShowMediaPlayer — жизненный цикл, пауза и повтор", () => {
  test("preload='auto' только у стартующих сразу, остальным 'metadata'", () => {
    vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
    const s = makeSlide("s1", [videoObj("vAuto"), videoObj("vClick")], [autoStartBuild("vAuto")]);
    const layer = document.createElement("div");
    const player = new ShowMediaPlayer("doc1", () => {});
    player.mountSlide(0, s, buildSchedule(s), 0, layer, SLIDE_SIZE);

    const vAuto = layer.querySelector<HTMLVideoElement>(".show-media-box[data-object-id='vAuto'] video")!;
    const vClick = layer.querySelector<HTMLVideoElement>(".show-media-box[data-object-id='vClick'] video")!;
    expect(vAuto.preload).toBe("auto");
    expect(vClick.preload).toBe("metadata");

    player.stopAll();
  });

  test("смена слайда и stopAll уничтожают дорожки, вызывают pause и не вешают слушатель на AbortError", async () => {
    const pauseSpy = vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
    const abortErr = Object.assign(new Error("aborted"), { name: "AbortError" });
    vi.spyOn(HTMLMediaElement.prototype, "play").mockRejectedValue(abortErr);
    const addListenerSpy = vi.spyOn(window, "addEventListener");

    const s1 = makeSlide("s1", [videoObj("v1")], [autoStartBuild("v1")]);
    const s2 = makeSlide("s2", []);
    const layer1 = document.createElement("div");
    const player = new ShowMediaPlayer("doc1", () => {});
    const sched1 = buildSchedule(s1);
    player.mountSlide(0, s1, sched1, 1, layer1, SLIDE_SIZE);

    const video1 = layer1.querySelector<HTMLVideoElement>("video")!;
    expect(video1).not.toBeNull();
    expect(video1.getAttribute("src")).toContain("mkmedia://localhost/doc1/");

    // Уход на другой слайд уничтожает дорожку и чистит DOM.
    player.prepareSlideChange(0, 1, s2);
    await vi.advanceTimersByTimeAsync(0);
    expect(pauseSpy).toHaveBeenCalled();
    expect(layer1.querySelector(".show-media-box")).toBeNull();
    expect(video1.hasAttribute("src")).toBe(false);

    // AbortError не должен вешать keydown/pointerdown слушатель на window.
    expect(addListenerSpy.mock.calls.some(([ev]) => ev === "keydown" || ev === "pointerdown")).toBe(false);

    // Повторное монтирование и stopAll (dispose) также полностью убирают элементы.
    const layer2 = document.createElement("div");
    player.mountSlide(0, s1, sched1, 1, layer2, SLIDE_SIZE);
    expect(layer2.querySelector(".show-media-box")).not.toBeNull();
    player.stopAll();
    await vi.advanceTimersByTimeAsync(0);
    expect(layer2.querySelector(".show-media-box")).toBeNull();
  });

  test("на живой дорожке ошибка не-AbortError вешает слушатель жеста и повторяет play, а AbortError — нет", async () => {
    vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
    const addListenerSpy = vi.spyOn(window, "addEventListener");

    // 1) AbortError на живой дорожке НЕ должен вешать keydown/pointerdown слушатель.
    const abortErr = Object.assign(new Error("aborted"), { name: "AbortError" });
    const playSpy = vi.spyOn(HTMLMediaElement.prototype, "play").mockRejectedValueOnce(abortErr);
    const s = makeSlide("s1", [videoObj("v1")], [autoStartBuild("v1")]);
    const sched = buildSchedule(s);
    const layer1 = document.createElement("div");
    const player1 = new ShowMediaPlayer("doc1", () => {});
    player1.mountSlide(0, s, sched, 1, layer1, SLIDE_SIZE);
    await vi.advanceTimersByTimeAsync(0);
    expect(addListenerSpy.mock.calls.some(([ev]) => ev === "keydown" || ev === "pointerdown")).toBe(false);
    player1.stopAll();

    // 2) NotAllowedError на живой дорожке ВЕШАЕТ слушатель жеста и повторяет play() при pointerdown.
    addListenerSpy.mockClear();
    const notAllowed = Object.assign(new Error("autoplay blocked"), { name: "NotAllowedError" });
    playSpy.mockRejectedValueOnce(notAllowed).mockResolvedValue(undefined);
    const layer2 = document.createElement("div");
    const player2 = new ShowMediaPlayer("doc1", () => {});
    player2.mountSlide(0, s, sched, 1, layer2, SLIDE_SIZE);
    await vi.advanceTimersByTimeAsync(0);
    expect(addListenerSpy.mock.calls.some(([ev]) => ev === "pointerdown")).toBe(true);
    expect(addListenerSpy.mock.calls.some(([ev]) => ev === "keydown")).toBe(true);

    const callsBeforeGesture = playSpy.mock.calls.length;
    window.dispatchEvent(new Event("pointerdown"));
    await vi.advanceTimersByTimeAsync(0);
    expect(playSpy.mock.calls.length).toBeGreaterThan(callsBeforeGesture);

    player2.stopAll();
  });

  test("pauseAll и resumeAll сохраняют остаток задержки отложенного запуска", async () => {
    vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
    vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});

    const builds: Build[] = [
      { id: "b1", object: "v1", phase: "in", effect: { type: "startMovie" }, durationMs: 0, trigger: { type: "afterPrevious", delayMs: 1000 }, delivery: "allAtOnce" },
    ];
    const s = makeSlide("s1", [videoObj("v1")], builds);
    const sched = buildSchedule(s);
    const layer = document.createElement("div");
    const player = new ShowMediaPlayer("doc1", () => {});
    player.mountSlide(0, s, sched, 0, layer, SLIDE_SIZE);

    player.playStep(s, sched.steps[0]);
    await vi.advanceTimersByTimeAsync(400);
    expect(player.snapshot()).toEqual([]);

    // Пауза на 400 мс: осталось 600 мс. Пока пауза, даже через 5 секунд не запускается.
    player.pauseAll();
    await vi.advanceTimersByTimeAsync(5000);
    expect(player.snapshot()).toEqual([]);

    // Снятие паузы: через 500 мс ещё не стартовало, через 600 мс — стартует!
    player.resumeAll();
    await vi.advanceTimersByTimeAsync(500);
    expect(player.snapshot()).toEqual([]);
    await vi.advanceTimersByTimeAsync(150);
    expect(player.snapshot()[0]).toMatchObject({ objectId: "v1", playing: true });

    player.stopAll();
  });

  test("обрезка и repeat='loop' возвращают к trimStartMs по кадру без ожидания timeupdate", async () => {
    const playSpy = vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
    vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});

    const s = makeSlide("s1", [videoObj("v1", { trimStartMs: 1000, trimEndMs: 3000, repeat: "loop" })], [autoStartBuild("v1")]);
    const layer = document.createElement("div");
    const player = new ShowMediaPlayer("doc1", () => {});
    player.mountSlide(0, s, buildSchedule(s), 1, layer, SLIDE_SIZE);

    const video = layer.querySelector<HTMLVideoElement>("video")!;
    video.currentTime = 2.99;
    // Один кадр rAF (~16 мс) — цикл должен сразу вернуть currentTime к 1.0 без события timeupdate.
    await vi.advanceTimersByTimeAsync(20);
    expect(video.currentTime).toBeCloseTo(1.0, 2);
    expect(playSpy.mock.calls.length).toBeGreaterThanOrEqual(2);

    player.stopAll();
  });

  test("repeat='loopBackAndForth' разворачивается на trimEndMs и снова идёт вперёд от trimStartMs", async () => {
    const playSpy = vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
    const pauseSpy = vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});

    const s = makeSlide("s1", [videoObj("v1", { trimStartMs: 1000, trimEndMs: 1200, repeat: "loopBackAndForth" })], [autoStartBuild("v1")]);
    const layer = document.createElement("div");
    const player = new ShowMediaPlayer("doc1", () => {});
    player.mountSlide(0, s, buildSchedule(s), 1, layer, SLIDE_SIZE);

    const video = layer.querySelector<HTMLVideoElement>("video")!;
    video.currentTime = 1.2;
    await vi.advanceTimersByTimeAsync(20);
    // У конца обрезки пауза и разворот назад (direction = -1).
    expect(pauseSpy).toHaveBeenCalled();
    expect(player.snapshot()[0]).toMatchObject({ objectId: "v1", playing: true, direction: -1 });

    // Через ~250 мс обратного хода по rAF дойдёт до 1.0 и снова пойдёт вперёд (direction = 1).
    await vi.advanceTimersByTimeAsync(300);
    expect(player.snapshot()[0]).toMatchObject({ objectId: "v1", playing: true, direction: 1 });
    expect(video.currentTime).toBeCloseTo(1.0, 2);
    expect(playSpy.mock.calls.length).toBeGreaterThanOrEqual(2);

    player.stopAll();
  });
});
