import { describe, expect, it } from "vitest";

import type { ChangeSummary } from "../bindings/ChangeSummary";
import type { Presentation } from "./types";
import { keepCurrentSlide, pruneSvgs, slideAfterHistory, slidesToRender } from "./sync";

function pres(...ids: string[]): Presentation {
  return { slides: ids.map((id) => ({ id })) } as unknown as Presentation;
}

const change = (over: Partial<ChangeSummary>): ChangeSummary => ({
  documentChanged: false,
  slideOrderChanged: false,
  changedSlides: [],
  removedSlides: [],
  ...over,
});

describe("slidesToRender", () => {
  it("без сводки перерисовывает все слайды", () => {
    expect(slidesToRender(null, pres("a", "b"))).toEqual(["a", "b"]);
  });
  it("смена темы перерисовывает все слайды", () => {
    expect(slidesToRender(change({ documentChanged: true }), pres("a", "b"))).toEqual(["a", "b"]);
  });
  it("иначе — только изменённые, которые ещё есть", () => {
    expect(slidesToRender(change({ changedSlides: ["b", "x"] }), pres("a", "b"))).toEqual(["b"]);
  });
});

describe("keepCurrentSlide", () => {
  it("оставляет текущий слайд, если он есть", () => {
    expect(keepCurrentSlide("b", ["a", "b"], pres("b", "a"))).toBe("b");
  });
  it("после удаления берёт слайд на том же месте", () => {
    expect(keepCurrentSlide("b", ["a", "b", "c"], pres("a", "c"))).toBe("c");
  });
  it("после удаления последнего берёт новый последний", () => {
    expect(keepCurrentSlide("c", ["a", "b", "c"], pres("a", "b"))).toBe("b");
  });
  it("без текущего — первый; без слайдов — null", () => {
    expect(keepCurrentSlide(null, [], pres("a"))).toBe("a");
    expect(keepCurrentSlide("a", ["a"], pres())).toBeNull();
  });
});

describe("pruneSvgs", () => {
  it("убирает картинки удалённых слайдов", () => {
    expect(pruneSvgs({ a: "1", b: "2" }, pres("a"))).toEqual({ a: "1" });
  });
});

describe("slideAfterHistory — какой слайд выбран после отмены и повтора, как Keynote 14.5", () => {
  it("вернулись слайды — выбран первый вернувшийся", () => {
    expect(slideAfterHistory("undo", "c", ["a", "b", "c"], ["a", "x", "y", "b", "c"])).toBe("x");
  });
  it("отмена убрала выбранный — выбран слайд перед ним", () => {
    expect(slideAfterHistory("undo", "b2", ["a", "b", "b2", "c"], ["a", "b", "c"])).toBe("b");
  });
  it("отмена убрала первый слайд — выбран следующий", () => {
    expect(slideAfterHistory("undo", "a", ["a", "b"], ["b"])).toBe("b");
  });
  it("повтор убрал выбранный — выбран следующий", () => {
    expect(slideAfterHistory("redo", "x", ["a", "x", "c"], ["a", "c"])).toBe("c");
  });
  it("повтор убрал последний — выбран предыдущий", () => {
    expect(slideAfterHistory("redo", "c", ["a", "c"], ["a"])).toBe("a");
  });
  it("набор не изменился — выбор прежний", () => {
    expect(slideAfterHistory("undo", "b", ["a", "b"], ["b", "a"])).toBe("b");
  });
  it("слайдов не осталось — ничего", () => {
    expect(slideAfterHistory("redo", "a", ["a"], [])).toBeNull();
  });
});
