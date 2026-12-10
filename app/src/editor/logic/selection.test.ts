import { describe, expect, it } from "vitest";

import { clickSlide, clickStartsTyping, hitTest, objectsInMarquee } from "./selection";

const obj = (
  id: string,
  x: number,
  y: number,
  w: number,
  h: number,
  rotation = 0,
) => ({ id, frame: { x, y, width: w, height: h, rotation } });

describe("выбор объектов на слайде", () => {
  const objects = [obj("bottom", 0, 0, 200, 200), obj("top", 50, 50, 50, 50)];

  it("щелчок берёт верхний объект", () => {
    expect(hitTest(objects, { x: 60, y: 60 })).toBe("top");
    expect(hitTest(objects, { x: 150, y: 150 })).toBe("bottom");
    expect(hitTest(objects, { x: 500, y: 500 })).toBeNull();
  });

  it("кривую ловят по самой линии, а не по рамке", () => {
    const curve = {
      id: "curve",
      frame: { x: 100, y: 90, width: 200, height: 20, rotation: 0 },
      content: { type: "shape", geometry: { type: "line", arrowStart: false, arrowEnd: false, bend: 60 }, fill: { type: "none" } },
    } as const;
    expect(hitTest([curve], { x: 200, y: 40 })).toBe("curve");
    expect(hitTest([curve], { x: 200, y: 100 })).toBeNull();
  });

  it("угловую ловят по её отрезкам, а не по рамке", () => {
    const elbow = {
      id: "elbow",
      frame: { x: 100, y: 100, width: 200, height: 100, rotation: 0 },
      content: { type: "shape", geometry: { type: "line", arrowStart: false, arrowEnd: false, elbow: { startRight: false, startBottom: false, vertical: false, middle: 0.5 } }, fill: { type: "none" } },
    } as const;
    expect(hitTest([elbow], { x: 150, y: 102 }, 4)).toBe("elbow");
    expect(hitTest([elbow], { x: 198, y: 150 }, 4)).toBe("elbow");
    expect(hitTest([elbow], { x: 150, y: 170 }, 4)).toBeNull();
  });

  it("рамка выбора берёт всё, что задела", () => {
    expect(
      objectsInMarquee(objects, { x: 90, y: 90, width: 300, height: 300 }),
    ).toEqual(["bottom", "top"]);
    expect(
      objectsInMarquee(objects, { x: 210, y: 0, width: 10, height: 10 }),
    ).toEqual([]);
  });
});

describe("выбор слайдов в ленте", () => {
  const order = ["a", "b", "c", "d", "e"];

  it("обычный щелчок — один слайд", () => {
    expect(
      clickSlide({ selected: ["a", "b"], anchor: "a" }, "c", order, {}),
    ).toEqual({ selected: ["c"], anchor: "c" });
  });

  it("Shift — диапазон от якоря", () => {
    expect(
      clickSlide({ selected: ["b"], anchor: "b" }, "d", order, { shift: true }),
    ).toEqual({ selected: ["b", "c", "d"], anchor: "b" });
    expect(
      clickSlide({ selected: ["d"], anchor: "d" }, "b", order, { shift: true })
        .selected,
    ).toEqual(["b", "c", "d"]);
  });

  it("Cmd — добавить или убрать один, порядок по ленте", () => {
    expect(
      clickSlide({ selected: ["d"], anchor: "d" }, "a", order, {
        toggle: true,
      }),
    ).toEqual({ selected: ["a", "d"], anchor: "a" });
    expect(
      clickSlide({ selected: ["a", "d"], anchor: "a" }, "d", order, {
        toggle: true,
      }).selected,
    ).toEqual(["a"]);
  });

  it("последний слайд Cmd-щелчком не снимается", () => {
    expect(
      clickSlide({ selected: ["a"], anchor: "a" }, "a", order, { toggle: true })
        .selected,
    ).toEqual(["a"]);
  });
});

describe("clickStartsTyping — щелчок по выделенному тексту сразу ставит курсор, как в Keynote", () => {
  const plain = { additive: false, moved: false, holdsText: true };
  it("второй щелчок по единственному выбранному объекту с текстом — ввод", () => {
    expect(clickStartsTyping(["t"], "t", plain)).toBe(true);
  });
  it("первый щелчок только выбирает", () => {
    expect(clickStartsTyping([], "t", plain)).toBe(false);
    expect(clickStartsTyping(["x"], "t", plain)).toBe(false);
  });
  it("перетаскивание, щелчок с Shift или ⌘, несколько выбранных — без ввода", () => {
    expect(clickStartsTyping(["t"], "t", { ...plain, moved: true })).toBe(false);
    expect(clickStartsTyping(["t"], "t", { ...plain, additive: true })).toBe(false);
    expect(clickStartsTyping(["t", "x"], "t", plain)).toBe(false);
  });
  it("объект без текста (картинка, линия, таблица) — без ввода", () => {
    expect(clickStartsTyping(["t"], "t", { ...plain, holdsText: false })).toBe(false);
  });
});
