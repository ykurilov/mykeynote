import { describe, expect, it } from "vitest";

import type { Frame } from "../../bindings/Frame";
import type { ShapeGeometry } from "../../bindings/ShapeGeometry";
import type { SlideObject } from "../../bindings/SlideObject";
import { controlDiameter, dragShapeControl, LINE_MARK_PX, shapeControls } from "./shapeControls";

const frame: Frame = { x: 700, y: 436.25, width: 110, height: 110, rotation: 0 };
const shape = (geometry: ShapeGeometry, f: Frame = frame, extra: object = {}) =>
  ({ id: "s", frame: f, opacity: 1, content: { type: "shape", geometry, fill: { type: "none" } }, ...extra }) as unknown as SlideObject;
const star = shape({ type: "star", points: 5, innerRatio: 0.381 });
const at = (o: SlideObject, id: string) => shapeControls(o).find((c) => c.id === id)!.at;

describe("ручки формы, как в Keynote", () => {
  it("у звезды две: глубина — на внутренней вершине справа от верхнего луча, лучи — дальше от центра (замер Keynote)", () => {
    const inner = at(star, "innerRadius");
    expect(inner.x).toBeCloseTo(767.25, 0);
    expect(inner.y).toBeCloseTo(474.25, 0);
    const points = at(star, "points");
    expect(points.x).toBeCloseTo(779.25, 0);
    expect(points.y).toBeCloseTo(461.75, 0);
  });

  it("глубину тянут вдоль луча от центра", () => {
    const g = dragShapeControl(star, "innerRadius", { x: 755 + 0.6 * 55 * Math.cos(-0.3 * Math.PI), y: 491.25 + 0.6 * 55 * Math.sin(-0.3 * Math.PI) });
    expect(g).toEqual({ type: "star", points: 5, innerRatio: 0.6 });
    expect(dragShapeControl(star, "innerRadius", { x: 755, y: 491.25 })).toMatchObject({ innerRatio: 0.05 });
  });

  it("лучи: ручку ведут к верхнему лучу — лучей больше, от него — меньше; 3…20", () => {
    const toward = (deg: number) => ({ x: 755 + 40 * Math.sin((deg * Math.PI) / 180), y: 491.25 - 40 * Math.cos((deg * Math.PI) / 180) });
    expect(dragShapeControl(star, "points", toward(20))).toMatchObject({ points: 10 });
    expect(dragShapeControl(star, "points", toward(66))).toMatchObject({ points: 3 });
    expect(dragShapeControl(star, "points", toward(1))).toMatchObject({ points: 20 });
    expect(dragShapeControl(star, "points", toward(200))).toMatchObject({ points: 3 });
  });

  it("многоугольник: стороны той же ручкой; скруглённый прямоугольник: радиус угла по верхнему краю", () => {
    const poly = shape({ type: "polygon", sides: 5 });
    expect(shapeControls(poly).map((c) => c.id)).toEqual(["sides"]);
    const rr = shape({ type: "roundedRectangle", cornerRadius: 20 }, { x: 0, y: 0, width: 200, height: 100, rotation: 0 });
    expect(at(rr, "cornerRadius")).toEqual({ x: 20, y: 0 });
    expect(dragShapeControl(rr, "cornerRadius", { x: 35.4, y: 30 })).toEqual({ type: "roundedRectangle", cornerRadius: 35 });
    expect(dragShapeControl(rr, "cornerRadius", { x: 400, y: 0 })).toMatchObject({ cornerRadius: 50 });
  });

  it("у кривой — ручка изгиба посередине, её тянут поперёк хорды; у соединительной прямой тоже, у простой линии — нет (Keynote 14, k23)", () => {
    const line: Frame = { x: 100, y: 90, width: 200, height: 20, rotation: 0 };
    const curve = shape({ type: "line", arrowStart: false, arrowEnd: true, bend: 40 }, line);
    expect(at(curve, "bend")).toEqual({ x: 200, y: 60 });
    expect(dragShapeControl(curve, "bend", { x: 120, y: 160 })).toEqual({ type: "line", arrowStart: false, arrowEnd: true, bend: -60 });
    const plain = shape({ type: "line", arrowStart: false, arrowEnd: false }, line);
    expect(shapeControls(plain)).toEqual([]);
    const connector = shape({ type: "line", arrowStart: false, arrowEnd: false, connector: true }, line);
    expect(at(connector, "bend")).toEqual({ x: 200, y: 100 });
    expect(dragShapeControl(connector, "bend", { x: 200, y: 70 })).toEqual({ type: "line", arrowStart: false, arrowEnd: false, connector: true, bend: 30 });
    const connected = shape({ type: "line", arrowStart: false, arrowEnd: false }, line, { content: { type: "shape", geometry: { type: "line", arrowStart: false, arrowEnd: false }, fill: { type: "none" }, connection: { start: "a", end: "b" } } });
    expect(at(connected, "bend")).toEqual({ x: 200, y: 100 });
    // Вернули ручку на хорду — линия снова прямая, но остаётся соединительной: ручка не пропадает.
    const straightened = dragShapeControl(curve, "bend", { x: 200, y: 100.3 });
    expect(straightened).toEqual({ type: "line", arrowStart: false, arrowEnd: true, connector: true });
    expect(at(shape(straightened, line), "bend")).toEqual({ x: 200, y: 100 });
  });

  it("у угловой — ручка поворота посередине среднего отрезка, её тянут вдоль пути; изгиба у неё нет", () => {
    const elbow = { startRight: false, startBottom: false, vertical: false, middle: 0.5 };
    const g = { type: "line", arrowStart: false, arrowEnd: false, elbow } as ShapeGeometry;
    const o = shape(g, { x: 100, y: 100, width: 200, height: 100, rotation: 0 });
    expect(shapeControls(o)).toEqual([{ id: "middle", at: { x: 200, y: 150 } }]);
    expect(dragShapeControl(o, "middle", { x: 150, y: 130 })).toEqual({ ...g, elbow: { ...elbow, middle: 0.25 } });
    expect(dragShapeControl(o, "middle", { x: 900, y: 130 })).toEqual({ ...g, elbow: { ...elbow, middle: 1 } });
  });

  it("у угловой с поворотом на конце (средний отрезок упёрся в конец) — точка в углу изгиба, как у Keynote", () => {
    const f = { x: 100, y: 100, width: 200, height: 100, rotation: 0 };
    const line = (elbow: object) => shape({ type: "line", arrowStart: false, arrowEnd: false, elbow } as ShapeGeometry, f);
    // Свободная угловая Keynote: от начала вниз, затем вбок к концу — точка в углу (начало по x, конец по y).
    expect(shapeControls(line({ startRight: false, startBottom: false, vertical: true, middle: 1 }))).toEqual([{ id: "middle", at: { x: 100, y: 200 } }]);
    expect(shapeControls(line({ startRight: false, startBottom: false, vertical: true, middle: 0 }))).toEqual([{ id: "middle", at: { x: 300, y: 100 } }]);
    expect(shapeControls(line({ startRight: false, startBottom: false, vertical: false, middle: 1 }))).toEqual([{ id: "middle", at: { x: 300, y: 100 } }]);
  });

  it("у линии ручки концов 4,5 точки экрана, зелёная точка мельче — 3, как у Keynote; у фигуры точка 6", () => {
    expect(LINE_MARK_PX).toBe(4.5);
    expect(controlDiameter(shape({ type: "line", arrowStart: false, arrowEnd: false }))).toBe(3.5);
    expect(controlDiameter(star)).toBe(6);
  });

  it("у соединительной угловой с обходом ручка — в точке прохода; её тянут куда угодно, путь пересчитает ядро", () => {
    const elbow = { startRight: false, startBottom: false, vertical: false, middle: 0.5, via: [200, 200] as [number, number], route: [[0, 0], [0.5, 0], [0.5, 1], [1, 1]] as [number, number][] };
    const g = { type: "line", arrowStart: false, arrowEnd: false, elbow } as ShapeGeometry;
    const o = shape(g, { x: 100, y: 100, width: 200, height: 100, rotation: 0 });
    expect(shapeControls(o)).toEqual([{ id: "middle", at: { x: 200, y: 200 } }]);
    expect(dragShapeControl(o, "middle", { x: 250.4, y: 330.6 })).toEqual({ ...g, elbow: { ...elbow, via: [250, 331] } });
  });

  it("у остальных фигур ручек нет", () => {
    for (const g of [{ type: "rectangle" }, { type: "triangle" }, { type: "ellipse" }, { type: "arrow" }] as ShapeGeometry[]) expect(shapeControls(shape(g))).toEqual([]);
  });

  it("поворот и отражение учитываются", () => {
    const turned = shape({ type: "star", points: 5, innerRatio: 0.381 }, { ...frame, rotation: 180 });
    const p = at(turned, "innerRadius");
    expect(p.x).toBeCloseTo(2 * 755 - 767.25, 0);
    expect(p.y).toBeCloseTo(2 * 491.25 - 474.25, 0);
    expect(dragShapeControl(turned, "innerRadius", p)).toMatchObject({ innerRatio: 0.38 });
    const flipped = shape({ type: "star", points: 5, innerRatio: 0.381 }, frame, { flipHorizontal: true });
    expect(at(flipped, "innerRadius").x).toBeCloseTo(2 * 755 - 767.25, 0);
  });

  it("у картинки с маской фигурой — ручки фигуры маски, как у Keynote (кадр k41); без маски фигурой — нет", () => {
    const f: Frame = { x: 0, y: 0, width: 200, height: 100, rotation: 0 };
    const picture = (maskShape?: ShapeGeometry) => ({ id: "p", frame: f, opacity: 1, content: { type: "image", media: "m", maskShape } }) as unknown as SlideObject;
    const masked = picture({ type: "roundedRectangle", cornerRadius: 20 });
    expect(shapeControls(masked)).toEqual([{ id: "cornerRadius", at: { x: 20, y: 0 } }]);
    expect(dragShapeControl(masked, "cornerRadius", { x: 41, y: 3 })).toEqual({ type: "roundedRectangle", cornerRadius: 41 });
    expect(shapeControls(picture())).toEqual([]);
    // Точка маски у Keynote мельче точки фигуры: около 5 точек экрана (кадр k41).
    expect(controlDiameter(masked)).toBe(5);
  });
});
