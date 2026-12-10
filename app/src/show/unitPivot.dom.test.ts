// @vitest-environment happy-dom
// Точка поворота буквы (`<use>`) задаётся явно: «центр рамки» у `<use>` WebKit считает без его x/y.
import { expect, it } from "vitest";
import { pinUnitCentres, pinUnitPivot, releaseUnitPivot, chunkCentres } from "./unitPivot";

it("буква на время эффекта поворачивается от начала своих координат, потом — снова от центра рамки", () => {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
  use.classList.add("show-unit");
  svg.append(use);
  document.body.append(svg);
  pinUnitPivot([use]);
  expect(use.style.transformBox).toBe("view-box");
  expect(use.style.transformOrigin).toMatch(/^0(px)? 0(px)?$/);
  releaseUnitPivot([use]);
  expect(use.style.transformBox).toBe("");
  expect(use.style.transformOrigin).toBe("");
});

it("буква «Кручения и масштабирования» крутится вокруг своего центра: точка — центр её рамки в координатах родителя `<use>`", () => {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  const wrap = document.createElementNS(ns, "g") as unknown as SVGGraphicsElement;
  const text = document.createElementNS(ns, "g") as unknown as SVGGraphicsElement;
  const a = document.createElementNS(ns, "use");
  const b = document.createElementNS(ns, "use");
  text.append(a, b);
  wrap.append(text);
  svg.append(wrap);
  document.body.append(svg);
  // обёртка сдвинута на (100, 50), текст внутри неё — ещё на (10, 0) и вдвое крупнее
  const m = (a0: number, d: number, e: number, f: number) => ({ a: a0, b: 0, c: 0, d, e, f });
  Object.assign(wrap, { getCTM: () => m(1, 1, 100, 50) });
  Object.assign(text, { getCTM: () => m(2, 2, 110, 50) });
  pinUnitCentres(wrap, [[a], [b]], [{ x: 10, y: 0, w: 20, h: 40 }, { x: 50, y: 0, w: 20, h: 40 }]);
  expect(a.style.transformBox).toBe("view-box");
  expect(a.style.transformOrigin).toBe("5px 10px");
  expect(b.style.transformOrigin).toBe("25px 10px");
  releaseUnitPivot([a, b]);
  expect(a.style.transformOrigin).toBe("");
});

it("точка «Кручения и масштабирования» — между серединой строки и серединой своего куска, на 70 % пути к куску (кадры K80: куски держатся у строки)", () => {
  const boxes = [{ x: 10, y: 20, w: 10, h: 10 }, { x: 50, y: 22, w: 10, h: 12 }, { x: 80, y: 20, w: 10, h: 10 }];
  // строка: x 10–90, y 20–34 → середина (50, 27); куски: (35, 27) и (85, 25)
  const c01 = { x: 39.5, y: 27, w: 0, h: 0 };
  expect(chunkCentres(boxes, [[0, 1], [2]])).toEqual([c01, c01, { x: 74.5, y: 25.6, w: 0, h: 0 }]);
  expect(chunkCentres([], [])).toEqual([]);
});

it("пробел внутри куска: у пропуска в рамках нет точки, середина куска — по его буквам", () => {
  // Рамки без пробела: массив с дыркой на месте 1.
  const boxes: { x: number; y: number; w: number; h: number }[] = [];
  boxes[0] = { x: 10, y: 20, w: 10, h: 10 };
  boxes[2] = { x: 30, y: 20, w: 10, h: 10 };
  boxes[3] = { x: 90, y: 20, w: 10, h: 10 };
  const out = chunkCentres(boxes, [[0, 1, 2], [3]]);
  expect(1 in out).toBe(false);
  // строка 10–100 → 55; кусок 10–40 → 25: 55 + 0,7·(25 − 55) = 34
  expect(out[0]).toEqual({ x: 34, y: 25, w: 0, h: 0 });
  expect(out[2]).toEqual(out[0]);
  expect(out[3]).toEqual({ x: 55 + 0.7 * 40, y: 25, w: 0, h: 0 });
});
