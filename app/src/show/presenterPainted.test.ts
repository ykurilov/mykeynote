// @vitest-environment happy-dom
// «В окне» окно докладчика открывается прозрачным и становится видно, когда нарисовало текущий слайд:
// у Keynote 14.5 оно появляется уже с раскладкой (запись 05.12), а у нас ≈0,3 с стояло белым и серым.
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { whenPresenterDrawn } from "./presenterPainted";

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("requestAnimationFrame", (cb: FrameRequestCallback) => setTimeout(() => cb(performance.now()), 16));
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
  document.body.replaceChildren();
});

const flush = () => vi.advanceTimersByTimeAsync(40);

test("сообщает, только когда в окне докладчика нарисован слайд, и через два кадра", async () => {
  const drawn = vi.fn();
  const stop = whenPresenterDrawn(document.body, drawn);
  document.body.innerHTML = `<div class="presenter"><div class="presenter__slide"><div class="presenter__slide-svg"></div></div></div>`;
  await flush();
  expect(drawn).not.toHaveBeenCalled();

  document.querySelector(".presenter__slide-svg")!.append(document.createElementNS("http://www.w3.org/2000/svg", "svg"));
  await vi.advanceTimersByTimeAsync(0);
  expect(drawn).not.toHaveBeenCalled();
  await flush();
  expect(drawn).toHaveBeenCalledTimes(1);

  document.querySelector(".presenter__slide-svg")!.append(document.createElementNS("http://www.w3.org/2000/svg", "svg"));
  await flush();
  expect(drawn).toHaveBeenCalledTimes(1);
  stop();
});

test("слайд уже нарисован к началу слежки — сообщает сразу после двух кадров", async () => {
  document.body.innerHTML = `<div class="presenter__slide-svg"><svg></svg></div>`;
  const drawn = vi.fn();
  whenPresenterDrawn(document.body, drawn);
  await flush();
  expect(drawn).toHaveBeenCalledTimes(1);
});

test("фото слайда раскодированы до сообщения: окно не выходит со слайдом без фото (запись g3 05.12)", async () => {
  const decoded: Array<() => void> = [];
  const sources: string[] = [];
  vi.stubGlobal(
    "Image",
    class {
      src = "";
      decode() {
        sources.push(this.src);
        return new Promise<void>((resolve) => decoded.push(resolve));
      }
    },
  );
  document.body.innerHTML = `<div class="presenter__slide-svg"><svg xmlns="http://www.w3.org/2000/svg"><image href="data:image/png;base64,AA"/></svg></div>`;
  const drawn = vi.fn();
  whenPresenterDrawn(document.body, drawn);
  await flush();
  expect(sources).toEqual(["data:image/png;base64,AA"]);
  expect(drawn).not.toHaveBeenCalled();

  decoded.forEach((resolve) => resolve());
  await flush();
  expect(drawn).toHaveBeenCalledTimes(1);
});
