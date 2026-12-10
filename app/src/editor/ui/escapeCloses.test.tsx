// @vitest-environment happy-dom
// Esc закрывает наши всплывающие окна, как у Keynote: выбор макета (Popover),
// список переходов и сборок (EffectPicker), окно выбора темы — даже когда
// фокус не внутри окна.
import { act, createElement, type ReactElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../editorApi", () => ({ editorApi: { themePreviews: () => new Promise(() => {}), userThemes: async () => [], themes: async () => [], themeCatalog: async () => [] } }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: async () => null }));

import { EffectPickerHost, pickEffect } from "./inspector/EffectPicker";
import { Popover } from "./Popover";
import { ThemeChooser } from "./ThemeChooser";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
const mount = (el: ReactElement) => {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(el));
};
const pressEscapeOutside = () => {
  (document.activeElement as HTMLElement | null)?.blur();
  act(() => {
    document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
  });
};

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

describe("Esc закрывает всплывающие окна", () => {
  it("выбор макета и другие окна под кнопкой", () => {
    const onClose = vi.fn();
    mount(createElement(Popover, { onClose, children: "Макеты" }));
    pressEscapeOutside();
    expect(onClose).toHaveBeenCalled();
  });

  it("список переходов и сборок", () => {
    mount(createElement(EffectPickerHost));
    const button = document.createElement("button");
    document.body.appendChild(button);
    act(() => pickEffect({ currentTarget: button } as never, [{ label: "Растворение", onSelect: () => {} }]));
    expect(document.querySelector(".effect-picker")).not.toBeNull();
    pressEscapeOutside();
    expect(document.querySelector(".effect-picker")).toBeNull();
  });

  it("окно выбора темы", () => {
    const onClose = vi.fn();
    mount(createElement(ThemeChooser, { current: "white", size: { width: 1920, height: 1080 }, onClose }));
    pressEscapeOutside();
    expect(onClose).toHaveBeenCalled();
  });
});
