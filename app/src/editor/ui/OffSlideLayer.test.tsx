// @vitest-environment happy-dom
// Замер Keynote 14.5 (k72, k74): часть объекта за краем слайда видна на сером холсте
// с непрозрачностью 25 % — и у выбранного, и у невыбранного, и при перетаскивании.
// Внутри слайда объект обычный; миниатюры, показ и экспорт режут по краю слайда.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, it } from "vitest";

import type { SlideObject } from "../../bindings/SlideObject";
import { OffSlideLayer } from "./OffSlideLayer";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

const size = { width: 1920, height: 1080 };
const svg = '<svg viewBox="0 0 1920 1080"><rect width="1920" height="1080"/></svg>';
const object = (x: number, y: number, width: number, height: number, rotation = 0): SlideObject =>
  ({ id: `o${x}`, frame: { x, y, width, height, rotation }, opacity: 1, locked: false, flipHorizontal: false, flipVertical: false, lockAspect: false, content: { type: "shape" } }) as unknown as SlideObject;

function draw(objects: SlideObject[], frameOf?: (o: SlideObject) => SlideObject["frame"]) {
  const host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  act(() => root!.render(createElement(OffSlideLayer, { svg, objects, size, frameOf })));
  return host.querySelector(".stage__offslide");
}

it("объект за краем слайда: под слайдом лежит бледная копия, не обрезанная по краю", () => {
  const layer = draw([object(-140, -60, 1200, 800)]);
  expect(layer).not.toBeNull();
  expect(layer!.querySelector("svg")).not.toBeNull();
});

it("повёрнутый объект, углом задевающий край, тоже даёт бледную часть", () => {
  expect(draw([object(10, 10, 400, 400, 45)])).not.toBeNull();
});

it("всё внутри слайда — второй копии нет", () => {
  expect(draw([object(0, 0, 1920, 1080), object(100, 100, 300, 200)])).toBeNull();
});

// Пока объект тянут или растягивают, холст показывает рамку из протяжки, а документ ещё старый:
// бледная часть должна появиться сразу, а не после отпускания.
it("во время протяжки берётся рамка протяжки, а не прежняя рамка документа", () => {
  const inside = object(100, 100, 300, 200);
  expect(draw([inside], () => ({ x: -50, y: 100, width: 300, height: 200, rotation: 0 }))).not.toBeNull();
});
