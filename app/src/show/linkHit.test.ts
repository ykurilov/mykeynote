import { describe, expect, it } from "vitest";
import type { SlideObject } from "../bindings/SlideObject";
import { linkAt } from "./linkHit";

const box = (id: string, x: number, extra: Partial<SlideObject> = {}) =>
  ({ id, locked: false, frame: { x, y: 0, width: 100, height: 100, rotation: 0 }, content: { type: "shape", fill: { type: "none" } }, ...extra }) as unknown as SlideObject;
const next = { type: "nextSlide" } as const;
const last = { type: "lastSlide" } as const;

describe("какой объект со ссылкой под щелчком в показе", () => {
  it("верхний объект под точкой: его ссылка или ничего, нижний не пробивается", () => {
    const objs = [box("a", 0, { link: next }), box("b", 50)];
    expect(linkAt(objs, { x: 20, y: 20 }, new Set())).toEqual(next);
    expect(linkAt(objs, { x: 70, y: 20 }, new Set())).toBeNull();
    expect(linkAt(objs, { x: 500, y: 20 }, new Set())).toBeNull();
  });

  it("ещё не появившийся объект щелчок не ловит", () => {
    const objs = [box("a", 0, { link: next }), box("b", 50, { link: last })];
    expect(linkAt(objs, { x: 70, y: 20 }, new Set(["b"]))).toEqual(next);
  });

  it("в группе — ссылка члена, иначе ссылка группы", () => {
    const group = { ...box("g", 0, { link: last }), content: { type: "group", objects: [box("m", 0, { link: next }), box("n", 60)] } } as unknown as SlideObject;
    expect(linkAt([group], { x: 20, y: 20 }, new Set())).toEqual(next);
    expect(linkAt([group], { x: 90, y: 20 }, new Set())).toEqual(last);
  });
});
