import { describe, expect, it } from "vitest";

import { makeTransitionEffect, newBuildEffect } from "./AnimatePanel";

describe("новая сборка из панели", () => {
  it("берёт умолчание эффекта Keynote, а не направление в панели", () => {
    expect(newBuildEffect("blinds", "up")).toEqual({ type: "blinds", direction: "left" });
    expect(newBuildEffect("mirror", "up")).toEqual({ type: "mirror", direction: "right", bounce: true });
    expect(newBuildEffect("cube", "down")).toEqual({ type: "cube", direction: "right", bounce: true });
    expect(newBuildEffect("spinAndScale", "down")).toEqual({ type: "spinAndScale", clockwise: true });
    expect(newBuildEffect("lineDraw", "up", true)).toEqual({
      type: "lineDraw",
      direction: "startToEnd",
      includeEndpoints: true,
      acceleration: "easeInOut",
    });
    expect(newBuildEffect("lineDraw", "up", false)).toEqual({
      type: "lineDraw",
      direction: "clockwise",
      includeEndpoints: true,
      acceleration: "easeInOut",
    });
  });

  it("остальные эффекты с направлением, как и прежде, берут направление панели", () => {
    expect(newBuildEffect("moveIn", "up")).toEqual({ type: "moveIn", direction: "up", bounce: true });
  });

  it("новый переход — с умолчаниями Keynote 14: «Отскок» у «Куба» и «Зеркально», «Диафрагма» наружу", () => {
    expect(makeTransitionEffect("cube", "left")).toEqual({ type: "cube", direction: "left", bounce: true });
    expect(makeTransitionEffect("flip", "up")).toEqual({ type: "flip", direction: "up", bounce: true });
    expect(makeTransitionEffect("iris", "left")).toEqual({ type: "iris", inward: false });
  });
});
