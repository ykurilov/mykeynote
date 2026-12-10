import { describe, expect, test } from "vitest";

import type { Build } from "../bindings/Build";
import type { Slide, SlideObject } from "../core/types";
import {
  extractSlideMedia,
  mediaEventsInStep,
  mediaStateAfter,
  nextPlaybackAction,
  planSlideMediaTransition,
  videoStrokeInset,
  type ActiveMediaTrack,
} from "./media";
import { buildSchedule, hiddenAfter, previewSchedule } from "./schedule";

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

function audioObj(id: string, overrides: Partial<Extract<SlideObject["content"], { type: "audio" }>> = {}): SlideObject {
  return {
    id,
    frame: { x: 40, y: 40, width: 120, height: 120, rotation: 0 },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: false,
    content: {
      type: "audio",
      media: `a-${id}`,
      volume: 1,
      playAcrossSlides: false,
      repeat: "none",
      trimStartMs: 0,
      description: "",
      ...overrides,
    },
  };
}

function slideWith(objects: SlideObject[], builds: Build[] = []): Slide {
  return {
    id: "s1",
    background: { type: "solid", color: "#000000" },
    objects,
    builds,
    skipped: false,
    notes: { paragraphs: [] },
  } as unknown as Slide;
}

describe("медиа-сборки и расписание показа", () => {
  test("видео без явной сборки запуска получает неявный шаг по щелчку и не скрыто до запуска", () => {
    const s = slideWith([videoObj("v1")]);
    const sched = buildSchedule(s);
    expect(sched.steps).toHaveLength(1);
    expect(sched.steps[0].auto).toBe(false);
    expect(sched.steps[0].durationMs).toBe(0);
    expect(sched.steps[0].animations[0].effect).toEqual({ type: "startMovie" });
    expect(sched.initiallyHidden).toEqual([]);
    expect(hiddenAfter(sched, 0).has("v1")).toBe(false);
    expect(mediaStateAfter(s, sched, 0).get("v1")).toBe("idle");
    expect(mediaStateAfter(s, sched, 1).get("v1")).toBe("playing");
  });

  test("автостарт видео (первая сборка startMovie «После перехода») запускается на шаге 0 без щелчка", () => {
    const builds: Build[] = [
      { id: "b1", object: "v1", phase: "in", effect: { type: "startMovie" }, durationMs: 0, trigger: { type: "afterPrevious", delayMs: 0 }, delivery: "allAtOnce" },
    ];
    const s = slideWith([videoObj("v1")], builds);
    const sched = buildSchedule(s);
    expect(sched.steps).toHaveLength(1);
    expect(sched.steps[0].auto).toBe(true);
    expect(mediaEventsInStep(s, sched.steps[0])).toEqual([{ objectId: "v1", action: "start", delayMs: 0 }]);
    expect(mediaStateAfter(s, sched, 1).get("v1")).toBe("playing");
  });

  test("явные сборки startMovie и stopMovie управляют состоянием, не скрывая постер", () => {
    const builds: Build[] = [
      { id: "b1", object: "v1", phase: "in", effect: { type: "startMovie" }, durationMs: 0, trigger: { type: "onClick" }, delivery: "allAtOnce" },
      { id: "b2", object: "v1", phase: "out", effect: { type: "stopMovie" }, durationMs: 0, trigger: { type: "onClick" }, delivery: "allAtOnce" },
    ];
    const s = slideWith([videoObj("v1")], builds);
    const sched = buildSchedule(s);
    // Явная сборка не дублируется неявной.
    expect(sched.steps).toHaveLength(2);
    expect(sched.initiallyHidden).toEqual([]);
    expect(hiddenAfter(sched, 0).has("v1")).toBe(false);
    expect(hiddenAfter(sched, 2).has("v1")).toBe(false);
    expect(mediaStateAfter(s, sched, 0).get("v1")).toBe("idle");
    expect(mediaStateAfter(s, sched, 1).get("v1")).toBe("playing");
    expect(mediaStateAfter(s, sched, 2).get("v1")).toBe("stopped");
  });

  test("аудио со сборками startAudio (afterPrevious) и stopAudio работает с задержкой", () => {
    const builds: Build[] = [
      { id: "b1", object: "a1", phase: "in", effect: { type: "startAudio" }, durationMs: 0, trigger: { type: "afterPrevious", delayMs: 300 }, delivery: "allAtOnce" },
      { id: "b2", object: "a1", phase: "out", effect: { type: "stopAudio" }, durationMs: 0, trigger: { type: "onClick" }, delivery: "allAtOnce" },
    ];
    const s = slideWith([audioObj("a1")], builds);
    const sched = buildSchedule(s);
    expect(sched.steps).toHaveLength(2);
    expect(sched.steps[0].auto).toBe(true);
    expect(mediaEventsInStep(s, sched.steps[0])).toEqual([{ objectId: "a1", action: "start", delayMs: 300 }]);
    expect(mediaEventsInStep(s, sched.steps[1])).toEqual([{ objectId: "a1", action: "stop", delayMs: 0 }]);
    expect(mediaStateAfter(s, sched, 1).get("a1")).toBe("playing");
    expect(mediaStateAfter(s, sched, 2).get("a1")).toBe("stopped");
  });

  test("визуальное появление (dissolve) прячет видео до шага, startMovie (afterPrevious) запускает после появления; визуальный out останавливает", () => {
    const builds: Build[] = [
      { id: "b1", object: "v1", phase: "in", effect: { type: "dissolve" }, durationMs: 500, trigger: { type: "onClick" }, delivery: "allAtOnce" },
      { id: "b2", object: "v1", phase: "in", effect: { type: "startMovie" }, durationMs: 0, trigger: { type: "afterPrevious", delayMs: 0 }, delivery: "allAtOnce" },
      { id: "b3", object: "v1", phase: "out", effect: { type: "dissolve" }, durationMs: 400, trigger: { type: "onClick" }, delivery: "allAtOnce" },
    ];
    const s = slideWith([videoObj("v1")], builds);
    const sched = buildSchedule(s);
    expect(sched.initiallyHidden).toEqual([{ object: "v1" }]);
    expect(hiddenAfter(sched, 0).has("v1")).toBe(true);
    expect(mediaStateAfter(s, sched, 0).get("v1")).toBe("idle");
    expect(mediaEventsInStep(s, sched.steps[0])).toEqual([{ objectId: "v1", action: "start", delayMs: 500 }]);
    expect(mediaStateAfter(s, sched, 1).get("v1")).toBe("playing");
    expect(mediaEventsInStep(s, sched.steps[1])).toEqual([{ objectId: "v1", action: "stop", delayMs: 0 }]);
    expect(mediaStateAfter(s, sched, 2).get("v1")).toBe("stopped");
    expect(hiddenAfter(sched, 2).has("v1")).toBe(true);
  });

  test("previewSchedule не добавляет неявные медиа-шаги", () => {
    const s = slideWith([videoObj("v1")]);
    const sched = previewSchedule(s, []);
    expect(sched.steps).toHaveLength(0);
  });

  test("extractSlideMedia зажимает громкость в [0, 1]", () => {
    const s = slideWith([videoObj("v1", { volume: 1.5 }), audioObj("a1", { volume: -0.2 })]);
    const specs = extractSlideMedia(s);
    expect(specs.map((x) => [x.objectId, x.volume])).toEqual([
      ["v1", 1],
      ["a1", 0],
    ]);
  });

  test("сдвиг video внутрь по толщине обводки: 24 → 12, без обводки → 0, на мелком кадре — не глубже четверти", () => {
    const styled = videoObj("v24", { stroke: { color: "#ffffff", width: 24, dash: "solid" } });
    const plain = videoObj("v0");
    const specs = extractSlideMedia(slideWith([styled, plain, audioObj("a1")]));
    expect(specs.find((x) => x.objectId === "v24")?.strokeWidth).toBe(24);
    expect(specs.find((x) => x.objectId === "v0")?.strokeWidth).toBeUndefined();
    expect(specs.find((x) => x.objectId === "a1")?.strokeWidth).toBeUndefined();

    expect(videoStrokeInset(960, 540, 24)).toBe(12);
    expect(videoStrokeInset(960, 540, 0)).toBe(0);
    expect(videoStrokeInset(960, 540, undefined)).toBe(0);
    expect(videoStrokeInset(40, 20, 500)).toBe(5);
  });
});

