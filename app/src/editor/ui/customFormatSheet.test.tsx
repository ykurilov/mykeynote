// @vitest-environment happy-dom
// Окно «Пользовательский формат»: плашка добавляется щелчком, свой текст вписывается в поле,
// «OK» отдаёт формат с плашками по порядку, образец считает ядро.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../editorApi", () => ({ editorApi: { formatPreview: async (_f: unknown, raw: string) => `образец ${raw}` } }));

import { newCustomFormat } from "../logic/customFormat";
import { CustomFormatSheet } from "./inspector/CustomFormatSheet";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

const q = <T extends Element>(sel: string) => document.body.querySelector<T>(sel)!;
const type = (input: HTMLInputElement, value: string) => {
  const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
  set.call(input, value);
  input.dispatchEvent(new Event("input", { bubbles: true }));
};

describe("окно «Пользовательский формат»", () => {
  it("десятичные после целого, свой текст в конце, «OK» отдаёт формат", async () => {
    const onOk = vi.fn();
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(CustomFormatSheet, { initial: newCustomFormat("number"), currency: "₽", onOk, onClose: () => {} })));
    expect(q(".custom-format__preview").textContent).toBe("образец 1234");
    await act(async () => q<HTMLButtonElement>('[aria-label="Добавить: Десятичные знаки"]').click());
    await act(async () => type(q<HTMLInputElement>('[aria-label="Свой текст"]'), " шт."));
    await act(async () => q<HTMLFormElement>(".custom-format").requestSubmit());
    expect(onOk).toHaveBeenCalledWith({
      type: "custom",
      name: "Пользовательский формат",
      kind: "number",
      tokens: [{ type: "integer", thousands: true, digits: 1 }, { type: "decimals", places: 2, zeros: false }, { type: "literal", text: " шт." }],
    });
  });

  it("тип «Текст» меняет набор плашек", async () => {
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(CustomFormatSheet, { initial: newCustomFormat("number"), currency: "₽", onOk: () => {}, onClose: () => {} })));
    const kind = q<HTMLSelectElement>('[aria-label="Тип"]');
    await act(async () => {
      kind.value = "text";
      kind.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect([...document.body.querySelectorAll(".custom-format__pal-row > span")].map((e) => e.textContent)).toEqual(["Текст:", "Пробел:"]);
    expect(q(".custom-format__field .custom-format__chip").textContent).toBe("Текст");
  });
});
