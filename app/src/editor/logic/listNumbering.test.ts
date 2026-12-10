import { describe, expect, it } from "vitest";

import type { Bullet } from "../../bindings/Bullet";
import cases from "./listNumbering.cases.json";
import { ListCounter, numberText, parseNumberText } from "./listNumbering";

// Те же случаи проверяет mk-model (crates/model/tests/list_numbering.rs): номера в редакторе и в показе одни.
describe("номера списков как у Keynote", () => {
  for (const c of cases.cases) {
    it(c.name, () => {
      const counter = new ListCounter();
      expect(c.paragraphs.map((p) => counter.label(p.bullet as Bullet, p.level))).toEqual(c.labels);
    });
  }
});

describe("поле «Начать с:» в виде списка, как у Keynote", () => {
  it("номер пишется без точки и скобок и читается обратно; цифры понимаются всегда", () => {
    expect([numberText("upperRoman", 3), numberText("lowerAlpha", 28), numberText("decimal", 7)]).toEqual(["III", "bb", "7"]);
    expect([parseNumberText("upperRoman", "xiv"), parseNumberText("upperAlpha", "AA"), parseNumberText("lowerRoman", "5")]).toEqual([14, 27, 5]);
    expect([parseNumberText("decimal", "V"), parseNumberText("upperAlpha", "AB")]).toEqual([undefined, undefined]);
  });
});
