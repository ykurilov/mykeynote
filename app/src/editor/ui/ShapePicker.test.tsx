// @vitest-environment happy-dom
// Окно кнопки «Фигура»: разделы слева, поиск сверху с подписями найденного, перо.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ShapePicker } from "./ShapePicker";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
const onPick = vi.fn();
const onPen = vi.fn();
const mount = () => {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(createElement(ShapePicker, { onPick, onPen })));
};
const items = () => [...document.querySelectorAll<HTMLButtonElement>(".shape-picker__item")].map((b) => b.title);
const type = (text: string) => {
  const input = document.querySelector<HTMLInputElement>(".shape-picker__search")!;
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, text);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
};

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  onPick.mockClear();
  onPen.mockClear();
});

describe("окно «Фигура»", () => {
  it("открывается на «Основных»; щелчок по разделу показывает его фигуры", () => {
    mount();
    expect(items()[0]).toBe("Линия");
    expect(items()).toHaveLength(15);
    const geo = [...document.querySelectorAll<HTMLElement>(".shape-picker__category")].find((c) => c.textContent === "Геометрия")!;
    act(() => geo.click());
    expect(geo.getAttribute("aria-selected")).toBe("true");
    expect(items()).toContain("Куб");
  });

  it("после «Животных» (там два «Муравья») «Символы» начинаются с первой фигуры раздела, без чужих", () => {
    mount();
    const open = (name: string) => act(() => [...document.querySelectorAll<HTMLElement>(".shape-picker__category")].find((c) => c.textContent === name)!.click());
    open("Животные");
    open("Символы");
    expect(items()[0]).toBe("Конец");
    expect(items()).toHaveLength(182);
  });

  it("поиск показывает найденные с подписями; без совпадений — пусто, как у Keynote", () => {
    mount();
    type("конус 1");
    expect(items().map((s) => s.replace(/\u00a0/g, " "))).toEqual(["Конус 1"]);
    type("ццццц");
    expect(items()).toEqual([]);
    expect(document.querySelector(".shape-picker__grid")?.textContent).toBe("");
    type("кот");
    expect([...document.querySelectorAll(".shape-picker__caption")].map((c) => c.textContent)).toEqual(["Кот", "Кот", "Котел"]);
  });

  it("крестик в поле поиска, как у Keynote: только с текстом, очищает и возвращает раздел", () => {
    mount();
    const clear = () => document.querySelector<HTMLButtonElement>(".shape-picker__clear");
    expect(clear()).toBeNull();
    type("кот");
    expect(clear()).not.toBeNull();
    act(() => clear()!.click());
    expect(document.querySelector<HTMLInputElement>(".shape-picker__search")!.value).toBe("");
    expect(document.activeElement).toBe(document.querySelector(".shape-picker__search"));
    expect(clear()).toBeNull();
    expect(items()).toContain("Двойная стрелка");
  });

  it("щелчок по фигуре вставляет её, перо — включает перо", () => {
    mount();
    act(() => document.querySelector<HTMLButtonElement>('.shape-picker__item[title="Двойная стрелка"]')!.click());
    expect(onPick).toHaveBeenCalledWith(expect.objectContaining({ name: "Двойная стрелка", kind: "doubleArrow" }));
    act(() => document.querySelector<HTMLButtonElement>(".shape-picker__pen")!.click());
    expect(onPen).toHaveBeenCalled();
  });
});

describe("«Мои фигуры» в окне «Фигура»", () => {
  const star = {
    id: "u1",
    name: "Красная звезда",
    object: { content: { type: "shape", geometry: { type: "star", points: 5, innerRatio: 0.38 }, fill: { type: "solid", color: "#c80000" } }, frame: { x: 0, y: 0, width: 300, height: 200 } },
  } as never;
  const mine = (list: unknown[]) => ({ list: vi.fn(async () => list as never), insert: vi.fn(), rename: vi.fn(async () => {}), remove: vi.fn(async () => {}) });
  const mountMine = async (api: ReturnType<typeof mine>) => {
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(ShapePicker, { onPick, onPen, mine: api })));
  };
  const categories = () => [...document.querySelectorAll(".shape-picker__category")].map((c) => c.textContent);

  it("пустой раздел не показывается, как у Keynote", async () => {
    await mountMine(mine([]));
    expect(categories()).not.toContain("Мои фигуры");
  });

  it("раздел последним; щелчок по фигуре вставляет её", async () => {
    const api = mine([star]);
    await mountMine(api);
    expect(categories().at(-1)).toBe("Мои фигуры");
    const cat = [...document.querySelectorAll<HTMLElement>(".shape-picker__category")].at(-1)!;
    act(() => cat.click());
    expect(items()).toEqual(["Красная звезда"]);
    act(() => document.querySelector<HTMLButtonElement>(".shape-picker__item")!.click());
    expect(api.insert).toHaveBeenCalledWith("u1");
    expect(onPick).not.toHaveBeenCalled();
  });

  it("поиск находит и свои фигуры по имени", async () => {
    await mountMine(mine([star]));
    type("красная");
    expect(items()).toContain("Красная звезда");
  });
});
