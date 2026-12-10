// Раскладка панели «Переходы» в браузере: у Keynote (замер K108) строки ниже поля направления стоят одинаково
// у «Со свистом» (список с картинками) и у «Отражения» (обычный список): «Начать переход» — на 79 px ниже поля направления.
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { act } from "react";

vi.mock("../../actions", () => ({ execute: () => Promise.resolve(), seal: () => undefined, previewBuilds: () => undefined, previewTransition: () => undefined }));

import "../../../styles.css";
import "../../editor.css";
import { useDocument } from "../../../core/store";
import { testTheme } from "../../logic/testTheme";
import type { TransitionEffect } from "../../../bindings/TransitionEffect";
import { AnimatePanel } from "./AnimatePanel";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  host?.remove();
  host = null;
});

function layout(effect: TransitionEffect) {
  useDocument.setState({
    doc: "doc1",
    currentSlide: "s1",
    presentation: { slides: [{ id: "s1", objects: [], transition: { effect, durationMs: 1000, trigger: { type: "onClick" } } }], theme: { ...testTheme, imageStyles: [] } },
  } as never);
  host = document.createElement("div");
  host.className = "inspector";
  host.style.cssText = "width: 270px; background: #f1f0f0;";
  document.body.append(host);
  root = createRoot(host);
  act(() => root!.render(<AnimatePanel />));
  const direction = host.querySelector('[aria-label="Направление перехода"]')!;
  const field = direction.tagName === "SELECT" ? direction.parentElement! : direction;
  const label = (text: string) => [...host!.querySelectorAll(".trans-start__label")].find((e) => e.textContent === text)!.getBoundingClientRect().top;
  const top = field.getBoundingClientRect().top;
  const out = { start: label("Начать переход") - top, delay: label("Задержка") - top };
  act(() => root?.unmount());
  root = null;
  host.remove();
  host = null;
  return out;
}

test("«Со свистом» и «Отражение»: «Начать переход» и «Задержка» на одной высоте под полем направления", () => {
  const swoosh = layout({ type: "swoosh", direction: "left" });
  const reflection = layout({ type: "reflection", direction: "left" });
  console.log("LAYOUT", JSON.stringify({ swoosh, reflection }));
  expect(swoosh.start).toBeCloseTo(reflection.start, 0);
  expect(swoosh.delay).toBeCloseTo(reflection.delay, 0);
});
