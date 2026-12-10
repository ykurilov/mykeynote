// @vitest-environment happy-dom
// Окно показа не засыпает: без перерисовок WebKit на загруженном Mac выводит первый кадр перехода с опозданием до секунды.
import { expect, it, vi } from "vitest";
import { keepShowAwake } from "./keepAwake";

it("точка в углу меняется каждый кадр, пока показ открыт, и исчезает после остановки", () => {
  const frames: FrameRequestCallback[] = [];
  vi.stubGlobal("requestAnimationFrame", (cb: FrameRequestCallback) => frames.push(cb));
  vi.stubGlobal("cancelAnimationFrame", () => frames.splice(0));
  const stop = keepShowAwake(document);
  const dot = document.body.lastElementChild as HTMLElement;
  expect(dot.style.pointerEvents).toBe("none");
  expect([dot.style.width, dot.style.height]).toEqual(["1px", "1px"]);
  const seen = new Set<string>();
  for (let i = 0; i < 4; i++) {
    frames.shift()!(i * 16);
    seen.add(dot.style.opacity);
  }
  expect(seen.size).toBe(2);
  stop();
  expect(dot.isConnected).toBe(false);
  expect(frames).toHaveLength(0);
  vi.unstubAllGlobals();
});
