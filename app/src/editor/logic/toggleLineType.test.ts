import { describe, expect, it } from "vitest";
import type { SlideObject } from "../../bindings/SlideObject";
import { canToggleLineType, toggledLineType } from "./objects";

const frame = { x: 100, y: 200, width: 300, height: 40, rotation: 0 };
const line = (geometry: object, connection: object | null = { start: "a", end: "b" }): SlideObject =>
  ({ id: "l", frame, opacity: 1, locked: false, flipHorizontal: false, flipVertical: false, lockAspect: false, content: { type: "shape", geometry: { type: "line", arrowStart: false, arrowEnd: false, ...geometry }, fill: { type: "none" }, ...(connection ? { connection } : {}) } }) as unknown as SlideObject;

// Замер Keynote 14 (k11, 30.11): «Формат › Фигуры и линии › Переключить тип линии» у соединительной
// прямой даёт угловую через середину прямой (там её зелёная ручка), у угловой — снова прямую.
describe("Переключить тип линии", () => {
  it("прямая становится угловой через свою середину", () => {
    const g = toggledLineType(line({}));
    expect(g.type === "line" && g.elbow?.via).toEqual([250, 220]);
    expect(g.type === "line" && g.bend).toBeFalsy();
  });

  it("кривая становится угловой через середину дуги", () => {
    const g = toggledLineType(line({ bend: 30 }));
    expect(g.type === "line" && g.elbow?.via).toEqual([250, 190]);
  });

  it("угловая становится прямой", () => {
    const g = toggledLineType(line({ elbow: { startRight: false, startBottom: false, vertical: true, middle: 0.5, via: [1, 2] } }));
    expect(g).toEqual({ type: "line", arrowStart: false, arrowEnd: false });
  });

  it("только у соединительных линий без замка; простая линия и фигура — пункт серый", () => {
    expect(canToggleLineType([line({})])).toBe(true);
    expect(canToggleLineType([line({}), line({ bend: 10 })])).toBe(true);
    expect(canToggleLineType([line({}, null)])).toBe(false);
    expect(canToggleLineType([{ ...line({}), locked: true }])).toBe(false);
    expect(canToggleLineType([])).toBe(false);
  });
});
