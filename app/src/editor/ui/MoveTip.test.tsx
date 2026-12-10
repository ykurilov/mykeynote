// @vitest-environment happy-dom
// Замер Keynote 14.5 (k74, k75): пока объект тянут, ручки выделения спрятаны, а у курсора — тёмный
// ярлычок «x: … пт  y: … пт» с левым верхним углом объекта. Левый край ярлычка на 16 пт правее курсора,
// верхний — на 46 пт выше, при любой точке захвата.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, it } from "vitest";

import { MoveTip, ResizeTip } from "./MoveTip";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

function draw(cursor: { x: number; y: number }, position: { x: number; y: number }) {
  const host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  act(() => root!.render(createElement(MoveTip, { cursor, position })));
  return host.querySelector<HTMLElement>(".move-tip");
}

it("ярлычок показывает левый верхний угол объекта в пунктах, как Keynote", () => {
  expect(draw({ x: 300, y: 400 }, { x: -106, y: -51 })?.textContent).toBe("x: -106 пт  y: -51 пт");
});

it("ярлычок стоит на 16 пт правее и 46 пт выше курсора", () => {
  const tip = draw({ x: 300, y: 400 }, { x: 10, y: 20 })!;
  expect(tip.style.left).toBe("316px");
  expect(tip.style.top).toBe("354px");
});

it("дробная позиция округляется до целых пунктов", () => {
  expect(draw({ x: 0, y: 0 }, { x: 12.6, y: -0.4 })?.textContent).toBe("x: 13 пт  y: 0 пт");
});

// Замер k78: при изменении размера — тот же ярлычок «шир.: … пт;    выс.: … пт» на тех же отступах от курсора.
it("при изменении размера ярлычок показывает ширину и высоту и стоит у курсора", () => {
  const host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  act(() => root!.render(createElement(ResizeTip, { cursor: { x: 300, y: 400 }, size: { width: 302, height: 301.6 } })));
  const tip = host.querySelector<HTMLElement>(".move-tip");
  expect(tip?.textContent).toBe("шир.: 302 пт;    выс.: 302 пт");
  expect(tip?.style.left).toBe("316px");
  // У Keynote этот ярлычок на 2 точки ниже, чем при перетаскивании (пара 15).
  expect(tip?.style.top).toBe("356px");
});

// Замер k87: ярлычки пишут длину в единицах из «Настройки › Линейки».
it("ярлычки в сантиметрах и дюймах, как у Keynote", () => {
  const host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  act(() => root!.render(createElement(MoveTip, { cursor: { x: 0, y: 0 }, position: { x: 757.4, y: 641.2 }, units: "centimetres" })));
  expect(host.querySelector(".move-tip")?.textContent).toBe("x: 26,72 см  y: 22,62 см");
  act(() => root!.render(createElement(ResizeTip, { cursor: { x: 0, y: 0 }, size: { width: 250, height: 250 }, units: "inches" })));
  expect(host.querySelector(".move-tip")?.textContent).toBe("шир.: 3,47″;    выс.: 3,47″");
});
