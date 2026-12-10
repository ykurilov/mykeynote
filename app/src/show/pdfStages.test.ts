import { describe, expect, it } from "vitest";

import type { BuildEffect } from "../bindings/BuildEffect";
import type { SlideObject } from "../core/types";
import { actionPosesAfter } from "./actionTrack";
import { pdfBuildStages } from "./pdfStages";
import { buildSchedule } from "./schedule";
import { build, shapeObject, slide, textObject } from "./testSlides";

const placed = (o: SlideObject, opacity = 1): SlideObject => ({ ...o, frame: { x: 100, y: 200, width: 40, height: 20, rotation: 0 }, opacity });
const move = (x: number, y: number): BuildEffect => ({ type: "move", points: [{ x, y }], curved: false, alignToPath: false, acceleration: "none" });

describe("стадии анимаций для PDF", () => {
  it("слайд без щелчков — без стадий (одна страница, всё на месте)", () => {
    const auto = slide("auto", { objects: [shapeObject("a")], builds: [build("a", { trigger: { type: "afterPrevious", delayMs: 0 } })] });
    expect(pdfBuildStages([slide("plain", { objects: [shapeObject("a")] }), auto])).toEqual({});
  });

  it("страница до щелчков и после каждого: появления и исчезновения", () => {
    const s = slide("s", { objects: [shapeObject("a"), shapeObject("b")], builds: [build("a"), build("b"), build("a", { phase: "out" })] });
    expect(pdfBuildStages([s]).s.map((st) => st.hidden.sort())).toEqual([["a", "b"], ["b"], [], ["a"]]);
  });

  it("сами идущие сборки уже сыграны на первой странице", () => {
    const s = slide("s", { objects: [shapeObject("a"), shapeObject("b")], builds: [build("a", { trigger: { type: "afterPrevious", delayMs: 0 } }), build("b")] });
    expect(pdfBuildStages([s]).s.map((st) => st.hidden)).toEqual([["b"], []]);
  });

  it("по пунктам и «по выделенному пункту»: ключи абзацев и приглушённые пункты", () => {
    const s = slide("s", { objects: [textObject("t", ["один", "два"])], builds: [build("t", { delivery: "byHighlightedParagraph" })] });
    const stages = pdfBuildStages([s]).s;
    expect(stages.map((st) => st.hidden.sort())).toEqual([["t#0", "t#1"], ["t#1"], []]);
    expect(stages.map((st) => st.dimmed)).toEqual([[], [], ["t#0"]]);
  });

  it("действие: итог позы и центр объекта, непрозрачность — множитель к своей", () => {
    const s = slide("s", { objects: [placed(shapeObject("a"), 0.5)], builds: [build("a", { phase: "action", effect: move(130, 210), durationMs: 1000 })] });
    const [before, after] = pdfBuildStages([s]).s;
    expect(before.poses).toEqual([]);
    const pose = actionPosesAfter(buildSchedule(s), 1).get("a")!;
    expect(after.poses).toEqual([{ object: "a", dx: pose.dx, dy: pose.dy, rotation: pose.rotation, sx: pose.sx, sy: pose.sy, cx: 120, cy: 210, opacity: pose.opacity / 0.5 }]);
  });
});
