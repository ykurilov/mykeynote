import { expect, test } from "vitest";
import { slideByNumber } from "./goToSlide";

test("номер слайда из окна «Слайд…» — слайд по порядку ленты", () => {
  const slides = [{ id: "a" }, { id: "b" }, { id: "c" }];
  expect(slideByNumber(slides, "2")).toBe("b");
  expect(slideByNumber(slides, " 3 ")).toBe("c");
  for (const bad of ["0", "4", "1.5", "", "два"]) expect(slideByNumber(slides, bad)).toBeNull();
});
