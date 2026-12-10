import { describe, expect, it } from "vitest";

import { customSlideSize } from "./slideSize";

describe("«Свой размер слайда…»", () => {
  it("целые точки в допустимых пределах", () => {
    expect(customSlideSize(1080, 1920)).toEqual({ width: 1080, height: 1920 });
    expect(customSlideSize(800.4, 600.6)).toEqual({ width: 800, height: 601 });
  });

  it("слишком маленький, огромный или пустой размер не принимается", () => {
    expect(customSlideSize(10, 600)).toBeNull();
    expect(customSlideSize(800, 20000)).toBeNull();
    expect(customSlideSize(Number.NaN, 600)).toBeNull();
  });
});
