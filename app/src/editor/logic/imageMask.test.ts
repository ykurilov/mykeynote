import { describe, expect, it } from "vitest";
import menuRs from "../../../src-tauri/src/menu.rs?raw";
import type { SlideObject } from "../../bindings/SlideObject";
import { MASK_SHAPES, withMaskShape, withoutMask } from "./imageMask";

const image = (extra: object = {}): SlideObject =>
  ({
    id: "p",
    frame: { x: 100, y: 50, width: 200, height: 100, rotation: 0 },
    content: { type: "image", media: "m", description: "", ...extra },
  }) as unknown as SlideObject;

describe("маска фигурой", () => {
  it("ставит фигуру, прямоугольник её снимает", () => {
    const oval = withMaskShape(image(), { type: "ellipse" });
    expect(oval.content).toMatchObject({ maskShape: { type: "ellipse" } });
    expect(withMaskShape(oval, { type: "rectangle" }).content).not.toHaveProperty("maskShape");
  });

  it("на целой картинке маска — фигура 100×100 пт посередине, как у Keynote (замер k29, k31)", () => {
    const big = { ...image(), frame: { x: 100, y: 50, width: 1000, height: 600, rotation: 15 } };
    const o = withMaskShape(big, { type: "ellipse" });
    expect(o.frame).toEqual({ x: 550, y: 300, width: 100, height: 100, rotation: 15 });
    expect(o.content).toMatchObject({ crop: { left: 0.45, right: 0.45, top: 250 / 600, bottom: 250 / 600 } });
    // Маленькая картинка — маска по меньшей стороне.
    expect(withMaskShape(image(), { type: "ellipse" }).frame).toMatchObject({ x: 150, y: 50, width: 100, height: 100 });
  });

  it("уже обрезанная картинка при смене фигуры остаётся как была", () => {
    const cropped = image({ crop: { left: 0.1, right: 0.1, top: 0, bottom: 0 }, maskShape: { type: "ellipse" } });
    const o = withMaskShape(cropped, { type: "star", points: 5, innerRatio: 0.38 });
    expect(o.frame).toEqual(cropped.frame);
    expect(o.content).toMatchObject({ crop: { left: 0.1, right: 0.1, top: 0, bottom: 0 } });
  });

  it("в подменю двенадцать фигур Keynote, все не линии", () => {
    expect(MASK_SHAPES).toHaveLength(12);
    expect(MASK_SHAPES.every((s) => s.geometry.type !== "line")).toBe(true);
    // Радиус как у фигуры «Закругленный прямоугольник» Keynote.
    expect(MASK_SHAPES.find((m) => m.id === "roundedRectangle")?.geometry).toEqual({ type: "roundedRectangle", cornerRadius: 15 });
    for (const m of MASK_SHAPES) expect(menuRs).toContain(`On("format.maskShape.${m.id}", "${m.label}", None)`);
  });

  it("«Сбросить маску» возвращает картинку целиком на её место", () => {
    const o = withoutMask(image({ crop: { left: 0.25, right: 0.25, top: 0, bottom: 0.5 }, maskShape: { type: "ellipse" } }));
    expect(o.frame).toMatchObject({ x: 0, y: 50, width: 400, height: 200 });
    expect(o.content).not.toHaveProperty("crop");
    expect(o.content).not.toHaveProperty("maskShape");
  });
});
