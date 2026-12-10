import { describe, expect, it } from "vitest";

import { insertionIndex, moveSlidesTarget, navigatorSlideNumbers } from "./slideOrder";

describe("перестановка слайдов перетаскиванием", () => {
  const mids = [50, 150, 250, 350]; // середины миниатюр по вертикали

  it("место вставки — перед первой миниатюрой, чья середина ниже мыши", () => {
    expect(insertionIndex(mids, 10)).toBe(0);
    expect(insertionIndex(mids, 160)).toBe(2);
    expect(insertionIndex(mids, 999)).toBe(4);
  });

  it("индекс для moveSlides считается без перетаскиваемых", () => {
    const order = ["a", "b", "c", "d"];
    expect(moveSlidesTarget(order, ["a"], 3)).toBe(2); // a между c и d
    expect(moveSlidesTarget(order, ["d"], 0)).toBe(0);
    expect(moveSlidesTarget(order, ["b", "c"], 4)).toBe(2);
  });

  it("бросили на то же место — перестановки нет", () => {
    const order = ["a", "b", "c", "d"];
    expect(moveSlidesTarget(order, ["b"], 1)).toBeNull();
    expect(moveSlidesTarget(order, ["b"], 2)).toBeNull();
    expect(moveSlidesTarget(order, ["b", "c"], 3)).toBeNull();
  });
});

describe("нумерация слайдов в навигаторе", () => {
  it("пропущенные слайды без номера, остальные подряд с 1, как у Keynote", () => {
    expect(navigatorSlideNumbers([{ skipped: false }, { skipped: false }, { skipped: false }])).toEqual([1, 2, 3]);
    expect(navigatorSlideNumbers([{ skipped: false }, { skipped: true }, { skipped: false }])).toEqual([1, null, 2]);
    expect(navigatorSlideNumbers([{ skipped: true }, { skipped: false }, { skipped: true }, { skipped: false }])).toEqual([null, 1, null, 2]);
    expect(navigatorSlideNumbers([{ skipped: true }, { skipped: true }])).toEqual([null, null]);
  });
});
