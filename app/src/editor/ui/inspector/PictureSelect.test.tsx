// @vitest-environment happy-dom
// Список с картинками встаёт на целые пиксели: иначе образцы в пунктах
// ложатся между пикселями и края квадратов и штрихов расплываются.
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it } from "vitest";

import { dashOptions } from "./linePictures";
import { PictureSelect } from "./PictureSelect";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

describe("список с картинками", () => {
  it("открывается на целых пикселях, даже если кнопка стоит между ними", () => {
    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);
    act(() => root.render(<PictureSelect value="dash" options={dashOptions} onChange={() => {}} label="Вид линии" width={120.5} />));
    const button = host.querySelector("button")!;
    button.getBoundingClientRect = () => ({ left: 1012.3, top: 400.6, width: 120.5, height: 25.5, right: 1132.8, bottom: 426.1, x: 1012.3, y: 400.6, toJSON: () => ({}) });
    act(() => button.click());
    const menu = document.querySelector<HTMLElement>(".picture-menu")!;
    for (const v of [menu.style.left, menu.style.top, menu.style.minWidth]) expect(Number.isInteger(parseFloat(v)), v).toBe(true);
    act(() => root.unmount());
    host.remove();
  });

  it("список «Со свистом» как у Keynote: первый пункт ложится на кнопку, меню идёт вниз, а не вверх к отмеченному", () => {
    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);
    const options = ["a", "b", "c"].map((v) => ({ value: v, label: v, picture: v }));
    act(() => root.render(<PictureSelect value="c" options={options} onChange={() => {}} label="Направление" width={200} from="first" />));
    const button = host.querySelector("button")!;
    button.getBoundingClientRect = () => ({ left: 1000, top: 400, width: 200, height: 24, right: 1200, bottom: 424, x: 1000, y: 400, toJSON: () => ({}) });
    act(() => button.click());
    // Середина первого пункта (5 + 12 от верха меню) — на середине кнопки (412).
    expect(parseFloat(document.querySelector<HTMLElement>(".picture-menu")!.style.top)).toBe(395);
    act(() => root.unmount());
    host.remove();
  });
});
