// Смена масштаба держит на месте точку слайда в середине видимой области, как Keynote,
// даже когда браузер уже подрезал прокрутку под уменьшившийся слайд.
import { afterEach, expect, test } from "vitest";
import { createElement, useRef } from "react";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import { useZoomKeepsCentre } from "./useZoomKeepsCentre";

const SLIDE = { width: 1920, height: 1080 };
let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
});

function Canvas({ scale }: { scale: number }) {
  const ref = useRef<HTMLDivElement>(null);
  const onScroll = useZoomKeepsCentre(ref, scale, SLIDE);
  return createElement(
    "div",
    { ref, onScroll, "data-testid": "canvas", style: { width: 400, height: 300, overflow: "auto" } },
    createElement("div", { style: { width: SLIDE.width * scale, height: SLIDE.height * scale } }),
  );
}

function render(scale: number) {
  flushSync(() => root!.render(createElement(Canvas, { scale })));
  return document.querySelector<HTMLDivElement>('[data-testid="canvas"]')!;
}

test("уменьшение у правого края: середина остаётся той же точкой слайда", async () => {
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  const el = render(1);
  el.scrollLeft = 1400;
  el.scrollTop = 700;
  await new Promise((r) => requestAnimationFrame(() => r(null)));
  render(0.75);
  // Точка в середине: (1400 + 200) / 1 = 1600 → 1600 × 0,75 − 200 = 1000; по высоте (700 + 150) × 0,75 − 150 = 487,5.
  expect(el.scrollLeft).toBeCloseTo(1000, 0);
  expect(Math.abs(el.scrollTop - 487.5)).toBeLessThanOrEqual(1);
});
