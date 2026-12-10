import { describe, expect, it } from "vitest";

import { clockText, timerText } from "./presenterTimer";

describe("часы и таймер докладчика", () => {
  it("прошло: ЧЧ:ММ:СС с начала", () => {
    expect(timerText(0, 0, { mode: "elapsed", durationMs: 0 })).toEqual({ text: "00:00:00", overtime: false });
    expect(timerText(3_723_400, 0, { mode: "elapsed", durationMs: 0 })).toEqual({ text: "01:02:03", overtime: false });
  });

  it("осталось: обратный отсчёт, после нуля — с минусом и пометкой", () => {
    const s = { mode: "remaining" as const, durationMs: 10 * 60_000 };
    expect(timerText(1_000, 0, s)).toEqual({ text: "00:09:59", overtime: false });
    expect(timerText(10 * 60_000, 0, s)).toEqual({ text: "00:00:00", overtime: false });
    expect(timerText(10 * 60_000 + 5_000, 0, s)).toEqual({ text: "-00:00:05", overtime: true });
  });

  it("часы — время суток ЧЧ:ММ", () => {
    expect(clockText(new Date(2026, 10, 27, 9, 5, 30))).toBe("09:05");
  });
});
