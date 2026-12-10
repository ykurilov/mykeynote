// @vitest-environment happy-dom
// Return в поле с числом, как у Keynote 14.5 (кадры k92): число применяется, поле остаётся в фокусе,
// а вся запись в нём выделена — можно сразу набирать следующее значение.
import { act, createElement, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, it } from "vitest";

import { NumberField } from "./controls";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

function Field() {
  const [v, setV] = useState(200);
  return createElement(NumberField, { label: "Ширина", value: v, suffix: "пт", onCommit: setV });
}

it("после Return вся запись в поле выделена, фокус в поле", async () => {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(Field)));
  const input = document.querySelector<HTMLInputElement>("input")!;
  input.focus();
  const setValue = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
  await act(async () => {
    setValue.call(input, "210");
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await act(async () => void input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })));
  expect(input.value).toBe("210 пт");
  expect(document.activeElement).toBe(input);
  expect([input.selectionStart, input.selectionEnd]).toEqual([0, "210 пт".length]);
});

// Кадры k92 (см и ″): поле в фокусе с выделенной записью, щелчок по стрелке — новое число снова выделено целиком.
it("щелчок по стрелке в поле с фокусом оставляет всю запись выделенной", async () => {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(Field)));
  const input = document.querySelector<HTMLInputElement>("input")!;
  input.focus();
  await act(async () => void input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })));
  const up = document.querySelector<HTMLButtonElement>(".stepper button")!;
  const pointer = (type: string) => {
    const e = new PointerEvent(type, { bubbles: true, button: 0 });
    return e;
  };
  await act(async () => void up.dispatchEvent(pointer("pointerdown")));
  await act(async () => void up.dispatchEvent(pointer("pointerup")));
  expect(input.value).toBe("201 пт");
  expect(document.activeElement).toBe(input);
  expect([input.selectionStart, input.selectionEnd]).toEqual([0, "201 пт".length]);
});
