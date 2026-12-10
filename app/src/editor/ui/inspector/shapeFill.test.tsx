// @vitest-environment happy-dom
// Заливка фигуры и текстового поля, как у Keynote: все шесть пунктов списка работают —
// сложный градиент, картинка и картинка с наложением цвета, как у фона слайда.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { Fill } from "../../../bindings/Fill";
import type { ImageFit } from "../../../bindings/ImageFit";

const pickPath = vi.fn(async () => "/tmp/кот.png" as string | null);
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: () => pickPath() }));
vi.mock("../../../core/api", () => ({ core: { addMedia: vi.fn(async () => ({ media: { id: "m-cat" } })) } }));
vi.mock("../../colorPanel", () => ({ attachColorPanel: () => () => {} }));
vi.mock("../../actions", () => ({ seal: vi.fn(async () => {}), execute: vi.fn(async () => {}), IMAGE_EXTENSIONS: ["png"] }));

import { useDocument } from "../../../core/store";
import { FillControl, fillCss } from "./common";
import { FillDetails } from "./FillEditor";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  pickPath.mockClear();
});

async function mount(fill: Fill) {
  useDocument.setState({ doc: "/tmp/doc.mykey" });
  const onChange = vi.fn();
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(FillControl, { fill, label: "Заливка", onChange })));
  return onChange;
}
const q = <T extends HTMLElement = HTMLElement>(label: string) => document.querySelector(`[aria-label="${label}"]`) as T | null;
async function choose(label: string, value: string) {
  const select = q<HTMLSelectElement>(label)!;
  await act(async () => {
    select.value = value;
    select.dispatchEvent(new Event("change", { bubbles: true }));
  });
}
const solid: Fill = { type: "solid", color: "#4e80ee" };
const image: Fill = { type: "image", media: "m-cat", fit: "cover" };

