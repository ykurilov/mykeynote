import { describe, expect, it } from "vitest";

import { snappedAnew } from "./snapFeedback";
import type { Guide } from "./snapping";

const line = (position: number): Guide => ({ orientation: "vertical", position, from: 0, to: 500 });
const arrow: Guide = { orientation: "horizontal", position: 100, from: 200, to: 300, spacing: true };

// Тактильная отдача, как у Keynote: щелчок в миг прилипания, а не на каждом шаге мыши, пока объект держится у линии.
describe("щелчок трекпада при прилипании", () => {
  it("появилась линия — щелчок", () => {
    expect(snappedAnew([], [line(500)])).toBe(true);
  });

  it("та же линия на следующем шаге — без щелчка", () => {
    expect(snappedAnew([line(500)], [line(500)])).toBe(false);
  });

  it("к прежней линии добавилась ещё одна — щелчок", () => {
    expect(snappedAnew([line(500)], [line(500), line(250)])).toBe(true);
  });

  it("линия пропала — без щелчка", () => {
    expect(snappedAnew([line(500)], [])).toBe(false);
  });

  it("появилась стрелка равных промежутков — щелчок", () => {
    expect(snappedAnew([], [arrow])).toBe(true);
  });
});
