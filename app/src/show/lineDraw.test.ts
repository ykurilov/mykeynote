import { describe, expect, it } from "vitest";
import type { Acceleration } from "../bindings/Acceleration";
import type { BuildPhase } from "../bindings/BuildPhase";
import type { LineDrawDirection } from "../bindings/LineDrawDirection";
import fixture from "./fixtures/lineDrawCases.json";
import { applyAcceleration, type HeadFrame, lineDrawFrame } from "./lineDraw";

interface FixtureCase {
  t: number;
  phase: BuildPhase;
  direction: LineDrawDirection;
  includeEndpoints: boolean;
  acceleration: Acceleration;
  segments: [number, number][];
  startHead: HeadFrame;
  endHead: HeadFrame;
  fillOpacity: number;
}

function expectHeadClose(actual: HeadFrame, expected: HeadFrame) {
  expect(actual.visible).toBe(expected.visible);
  expect(actual.forwardTangent).toBe(expected.forwardTangent);
  expect(actual.u).toBeCloseTo(expected.u, 4);
  expect(actual.scale).toBeCloseTo(expected.scale, 4);
  expect(actual.opacity).toBeCloseTo(expected.opacity, 4);
}

describe("Прорисовка линии — расчёт кадра (Keynote 14.5)", () => {
  it("кривые ускорения ведут себя монотонно от 0 до 1", () => {
    expect(applyAcceleration(0.5, "none")).toBeCloseTo(0.5, 4);
    expect(applyAcceleration(0.5, "easeIn")).toBeCloseTo(0.25, 4);
    expect(applyAcceleration(0.5, "easeOut")).toBeCloseTo(0.75, 4);
    expect(applyAcceleration(0.5, "easeInOut")).toBeCloseTo(0.5, 4);
    expect(applyAcceleration(0.25, "easeInOut")).toBeLessThan(0.25);
    expect(applyAcceleration(0.75, "easeInOut")).toBeGreaterThan(0.75);
  });

  it("сборка линии: при includeEndpoints=true стрелка едет за растущим концом, при false — появляется в конце", () => {
    const midOn = lineDrawFrame(0.5, "in", "startToEnd", true, "none");
    expect(midOn.segments).toEqual([[0, 0.5]]);
    expect(midOn.endHead.visible).toBe(true);
    expect(midOn.endHead.u).toBeCloseTo(0.5, 4);
    expect(midOn.endHead.scale).toBeCloseTo(1, 3);

    const midOff = lineDrawFrame(0.5, "in", "startToEnd", false, "none");
    expect(midOff.segments).toEqual([[0, 0.5]]);
    expect(midOff.endHead.visible).toBe(false);

    const lateOff = lineDrawFrame(0.95, "in", "startToEnd", false, "none");
    expect(lateOff.endHead.visible).toBe(true);
    expect(lateOff.endHead.u).toBeCloseTo(1, 4);
  });

  it("разборка линии «От середины к концам» даёт два отрезка и гасит заливку в первой половине", () => {
    const midOut = lineDrawFrame(0.5, "out", "fromCenter", true, "none");
    expect(midOut.segments).toEqual([
      [0, 0.25],
      [0.75, 1],
    ]);
    expect(midOut.fillOpacity).toBeCloseTo(0, 4);

    const earlyOut = lineDrawFrame(0.25, "out", "startToEnd", true, "none");
    expect(earlyOut.fillOpacity).toBeCloseTo(0.5, 4);
  });

  it("заливка фигуры при сборке проявляется только во второй половине хода", () => {
    expect(lineDrawFrame(0.2, "in", "clockwise", true, "none").fillOpacity).toBeCloseTo(0, 4);
    expect(lineDrawFrame(0.5, "in", "clockwise", true, "none").fillOpacity).toBeCloseTo(0, 4);
    expect(lineDrawFrame(0.75, "in", "clockwise", true, "none").fillOpacity).toBeCloseTo(0.5, 4);
    expect(lineDrawFrame(1, "in", "clockwise", true, "none").fillOpacity).toBeCloseTo(1, 4);
  });

  it("совпадает с общим JSON-эталоном между TS и Rust", () => {
    const cases = fixture.cases as FixtureCase[];
    expect(cases.length).toBeGreaterThanOrEqual(30);
    for (const c of cases) {
      const got = lineDrawFrame(c.t, c.phase, c.direction, c.includeEndpoints, c.acceleration);
      expect(got.segments.length).toBe(c.segments.length);
      for (let i = 0; i < c.segments.length; i++) {
        expect(got.segments[i][0]).toBeCloseTo(c.segments[i][0], 4);
        expect(got.segments[i][1]).toBeCloseTo(c.segments[i][1], 4);
      }
      expectHeadClose(got.startHead, c.startHead);
      expectHeadClose(got.endHead, c.endHead);
      expect(got.fillOpacity).toBeCloseTo(c.fillOpacity, 4);
    }
  });
});
