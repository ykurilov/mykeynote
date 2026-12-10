import { describe, expect, test } from "vitest";
import { guideTipText, placeGuide } from "./ownGuides";

// Кадры Keynote k99: слайд 1920 × 1080, направляющие тянут из линеек.
describe("свои направляющие: ярлычок, как у Keynote (k99)", () => {
  test("горизонтальная: «y: 280 пт  25,95 %» — пункты целыми, доля высоты слайда до сотых", () => {
    expect(guideTipText("horizontal", 280.26, { width: 1920, height: 1080 }, "points")).toBe("y: 280 пт  25,95 %");
  });

  test("вертикальная: «x: 1353 пт  70,46 %» — доля ширины слайда", () => {
    expect(guideTipText("vertical", 1352.8, { width: 1920, height: 1080 }, "points")).toBe("x: 1353 пт  70,46 %");
  });

  test("длина — в единицах линейки из настроек", () => {
    expect(guideTipText("vertical", 200, { width: 1920, height: 1080 }, "centimetres")).toBe("x: 7,06 см  10,42 %");
  });
});

describe("свои направляющие: где остаются после перетаскивания (k99)", () => {
  const size = { width: 1920, height: 1080 };
  const list = [
    { axis: "horizontal" as const, position: 280 },
    { axis: "vertical" as const, position: 1353 },
  ];

  test("из линейки на слайд — новая направляющая в конце списка", () => {
    expect(placeGuide(list, { axis: "horizontal", position: 500 }, size)).toEqual([...list, { axis: "horizontal", position: 500 }]);
  });

  test("из линейки и обратно, не дойдя до слайда, — ничего не меняется", () => {
    expect(placeGuide(list, { axis: "vertical", position: -20 }, size)).toBeNull();
  });

  test("свою направляющую перенесли — меняется только её место", () => {
    expect(placeGuide(list, { index: 0, axis: "horizontal", position: 203 }, size)).toEqual([{ axis: "horizontal", position: 203 }, list[1]]);
  });

  test("утащили за край слайда — направляющая убрана", () => {
    expect(placeGuide(list, { index: 1, axis: "vertical", position: -20 }, size)).toEqual([list[0]]);
    expect(placeGuide(list, { index: 0, axis: "horizontal", position: 1081 }, size)).toEqual([list[1]]);
  });

  test("свою не сдвинули — список не меняется, шага отмены нет", () => {
    expect(placeGuide(list, { index: 1, axis: "vertical", position: 1353 }, size)).toBeNull();
  });

  test("края слайда — ещё на слайде", () => {
    expect(placeGuide([], { axis: "vertical", position: 0 }, size)).toEqual([{ axis: "vertical", position: 0 }]);
    expect(placeGuide([], { axis: "horizontal", position: 1080 }, size)).toEqual([{ axis: "horizontal", position: 1080 }]);
  });
});
