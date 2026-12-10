// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../../../show", () => ({
  recordSlideshow: vi.fn(async () => {}),
  clearRecording: vi.fn(async () => {}),
  startSlideshow: vi.fn(async () => {}),
}));

import type { Presentation } from "../../../bindings/Presentation";
import { useDocument } from "../../../core/store";
import { recordSlideshow, clearRecording, startSlideshow } from "../../../show";
import { DocumentPanel } from "./DocumentPanel";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function makePresentation(recording?: Presentation["recording"]): Presentation {
  return {
    id: "p1",
    title: "Демо",
    theme: {
      id: "t1",
      name: "Базовая белая",
      palette: { background: "#ffffff", text: "#000000", accent: "#007aff", subtle: "#8e8e93", series: ["#007aff"] },
      fonts: { heading: "Helvetica Neue", body: "Helvetica Neue" },
      layouts: [],
    },
    slideSize: { width: 1920, height: 1080 },
    slides: [],
    show: {
      kind: "normal",
      autoAdvanceSlideMs: 5000,
      autoAdvanceBuildMs: 2000,
      autoPlayOnOpen: false,
      loop: false,
      restartOnIdleMinutes: null,
      soundtrack: { mode: "off", volume: 1, tracks: [] },
    },
    view: {
      zoom: 1,
      showNotes: false,
      notesHeight: 140,
      navigatorView: "slides",
      showComments: false,
    },
    recording,
  } as unknown as Presentation;
}

let root: Root | null = null;

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  vi.clearAllMocks();
});

function mountOnAudioTab(recording?: Presentation["recording"]) {
  useDocument.setState({ doc: "d1", presentation: makePresentation(recording), svgs: {} });
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(createElement(DocumentPanel)));
  const audioTab = Array.from(document.querySelectorAll("button")).find((b) => b.textContent?.trim() === "Аудио");
  expect(audioTab).toBeTruthy();
  act(() => audioTab!.click());
}

describe("DocumentPanel — вкладка «Аудио», секция «Запись»", () => {
  it("без записи показывает подсказку и кнопку «Записать…»", () => {
    mountOnAudioTab(undefined);
    const btn = Array.from(document.querySelectorAll("button")).find((b) => b.textContent?.trim() === "Записать…");
    expect(btn).toBeTruthy();
    expect(Array.from(document.querySelectorAll("button")).find((b) => b.textContent?.trim() === "Очистить")).toBeUndefined();
    act(() => btn!.click());
    expect(recordSlideshow).toHaveBeenCalledTimes(1);
  });

  it("при наличии записи показывает длительность, «Записать…», «Очистить» и «Воспроизвести запись»", () => {
    mountOnAudioTab({
      durationMs: 42_000,
      audio: "m-voice",
      events: [{ atMs: 0, slide: "s0", step: 0 }],
    });
    expect(document.body.textContent).toContain("00:42");
    expect(document.body.textContent).toContain("с голосом");

    const clearBtn = Array.from(document.querySelectorAll("button")).find((b) => b.textContent?.trim() === "Очистить");
    const playBtn = Array.from(document.querySelectorAll("button")).find((b) => b.textContent?.trim() === "Воспроизвести запись");
    expect(clearBtn).toBeTruthy();
    expect(playBtn).toBeTruthy();

    act(() => clearBtn!.click());
    expect(clearRecording).toHaveBeenCalledTimes(1);
    act(() => playBtn!.click());
    expect(startSlideshow).toHaveBeenCalledWith(undefined, undefined, "play");
  });
});
