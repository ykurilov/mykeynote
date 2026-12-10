// @vitest-environment happy-dom
// Жизнь всплывающего окна отдельным окном: закрытие до того, как Rust назвал окно, окно,
// закрытое не страницей, рабочая область экрана от Rust и откат к окну на странице.
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
let gone: ((e: { payload: string }) => void) | null = null;
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: (_: string, f: (e: { payload: string }) => void) => ((gone = f), Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ onMoved: () => Promise.resolve(() => {}), onScaleChanged: () => Promise.resolve(() => {}) }),
}));

import { Popover } from "./Popover";
import { closePopoverHost, openPopoverHost, placePopoverHost, popoverArea, reprepare } from "./popoverWindow";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const frame = { left: 100, top: 100, width: 200, height: 100, arrowX: 100, arrowDown: false };
const flush = () => act(async () => await new Promise((r) => setTimeout(r, 0)));

/** Ответы Rust: место — имя окна, область — второй монитор левее главного. */
let placed: (label: string) => void = () => {};
beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) => {
    if (cmd === "window_popover_place") return new Promise((r) => (placed = r));
    if (cmd === "window_popover_area") return Promise.resolve([-1920, -64, 1920, 1055]);
    return Promise.resolve(null);
  });
  (window as unknown as { __TAURI_INTERNALS__: object }).__TAURI_INTERNALS__ = {};
});
afterEach(() => {
  delete (window as unknown as { __TAURI_INTERNALS__?: object }).__TAURI_INTERNALS__;
  vi.restoreAllMocks();
  document.body.innerHTML = "";
});

const fakeWindow = () => {
  const d = document.implementation.createHTMLDocument("");
  return { document: d } as unknown as Window;
};
/** Окна, которые открывала страница, и их метки (`about:blank#метка`). */
const openWindows = () => {
  const tokens: string[] = [];
  vi.spyOn(window, "open").mockImplementation((url) => (tokens.push(String(url).split("#")[1]), fakeWindow()));
  return tokens;
};

