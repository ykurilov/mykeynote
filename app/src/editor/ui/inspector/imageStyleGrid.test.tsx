// @vitest-environment happy-dom
// «Стили изображений», как у Keynote: шесть стилей на первой странице, на второй — свои
// стили документа и кнопка «Новый набор параметров стиля»; стрелки и точки страниц.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Command } from "../../../bindings/Command";
import type { ObjectStyle } from "../../../bindings/ObjectStyle";
import type { SlideObject } from "../../../bindings/SlideObject";

const executed: Command[] = [];
vi.mock("../../actions", () => ({
  updateObjects: vi.fn(async () => {}),
  execute: vi.fn(async (c: Command) => void executed.push(c)),
}));
const menus: { label: string; onSelect?: () => void }[][] = [];
vi.mock("../Popover", () => ({
  popupMenu: vi.fn(async (items: { label: string; onSelect?: () => void }[]) => void menus.push(items)),
}));

import { useDocument } from "../../../core/store";
import { imageStyles } from "../../logic/styles";
import { testTheme } from "../../logic/testTheme";
import { StyleGrid } from "./StyleGrid";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const own: ObjectStyle = { fill: { type: "none" }, stroke: { color: "#00ff00", width: 9, dash: "solid" } };
const picture: SlideObject = {
  id: "i",
  frame: { x: 0, y: 0, width: 200, height: 100, rotation: 0 },
  opacity: 1,
  locked: false,
  flipHorizontal: false,
  flipVertical: false,
  lockAspect: true,
  shadow: { color: "#00000080", offsetX: 0, offsetY: 4, blur: 8 },
  content: { type: "image", media: "m", stroke: { color: "#ff0000", width: 5, dash: "solid" } },
} as unknown as SlideObject;

let root: Root | null = null;
beforeEach(() => {
  executed.length = 0;
  menus.length = 0;
});
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

async function mount(imageStylesOfDoc: ObjectStyle[]) {
  useDocument.setState({ doc: null, presentation: { slides: [], theme: { ...testTheme, imageStyles: imageStylesOfDoc } } } as never);
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(StyleGrid, { objects: [picture] })));
}
const q = (label: string) => document.querySelector(`[aria-label="${label}"]`) as HTMLElement | null;
const dots = () => document.querySelectorAll(".style-grid__dot").length;

