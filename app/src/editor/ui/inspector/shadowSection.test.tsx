// @vitest-environment happy-dom
// «Тень» как у Keynote: четыре вида, ряды «Размывание», «Сдвиг», «Непрозрачность»,
// «Угол:» (у контактной — «Перспектива:»), у искривлённой — «Вогнутая — Выпуклая».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import type { Shadow } from "../../../bindings/Shadow";
import type { SlideObject } from "../../../bindings/SlideObject";
import { keynoteShadow } from "../../logic/shadow";
import { ShadowSection } from "./ShadowSection";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const shape = (shadow?: Shadow): SlideObject =>
  ({
    id: "s",
    frame: { x: 0, y: 0, width: 200, height: 100, rotation: 0 },
    opacity: 1,
    shadow,
    content: { type: "shape", geometry: { type: "rectangle" }, fill: { type: "none" } },
  }) as unknown as SlideObject;

let host: HTMLDivElement;
let root: Root;
let object: SlideObject;
const draw = () => act(() => root.render(createElement(ShadowSection, { object, edit: (_field, f) => void (object = f(object)) })));

beforeEach(() => {
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

const q = <T extends Element>(label: string) => host.querySelector<T>(`[aria-label="${label}"]`)!;
const choose = (kind: string) => {
  const select = q<HTMLSelectElement>("Тень");
  act(() => {
    select.value = kind;
    select.dispatchEvent(new Event("change", { bubbles: true }));
  });
  draw();
};
const type = (label: string, v: string) => {
  const input = q<HTMLInputElement>(label);
  act(() => {
    input.value = v;
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  act(() => {
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  });
  draw();
};
const captions = () => [...host.querySelectorAll(".shadow-row__caption, .insp-row__label, .shadow-row__ends span")].map((e) => e.textContent);

describe("«Тень» как у Keynote", () => {
  it("виды — как в списке Keynote, все доступны", () => {
    object = shape();
    draw();
    const options = [...q<HTMLSelectElement>("Тень").options];
    expect(options.map((o) => o.textContent)).toEqual(["Нет тени", "Тень", "Контактная тень", "Искривленная тень"]);
    expect(options.every((o) => !o.disabled)).toBe(true);
    expect(captions()).toEqual([]);
  });

  it("«Тень»: числа Keynote, угол и сдвиг меняют смещение, непрозрачность — прозрачность цвета", () => {
    object = shape();
    draw();
    choose("drop");
    expect(object.shadow).toEqual(keynoteShadow("drop"));
    expect(captions()).toEqual(["Размывание", "Сдвиг", "Непрозрачность", "Угол:"]);
    expect(q<HTMLInputElement>("Угол тени, градусы").value).toBe("270°");
    type("Угол тени, градусы", "0");
    type("Сдвиг тени, пт", "8");
    expect(object.shadow).toMatchObject({ offsetX: 8, offsetY: 0 });
    type("Непрозрачность тени, %", "25");
    expect(object.shadow?.color).toBe("#00000040");
  });

  it("«Контактная тень»: «Перспектива:» вместо угла; «Искривленная» — бегунок «Вогнутая — Выпуклая» без размывания", () => {
    object = shape(keynoteShadow("drop"));
    draw();
    choose("contact");
    expect(captions()).toEqual(["Размывание", "Сдвиг", "Непрозрачность", "Перспектива:"]);
    type("Перспектива тени", "20");
    expect(object.shadow?.kind).toEqual({ type: "contact", perspective: 20 });
    choose("curved");
    expect(captions()).toEqual(["Вогнутая", "Выпуклая", "Сдвиг", "Непрозрачность", "Угол:"]);
    expect(q<HTMLInputElement>("Кривая тени").value).toBe("-12");
    choose("none");
    expect(object.shadow).toBeUndefined();
  });
});
