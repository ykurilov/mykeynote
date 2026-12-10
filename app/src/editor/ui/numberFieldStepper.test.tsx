// @vitest-environment happy-dom
// Кнопки шага у поля с числом, как у Keynote 14.5 (замер k91): шаг сразу при нажатии; держишь — повтор
// с 0,6 с и дальше каждые 0,1 с (удержание 0,7 с — +3, 1 с — +6, 2 с — +16), отпустил — повтор кончился.
import { act, createElement, useState } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { NumberField } from "./controls";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let commits: number[] = [];
beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval", "Date", "performance"] });
  commits = [];
});
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  vi.useRealTimers();
});

function Field() {
  const [v, setV] = useState(200);
  return createElement(NumberField, { label: "Ширина", value: v, onCommit: (n: number) => (commits.push(n), setV(n)) });
}

// Событие с меткой времени, когда кнопку нажали на самом деле: страница может получить его позже.
function pointer(type: string, at: number): PointerEvent {
  const e = new PointerEvent(type, { bubbles: true, button: 0 });
  Object.defineProperty(e, "timeStamp", { value: at });
  return e;
}

async function hold(seconds: number): Promise<number> {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(Field)));
  const up = document.querySelector<HTMLButtonElement>(".stepper button")!;
  await act(async () => void up.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, button: 0 })));
  await act(async () => void vi.advanceTimersByTime(seconds * 1000));
  await act(async () => void up.dispatchEvent(new PointerEvent("pointerup", { bubbles: true, button: 0 })));
  await act(async () => void vi.advanceTimersByTime(2000));
  return commits.at(-1) ?? 200;
}

it("короткое нажатие — один шаг", async () => {
  expect(await hold(0.05)).toBe(201);
});

it("держишь 0,5 с — всё ещё один шаг, повтор не начался", async () => {
  expect(await hold(0.5)).toBe(201);
});

it("держишь 0,7 с, 1 с и 2 с — +3, +6 и +16, как у Keynote", async () => {
  expect(await hold(0.7)).toBe(203);
  act(() => root?.unmount());
  commits = [];
  expect(await hold(1)).toBe(206);
  act(() => root?.unmount());
  commits = [];
  expect(await hold(2)).toBe(216);
});

it("таймеры опаздывают (занятая страница) — счёт всё равно по времени удержания, как у Keynote (k91, k92)", async () => {
  // Каждый таймер срабатывает на 8 мс позже: так бывает, пока страница перерисовывает поле.
  const realSetTimeout = globalThis.setTimeout;
  const late = vi
    .spyOn(globalThis, "setTimeout")
    .mockImplementation(((fn: () => void, ms?: number) => realSetTimeout(fn, (ms ?? 0) + 8)) as typeof setTimeout);
  try {
    expect(await hold(1)).toBe(206);
    act(() => root?.unmount());
    commits = [];
    expect(await hold(2)).toBe(216);
  } finally {
    late.mockRestore();
  }
});

it("нажатие дошло до страницы с опозданием — считается от настоящего нажатия по метке события (k92: 1 с — +6)", async () => {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(Field)));
  const up = document.querySelector<HTMLButtonElement>(".stepper button")!;
  const pressedAt = performance.now();
  await act(async () => void vi.advanceTimersByTime(30));
  await act(async () => void up.dispatchEvent(pointer("pointerdown", pressedAt)));
  await act(async () => void vi.advanceTimersByTime(970));
  await act(async () => void up.dispatchEvent(pointer("pointerup", pressedAt + 1000)));
  await act(async () => void vi.advanceTimersByTime(2000));
  expect(commits.at(-1)).toBe(206);
});
