// @vitest-environment happy-dom
// Ряды градиента, как у Keynote: «Заливка градиентом» (два цвета, обмен, «Угол:», ↓ →, поле угла)
// и «Сложная заливка градиентом» (точки под полосой, линейный/радиальный значками, обмен, угол).
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { Fill } from "../../../bindings/Fill";

const attachColorPanel = vi.fn((_hex: string, _pick: (c: string) => void) => () => {});
vi.mock("../../colorPanel", () => ({ attachColorPanel: (hex: string, pick: (c: string) => void) => attachColorPanel(hex, pick) }));
vi.mock("../../actions", () => ({ seal: vi.fn(async () => {}) }));

import { AdvancedGradient, type AdvancedGradientFill } from "./AdvancedGradient";
import { GradientLine } from "./GradientLine";
import { FillControl } from "./common";
import { fillForKind, fillKindOf } from "./FillEditor";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  attachColorPanel.mockClear();
});

async function mount(el: ReturnType<typeof createElement>) {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(el));
}
const q = (label: string) => document.querySelector(`[aria-label="${label}"]`) as HTMLElement | null;
const two: Extract<Fill, { type: "linearGradient" }> = {
  type: "linearGradient",
  angle: 90,
  stops: [
    { offset: 0, color: "#66bbff" },
    { offset: 1, color: "#2266aa" },
  ],
};

describe("ряд «Заливка градиентом»", () => {
  it("угол — в градусах Keynote: 90° модели — это 270° (сверху вниз)", async () => {
    await mount(createElement(GradientLine, { fill: two, label: "Фон", onChange: vi.fn() }));
    expect((q("Фон: угол градиента") as HTMLInputElement).value).toBe("270°");
    expect(q("Фон: угол")?.getAttribute("aria-valuenow")).toBe("270");
  });

  it("кнопки — значки, а не буквы; обмен меняет цвета местами одним шагом", async () => {
    const onChange = vi.fn();
    await mount(createElement(GradientLine, { fill: two, label: "Фон", onChange }));
    for (const name of ["Фон: обмен цветами", "Фон: сверху вниз", "Фон: слева направо"]) {
      expect(q(name)?.querySelector("svg"), name).not.toBeNull();
      expect(q(name)?.textContent).toBe("");
    }
    act(() => q("Фон: обмен цветами")!.click());
    expect(onChange).toHaveBeenLastCalledWith({ ...two, stops: [{ offset: 0, color: "#2266aa" }, { offset: 1, color: "#66bbff" }] }, true);
    act(() => q("Фон: слева направо")!.click());
    expect(onChange).toHaveBeenLastCalledWith({ ...two, angle: 0 }, true);
  });

  it("у фигуры тот же ряд, что у фона слайда", async () => {
    await mount(createElement(FillControl, { fill: two, label: "Заливка", onChange: vi.fn() }));
    expect(q("Заливка: обмен цветами")).not.toBeNull();
    expect((q("Заливка: угол градиента") as HTMLInputElement).value).toBe("270°");
  });
});

