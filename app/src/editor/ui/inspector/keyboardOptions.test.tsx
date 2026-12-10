// @vitest-environment happy-dom
// «Клавиатура» в панели «Анимация»: у списка направления «»» перед подписью, как у Keynote.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../../actions", () => ({ execute: () => Promise.resolve(), seal: () => undefined, previewBuilds: () => undefined }));

import { KeyboardOptions } from "./AnimatePanel";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
async function mount(order: "forward" | "backward") {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(KeyboardOptions, { effect: { type: "keyboard", order, cursor: true }, word: "", onChange: () => undefined })));
}
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

describe("«Клавиатура»: список направления", () => {
  it("«Вперед» — двойная стрелка вправо перед подписью", async () => {
    await mount("forward");
    const face = document.querySelector(".popup__face .keyboard-order");
    expect(face?.textContent).toBe("Вперед");
    expect(face?.querySelector("svg path")?.getAttribute("d")).toBe("M1.5 1l4 4-4 4M6.5 1l4 4-4 4");
  });

  it("«Назад» — двойная стрелка влево", async () => {
    await mount("backward");
    const face = document.querySelector(".popup__face .keyboard-order");
    expect(face?.textContent).toBe("Назад");
    expect(face?.querySelector("svg path")?.getAttribute("d")).toBe("M5.5 1 1.5 5l4 4M10.5 1l-4 4 4 4");
  });
});
