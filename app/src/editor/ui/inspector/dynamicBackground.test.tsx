// @vitest-environment happy-dom
// Панель «Динамический»: образцы — картинки нашего рендера, щелчок ставит образец,
// «Просмотр движения» останавливает фон на холсте.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { DynamicFill } from "../../logic/dynamicBackground";

const fill = (style: "blur" | "mountains", a: string, b: string): DynamicFill => ({
  type: "dynamic",
  style,
  stops: [
    { offset: 0, color: a },
    { offset: 1, color: b },
  ],
  angle: 33.7,
  scale: 1.42,
  speed: 41.57,
});
const presets = [
  { id: "rainbow", name: "Радуга", fill: fill("blur", "#6ff0fc", "#b42ef6"), svg: '<svg data-id="rainbow"></svg>' },
  { id: "blueMountains", name: "Синие горы", fill: fill("mountains", "#0b0b12", "#0c0c78"), svg: '<svg data-id="blueMountains"></svg>' },
];
const dynamicBackgrounds = vi.fn(async () => presets);
vi.mock("../../../core/api", () => ({ core: { dynamicBackgrounds: () => dynamicBackgrounds() } }));

import { useEditor } from "../../editorState";
import { DynamicBackground } from "./DynamicBackground";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  useEditor.setState({ motionPreview: true });
});

async function mount(current: DynamicFill, onChange = vi.fn()) {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(DynamicBackground, { fill: current, onChange })));
  return onChange;
}

describe("панель «Динамический»", () => {
  it("образцы — картинки ядра с названиями Keynote; текущий отмечен", async () => {
    await mount({ ...presets[0].fill, speed: 10 });
    const items = [...document.querySelectorAll(".dyn-presets__item")];
    expect(items.map((b) => b.getAttribute("aria-label"))).toEqual(["Радуга", "Синие горы"]);
    expect(items.map((b) => b.querySelector("svg")?.getAttribute("data-id"))).toEqual(["rainbow", "blueMountains"]);
    expect(items.map((b) => b.getAttribute("aria-pressed"))).toEqual(["true", "false"]);
  });

  it("щелчок по образцу ставит его фоном одним шагом отмены", async () => {
    const onChange = await mount(presets[0].fill);
    act(() => (document.querySelector('[aria-label="Синие горы"]') as HTMLButtonElement).click());
    expect(onChange).toHaveBeenCalledWith(presets[1].fill, true);
  });

  it("цвета — по колодцу на точку, угол и числа как в Keynote", async () => {
    await mount(presets[0].fill);
    expect(document.querySelectorAll(".dyn-colors__well").length).toBe(2);
    const angle = document.querySelector('[aria-label="Динамический фон: угол, градусы"]') as HTMLInputElement;
    expect(angle.value).toBe("33,7°");
    expect((document.querySelector('[aria-label="Динамический фон: скорость, число"]') as HTMLInputElement).value).toBe("41,57");
  });

  // Полоса и колодцы шириной 200 пт от x = 0: место точки = x / 200.
  const fakeRect = () => {
    for (const el of document.querySelectorAll<HTMLElement>(".dyn-colors__bar, .dyn-colors__wells"))
      el.getBoundingClientRect = () => ({ left: 0, top: 0, right: 200, bottom: 20, width: 200, height: 20, x: 0, y: 0, toJSON: () => ({}) }) as DOMRect;
  };
  const pointer = (el: Element, type: string, x: number, y = 0) =>
    el.dispatchEvent(new PointerEvent(type, { bubbles: true, clientX: x, clientY: y, buttons: type === "pointerup" ? 0 : 1, pointerId: 1 }));
  const three = (): DynamicFill => ({ ...presets[0].fill, stops: [{ offset: 0, color: "#000000" }, { offset: 0.5, color: "#808080" }, { offset: 1, color: "#ffffff" }] });

  it("щелчок по полосе цветов добавляет точку цветом полосы в этом месте", async () => {
    const onChange = await mount(presets[0].fill);
    fakeRect();
    act(() => pointer(document.querySelector(".dyn-colors__bar")!, "pointerdown", 50));
    const [next, final] = onChange.mock.calls.at(-1)!;
    expect(final).toBe(true);
    expect(next.stops.map((s: { offset: number }) => s.offset)).toEqual([0, 0.25, 1]);
  });

  it("точку цвета тянут вдоль полосы; отпустили — один шаг отмены", async () => {
    const onChange = await mount(three());
    fakeRect();
    const pin = document.querySelectorAll(".dyn-colors__well")[1];
    act(() => pointer(pin, "pointerdown", 100));
    act(() => pointer(pin, "pointermove", 150));
    expect(onChange.mock.calls.at(-1)![0].stops.map((s: { offset: number }) => s.offset)).toEqual([0, 0.75, 1]);
    expect(onChange.mock.calls.at(-1)![1]).toBe(false);
    act(() => pointer(pin, "pointerup", 150));
    expect(onChange.mock.calls.at(-1)![1]).toBe(true);
  });

  it("точку стаскивают вниз с полосы — она убирается, как в Keynote", async () => {
    const onChange = await mount(three());
    fakeRect();
    const pin = document.querySelectorAll(".dyn-colors__well")[1];
    act(() => pointer(pin, "pointerdown", 100, 0));
    act(() => pointer(pin, "pointermove", 100, 40));
    act(() => pointer(pin, "pointerup", 100, 40));
    const [next, final] = onChange.mock.calls.at(-1)!;
    expect(final).toBe(true);
    expect(next.stops.map((s: { color: string }) => s.color)).toEqual(["#000000", "#ffffff"]);
  });

  it("Delete на точке убирает её; две последние точки остаются", async () => {
    const onChange = await mount(three());
    const key = (el: Element) => el.dispatchEvent(new KeyboardEvent("keydown", { key: "Delete", bubbles: true }));
    act(() => key(document.querySelectorAll(".dyn-colors__well")[0]));
    expect(onChange.mock.calls.at(-1)![0].stops.length).toBe(2);
    act(() => root?.unmount());
    const two = await mount(presets[0].fill);
    act(() => key(document.querySelectorAll(".dyn-colors__well")[0]));
    expect(two).not.toHaveBeenCalled();
  });

  it("«Просмотр движения» выключает движение фона на холсте", async () => {
    await mount(presets[0].fill);
    const toggle = document.querySelector('[aria-label="Просмотр движения"]') as HTMLInputElement;
    expect(toggle.checked).toBe(true);
    act(() => toggle.click());
    expect(useEditor.getState().motionPreview).toBe(false);
  });
});