describe("переход между слайдами (playAcrossSlides)", () => {
  test("аудио с playAcrossSlides продолжает играть при движении вперёд и останавливается при возврате назад", () => {
    const active: ActiveMediaTrack[] = [
      { key: "0:a1", objectId: "a1", kind: "audio", media: "a-a1", originSlide: 0, playAcrossSlides: true, currentTimeS: 4.2, direction: 1, playing: true },
      { key: "0:a2", objectId: "a2", kind: "audio", media: "a-a2", originSlide: 0, playAcrossSlides: false, currentTimeS: 2.0, direction: 1, playing: true },
    ];
    const next = slideWith([]);
    const forward = planSlideMediaTransition(0, 1, next, active);
    expect([...forward.keepAudioKeys]).toEqual(["0:a1"]);

    const deeper = planSlideMediaTransition(1, 2, next, active);
    expect([...deeper.keepAudioKeys]).toEqual(["0:a1"]);

    const backToOrigin = planSlideMediaTransition(1, 0, next, active);
    expect([...backToOrigin.keepAudioKeys]).toEqual([]);

    const stepBack = planSlideMediaTransition(2, 1, next, active);
    expect([...stepBack.keepAudioKeys]).toEqual([]);
  });

  test("видео с playAcrossSlides передаёт currentTimeS на следующий слайд с тем же media", () => {
    const active: ActiveMediaTrack[] = [
      { key: "0:v1", objectId: "v1", kind: "video", media: "shared-mp4", originSlide: 0, playAcrossSlides: true, currentTimeS: 7.5, direction: 1, playing: true },
    ];
    const slideWithSame = slideWith([videoObj("v2", { media: "shared-mp4", playAcrossSlides: true })]);
    const t1 = planSlideMediaTransition(0, 1, slideWithSame, active);
    expect(t1.videoHandoff.get("v2")).toEqual({ currentTimeS: 7.5, direction: 1 });

    const slideWithOther = slideWith([videoObj("v3", { media: "other-mp4", playAcrossSlides: true })]);
    const t2 = planSlideMediaTransition(0, 1, slideWithOther, active);
    expect(t2.videoHandoff.size).toBe(0);
  });
});

describe("обрезка и повтор (nextPlaybackAction)", () => {
  test("repeat=none останавливается у конца обрезки", () => {
    expect(nextPlaybackAction(2.0, 1.0, 4.0, "none", 1)).toEqual({ kind: "continue" });
    expect(nextPlaybackAction(3.98, 1.0, 4.0, "none", 1)).toEqual({ kind: "stop", seekS: 4.0 });
  });

  test("repeat=loop возвращается к началу обрезки", () => {
    expect(nextPlaybackAction(4.0, 1.5, 4.0, "loop", 1)).toEqual({ kind: "loop", seekS: 1.5, direction: 1 });
  });

  test("repeat=loopBackAndForth разворачивается у конца и снова идёт вперёд у начала", () => {
    expect(nextPlaybackAction(3.99, 1.0, 4.0, "loopBackAndForth", 1)).toEqual({ kind: "reverse", direction: -1 });
    expect(nextPlaybackAction(1.005, 1.0, 4.0, "loopBackAndForth", -1)).toEqual({ kind: "forward", seekS: 1.0, direction: 1 });
  });
});
