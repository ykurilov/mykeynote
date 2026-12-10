// @vitest-environment happy-dom
// Окно «Сочетания клавиш» показа в окне, как у Keynote 14.5 (кадр 05.12): разделы «Навигация», «Вид»,
// «Окно экрана докладчика» сворачиваются, «Навигация» открыта сразу; клавиши, нажатые в окне справки,
// уходят окну, которое его открыло, — показ листается, ? закрывает справку, Esc кончает показ.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

const emitted: unknown[][] = [];
vi.mock("@tauri-apps/api/event", () => ({
  emitTo: vi.fn(async (...args: unknown[]) => {
    emitted.push(args);
  }),
}));

let forwarded: ((e: { payload: unknown }) => void) | null = null;
vi.mock("@tauri-apps/api/webviewWindow", () => ({
  getCurrentWebviewWindow: () => ({
    listen: vi.fn(async (name: string, cb: (e: { payload: unknown }) => void) => {
      if (name === "show-forward-key") forwarded = cb;
      return () => {};
    }),
  }),
}));

import { listenForwardedKeys, ShortcutsWindow } from "./ShortcutsWindow";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  emitted.length = 0;
});

function mount() {
  window.history.replaceState(null, "", "/index.html?view=shortcuts&from=presenter-2");
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(createElement(ShortcutsWindow)));
}

const headers = () => [...document.querySelectorAll<HTMLButtonElement>(".show-keys__header")];
const header = (title: string) => headers().find((h) => h.textContent?.trim() === title)!;
const labels = () => [...document.querySelectorAll(".show-keys__row > span:last-child")].map((e) => e.textContent);

describe("окно «Сочетания клавиш» показа в окне", () => {
  it("три раздела Keynote без «Фильмов», открыта только «Навигация»", () => {
    mount();
    expect(headers().map((h) => h.textContent?.trim())).toEqual(["Навигация", "Вид", "Окно экрана докладчика"]);
    expect(headers().map((h) => h.getAttribute("aria-expanded"))).toEqual(["true", "false", "false"]);
    expect(labels()).toContain("Перейти к последнему слайду");
    expect(labels()).not.toContain("Завершить режим презентации");
    // Плашки подписаны, как у Keynote: «Конец», а не End.
    const caps = [...document.querySelectorAll(".show-keys kbd")].map((k) => k.textContent);
    expect(caps).toContain("Конец");
    expect(caps).not.toContain("End");
  });

  it("щелчок по заголовку раскрывает и сворачивает раздел", () => {
    mount();
    act(() => header("Вид").click());
    expect(header("Вид").getAttribute("aria-expanded")).toBe("true");
    expect(labels()).toContain("Завершить режим презентации");
    act(() => header("Навигация").click());
    expect(header("Навигация").getAttribute("aria-expanded")).toBe("false");
    expect(labels()).not.toContain("Перейти к последнему слайду");
    act(() => header("Окно экрана докладчика").click());
    expect(labels()).toContain("Перейти к текущему слайду в навигаторе слайдов");
  });

  it("нажатая в справке клавиша уходит окну, открывшему её", () => {
    mount();
    const e = new KeyboardEvent("keydown", { key: "ArrowRight", code: "ArrowRight", bubbles: true, cancelable: true });
    act(() => {
      document.body.dispatchEvent(e);
    });
    expect(e.defaultPrevented).toBe(true);
    expect(emitted).toEqual([["presenter-2", "show-forward-key", { key: "ArrowRight", code: "ArrowRight", shiftKey: false, metaKey: false, altKey: false, ctrlKey: false }]]);
  });

  it("окно показа получает переданную клавишу как свою", async () => {
    await listenForwardedKeys();
    const got: KeyboardEvent[] = [];
    window.addEventListener("keydown", (e) => got.push(e), { once: true });
    forwarded!({ payload: { key: "?", code: "Slash", shiftKey: true, metaKey: false, altKey: false, ctrlKey: false } });
    expect(got.map((e) => [e.key, e.shiftKey])).toEqual([["?", true]]);
  });
});
