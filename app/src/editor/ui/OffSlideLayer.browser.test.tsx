// Настоящая отрисовка браузера (WebKit — движок окна приложения): часть объекта за краем слайда
// на сером холсте — 25 % поверх серого, как в Keynote (замер k72: синий 77,142,218 → 193,209,227),
// внутри слайда цвет прежний. И стрелка доступной «Выровнять» — синяя (замер k74).
import { act, createElement, Fragment } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, it } from "vitest";
import { page } from "vitest/browser";

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";
import { SlideSvg } from "../../core/SlideSvg";
import { OffSlideLayer } from "./OffSlideLayer";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

async function pixels(element: HTMLElement) {
  const base64 = await page.screenshot({ element, save: false });
  const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${base64}`)).blob());
  const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
  const g = canvas.getContext("2d")!;
  g.drawImage(bitmap, 0, 0);
  const k = bitmap.width / element.getBoundingClientRect().width;
  return (x: number, y: number) => [...g.getImageData(Math.round(x * k), Math.round(y * k), 1, 1).data.slice(0, 3)];
}

const near = (got: number[], want: number[]) => got.every((v, i) => Math.abs(v - want[i]) <= 3);

it("за краем слайда объект бледный (25 % поверх серого холста), внутри — прежний цвет", async () => {
  const host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 400px; height: 300px; background: rgb(232, 231, 230);";
  document.body.append(host);
  const svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080" width="1920" height="1080"><rect width="1920" height="1080" fill="#fff"/><rect x="-140" y="-600" width="1200" height="1200" fill="rgb(77,142,218)"/></svg>';
  const objects = [{ id: "o", frame: { x: -140, y: -600, width: 1200, height: 1200, rotation: 0 } }] as unknown as SlideObject[];
  root = createRoot(host);
  // Слайд 192×108 точек в (100, 100): масштаб 0,1.
  act(() =>
    root!.render(
      createElement("div", { className: "stage", style: { position: "absolute", left: 100, top: 100, margin: 0, width: 192, height: 108 } },
        createElement(Fragment, null, createElement(OffSlideLayer, { svg, objects, size: { width: 1920, height: 1080 } }), createElement(SlideSvg, { svg, className: "stage__slide" }))),
    ),
  );
  await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  const at = await pixels(host);
  expect(at(150, 70), "над слайдом — бледный синий").toSatisfy((c: number[]) => near(c, [193, 209, 227]));
  expect(at(150, 130), "внутри слайда — прежний синий").toSatisfy((c: number[]) => near(c, [77, 142, 218]));
  expect(at(250, 130), "внутри слайда без объекта — белый").toSatisfy((c: number[]) => near(c, [255, 255, 255]));
  expect(at(250, 70), "над слайдом без объекта — серый холст").toSatisfy((c: number[]) => near(c, [232, 231, 230]));
});

it("стрелка доступной «Выровнять» синяя, недоступной «Распределить» — без синего", async () => {
  const host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 300px; height: 40px; padding: 10px; background: #ececec; --system-accent: rgb(0, 122, 255);";
  document.body.append(host);
  root = createRoot(host);
  const button = (label: string, off: boolean) =>
    createElement("button", { className: `popup popup--pulldown push-menu ${off ? "popup--plain popup--off" : ""}` },
      createElement("span", { className: "push-menu__label" }, label), createElement("span", { className: "popup__arrows" }, "⌄"));
  act(() => root!.render(createElement(Fragment, null, button("Выровнять", false), button("Распределить", true))));
  await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  const [align, spread] = [...host.querySelectorAll<HTMLElement>(".popup__arrows")];
  const at = await pixels(host);
  const spot = (el: HTMLElement) => {
    const r = el.getBoundingClientRect();
    return at(r.left + 3, r.top + 3);
  };
  const [r, , b] = spot(align);
  expect(b - r, "синий квадратик у «Выровнять»").toBeGreaterThan(120);
  const [r2, , b2] = spot(spread);
  expect(Math.abs(b2 - r2), "у «Распределить» синего нет").toBeLessThan(20);
});