describe("ряд «Сложная заливка градиентом»", () => {
  const three: AdvancedGradientFill = { ...two, stops: [two.stops[0], { offset: 0.5, color: "#ffffff" }, two.stops[1]] };

  it("как у Keynote: нет «−» и поля места точки; вид, обмен и угол — значками", async () => {
    await mount(createElement(AdvancedGradient, { fill: three, label: "Фон", onChange: vi.fn() }));
    expect(q("Фон: убрать точку")).toBeNull();
    expect(q("Фон: место точки")).toBeNull();
    for (const name of ["Линейный", "Радиальный", "Фон: обратить градиент"]) {
      const b = document.querySelector(`[title="${name}"], [aria-label="${name}"]`);
      expect(b?.querySelector("svg"), name).not.toBeNull();
    }
    expect(q("Фон: угол")).not.toBeNull();
    expect((q("Фон: угол градиента") as HTMLInputElement).value).toBe("270°");
  });

  it("щелчок по точке открывает «Цвета» с её цветом; выбранный цвет ставится точке", async () => {
    const onChange = vi.fn();
    await mount(createElement(AdvancedGradient, { fill: three, label: "Фон", onChange }));
    act(() => q("Фон: точка 2")!.click());
    expect(attachColorPanel).toHaveBeenCalledWith("#ffffff", expect.any(Function));
    act(() => attachColorPanel.mock.calls[0][1]("#ff0000"));
    expect(onChange).toHaveBeenLastCalledWith({ ...three, stops: [three.stops[0], { offset: 0.5, color: "#ff0000" }, three.stops[2]] }, false);
  });

  it("Delete убирает выбранную точку; две последние остаются", async () => {
    const onChange = vi.fn();
    await mount(createElement(AdvancedGradient, { fill: three, label: "Фон", onChange }));
    const stop = q("Фон: точка 2")!;
    act(() => stop.dispatchEvent(new KeyboardEvent("keydown", { key: "Delete", bubbles: true })));
    // Две точки остаются сложным градиентом: у первой — маркер середины.
    expect(onChange).toHaveBeenLastCalledWith({ ...three, stops: [{ ...three.stops[0], midpoint: 0.5 }, three.stops[2]] }, true);
    onChange.mockClear();
    act(() => root?.unmount());
    document.body.innerHTML = "";
    await mount(createElement(AdvancedGradient, { fill: two, label: "Фон", onChange }));
    act(() => q("Фон: точка 1")!.dispatchEvent(new KeyboardEvent("keydown", { key: "Backspace", bubbles: true })));
    expect(onChange).not.toHaveBeenCalled();
  });

  it("как у Keynote: над полосой маркер середины между соседними точками", async () => {
    const twoAdv: AdvancedGradientFill = { ...two, stops: [{ ...two.stops[0], midpoint: 0.3 }, two.stops[1]] };
    await mount(createElement(AdvancedGradient, { fill: twoAdv, label: "Фон", onChange: vi.fn() }));
    expect(q("Фон: середина 1")?.style.left).toBe("30%");
    expect(q("Фон: середина 2")).toBeNull();
    act(() => root?.unmount());
    document.body.innerHTML = "";
    await mount(createElement(AdvancedGradient, { fill: three, label: "Фон", onChange: vi.fn() }));
    expect(q("Фон: середина 1")?.style.left).toBe("25%");
    expect(q("Фон: середина 2")?.style.left).toBe("75%");
  });

  it("как у Keynote: пока по точке не щёлкнули, ни одна не выделена", async () => {
    await mount(createElement(AdvancedGradient, { fill: three, label: "Фон", onChange: vi.fn() }));
    expect(document.querySelectorAll(".adv-gradient__stop--on")).toHaveLength(0);
    const stop = q("Фон: точка 2")!;
    stop.setPointerCapture = () => {};
    act(() => stop.dispatchEvent(new PointerEvent("pointerdown", { clientX: 50, clientY: 0, buttons: 1, bubbles: true })));
    expect(stop.classList.contains("adv-gradient__stop--on")).toBe(true);
    expect(document.querySelectorAll(".adv-gradient__stop--on")).toHaveLength(1);
  });

  it("маркер середины перетаскивается внутри отрезка", async () => {
    const onChange = vi.fn();
    const twoAdv: AdvancedGradientFill = { ...two, stops: [{ ...two.stops[0], midpoint: 0.5 }, two.stops[1]] };
    await mount(createElement(AdvancedGradient, { fill: twoAdv, label: "Фон", onChange }));
    const bar = q("Фон: полоса градиента")!;
    bar.getBoundingClientRect = () => ({ left: 0, top: 0, width: 100, height: 20, right: 100, bottom: 20, x: 0, y: 0, toJSON: () => ({}) });
    const mid = q("Фон: середина 1")!;
    mid.setPointerCapture = () => {};
    act(() => mid.dispatchEvent(new PointerEvent("pointerdown", { clientX: 50, clientY: 0, buttons: 1, bubbles: true })));
    act(() => mid.dispatchEvent(new PointerEvent("pointermove", { clientX: 20, clientY: 0, buttons: 1, bubbles: true })));
    expect(onChange).toHaveBeenLastCalledWith({ ...twoAdv, stops: [{ ...two.stops[0], midpoint: 0.2 }, two.stops[1]] }, false);
    act(() => mid.dispatchEvent(new PointerEvent("pointerup", { clientX: 20, clientY: 0, bubbles: true })));
    expect(onChange).toHaveBeenLastCalledWith(expect.anything(), true);
    expect(onChange).not.toHaveBeenCalledWith(expect.objectContaining({ stops: expect.arrayContaining([expect.objectContaining({ offset: 0.2 })]) }), expect.anything());
  });

  it("обращение зеркалит маркер середины", async () => {
    const onChange = vi.fn();
    const twoAdv: AdvancedGradientFill = { ...two, stops: [{ ...two.stops[0], midpoint: 0.3 }, two.stops[1]] };
    await mount(createElement(AdvancedGradient, { fill: twoAdv, label: "Фон", onChange }));
    act(() => q("Фон: обратить градиент")!.click());
    expect(onChange).toHaveBeenLastCalledWith({ ...twoAdv, stops: [{ offset: 0, color: "#2266aa", midpoint: 0.7 }, { offset: 1, color: "#66bbff" }] }, true);
  });
});

describe("сложный градиент на двух точках, как у Keynote", () => {
  it("выбор «Сложной заливки градиентом» не добавляет точку, а ставит маркер середины", async () => {
    const adv = await fillForKind(two, "advancedGradient");
    expect(adv).toEqual({ ...two, stops: [{ ...two.stops[0], midpoint: 0.5 }, two.stops[1]] });
    expect(fillKindOf(adv!)).toBe("advancedGradient");
    expect(fillKindOf(two)).toBe("gradient");
  });

  it("из цвета — две точки с маркером; обратно в простой — без маркеров", async () => {
    const adv = await fillForKind({ type: "solid", color: "#ff0000" }, "advancedGradient");
    expect(adv?.type === "linearGradient" && adv.stops.length).toBe(2);
    expect(fillKindOf(adv!)).toBe("advancedGradient");
    const plain = await fillForKind(adv!, "gradient");
    expect(fillKindOf(plain!)).toBe("gradient");
    expect(plain?.type === "linearGradient" && plain.stops.every((s) => s.midpoint === undefined)).toBe(true);
  });
});
