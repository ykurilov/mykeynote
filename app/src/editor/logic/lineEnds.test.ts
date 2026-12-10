import { describe, expect, it } from "vitest";
import type { ShapeGeometry } from "../../bindings/ShapeGeometry";
import { LINE_ENDS, lineEnds, withLineEnds } from "./lineEnds";

describe("концы линии", () => {
  it("десять видов и «нет» — в порядке списка Keynote", () => {
    expect(LINE_ENDS).toEqual(["none", "arrow", "circle", "diamond", "openArrow", "barbedArrow", "square", "openSquare", "openCircle", "invertedArrow", "bar"]);
  });

  it("старые флажки читаются как стрелка, вид главнее флажка", () => {
    expect(lineEnds({ type: "line", arrowStart: false, arrowEnd: true })).toEqual(["none", "arrow"]);
    expect(lineEnds({ type: "line", arrowStart: true, arrowEnd: true, startHead: "circle" })).toEqual(["circle", "arrow"]);
    expect(lineEnds({ type: "rectangle" })).toBeNull();
  });

  it("запись — как в ядре: стрелка и «нет» флажками, прочее видом рядом с флажком", () => {
    const g: ShapeGeometry = { type: "line", arrowStart: false, arrowEnd: false, bend: 30 };
    expect(withLineEnds(g, "none", "arrow")).toEqual({ type: "line", arrowStart: false, arrowEnd: true, bend: 30 });
    expect(withLineEnds(g, "bar", "openCircle")).toEqual({ type: "line", arrowStart: true, arrowEnd: true, bend: 30, startHead: "bar", endHead: "openCircle" });
    expect(withLineEnds(withLineEnds(g, "bar", "openCircle"), "none", "none")).toEqual({ type: "line", arrowStart: false, arrowEnd: false, bend: 30 });
  });
});
