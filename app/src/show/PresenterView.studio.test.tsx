// @vitest-environment happy-dom
// Студия записи показа в покое: на слайде 1 из 3 справа должен показываться слайд 2 с подписью
// «Следующий: слайд 2 из 3» и его картинкой, а не «Конец слайд-шоу» — в том числе до первого ответа окна показа.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { Presentation } from "../core/types";
import type { FrozenSlide, ShowState } from "./channel";
import { DEFAULT_SHOW_SETTINGS } from "./navigation";
import { slide } from "./testSlides";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let stateCb: ((s: ShowState) => void) | null = null;
let frozenCb: ((f: FrozenSlide) => void) | null = null;

vi.mock("../core/api", () => ({
  core: {
    presentation: vi.fn(async (): Promise<Presentation> => ({
      version: 1,
      slideSize: { width: 1920, height: 1080 },
      themeId: "white",
      slides: [slide("s1"), slide("s2"), slide("s3")],
      show: DEFAULT_SHOW_SETTINGS,
    }) as unknown as Presentation),
    renderSlideSvg: vi.fn(async (_doc: string, slideId: string) => `<svg data-slide="${slideId}"><rect width="1920" height="1080" fill="#fff"/></svg>`),
    execute: vi.fn(async () => undefined),
  },
}));

vi.mock("../core/events", () => ({
  onWorkspaceEvent: vi.fn(async () => () => {}),
}));

vi.mock("./channel", () => ({
  onState: vi.fn(async (cb: (s: ShowState) => void) => {
    stateCb = cb;
    return () => {
      stateCb = null;
    };
  }),
  onPresenter: vi.fn(async () => () => {}),
  onFrozen: vi.fn(async (cb: (f: FrozenSlide) => void) => {
    frozenCb = cb;
    return () => {
      frozenCb = null;
    };
  }),
  sayHello: vi.fn(async () => undefined),
  sendNav: vi.fn(async () => undefined),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
}));

vi.mock("@tauri-apps/api/webviewWindow", () => ({
  getCurrentWebviewWindow: () => ({
    listen: vi.fn(async () => () => {}),
  }),
}));

import { PresenterView } from "./PresenterView";

let host: HTMLDivElement | null = null;
let root: Root | null = null;

afterEach(() => {
  if (root) act(() => root!.unmount());
  host?.remove();
  root = null;
  host = null;
  stateCb = null;
  frozenCb = null;
});

async function flush() {
  for (let i = 0; i < 6; i++) {
    await act(async () => {
      await Promise.resolve();
    });
  }
}

describe("PresenterView — студия записи в покое", () => {
  it("на слайде 1 из 3 до старта записи справа показывает «Следующий: слайд 2 из 3» с картинкой, а не «Конец слайд-шоу»", async () => {
    host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    act(() => root!.render(createElement(PresenterView, { doc: "doc-1", recordingStudio: true })));
    await flush();

    // 1. Даже до первого state от скрытого окна показа — уже видны слайд 1 и слайд 2.
    const currentCaption = host.querySelector(".presenter__pane--current figcaption")?.textContent?.trim();
    const nextCaption = host.querySelector(".presenter__pane--next figcaption")?.textContent?.trim();
    expect(currentCaption).toBe("Текущий: слайд 1 из 3");
    expect(nextCaption).toBe("Следующий: слайд 2 из 3");
    expect(host.querySelector(".presenter__pane--current svg[data-slide='s1']")).not.toBeNull();
    expect(host.querySelector(".presenter__pane--next svg[data-slide='s2']")).not.toBeNull();
    expect(host.querySelector(".presenter__pane--next .presenter__end")).toBeNull();

    // 2. После прихода state на слайде 1 в покое — всё так же слайд 1 и слайд 2.
    act(() => stateCb?.({ position: { slide: 0, step: 0 }, ended: false, startedAt: 0 }));
    await flush();
    expect(host.querySelector(".presenter__pane--current figcaption")?.textContent?.trim()).toBe("Текущий: слайд 1 из 3");
    expect(host.querySelector(".presenter__pane--next figcaption")?.textContent?.trim()).toBe("Следующий: слайд 2 из 3");
    expect(host.querySelector(".presenter__pane--next svg[data-slide='s2']")).not.toBeNull();
    expect(host.querySelector(".presenter__pane--next .presenter__end")).toBeNull();

    // 3. На последнем слайде (3 из 3) справа честно «Конец слайд-шоу».
    act(() => stateCb?.({ position: { slide: 2, step: 0 }, ended: false, startedAt: 0 }));
    await flush();
    expect(host.querySelector(".presenter__pane--current figcaption")?.textContent?.trim()).toBe("Текущий: слайд 3 из 3");
    expect(host.querySelector(".presenter__pane--next figcaption")?.textContent?.trim()).toBe("Конец слайд-шоу");
    expect(host.querySelector(".presenter__pane--next .presenter__end")?.textContent?.trim()).toBe("Конец слайд-шоу");
  });
});

describe("PresenterView — открыт посреди показа, пока агент правит документ", () => {
  it("текущий слайд берёт в той версии, что заморозило окно показа", async () => {
    host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    act(() => root!.render(createElement(PresenterView, { doc: "doc-1" })));
    await flush();
    act(() => stateCb?.({ position: { slide: 1, step: 0 }, slideId: "s2", ended: false, startedAt: 0 }));
    await flush();
    expect(host.querySelector(".presenter__pane--current svg[data-slide='s2']")).not.toBeNull();
    act(() => frozenCb?.({ slide: slide("s2"), svg: '<svg data-slide="s2" data-from="show"></svg>', before: ["s1"] }));
    await flush();
    expect(host.querySelector(".presenter__pane--current svg[data-from='show']")).not.toBeNull();
    expect(host.querySelector(".presenter__pane--current figcaption")?.textContent?.trim()).toBe("Текущий: слайд 2 из 3");
  });

  it("копия, опоздавшая к уходу со слайда, при возврате на него не ставится", async () => {
    host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    act(() => root!.render(createElement(PresenterView, { doc: "doc-1" })));
    await flush();
    act(() => stateCb?.({ position: { slide: 1, step: 0 }, slideId: "s2", ended: false, startedAt: 0 }));
    await flush();
    act(() => stateCb?.({ position: { slide: 2, step: 0 }, slideId: "s3", ended: false, startedAt: 0 }));
    await flush();
    act(() => frozenCb?.({ slide: slide("s2"), svg: '<svg data-slide="s2" data-from="show"></svg>', before: ["s1"] }));
    await flush();
    act(() => stateCb?.({ position: { slide: 1, step: 0 }, slideId: "s2", ended: false, startedAt: 0 }));
    await flush();
    expect(host.querySelector(".presenter__pane--current svg[data-slide='s2']")).not.toBeNull();
    expect(host.querySelector(".presenter__pane--current svg[data-from='show']")).toBeNull();
  });
});
