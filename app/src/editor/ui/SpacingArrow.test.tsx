// @vitest-environment happy-dom
// Стрелка равного промежутка, как у Keynote (замер k76): линия 1 пт между краями, на концах засечки 15 пт
// и открытые уголки 5 пт длиной, ±3,25 пт; вертикальная — та же, повёрнутая.
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import { expect, it } from "vitest";

import { SpacingArrow } from "./SpacingArrow";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const draw = (orientation: "horizontal" | "vertical") => {
  const host = document.createElement("div");
  document.body.replaceChildren(host);
  act(() => createRoot(host).render(createElement("svg", null, createElement(SpacingArrow, { guide: { orientation, position: 100, from: 200, to: 400, spacing: true }, scale: 0.5 }))));
  return host.querySelector("path")!.getAttribute("d");
};

// Замеры k77, k78: у Keynote горизонтальная стрелка на 3 точки экрана выше середины общей части объектов.
it("горизонтальная: линия от края до края, засечки и уголки на концах, на 3 точки экрана выше", () => {
  expect(draw("horizontal")).toBe("M100 47H200M100.5 39.5V54.5M199.5 39.5V54.5M106 43.75L101 47L106 50.25M194 43.75L199 47L194 50.25");
});

it("вертикальная — та же стрелка, повёрнутая", () => {
  expect(draw("vertical")).toBe("M50 100V200M42.5 100.5H57.5M42.5 199.5H57.5M46.75 106L50 101L53.25 106M46.75 194L50 199L53.25 194");
});

it("стоит на сетке в полпикселя — линия не размывается", () => {
  const host = document.createElement("div");
  document.body.replaceChildren(host);
  act(() => createRoot(host).render(createElement("svg", null, createElement(SpacingArrow, { guide: { orientation: "horizontal", position: 575.5, from: 558, to: 859, spacing: true }, scale: 0.5875 }))));
  expect(host.querySelector("path")!.getAttribute("d")).toMatch(/^M328 335H504.5M/);
});

// Замер k82: стрелка согласованного размера той же формы, на 12 точек экрана снаружи объекта — над верхом или слева.
it("стрелка размера по ширине — на 12 точек экрана выше верха объекта", () => {
  const host = document.createElement("div");
  document.body.replaceChildren(host);
  act(() => createRoot(host).render(createElement("svg", null, createElement(SpacingArrow, { guide: { orientation: "horizontal", position: 100, from: 200, to: 400, spacing: true, size: true }, scale: 0.5 }))));
  expect(host.querySelector("path")!.getAttribute("d")).toMatch(/^M100 38H200M100.5 30.5V45.5M/);
});

it("стрелка размера по высоте — на 12 точек экрана левее объекта", () => {
  const host = document.createElement("div");
  document.body.replaceChildren(host);
  act(() => createRoot(host).render(createElement("svg", null, createElement(SpacingArrow, { guide: { orientation: "vertical", position: 100, from: 200, to: 400, spacing: true, size: true }, scale: 0.5 }))));
  expect(host.querySelector("path")!.getAttribute("d")).toMatch(/^M38 100V200M30.5 100.5H45.5M/);
});
