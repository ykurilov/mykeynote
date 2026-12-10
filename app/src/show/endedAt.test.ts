import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../core/api", () => ({ core: {} }));

import { useDocument } from "../core/store";
import { selectLastShownSlide } from "./endedAt";

const slides = (...ids: string[]) => ({ id: "p", slides: ids.map((id) => ({ id })) });

beforeEach(() => {
  useDocument.setState({ doc: "a", presentation: slides("s1", "s2", "s3"), currentSlide: "s1" } as never);
});

describe("выход из показа: редактор на последнем показанном слайде", () => {
  it("тот же документ — выбран слайд, где закончили", () => {
    expect(selectLastShownSlide({ doc: "a", slide: "s3" })).toBe(true);
    expect(useDocument.getState().currentSlide).toBe("s3");
  });

  it("показ другого документа — выбор не меняется", () => {
    expect(selectLastShownSlide({ doc: "b", slide: "s3" })).toBe(false);
    expect(useDocument.getState().currentSlide).toBe("s1");
  });

  it("слайд удалили во время показа — выбор не меняется", () => {
    // Окно этого документа всё равно возвращается с экрана показа: о его отрисовке надо сказать.
    expect(selectLastShownSlide({ doc: "a", slide: "gone" })).toBe(true);
    expect(useDocument.getState().currentSlide).toBe("s1");
  });
});
