// @vitest-environment happy-dom
// «Куб» и «Зеркально»: на время эффекта объект рисуется копией в HTML-слое — там WebKit даёт честную перспективу.
import { expect, it } from "vitest";
import { liftToDepth } from "./depthLift";

const ns = "http://www.w3.org/2000/svg";
const rect = (x: number, y: number, width: number, height: number) => () => ({ x, y, left: x, top: y, width, height, right: x + width, bottom: y + height, toJSON: () => ({}) }) as DOMRect;

function scene() {
  const layer = document.createElement("div");
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 1920 1080");
  const other = document.createElementNS(ns, "rect");
  const group = document.createElementNS(ns, "g");
  group.setAttribute("transform", "translate(10 20)");
  const wrap = document.createElementNS(ns, "g") as unknown as SVGGraphicsElement;
  wrap.setAttribute("class", "show-build");
  wrap.dataset.buildKey = "o1";
  wrap.dataset.hidden = "";
  const shape = document.createElementNS(ns, "path");
  wrap.append(shape);
  group.append(wrap);
  svg.append(other, group);
  layer.append(svg);
  document.body.append(layer);
  layer.getBoundingClientRect = rect(100, 50, 960, 540);
  return { layer, svg, wrap };
}

it("копия объекта — в своём слое поверх слайда, с теми же обёртками; оригинал скрыт до конца эффекта", () => {
  const { layer, wrap } = scene();
  wrap.getBoundingClientRect = rect(400, 250, 200, 100);
  const lift = liftToDepth(layer, wrap);
  expect(lift).toBeDefined();
  const stage = lift!.stage;
  expect(stage.parentElement).toBe(layer);
  expect(stage.classList.contains("show-depth")).toBe(true);
  expect(stage.style.transformOrigin).toBe("400px 250px");
  const copy = stage.querySelector("svg");
  expect(copy?.getAttribute("viewBox")).toBe("0 0 1920 1080");
  expect(copy?.querySelector("rect")).toBeNull();
  expect(copy?.querySelector("g")?.getAttribute("transform")).toBe("translate(10 20)");
  const copied = copy?.querySelector("g > g") as HTMLElement | null;
  expect(copied?.querySelector("path")).not.toBeNull();
  expect(copied?.hasAttribute("data-hidden")).toBe(false);
  // Щелчок сразу после досрочного конца ищет обёртки сборки: копия ему не попадается.
  expect(stage.querySelector("[data-build-key], .show-build")).toBeNull();
  expect([...layer.querySelectorAll('g.show-build[data-build-key="o1"]')]).toEqual([wrap]);
  expect((wrap as unknown as HTMLElement).hasAttribute("data-lifted")).toBe(true);
  lift!.release();
  expect(stage.isConnected).toBe(false);
  expect((wrap as unknown as HTMLElement).hasAttribute("data-lifted")).toBe(false);
});

it("объект без размера на экране остаётся на месте", () => {
  const { layer, wrap } = scene();
  wrap.getBoundingClientRect = rect(0, 0, 0, 0);
  expect(liftToDepth(layer, wrap)).toBeUndefined();
  expect((wrap as unknown as HTMLElement).hasAttribute("data-lifted")).toBe(false);
});

it("у копии свои id: градиент, обрезка и маска отражения не дублируются, ссылки ведут на копии", () => {
  const { layer, wrap } = scene();
  wrap.getBoundingClientRect = rect(400, 250, 200, 100);
  const defs = document.createElementNS(ns, "defs");
  for (const [tag, id] of [["linearGradient", "g1"], ["clipPath", "c1"], ["mask", "m1"]]) {
    const d = document.createElementNS(ns, tag);
    d.setAttribute("id", id);
    defs.append(d);
  }
  wrap.prepend(defs);
  const shape = wrap.querySelector("path")!;
  shape.setAttribute("fill", "url(#g1)");
  shape.setAttribute("clip-path", "url('#c1')");
  shape.setAttribute("style", "mask: url(#m1); filter: url(#outside)");
  const use = document.createElementNS(ns, "use");
  use.setAttribute("href", "#g1");
  wrap.append(use);
  const lift = liftToDepth(layer, wrap)!;
  const ids = [...layer.querySelectorAll("[id]")].map((e) => e.id);
  expect(new Set(ids).size).toBe(ids.length);
  const copy = lift.stage.querySelector("path")!;
  const own = (tag: string) => lift.stage.querySelector(tag)!.id;
  expect(own("linearGradient")).not.toBe("g1");
  expect(copy.getAttribute("fill")).toBe(`url(#${own("linearGradient")})`);
  expect(copy.getAttribute("clip-path")).toBe(`url('#${own("clipPath")}')`);
  expect(copy.getAttribute("style")).toBe(`mask: url(#${own("mask")}); filter: url(#outside)`);
  expect(lift.stage.querySelector("use")!.getAttribute("href")).toBe(`#${own("linearGradient")}`);
  expect(shape.getAttribute("fill")).toBe("url(#g1)");
});
