import { describe, expect, it } from "vitest";

import { paneCaptions } from "./presenterCaptions";

describe("подписи над слайдами докладчика как в Keynote", () => {
  it("текущий и следующий — номер из общего числа", () => {
    expect(paneCaptions({ current: 1, upcoming: { slide: 2, sameSlide: false }, total: 4, buildsLeft: 0 })).toEqual({
      current: "Текущий: слайд 2 из 4",
      next: "Следующий: слайд 3 из 4",
    });
  });

  it("на текущем слайде остались анимации — над следующим их число", () => {
    expect(paneCaptions({ current: 1, upcoming: { slide: 1, sameSlide: true }, total: 4, buildsLeft: 2 }).next).toBe("Анимаций осталось: 2");
  });

  it("после последнего слайда — конец показа", () => {
    expect(paneCaptions({ current: 3, upcoming: null, total: 4, buildsLeft: 0 })).toEqual({
      current: "Текущий: слайд 4 из 4",
      next: "Конец слайд-шоу",
    });
  });

  it("показ ещё не начался — подписи без номера", () => {
    expect(paneCaptions({ current: null, upcoming: null, total: 4, buildsLeft: 0 })).toEqual({ current: "Текущий слайд", next: "Следующий слайд" });
  });
});
