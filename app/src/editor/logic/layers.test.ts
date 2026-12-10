import { describe, expect, it } from "vitest";

import { layerMove } from "./layers";

const order = ["a", "b", "c", "d"]; // a — самый низ

describe("порядок слоёв", () => {
  it("на передний план — в конец", () => {
    expect(layerMove(order, ["b"], "front")).toEqual({
      objects: ["b"],
      toIndex: 3,
    });
  });
  it("на задний план — в начало", () => {
    expect(layerMove(order, ["c"], "back")).toEqual({
      objects: ["c"],
      toIndex: 0,
    });
  });
  it("вперёд — над ближайшим соседом сверху", () => {
    // rest = a c d; b встаёт после c → индекс 2
    expect(layerMove(order, ["b"], "forward")).toEqual({
      objects: ["b"],
      toIndex: 2,
    });
  });
  it("назад — под ближайшим соседом снизу", () => {
    // rest = a b d; c встаёт перед b → индекс 1
    expect(layerMove(order, ["c"], "backward")).toEqual({
      objects: ["c"],
      toIndex: 1,
    });
  });
  it("несколько объектов идут вместе в порядке документа", () => {
    expect(layerMove(order, ["c", "a"], "front")).toEqual({
      objects: ["a", "c"],
      toIndex: 2,
    });
  });
  it("уже сверху — делать нечего", () => {
    expect(layerMove(order, ["d"], "front")).toBeNull();
    expect(layerMove(order, ["d"], "forward")).toBeNull();
    expect(layerMove(order, ["a"], "backward")).toBeNull();
    expect(layerMove(order, ["a", "b"], "back")).toBeNull();
  });
});
