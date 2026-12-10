import { describe, expect, it } from "vitest";

import type { BuildEffect } from "../bindings/BuildEffect";
import { IDENTITY_POSE, ease, objectPose, pathPoint, poseTransform } from "./actionMotion";

const move = (x: number, y: number, over: Partial<Extract<BuildEffect, { type: "move" }>> = {}): BuildEffect => ({
  type: "move",
  points: [{ x, y }],
  curved: false,
  alignToPath: false,
  acceleration: "none",
  ...over,
});
const rotate = (degrees: number): BuildEffect => ({ type: "rotate", degrees, acceleration: "none" });

describe("ease", () => {
  it("концы на месте при любом ускорении", () => {
    for (const a of ["none", "easeIn", "easeOut", "easeInOut"] as const) {
      expect(ease(a, 0)).toBe(0);
      expect(ease(a, 1)).toBe(1);
    }
  });
  it("разгон отстаёт, остановка опережает, ровно — линейно", () => {
    expect(ease("none", 0.25)).toBeCloseTo(0.25);
    expect(ease("easeIn", 0.25)).toBeLessThan(0.25);
    expect(ease("easeOut", 0.25)).toBeGreaterThan(0.25);
    expect(ease("easeInOut", 0.5)).toBeCloseTo(0.5);
  });
});

describe("pathPoint", () => {
  it("прямой путь — по длине ломаной с постоянной скоростью", () => {
    const pts = [
      { x: 100, y: 0 },
      { x: 100, y: 300 },
    ];
    expect(pathPoint(pts, false, 0)).toEqual({ x: 0, y: 0 });
    expect(pathPoint(pts, false, 0.125).x).toBeCloseTo(50);
    expect(pathPoint(pts, false, 0.5)).toEqual({ x: 100, y: 100 });
    expect(pathPoint(pts, false, 1)).toEqual({ x: 100, y: 300 });
  });
  it("кривая проходит через промежуточную точку и приходит в конец", () => {
    const pts = [
      { x: 100, y: -100 },
      { x: 200, y: 0 },
    ];
    const mid = pathPoint(pts, true, 0.5);
    expect(mid.x).toBeCloseTo(100, 0);
    expect(mid.y).toBeCloseTo(-100, 0);
    const end = pathPoint(pts, true, 1);
    expect(end.x).toBeCloseTo(200);
    expect(end.y).toBeCloseTo(0);
  });
});

describe("objectPose", () => {
  it("без действий — исходное состояние", () => {
    expect(objectPose([], 1)).toEqual(IDENTITY_POSE);
  });

  it("сыгранные действия складываются: путь за путём, поворот за поворотом", () => {
    const pose = objectPose(
      [
        { effect: move(100, 0), progress: 1 },
        { effect: move(0, 50), progress: 1 },
        { effect: rotate(90), progress: 1 },
        { effect: rotate(-30), progress: 1 },
      ],
      1,
    );
    expect(pose.dx).toBe(100);
    expect(pose.dy).toBe(50);
    expect(pose.rotation).toBe(60);
  });

  it("середина действия — середина пути; не начатые не влияют", () => {
    const pose = objectPose(
      [
        { effect: move(200, 0), progress: 0.5 },
        { effect: rotate(90), progress: 0 },
      ],
      1,
    );
    expect(pose.dx).toBeCloseTo(100);
    expect(pose.rotation).toBe(0);
  });

  it("«Выровнять по траектории» поворачивает объект по ходу пути", () => {
    const pts = [
      { x: 100, y: 0 },
      { x: 100, y: 100 },
    ];
    expect(objectPose([{ effect: move(0, 0, { points: pts, alignToPath: true }), progress: 1 }], 1).rotation).toBeCloseTo(90);
    expect(objectPose([{ effect: move(0, 0, { points: pts }), progress: 1 }], 1).rotation).toBe(0);
  });

  it("масштаб и прозрачность — к своему значению от предыдущего", () => {
    const acts = [
      { effect: { type: "resize", percent: 200, acceleration: "none" } as BuildEffect, progress: 1 },
      { effect: { type: "resize", percent: 50, acceleration: "none" } as BuildEffect, progress: 0.5 },
      { effect: { type: "opacity", opacity: 0.2, acceleration: "none" } as BuildEffect, progress: 0.5 },
    ];
    const pose = objectPose(acts, 0.8);
    expect(pose.sx).toBeCloseTo(1.25);
    expect(pose.sy).toBeCloseTo(1.25);
    expect(pose.opacity).toBeCloseTo(0.5);
  });

  it("акцент временный: в конце объект как был", () => {
    const pulse = { effect: { type: "emphasis", kind: "pulse" } as BuildEffect, progress: 0.5 };
    expect(objectPose([pulse], 1).sx).toBeGreaterThan(1);
    expect(objectPose([{ ...pulse, progress: 1 }], 1)).toEqual(IDENTITY_POSE);
    const blink = { effect: { type: "emphasis", kind: "blink" } as BuildEffect, progress: 0.3 };
    expect(objectPose([blink], 1).opacity).toBeLessThan(1);
  });
});

describe("poseTransform", () => {
  it("поворот и масштаб — вокруг центра объекта, после сдвига", () => {
    expect(poseTransform(IDENTITY_POSE, { x: 10, y: 20 })).toBe("");
    expect(poseTransform({ ...IDENTITY_POSE, dx: 5, rotation: 90, sx: 2, sy: 2 }, { x: 10, y: 20 })).toBe(
      "translate(5 0) translate(10 20) rotate(90) scale(2 2) translate(-10 -20)",
    );
  });
});