describe("заливка фигуры, как у Keynote", () => {
  it("все шесть пунктов списка доступны", async () => {
    await mount(solid);
    const options = [...q<HTMLSelectElement>("Заливка")!.options];
    expect(options.map((o) => o.textContent)).toEqual(["Нет", "Заливка цветом", "Заливка градиентом", "Сложная заливка градиентом", "Заливка изображением", "Сложная заливка изображением"]);
    for (const o of options) expect(o.disabled, o.textContent!).toBe(false);
  });

  it("«Заливка изображением» открывает выбор картинки и заполняет ею фигуру", async () => {
    const onChange = await mount(solid);
    await choose("Заливка", "image");
    expect(pickPath).toHaveBeenCalledOnce();
    expect(onChange).toHaveBeenLastCalledWith({ type: "image", media: "m-cat", fit: "cover" }, true);
  });

  it("«Сложная заливка изображением» у картинки добавляет наложение цвета без нового выбора", async () => {
    const onChange = await mount(image);
    await choose("Заливка", "advancedImage");
    expect(pickPath).not.toHaveBeenCalled();
    expect(onChange).toHaveBeenLastCalledWith({ ...image, tint: "#00000080" }, true);
  });

  it("у картинки — способ заполнения, «Выбрать…» и масштаб у мозаики; у сложной — наложение цвета", async () => {
    const onChange = await mount({ ...image, fit: "tile", tint: "#ff000040" });
    expect(q<HTMLSelectElement>("Заливка: масштаб изображения")!.value).toBe("tile");
    expect([...document.querySelectorAll("button")].some((b) => b.textContent === "Выбрать…")).toBe(true);
    expect(q<HTMLInputElement>("Заливка: масштаб")!.disabled).toBe(false);
    expect(q("Заливка: цвет поверх изображения")).not.toBeNull();
    await choose("Заливка: масштаб изображения", "stretch");
    expect(onChange).toHaveBeenLastCalledWith({ ...image, fit: "stretch", tint: "#ff000040" }, true);
  });

  it("шкала «Масштаба» как у Keynote: 0–200 %, 100 % посередине, больше 200 % — бегунок в конце", async () => {
    await mount({ ...image, fit: "tile" });
    const slider = q<HTMLInputElement>("Заливка: масштаб")!;
    expect([slider.min, slider.max, slider.value]).toEqual(["0", "200", "100"]);
    act(() => root?.unmount());
    document.body.innerHTML = "";
    await mount({ ...image, fit: "tile", scale: 4 });
    expect(q<HTMLInputElement>("Заливка: масштаб")!.value).toBe("200");
    expect(q<HTMLInputElement>("Заливка: масштаб, %")!.value).toContain("400");
  });

  it("способы заполнения у фигуры названы как у Keynote: «Заполнить», «Вместить»", async () => {
    await mount(image);
    const labels = [...q<HTMLSelectElement>("Заливка: масштаб изображения")!.options].map((o) => o.textContent);
    expect(labels).toEqual(["Исходный размер", "Растянуть", "Мозаика", "Заполнить", "Вместить"]);
  });

  it("«Масштаб» у картинки виден всегда, но доступен только у «Исходного размера» и «Мозаики»", async () => {
    await mount(image);
    expect(q<HTMLInputElement>("Заливка: масштаб")!.disabled).toBe(true);
    expect(q<HTMLInputElement>("Заливка: масштаб, %")!.disabled).toBe(true);
  });

  it("наложение цвета — образец справа от «Выбрать…», без отдельного поля непрозрачности; выбор цвета в табличке сохраняет прозрачность", async () => {
    const onChange = await mount({ ...image, tint: "#ff000040" });
    const well = q("Заливка: цвет поверх изображения")!;
    const choose = [...document.querySelectorAll("button")].find((b) => b.textContent === "Выбрать…")!;
    expect(well.closest(".bg-image__choose-row")).toBe(choose.closest(".bg-image__choose-row"));
    expect(well.closest(".bg-image__choose-row")).not.toBeNull();
    expect(q("Заливка: непрозрачность цвета")).toBeNull();
    await act(async () => (well as HTMLButtonElement).click());
    const cell = document.querySelector<HTMLButtonElement>(".color-palette__cell")!;
    await act(async () => cell.click());
    expect(onChange).toHaveBeenLastCalledWith({ ...image, tint: cell.getAttribute("aria-label")!.slice(0, 7) + "40" }, false);
  });

  it("«Сложная заливка градиентом» из цвета — две точки и маркер середины, как у Keynote", async () => {
    const onChange = await mount(solid);
    await choose("Заливка", "advancedGradient");
    const f = onChange.mock.lastCall![0] as Extract<Fill, { type: "linearGradient" }>;
    expect(f.type).toBe("linearGradient");
    expect(f.stops).toHaveLength(2);
    expect(f.stops[0]).toMatchObject({ color: "#4e80ee", midpoint: 0.5 });
  });

  it("образец картинки в заголовке «Заливка», как у Keynote, от способа заполнения не зависит", () => {
    const img = (fit: ImageFit): Fill => ({ type: "image", media: "m1", fit });
    const all = (["cover", "contain", "stretch", "original", "tile"] as ImageFit[]).map((f) => fillCss(img(f)));
    expect(new Set(all).size).toBe(1);
    expect(all[0]).toContain("/ cover no-repeat");
  });

  it("радиальный градиент показан как «Сложная заливка градиентом» с её рядом", async () => {
    await mount({ type: "radialGradient", stops: [{ offset: 0, color: "#ffffff" }, { offset: 1, color: "#000000" }] });
    expect(q<HTMLSelectElement>("Заливка")!.value).toBe("advancedGradient");
    expect(q("Заливка: обратить градиент")).not.toBeNull();
  });

  it("у ячейки таблицы, как у Keynote, доступны все шесть пунктов", async () => {
    useDocument.setState({ doc: "/tmp/doc.mykey" });
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(FillControl, { fill: solid, label: "Заливка ячейки", onChange: vi.fn() })));
    expect([...q<HTMLSelectElement>("Заливка ячейки")!.options].filter((o) => o.disabled).map((o) => o.value)).toEqual([]);
  });

  it("у фона слайда прежние названия способов, и «Масштаб» только у «Исходного размера» и «Мозаики»", async () => {
    useDocument.setState({ doc: "/tmp/doc.mykey" });
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(FillDetails, { fill: image, label: "Фон", place: "background", onChange: vi.fn() })));
    const labels = [...q<HTMLSelectElement>("Фон: масштаб изображения")!.options].map((o) => o.textContent);
    expect(labels).toContain("Масштабировать до заполнения");
    expect(q("Фон: масштаб")).toBeNull();
  });
});
