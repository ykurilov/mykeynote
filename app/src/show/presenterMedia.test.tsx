// @vitest-environment happy-dom
// Зеркало видео в окне докладчика: играет без звука (чтобы не было двойного звука с окном показа),
// повторяет рамку/отражение и реагирует на паузу показа (B/W/F).
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, test, vi } from "vitest";

import type { SlideObject } from "../core/types";
import type { ShowMediaSync } from "./channel";
import type { DeckSource } from "./deckSource";
import { makeDeck } from "./navigation";
import { PresenterMediaLayer } from "./PresenterView";
import { slide } from "./testSlides";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLDivElement | null = null;
let root: Root | null = null;

afterEach(() => {
  if (root) act(() => root!.unmount());
  host?.remove();
  root = null;
  host = null;
});

function mkVideo(id: string): SlideObject {
  return {
    id,
    frame: { x: 192, y: 108, width: 960, height: 540, rotation: 0 },
    opacity: 1,
    locked: false,
    flipHorizontal: true,
    flipVertical: false,
    lockAspect: true,
    content: {
      type: "video",
      media: "m_vid",
      posterTimeMs: 0,
      volume: 0.9,
      playAcrossSlides: false,
      repeat: "none",
      trimStartMs: 0,
      description: "",
    },
  };
}

describe("зеркало видео в окне докладчика", () => {
  test("монтирует беззвучное <video> в координатах слайда и синхронизирует play/pause", () => {
    const playSpy = vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
    const pauseSpy = vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});

    const s1 = slide("s1", { objects: [mkVideo("v1")] });
    const source = { doc: "doc1", deck: makeDeck([s1]), slideSize: { width: 1920, height: 1080 } } as unknown as DeckSource;
    const sync: ShowMediaSync = {
      slide: 0,
      objectId: "v1",
      kind: "video",
      media: "m_vid",
      playing: true,
      hasPlayed: true,
      currentTimeS: 2.5,
      updatedAt: Date.now(),
      trimStartMs: 0,
      repeat: "none",
      direction: 1,
    };

    host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    act(() => {
      root!.render(<PresenterMediaLayer source={source} slideIndex={0} media={[sync]} paused={false} />);
    });

    const box = host.querySelector<HTMLDivElement>(".show-media-box[data-object-id='v1']");
    const video = host.querySelector<HTMLVideoElement>("video.show-media-video");
    expect(box).not.toBeNull();
    expect(box!.style.left).toBe("10%");
    expect(box!.style.top).toBe("10%");
    expect(box!.style.width).toBe("50%");
    expect(box!.style.height).toBe("50%");
    expect(video).not.toBeNull();
    expect(video!.muted).toBe(true);
    expect(video!.volume).toBe(0);
    expect(video!.style.transform).toContain("scaleX(-1)");
    expect(playSpy).toHaveBeenCalled();

    // Пауза показа ставит зеркало докладчика на паузу.
    act(() => {
      root!.render(<PresenterMediaLayer source={source} slideIndex={0} media={[sync]} paused={true} />);
    });
    expect(pauseSpy).toHaveBeenCalled();

    // На другом слайде (например «Следующий слайд») слой видео не монтируется.
    act(() => {
      root!.render(<PresenterMediaLayer source={source} slideIndex={1} media={[sync]} paused={false} />);
    });
    expect(host.querySelector("video")).toBeNull();

    playSpy.mockRestore();
    pauseSpy.mockRestore();
  });
});
