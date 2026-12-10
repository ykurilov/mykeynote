// @vitest-environment happy-dom
// Галерея на показе: один щелчок — один следующий кадр (Keynote 14.5, k62).
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { ShowController } from "./controller";
import type { DeckSource } from "./deckSource";
import { makeDeck } from "./navigation";
import { buildSchedule, galleryPreviewId, previewSchedule } from "./schedule";
import { galleryObject, shapeObject, slide } from "./testSlides";

vi.mock("./channel", () => ({ publishState: vi.fn(async () => {}) }));

const settle = () => vi.advanceTimersByTimeAsync(50);

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const SVG = `<svg><g data-object-id="g">${[2, 1, 0].map((k) => `<g data-chart-part="i${k}"><rect/></g>`).join("")}</g></svg>`;

/** Скрытые кадры: ещё не открытые и ушедшие (ушедший скрывается, когда доиграет его анимация). */
function hiddenFrames(frame: HTMLElement): string[] {
  return [...frame.querySelectorAll("g.show-build[data-hidden]")].map((w) => w.getAttribute("data-build-key")!);
}

test("щелчок по показу листает галерею на один кадр", async () => {
  const deck = makeDeck([slide("s", { objects: [galleryObject("g", 3)], builds: [] })]);
  const source = { deck, slideSize: { width: 1920, height: 1080 }, svg: async () => SVG, svgOf: async () => SVG, prefetch: () => {} } as unknown as DeckSource;
  const frame = document.createElement("div");
  const controller = new ShowController(source, frame, vi.fn());
  controller.start({ slide: 0, step: 0 });
  await settle();
  expect(hiddenFrames(frame)).toEqual(["g$i2", "g$i1"]);
  controller.act("next");
  await vi.advanceTimersByTimeAsync(5000);
  expect(controller.position).toEqual({ slide: 0, step: 1 });
  expect(hiddenFrames(frame)).not.toContain("g$i1");
  expect(hiddenFrames(frame)).toContain("g$i2");
  controller.act("next");
  await vi.advanceTimersByTimeAsync(5000);
  expect(controller.position).toEqual({ slide: 0, step: 2 });
  expect(hiddenFrames(frame)).not.toContain("g$i2");
  expect(controller.ended).toBe(false);
});

test("эффект «Нет» отключает листание галереи на показе", () => {
  const s = slide("s", { objects: [galleryObject("g", 3, { type: "none" })], builds: [] });
  const sched = buildSchedule(s);
  expect(sched.steps).toHaveLength(0);
  expect(sched.initiallyHidden).toHaveLength(0);
});

test("эффекты Наплыв, Выцветание и перемещение и Смещение внутрь задают длительность и предпросмотр", () => {
  for (const tr of [
    { type: "dissolve" as const, durationMs: 500 },
    { type: "fadeAndMove" as const, durationMs: 700, direction: "right" as const, travelDistance: 60 },
    { type: "moveIn" as const, durationMs: 600, direction: "left" as const },
  ]) {
    const s = slide("s", { objects: [galleryObject("g", 3, tr)], builds: [] });
    const sched = buildSchedule(s);
    expect(sched.steps).toHaveLength(2);
    expect(sched.steps[0].animations).toHaveLength(2);
    for (const a of sched.steps[0].animations) {
      expect(a.durationMs).toBe(tr.durationMs);
      expect(a.gallery?.transition).toEqual(tr);
      expect(a.gallery?.width).toBe(600);
    }
    const prev = previewSchedule(s, [galleryPreviewId("g")]);
    expect(prev.steps).toHaveLength(1);
    expect(prev.steps[0].animations.map((a) => a.durationMs)).toEqual([tr.durationMs, tr.durationMs]);
  }
});

test("положение сборки галереи в slide.builds задаёт порядок её листания среди сборок слайда", () => {
  const g = galleryObject("g", 2, { type: "dissolve", durationMs: 500 });
  const sh = shapeObject("sh");
  const bShape = {
    id: "b-sh",
    object: "sh",
    phase: "in" as const,
    effect: { type: "dissolve" as const },
    trigger: { type: "onClick" as const },
    durationMs: 500,
    delivery: "allAtOnce" as const,
  };
  const bGal = {
    id: "b-gal",
    object: "g",
    phase: "action" as const,
    effect: { type: "dissolve" as const },
    trigger: { type: "onClick" as const },
    durationMs: 500,
    delivery: "allAtOnce" as const,
  };

  const galFirst = buildSchedule(slide("s", { objects: [sh, g], builds: [bGal, bShape] }));
  expect(galFirst.steps).toHaveLength(2);
  expect(galFirst.steps[0].animations.map((a) => a.target.object)).toEqual(["g", "g"]);
  expect(galFirst.steps[1].animations.map((a) => a.target.object)).toEqual(["sh"]);

  const shapeFirst = buildSchedule(slide("s", { objects: [sh, g], builds: [bShape, bGal] }));
  expect(shapeFirst.steps).toHaveLength(2);
  expect(shapeFirst.steps[0].animations.map((a) => a.target.object)).toEqual(["sh"]);
  expect(shapeFirst.steps[1].animations.map((a) => a.target.object)).toEqual(["g", "g"]);
});

test("отдельные сборки кадров 3-кадровой галереи перемежаются с фигурой, имеют свой запуск и точечный предпросмотр", () => {
  const g = galleryObject("g", 3, { type: "dissolve", durationMs: 500 });
  const sh = shapeObject("sh");
  const bGal1 = {
    id: "b-g1",
    object: "g",
    phase: "action" as const,
    effect: { type: "dissolve" as const },
    trigger: { type: "afterPrevious" as const, delayMs: 0 },
    durationMs: 500,
    delivery: "allAtOnce" as const,
  };
  const bShape = {
    id: "b-sh",
    object: "sh",
    phase: "in" as const,
    effect: { type: "dissolve" as const },
    trigger: { type: "onClick" as const },
    durationMs: 500,
    delivery: "allAtOnce" as const,
  };
  const bGal2 = {
    id: "b-g2",
    object: "g",
    phase: "action" as const,
    effect: { type: "dissolve" as const },
    trigger: { type: "onClick" as const },
    durationMs: 500,
    delivery: "allAtOnce" as const,
  };

  const s = slide("s", { objects: [g, sh], builds: [bGal1, bShape, bGal2] });
  const sched = buildSchedule(s);
  expect(sched.steps).toHaveLength(3);
  expect(sched.steps[0].auto).toBe(true);
  expect(sched.steps[0].animations.map((a) => `${a.target.part}:${a.phase}`)).toEqual(["i1:in", "i0:out"]);
  expect(sched.steps[1].auto).toBe(false);
  expect(sched.steps[1].animations.map((a) => a.target.object)).toEqual(["sh"]);
  expect(sched.steps[2].auto).toBe(false);
  expect(sched.steps[2].animations.map((a) => `${a.target.part}:${a.phase}`)).toEqual(["i2:in", "i1:out"]);

  // Предпросмотр именно второй строки галереи (b-g2): проигрывает переход i1 -> i2, скрывая i0 и i2 в initiallyHidden.
  const prev2 = previewSchedule(s, ["b-g2"]);
  expect(prev2.steps).toHaveLength(1);
  expect(prev2.steps[0].animations.map((a) => `${a.target.part}:${a.phase}`)).toEqual(["i2:in", "i1:out"]);
  const hiddenParts = prev2.initiallyHidden.filter((t) => t.object === "g").map((t) => t.part).sort();
  expect(hiddenParts).toEqual(["i0", "i2"]);
});