describe("Стили изображений", () => {
  it("у двух разных тем одинаковые шесть стилей Keynote, свои стили — после них", () => {
    const black = { ...testTheme, id: "black", palette: { ...testTheme.palette, background: "#000000", text: "#ffffff", accents: ["#ff0000"] } };
    expect(imageStyles(black)).toEqual(imageStyles(testTheme));
    expect(imageStyles(testTheme)).toHaveLength(6);
    expect(imageStyles({ ...testTheme, imageStyles: [own] })[6]).toEqual(own);
  });

  it("даже без своих стилей есть вторая страница с кнопкой нового стиля", async () => {
    await mount([]);
    expect(q("Стиль 6")).not.toBeNull();
    expect(q("Новый набор параметров стиля")).toBeNull();
    expect(dots()).toBe(2);
    act(() => q("Следующие стили")!.click());
    expect(q("Стиль 1")).toBeNull();
    expect(q("Новый набор параметров стиля")).not.toBeNull();
  });

  it("на странице с «+» остаток до шести — серые плитки-заглушки, как у Keynote", async () => {
    await mount([own]);
    act(() => q("Следующие стили")!.click());
    const cells = document.querySelectorAll(".style-grid > *");
    expect(cells).toHaveLength(6);
    expect(document.querySelectorAll(".style-grid__blank:not(.style-grid__thumb--new)")).toHaveLength(4);
    expect(q("Новый набор параметров стиля")!.querySelector(".style-grid__thumb--new")).not.toBeNull();
  });

  it("кнопка сохраняет стиль выбранной картинки в документ после своих стилей", async () => {
    await mount([own]);
    act(() => q("Следующие стили")!.click());
    expect(q("Стиль 7")).not.toBeNull();
    await act(async () => q("Новый набор параметров стиля")!.click());
    expect(executed).toEqual([
      { type: "setObjectStyles", grid: "image", own: true, styles: [own, { fill: { type: "none" }, stroke: picture.content.type === "image" ? picture.content.stroke : undefined, shadow: picture.shadow }] },
    ]);
  });

  it("стиль Keynote, как в Keynote, вновь определяется из выбранной картинки", async () => {
    await mount([own]);
    await act(async () => q("Стиль 2")!.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })));
    expect(menus[0].map((m) => m.label)).toEqual(["Применить стиль к изображению", "Вновь определить стиль из выбранного", "Удалить стиль"]);
    await act(async () => menus[0][1].onSelect?.());
    const keynote = imageStyles(testTheme);
    const mine = { fill: { type: "none" }, stroke: picture.content.type === "image" ? picture.content.stroke : undefined, shadow: picture.shadow };
    expect(executed).toEqual([{ type: "setObjectStyles", grid: "image", own: false, styles: [keynote[0], mine, ...keynote.slice(2)] }]);
  });

  it("свой стиль удаляется из контекстного меню", async () => {
    await mount([own]);
    act(() => q("Следующие стили")!.click());
    await act(async () => q("Стиль 7")!.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })));
    // Замер Keynote 30.11: у своего стиля изображения три пункта.
    expect(menus[0].map((m) => m.label)).toEqual(["Применить стиль к изображению", "Вновь определить стиль из выбранного", "Удалить стиль"]);
    await act(async () => menus[0][2].onSelect?.());
    expect(executed).toEqual([{ type: "setObjectStyles", grid: "image", own: true, styles: [] }]);
  });

  it("плитка картинки в пропорциях её рамки, как у Keynote: 2:1 → 57×28,5, вертикальная → 57×45,5", async () => {
    useDocument.setState({ doc: "doc1", presentation: { slides: [], theme: { ...testTheme, imageStyles: [] } } } as never);
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(StyleGrid, { objects: [picture] })));
    const wide = q("Стиль 1")!.querySelector(".style-grid__thumb") as HTMLElement;
    expect([wide.style.width, wide.style.height]).toEqual(["57px", "28.5px"]);
    const tall = { ...picture, frame: { ...picture.frame, width: 100, height: 200 } } as SlideObject;
    await act(async () => root!.render(createElement(StyleGrid, { objects: [tall] })));
    const t = q("Стиль 1")!.querySelector(".style-grid__thumb") as HTMLElement;
    expect([t.style.width, t.style.height]).toEqual(["57px", "45.5px"]);
  });

  it("рамки и выгнутая тень плиток картинки как у Keynote 14.5 (кадр kis4, «Простая белая»): обводка 2 пт — 0,75 px, белые поля 12 пт — 2,5 px, тень у углов 5,5 px", async () => {
    useDocument.setState({ doc: "doc1", presentation: { slides: [], theme: { ...testTheme, imageStyles: [] } } } as never);
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    const land = { ...picture, frame: { ...picture.frame, width: 300, height: 200 } } as SlideObject;
    await act(async () => root!.render(createElement(StyleGrid, { objects: [land] })));
    const thumb = (n: number) => q(`Стиль ${n}`)!.querySelector(".style-grid__thumb") as HTMLElement;
    expect(thumb(4).style.borderWidth).toBe("0.75px");
    expect(thumb(5).style.borderWidth).toBe("0.75px");
    expect(thumb(6).style.borderWidth).toBe("2.5px");
    const curve = thumb(6).querySelector(".style-grid__curved-shadow") as HTMLElement;
    expect(curve).not.toBeNull();
    expect(curve.style.height).toBe("5.5px");
  });

  it("тени плиток картинки как у Keynote 14.5 (кадр kis4): № 3 (20/10 пт вниз) — 1,35 px и размытие 2,4; № 5 (4/2 пт, 300°) — 0,5×0,86 px и 1,7", async () => {
    useDocument.setState({ doc: "doc1", presentation: { slides: [], theme: { ...testTheme, imageStyles: [] } } } as never);
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    const land = { ...picture, frame: { ...picture.frame, width: 300, height: 200 } } as SlideObject;
    await act(async () => root!.render(createElement(StyleGrid, { objects: [land] })));
    const thumb = (n: number) => q(`Стиль ${n}`)!.querySelector(".style-grid__thumb") as HTMLElement;
    expect(thumb(3).style.boxShadow).toContain("0px 1.35px 2.41px");
    expect(thumb(5).style.boxShadow).toContain("0.5px 0.86px 1.71px");
  });

  it("образец в плитке светлее картинки, как у Keynote 14.5 (кадр kis4: гамма 0,81 к цвету слайда), рамка не осветляется", async () => {
    useDocument.setState({ doc: "doc1", presentation: { slides: [], theme: { ...testTheme, imageStyles: [] } } } as never);
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(StyleGrid, { objects: [picture] })));
    const thumb = q("Стиль 4")!.querySelector(".style-grid__thumb") as HTMLElement;
    expect(thumb.style.filter).toBe("");
    const layer = thumb.querySelector(".style-grid__picture") as HTMLElement;
    expect(layer.style.background).toContain('url("');
    expect(layer.style.filter).toBe("url(#style-grid-tile-gamma)");
    const funcs = [...document.querySelectorAll("#style-grid-tile-gamma [exponent]")];
    expect(funcs.map((f) => [f.tagName.toLowerCase(), f.getAttribute("type"), f.getAttribute("exponent")])).toEqual([
      ["fefuncr", "gamma", "0.81"],
      ["fefuncg", "gamma", "0.81"],
      ["fefuncb", "gamma", "0.81"],
    ]);
  });

  it("у фильма плитки «Стили фильма» держат пропорции 16:9, отражение без зазора, тень без белой рамки и выгнутую тень у № 6", async () => {
    const video: SlideObject = {
      id: "v1",
      frame: { x: 0, y: 0, width: 1920, height: 1080, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: true,
      content: { type: "video", media: "vid1", poster: "poster1", volume: 1, startOnClick: true, playAcrossSlides: false, repeat: "none", trimStartMs: 0, description: "" },
    } as unknown as SlideObject;
    useDocument.setState({ doc: "doc1", presentation: { slides: [], theme: { ...testTheme, imageStyles: [] } } } as never);
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(StyleGrid, { objects: [video] })));

    expect(document.querySelector(".style-grid__caption")?.textContent).toBe("Стили фильма");

    // 1. Все шесть образцов сохраняют пропорции 16:9 (57×32,1 для 1–5 и 56×31,5 внутри рамки для № 6)
    const t1 = q("Стиль 1")!.querySelector(".style-grid__thumb") as HTMLElement;
    expect(t1.style.width).toBe("57px");
    expect(parseFloat(t1.style.height)).toBeCloseTo(32.1, 1);
    expect(t1.style.borderStyle).toBe("none");

    // 2. Отражение вплотную к нижнему краю (top: 100%, без зазора)
    const t2 = q("Стиль 2")!.querySelector(".style-grid__thumb") as HTMLElement;
    const refl = t2.querySelector(".style-grid__reflect-clip") as HTMLElement | null;
    expect(refl).not.toBeNull();
    expect(refl!.style.top).toBe("100%");
    expect(t2.querySelector(".style-grid__reflect-img")).not.toBeNull();

    // 3. Тень без белой/прозрачной рамки
    const t3 = q("Стиль 3")!.querySelector(".style-grid__thumb") as HTMLElement;
    expect(t3.style.borderStyle).toBe("none");
    // Тень вниз, как у Keynote («Тень», угол 270°).
    expect(t3.style.boxShadow).toContain(" 1.7px");
    expect(t3.style.boxShadow).not.toContain("-1.7px");

    // 4–5. Чёрная обводка 2 пт и белая 2 пт с тенью
    const t4 = q("Стиль 4")!.querySelector(".style-grid__thumb") as HTMLElement;
    const t5 = q("Стиль 5")!.querySelector(".style-grid__thumb") as HTMLElement;
    expect(t4.style.borderWidth).toBe("1.5px");
    expect(t5.style.borderWidth).toBe("1.5px");

    // 6. Белая рамка 5 px вокруг 56×31,5 и выгнутая тень снизу
    const t6 = q("Стиль 6")!.querySelector(".style-grid__thumb") as HTMLElement;
    expect(t6.style.width).toBe("56px");
    expect(t6.style.borderWidth).toBe("5px");
    expect(t6.style.boxSizing).toBe("content-box");
    expect(t6.querySelector(".style-grid__curved-shadow")).not.toBeNull();

    // Контекстное меню фильма говорит «Применить стиль к фильму»
    await act(async () => q("Стиль 2")!.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })));
    expect(menus[0][0].label).toBe("Применить стиль к фильму");
  });
});
