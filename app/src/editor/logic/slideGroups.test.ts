import { describe, expect, it } from "vitest";
import { dragLevel, draggedSlides, dropLevels, groupHidden, hasGroup, indentChanges, slideDrop, slideDropLabel } from "./slideGroups";

const deck = (...indents: number[]) => indents.map((indent, i) => ({ id: `s${i}`, indent, collapsed: false }));

describe("группы слайдов", () => {
  it("у слайда есть группа, если следующий правее", () => {
    const d = deck(0, 1, 1, 0);
    expect(d.map((_, i) => hasGroup(d, i))).toEqual([true, false, false, false]);
  });

  it("свёрнутая группа прячет всех потомков до слайда того же уровня", () => {
    const d = deck(0, 1, 2, 1, 0, 1);
    d[0].collapsed = true;
    expect([...groupHidden(d)]).toEqual(["s1", "s2", "s3"]);
  });

  it("Tab: не глубже предыдущего + 1, первый не двигается, потомки едут с родителем", () => {
    expect(indentChanges(deck(0, 0, 1), new Set(["s0"]), 1)).toEqual([]);
    expect(indentChanges(deck(0, 0, 1, 0), new Set(["s1"]), 1)).toEqual([
      { slide: "s1", indent: 1 },
      { slide: "s2", indent: 2 },
    ]);
    expect(indentChanges(deck(0, 1), new Set(["s1"]), 1)).toEqual([]);
  });

  it("Shift+Tab: на шаг влево вместе с потомками, не левее нуля", () => {
    expect(indentChanges(deck(0, 1, 2, 0), new Set(["s1"]), -1)).toEqual([
      { slide: "s1", indent: 0 },
      { slide: "s2", indent: 1 },
    ]);
    expect(indentChanges(deck(0, 0), new Set(["s1"]), -1)).toEqual([]);
  });
});

describe("перетаскивание в ленте (замер Keynote 14.5)", () => {
  const folded = (d: ReturnType<typeof deck>, ...ids: string[]) => {
    for (const s of d) if (ids.includes(s.id)) s.collapsed = true;
    return d;
  };

  it("уровень: исходный плюс целое от сдвига на 12 pt вниз — вправо от 12 pt, влево сразу", () => {
    expect(dragLevel(1, 0)).toBe(1);
    expect(dragLevel(1, 11.5)).toBe(1);
    expect(dragLevel(1, 12)).toBe(2);
    expect(dragLevel(1, 24)).toBe(3);
    expect(dragLevel(2, -1)).toBe(1);
    expect(dragLevel(2, -13)).toBe(0);
  });

  it("со слайдом едут только спрятанные в свёрнутой группе; дети раскрытой остаются", () => {
    const d = deck(0, 1, 2, 1, 0);
    expect(draggedSlides(d, ["s1"])).toEqual(["s1"]);
    expect(draggedSlides(folded(deck(0, 1, 2, 1, 0), "s1"), ["s1"])).toEqual(["s1", "s2"]);
    expect(draggedSlides(folded(deck(0, 1, 2, 1, 0), "s0"), ["s0"])).toEqual(["s0", "s1", "s2", "s3"]);
  });

  it("уровни места: от нуля до «на шаг правее слайда над местом»", () => {
    const d = deck(0, 1, 0, 0);
    expect(dropLevels(d, ["s3"], 3)).toEqual({ min: 0, max: 1 });
    expect(dropLevels(d, ["s3"], 2)).toEqual({ min: 0, max: 2 });
    expect(dropLevels(d, ["s3"], 0)).toEqual({ min: 0, max: 0 });
    // Перетаскиваемые слайды над местом не считаются.
    expect(dropLevels(d, ["s1"], 2)).toEqual({ min: 0, max: 1 });
  });

  it("на месте вправо: слайд уходит в группу предыдущего, его дети остаются на своём уровне", () => {
    // Keynote: 2 с детьми 3, 4 вправо → 2 на уровень 1, 3 и 4 не двигаются.
    const plan = slideDrop(deck(0, 0, 1, 2), ["s1"], 1, 1);
    expect(plan.toIndex).toBeNull();
    expect(plan.indents).toEqual([{ slide: "s1", indent: 1 }]);
  });

  it("на месте влево: дети, оказавшиеся слишком глубоко, подтягиваются ядром — команды для них нет", () => {
    // Keynote: 3 (уровень 1) с детьми 2 и 3 влево → 0, 1, 2.
    const plan = slideDrop(deck(0, 0, 1, 2, 3), ["s2"], 2, 0);
    expect(plan.toIndex).toBeNull();
    expect(plan.indents).toEqual([{ slide: "s2", indent: 0 }]);
  });

  it("уровень не выходит за пределы места", () => {
    expect(slideDrop(deck(0, 0), ["s1"], 1, 4).indents).toEqual([{ slide: "s1", indent: 1 }]);
    expect(slideDrop(deck(0, 0), ["s0"], 0, 3).indents).toEqual([]);
  });

  it("перенос с новым уровнем — порядок и сдвиг в одном плане", () => {
    const plan = slideDrop(deck(0, 0, 0, 0), ["s3"], 1, 1);
    expect(plan.toIndex).toBe(1);
    expect(plan.moving).toEqual(["s3"]);
    expect(plan.order).toEqual(["s0", "s3", "s1", "s2"]);
    expect(plan.indents).toEqual([{ slide: "s3", indent: 1 }]);
  });

  it("родитель раскрытой группы уезжает один, дети остаются под предыдущим слайдом", () => {
    // Keynote: 3 (с детьми 4, 5) — в конец без сдвига.
    const plan = slideDrop(deck(0, 0, 0, 1, 2, 0), ["s2"], 6, 0);
    expect(plan.order).toEqual(["s0", "s1", "s3", "s4", "s5", "s2"]);
    expect(plan.indents).toEqual([]);
  });

  it("свёрнутая группа едет целиком, дети сохраняют сдвиг относительно родителя", () => {
    const d = folded(deck(0, 1, 2, 0, 0), "s1");
    const plan = slideDrop(d, ["s1"], 5, 1);
    expect(plan.moving).toEqual(["s1", "s2"]);
    expect(plan.order).toEqual(["s0", "s3", "s4", "s1", "s2"]);
    // После переноса ядро сделало бы 1, 2 — это и нужно.
    expect(plan.indents).toEqual([]);
    // Без сдвига: ребёнок подтянется за родителем сам.
    expect(slideDrop(d, ["s1"], 5, 0).indents).toEqual([{ slide: "s1", indent: 0 }]);
  });

  it("несколько выбранных собираются на месте броска и встают на один уровень", () => {
    // Keynote: выбраны 3 и 6, тянем 6 вправо → 3 и 6 подряд на уровне 1, дети 3 остались.
    const plan = slideDrop(deck(0, 0, 0, 1, 2, 0), ["s2", "s5"], 6, 1);
    expect(plan.order).toEqual(["s0", "s1", "s3", "s4", "s2", "s5"]);
    expect(plan.toIndex).toBe(4);
    expect(plan.indents).toEqual([
      { slide: "s2", indent: 1 },
      { slide: "s5", indent: 1 },
    ]);
  });

  it("ничего не меняется — пустой план", () => {
    expect(slideDrop(deck(0, 1), ["s1"], 1, 1)).toEqual({ toIndex: null, moving: ["s1"], order: ["s0", "s1"], indents: [] });
  });

  it("подпись отмены как в Keynote", () => {
    expect(slideDropLabel(1)).toBe("перемещение слайда");
    expect(slideDropLabel(2)).toBe("перемещение слайдов");
  });
});
