import { describe, expect, test } from "vitest";

import { wordAt } from "./wordAt";

describe("wordAt — слово под указателем, как двойной щелчок в Keynote", () => {
  const text = "Заголовок презентации";
  test("внутри слова — всё слово", () => {
    expect(wordAt(text, 4)).toEqual([0, 9]);
    expect(wordAt(text, 15)).toEqual([10, 21]);
  });
  test("на начале и сразу за концом слова — это слово", () => {
    expect(wordAt(text, 10)).toEqual([10, 21]);
    expect(wordAt(text, 9)).toEqual([0, 9]);
    expect(wordAt(text, 21)).toEqual([10, 21]);
  });
  test("между пробелами слова нет — пустое выделение в точке", () => {
    expect(wordAt("a  b", 2)).toEqual([2, 2]);
  });
  test("пустая строка", () => {
    expect(wordAt("", 0)).toEqual([0, 0]);
  });
});
