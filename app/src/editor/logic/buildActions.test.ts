import { describe, expect, it } from "vitest";

import type { Build } from "../../bindings/Build";
import {
  actionChoiceOf,
  actionLabel,
  addAction,
  ghostOffset,
  makeActionEffect,
  rotationDegrees,
  rotationParts,
} from "./buildActions";
import { effectName } from "./buildOrder";

const b = (id: string, object: string, over: Partial<Build> = {}): Build => ({
  id,
  object,
  phase: "in",
  effect: { type: "dissolve" },
  trigger: { type: "onClick" },
  durationMs: 1000,
  delivery: "allAtOnce",
  ...over,
});

describe("действия: значения по умолчанию как в Keynote", () => {
  it("перемещение на 150 pt вправо, поворот на 45° против часовой, масштаб 150 %, прозрачность 50 %", () => {
    expect(makeActionEffect("move")).toEqual({ type: "move", points: [{ x: 150, y: 0 }], curved: false, alignToPath: false, acceleration: "easeInOut" });
    expect(makeActionEffect("rotate")).toEqual({ type: "rotate", degrees: -45, acceleration: "easeInOut" });
    expect(makeActionEffect("resize")).toEqual({ type: "resize", percent: 150, acceleration: "easeInOut" });
    expect(makeActionEffect("opacity")).toEqual({ type: "opacity", opacity: 0.5, acceleration: "easeInOut" });
    expect(makeActionEffect("pulse")).toEqual({ type: "emphasis", kind: "pulse" });
  });

  it("выбор и название читаются из эффекта", () => {
    expect(actionChoiceOf({ type: "emphasis", kind: "jiggle" })).toBe("jiggle");
    expect(actionChoiceOf(makeActionEffect("move"))).toBe("move");
    expect(actionLabel(makeActionEffect("move"))).toBe("Переместить");
    expect(actionLabel({ type: "emphasis", kind: "pulse" })).toBe("Импульсный");
  });

  it("в окне «Порядок» сборка и действие подписаны своими названиями", () => {
    expect(effectName(b("1", "a"))).toBe("Наплыв");
    expect(effectName(b("2", "a", { phase: "action", effect: makeActionEffect("rotate") }))).toBe("Повернуть");
  });
});

describe("«Добавить действие»", () => {
  it("новое действие идёт по нажатию сразу за действием, от которого добавлено", () => {
    const builds = [b("1", "a"), b("2", "a", { phase: "action", effect: makeActionEffect("move") }), b("3", "c")];
    const { builds: next, added } = addAction(builds, "a", "2", makeActionEffect("pulse"));
    expect(next.map((x) => x.id)).toEqual(["1", "2", added.id, "3"]);
    expect(added).toMatchObject({ object: "a", phase: "action", trigger: { type: "onClick" }, durationMs: 1000 });
  });

  it("первое действие — в конец списка", () => {
    const { builds: next, added } = addAction([b("1", "a"), b("3", "c")], "a", null, makeActionEffect("move"));
    expect(next[2]).toBe(added);
  });
});

describe("призрак конца пути", () => {
  it("начало пути — там, где объект закончил предыдущие перемещения", () => {
    const m1 = b("m1", "a", { phase: "action", effect: { ...makeActionEffect("move"), points: [{ x: 100, y: 0 }] } as Build["effect"] });
    const m2 = b("m2", "a", { phase: "action", effect: { ...makeActionEffect("move"), points: [{ x: 0, y: 40 }] } as Build["effect"] });
    const other = b("o", "x", { phase: "action", effect: makeActionEffect("move") });
    expect(ghostOffset([m1, other, m2], "m1")).toEqual({ x: 0, y: 0 });
    expect(ghostOffset([m1, other, m2], "m2")).toEqual({ x: 100, y: 0 });
  });
});

describe("поворот: направление, угол и обороты", () => {
  it("туда и обратно", () => {
    expect(rotationParts(-45)).toEqual({ clockwise: false, angle: 45, turns: 0 });
    expect(rotationParts(800)).toEqual({ clockwise: true, angle: 80, turns: 2 });
    expect(rotationDegrees({ clockwise: false, angle: 90, turns: 1 })).toBe(-450);
    expect(rotationDegrees({ clockwise: true, angle: 0, turns: 0 })).toBe(0);
  });
});
