// @vitest-environment happy-dom
import { expect, it } from "vitest";

import { trackKeyboardFocus } from "./keyboardFocus";

it("клавиша включает кольцо фокуса, нажатие мышью — снимает", () => {
  trackKeyboardFocus();
  const root = document.documentElement;
  expect("keyboard" in root.dataset).toBe(false);
  document.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab" }));
  expect("keyboard" in root.dataset).toBe(true);
  document.dispatchEvent(new Event("pointerdown"));
  expect("keyboard" in root.dataset).toBe(false);
  document.dispatchEvent(new KeyboardEvent("keydown", { key: "z", metaKey: true }));
  expect("keyboard" in root.dataset).toBe(false);
});