describe("всплывающее окно отдельным окном системы", () => {
  /** Окно, как в WebKit: сначала пустая первая страница, своя (`about:blank#метка`) приходит позже. */
  const revealWindow = () => {
    const rafs: FrameRequestCallback[] = [];
    let url = "";
    const location = { hash: "" };
    vi.spyOn(window, "open").mockImplementation((u) => {
      url = String(u);
      return Object.assign(fakeWindow(), { location, requestAnimationFrame: (f: FrameRequestCallback) => rafs.push(f) });
    });
    const settle = () => (location.hash = `#${url.split("#")[1]}`);
    return { rafs, settle };
  };
  const reveals = () => invoke.mock.calls.filter(([c]) => c === "window_popover_reveal").length;
  const opened = async (label: string) => {
    const h = openPopoverHost()!;
    placePopoverHost(h, frame);
    placed(label);
    await vi.advanceTimersByTimeAsync(0);
    return h;
  };

  it("проявляется, только когда в окне своя страница с содержимым и она нарисовала два кадра", async () => {
    vi.useFakeTimers();
    try {
      const w = revealWindow();
      const h = await opened("popover-1");
      h.root.append(h.win.document.createElement("div"));
      await vi.advanceTimersByTimeAsync(500);
      expect(reveals()).toBe(0); // первая пустая страница ещё сменится — нарисованное пропадёт
      w.settle();
      await vi.advanceTimersByTimeAsync(16);
      expect(reveals()).toBe(0);
      w.rafs.shift()!(0);
      expect(reveals()).toBe(0);
      w.rafs.shift()!(16);
      expect(reveals()).toBe(1);
      await vi.advanceTimersByTimeAsync(2000);
      expect(reveals()).toBe(1);
      closePopoverHost(h);
    } finally {
      vi.useRealTimers();
    }
  });

  it("страница сменилась после кадров — ждёт содержимое в новой, а не проявляет пустую", async () => {
    vi.useFakeTimers();
    try {
      const w = revealWindow();
      const h = await opened("popover-2");
      h.root.append(h.win.document.createElement("div"));
      w.settle();
      await vi.advanceTimersByTimeAsync(16);
      h.root.remove(); // окно сменило страницу
      w.rafs.shift()!(0);
      w.rafs.shift()!(16);
      await vi.advanceTimersByTimeAsync(300);
      expect(reveals()).toBe(0);
      const again = reprepare(h);
      again.root.append(h.win.document.createElement("div"));
      await vi.advanceTimersByTimeAsync(16 + 150);
      expect(reveals()).toBe(1);
      closePopoverHost(h);
    } finally {
      vi.useRealTimers();
    }
  });

  it("кадры не идут — проявляется через 150 мс после содержимого; своя страница не пришла — через секунду; и только раз", async () => {
    vi.useFakeTimers();
    try {
      const w = revealWindow();
      const h = await opened("popover-3");
      h.root.append(h.win.document.createElement("div"));
      w.settle();
      await vi.advanceTimersByTimeAsync(16 + 149);
      expect(reveals()).toBe(0);
      await vi.advanceTimersByTimeAsync(1);
      expect(reveals()).toBe(1);
      closePopoverHost(h);

      revealWindow();
      const h2 = await opened("popover-4");
      await vi.advanceTimersByTimeAsync(999);
      expect(reveals()).toBe(1);
      await vi.advanceTimersByTimeAsync(20);
      expect(reveals()).toBe(2);
      await vi.advanceTimersByTimeAsync(2000);
      expect(reveals()).toBe(2);
      closePopoverHost(h2);
    } finally {
      vi.useRealTimers();
    }
  });

  it("закрыто до того, как Rust назвал окно: Rust закрывает его по метке страницы", async () => {
    const tokens = openWindows();
    const h = openPopoverHost()!;
    placePopoverHost(h, frame);
    closePopoverHost(h);
    expect(tokens[0]).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("window_popover_close", { token: tokens[0], label: null });
    placed("popover-7");
    await flush();
    expect(invoke.mock.calls.filter(([c]) => c === "window_popover_close")).toHaveLength(1);
  });

  it("закрыто ещё до того, как стало на место: тоже по метке", () => {
    const tokens = openWindows();
    closePopoverHost(openPopoverHost()!);
    expect(invoke).toHaveBeenCalledWith("window_popover_close", { token: tokens[0], label: null });
  });

  it("у каждого окна своя метка; Rust закрыл прежнее — страница закрывает только его, не новое", async () => {
    const tokens = openWindows();
    const [oldGone, newGone] = [vi.fn(), vi.fn()];
    const old = openPopoverHost(oldGone)!;
    const now = openPopoverHost(newGone)!;
    expect(tokens[0]).not.toBe(tokens[1]);
    await flush();
    gone?.({ payload: tokens[0] });
    expect(oldGone).toHaveBeenCalledTimes(1);
    expect(newGone).not.toHaveBeenCalled();
    closePopoverHost(old);
    closePopoverHost(now);
  });

  it("рабочую область экрана страница спрашивает сразу при открытии окна документа, до первого всплывающего окна", async () => {
    vi.resetModules();
    await import("./popoverWindow");
    await flush();
    expect(invoke).toHaveBeenCalledWith("window_popover_area");
  });

  it("область — рабочая область экрана окна от Rust, а не главного экрана", async () => {
    vi.spyOn(window, "open").mockReturnValue(fakeWindow());
    closePopoverHost(openPopoverHost()!);
    await flush();
    expect(popoverArea()).toEqual({ left: -1920, top: -64, right: 0, bottom: 991 });
  });

  it("окно не открылось — всплывающее окно рисуется на странице", () => {
    vi.spyOn(window, "open").mockReturnValue(null);
    const host = document.createElement("div");
    document.body.appendChild(host);
    const root = createRoot(host);
    act(() => root.render(createElement(Popover, { onClose: () => {}, className: "probe", children: "содержимое" })));
    const shown = host.querySelector(".popover.probe");
    expect(shown?.textContent).toBe("содержимое");
    expect(shown?.classList.contains("popover--ghost")).toBe(false);
    act(() => root.unmount());
  });
});
