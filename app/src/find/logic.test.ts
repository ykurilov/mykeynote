import { describe, expect, it } from "vitest";

import type { TextMatch } from "../bindings/TextMatch";
import { firstFrom, keepCurrent, stepIndex } from "./logic";

const m = (slide: string, start: number, object = "o"): TextMatch => ({ slide, object, place: { kind: "body" }, start, len: 3 });

describe("шаги по найденному, как в Keynote", () => {
  it("следующее и предыдущее идут по кругу", () => {
    expect(stepIndex(3, null, 1)).toBe(0);
    expect(stepIndex(3, null, -1)).toBe(2);
    expect(stepIndex(3, 2, 1)).toBe(0);
    expect(stepIndex(3, 0, -1)).toBe(2);
    expect(stepIndex(0, null, 1)).toBeNull();
  });

  it("первое найденное — с текущего слайда и дальше", () => {
    const all = [m("a", 0), m("b", 0), m("c", 0)];
    expect(firstFrom(all, ["a", "b", "c"], "b")).toBe(1);
    expect(firstFrom([m("a", 0)], ["a", "b"], "b")).toBe(0);
    expect(firstFrom([], ["a"], "a")).toBeNull();
  });

  it("после правки документа остаётся на том же месте", () => {
    const before = m("b", 4);
    expect(keepCurrent([m("a", 0), m("b", 4), m("c", 1)], before)).toBe(1);
    expect(keepCurrent([m("a", 0), m("c", 1)], before)).toBeNull();
  });
});
