import { describe, expect, it } from "vitest";
import { cssAlign } from "./autoAlign";

describe("«Авто», как в mk-model: число — вправо, текст — влево", () => {
  it("числа по правому краю", () => {
    for (const n of ["42", "1 234,5", "-3%", "0.5", "1 000"]) expect(cssAlign("auto", n), n).toBe("right");
  });
  it("текст и пустое по левому", () => {
    for (const t of ["Итого", "", "12 шт", "A1", "Infinity"]) expect(cssAlign("auto", t), t).toBe("left");
  });
  it("заданное выравнивание не меняется", () => {
    expect(cssAlign("center", "42")).toBe("center");
    expect(cssAlign(undefined, "42")).toBeUndefined();
  });
});
