// @vitest-environment happy-dom
// Ряд переключателей: подсказка — `label`, имя для чтения с экрана — `ariaLabel`, если задано
// (кнопки отступа у абзаца справа налево: подсказка по месту, как у Keynote, имя — по действию).
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it } from "vitest";

import { ToggleGroup } from "./controls";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

describe("ToggleGroup", () => {
  it("подсказка остаётся по месту, имя для чтения — по действию", () => {
    const host = document.body.appendChild(document.createElement("div"));
    root = createRoot(host);
    const noop = () => {};
    act(() =>
      root!.render(
        createElement(ToggleGroup, {
          label: "Отступ",
          items: [
            { label: "Уменьшить отступ (⇧Tab)", ariaLabel: "Увеличить отступ (Tab)", on: false, onChange: noop, icon: null },
            { label: "Ж", on: false, onChange: noop, icon: null },
          ],
        }),
      ),
    );
    const [left, plain] = Array.from(host.querySelectorAll("button"));
    expect(left.title).toBe("Уменьшить отступ (⇧Tab)");
    expect(left.getAttribute("aria-label")).toBe("Увеличить отступ (Tab)");
    expect(plain.getAttribute("aria-label")).toBe("Ж");
  });
});
