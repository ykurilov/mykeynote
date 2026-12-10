import { describe, expect, it } from "vitest";

import type { BuildEffect } from "../bindings/BuildEffect";
import type { SlideObject } from "../core/types";
import { actionPosesAfter, actionPosesInStep } from "./actionTrack";
import { buildSchedule, hiddenAfter } from "./schedule";
import { build, shapeObject, slide, textObject } from "./testSlides";

const move = (x: number, y: number): BuildEffect => ({ type: "move", points: [{ x, y }], curved: false, alignToPath: false, acceleration: "none" });
const placed = (o: SlideObject, opacity = 1): SlideObject => ({ ...o, frame: { x: 100, y: 200, width: 40, height: 20, rotation: 0 }, opacity });
const action = (object: string, effect: BuildEffect, over = {}) => build(object, { phase: "action", effect, durationMs: 1000, ...over });

describe("действия в расписании", () => {
  const s = buildSchedule(
    slide("s", {
      objects: [placed(shapeObject("a"))],
      builds: [build("a"), action("a", move(100, 0)), action("a", move(0, 50), { trigger: { type: "afterPrevious", delayMs: 500 } })],
    }),
  );

  it("действие — шаг по щелчку, «после предыдущего» ждёт конца", () => {
    expect(s.steps).toHaveLength(2);
    expect(s.steps[1].animations.map((a) => [a.phase, a.startMs])).toEqual([
      ["action", 0],
      ["action", 1500],
    ]);
    expect(s.steps[1].durationMs).toBe(2500);
  });

  it("после действия объект виден (прячет только разборка)", () => {
    expect(hiddenAfter(s, 2).has("a")).toBe(false);
  });

  it("сыгранные действия держат итог до конца слайда", () => {
    expect(actionPosesAfter(s, 1).get("a")?.dx ?? 0).toBe(0);
    expect(actionPosesAfter(s, 2).get("a")).toMatchObject({ dx: 100, dy: 50 });
  });

  it("внутри шага — по времени: до начала, в середине, после конца", () => {
    expect(actionPosesInStep(s, 1, 500).get("a")).toMatchObject({ dx: 50, dy: 0 });
    expect(actionPosesInStep(s, 1, 1200).get("a")).toMatchObject({ dx: 100, dy: 0 });
    expect(actionPosesInStep(s, 1, 2000).get("a")).toMatchObject({ dx: 100, dy: 25 });
    expect(actionPosesInStep(s, 1, 9999).get("a")).toMatchObject({ dx: 100, dy: 50 });
    expect(actionPosesInStep(s, 0, 100).has("a")).toBe(false);
  });

  it("центр и непрозрачность объекта — из его рамки", () => {
    const one = buildSchedule(slide("s", { objects: [placed(shapeObject("a"), 0.5)], builds: [action("a", move(1, 0))] }));
    expect(one.actors.get("a")).toMatchObject({ center: { x: 120, y: 210 }, baseOpacity: 0.5 });
  });

  it("действие текста — всегда объект целиком, объект без появления не скрыт", () => {
    const t = buildSchedule(
      slide("s", {
        objects: [placed(textObject("t", ["раз", "два"]))],
        builds: [action("t", move(10, 0), { delivery: "byParagraph" }), build("t", { phase: "out" })],
      }),
    );
    expect(t.steps[0].animations.map((a) => a.target)).toEqual([{ object: "t" }]);
    expect(t.initiallyHidden).toEqual([]);
  });
});
