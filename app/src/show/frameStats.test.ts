import { describe, expect, it } from "vitest";

import { frameStats } from "./frameStats";

describe("замер плавности", () => {
  it("ровные 60 к/с — без пропусков", () => {
    const s = frameStats(Array(60).fill(1000 / 60));
    expect(s.frames).toBe(60);
    expect(s.fps).toBeCloseTo(60, 0);
    expect(s.dropped).toBe(0);
    expect(s.worstMs).toBeCloseTo(16.7, 1);
  });

  it("кадр 50 мс — два пропущенных кадра", () => {
    const s = frameStats([16.7, 16.7, 50, 16.7]);
    expect(s.dropped).toBe(2);
    expect(s.worstMs).toBe(50);
  });

  it("пустой замер", () => {
    expect(frameStats([])).toEqual({ frames: 0, fps: 0, dropped: 0, worstMs: 0, p95Ms: 0 });
  });

  it("95-й процентиль времени кадра", () => {
    const s = frameStats([...Array(19).fill(16), 40]);
    expect(s.p95Ms).toBe(16);
    expect(frameStats([...Array(18).fill(16), 40, 40]).p95Ms).toBe(40);
  });
});
