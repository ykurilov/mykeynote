// Часы съёмки фильма в настоящем движке: время страницы идёт только по команде,
// поэтому кадр в момент t один и тот же при любой скорости машины.
import { afterEach, expect, it } from "vitest";
import { installVirtualClock } from "./virtualClock";

afterEach(() => {
  document.body.innerHTML = "";
});

function page(): Window & typeof globalThis {
  const frame = document.createElement("iframe");
  document.body.append(frame);
  return frame.contentWindow as Window & typeof globalThis;
}

it("анимация стоит в точности на моменте часов, сколько бы настоящего времени ни прошло", async () => {
  const win = page();
  const clock = installVirtualClock(win);
  const box = win.document.createElement("div");
  win.document.body.append(box);
  box.animate([{ transform: "translateX(0px)" }, { transform: "translateX(800px)" }], { duration: 1000, delay: 200, fill: "both" });
  const x = () => new win.DOMMatrix(win.getComputedStyle(box).transform).m41;
  await clock.advanceTo(200);
  expect(x()).toBeCloseTo(0, 3);
  await new Promise((r) => setTimeout(r, 120));
  await clock.advanceTo(450);
  expect(x()).toBeCloseTo(200, 3);
  await clock.advanceTo(1200);
  expect(x()).toBeCloseTo(800, 3);
});

it("конец анимации выполняет её обещание, а цепочка за ним начинается в тот же момент часов", async () => {
  const win = page();
  const clock = installVirtualClock(win);
  const box = win.document.createElement("div");
  win.document.body.append(box);
  const seen: number[] = [];
  void box.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 300 }).finished.then(() => seen.push(win.performance.now()));
  await clock.advanceTo(299);
  expect(seen).toEqual([]);
  await clock.advanceTo(300);
  expect(seen).toEqual([300]);
});

it("таймеры и кадры экрана получают время часов", async () => {
  const win = page();
  const clock = installVirtualClock(win);
  const log: string[] = [];
  win.setTimeout(() => log.push(`b@${win.performance.now()}`), 500);
  win.setTimeout(() => log.push(`a@${win.performance.now()}`), 100);
  const tick = (t: number) => {
    log.push(`f@${t}`);
    if (t < 1000) win.requestAnimationFrame(tick);
  };
  win.requestAnimationFrame(tick);
  await clock.advanceTo(250);
  await clock.advanceTo(1000);
  expect(log).toEqual(["a@100", "f@250", "b@500", "f@1000"]);
  expect(win.Date.now()).toBe(Date.UTC(2026, 0, 1) + 1000);
});
