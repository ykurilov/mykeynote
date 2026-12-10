// Колода докладчика и показа во время правок: текущий слайд заморожен, удалённый стоит на прежнем месте.
import { describe, expect, test } from "vitest";

import { FrozenDeck } from "./frozenDeck";
import { makeDeck } from "./navigation";
import { build, shapeObject, slide } from "./testSlides";

const ids = (f: FrozenDeck) => f.deck.slides.map((s) => s.id);

describe("FrozenDeck", () => {
  test("слайд по id от окна показа: правка его не трогает, правки соседей видны", () => {
    const f = new FrozenDeck(makeDeck([slide("a"), slide("b"), slide("c")]));
    expect(f.enterId("b")).toBe(1);
    const edited = slide("b", { objects: [shapeObject("o")], builds: [build("o")] });
    f.update(makeDeck([slide("new"), slide("a"), edited, slide("c", { skipped: true })]));
    expect(ids(f)).toEqual(["new", "a", "b", "c"]);
    expect(f.deck.schedules[2].steps).toHaveLength(0);
    expect(f.deck.slides[3].skipped).toBe(true);
    expect(f.indexOf("b")).toBe(2);
  });

  test("удалённый текущий встаёт за уцелевшим, что шёл перед ним; уход с него убирает его", () => {
    const f = new FrozenDeck(makeDeck([slide("a"), slide("b"), slide("c"), slide("d")]));
    f.enterId("c");
    f.update(makeDeck([slide("d"), slide("a"), slide("b")]));
    expect(ids(f)).toEqual(["d", "a", "b", "c"]);
    f.update(makeDeck([slide("b"), slide("d")]));
    expect(ids(f)).toEqual(["b", "c", "d"]);
    expect(f.enter(2)).toBe(1);
    expect(ids(f)).toEqual(["b", "d"]);
    expect(f.current).toBe("d");
  });

  test("слайда нет в документе — встать на него нельзя", () => {
    const f = new FrozenDeck(makeDeck([slide("a")]));
    expect(f.enterId("x")).toBeNull();
    expect(f.current).toBeNull();
  });

  test("копия слайда от окна показа заменяет живую версию у докладчика, открытого посреди показа", () => {
    const edited = slide("b", { objects: [shapeObject("o")], builds: [build("o")] });
    const f = new FrozenDeck(makeDeck([slide("a"), edited]));
    f.enterId("b");
    f.freeze(slide("b"));
    expect(f.current).toBe("b");
    expect(f.deck.slides[1].objects).toHaveLength(0);
    expect(f.deck.schedules[1].steps).toHaveLength(0);
    f.update(makeDeck([slide("a"), edited, slide("c")]));
    expect(f.deck.slides[1].objects).toHaveLength(0);
  });

  test("копия удалённого слайда от окна показа встаёт за своими прежними соседями, а не в начало", () => {
    const f = new FrozenDeck(makeDeck([slide("a"), slide("c")]));
    f.freeze(slide("b"), ["a"]);
    expect(ids(f)).toEqual(["a", "b", "c"]);
    expect(f.indexOf("b")).toBe(1);
    f.update(makeDeck([slide("x"), slide("a"), slide("c")]));
    expect(ids(f)).toEqual(["x", "a", "b", "c"]);
  });
});
