// Проверка «Видео из интернета» в реальном WebKit:
// окно ввода ссылки (440 px), вкладка инспектора «Видео из интернета»,
// офлайн-заглушка с постером и песочный iframe в показе и на холсте.
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";

import "../../styles.css";
import "../editor.css";
import "../../show/show.css";
import type { Slide, SlideObject } from "../../core/types";
import { useDocument } from "../../core/store";
import { stopMediaPlayback, useMediaPlayback } from "../mediaActions";
import { buildSchedule } from "../../show/schedule";
import { ShowMediaPlayer } from "../../show/showMedia";
import { MediaOverlay } from "./MediaOverlay";
import { WebVideoModal } from "./WebVideoModal";
import { Body, Tabs } from "./inspector/common";
import { WebVideoTab } from "./inspector/WebVideoTab";
import "./inspector/table-cell.css";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLElement | null = null;

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  host?.remove();
  host = null;
  stopMediaPlayback();
  useDocument.setState({ doc: null });
});

function sampleWebVideo(overrides: Partial<Extract<SlideObject["content"], { type: "webVideo" }>> = {}): SlideObject {
  return {
    id: "wv1",
    frame: { x: 40, y: 30, width: 560, height: 315, rotation: 0 },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: true,
    content: {
      type: "webVideo",
      url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
      provider: "youTube",
      videoId: "dQw4w9WgXcQ",
      title: "Пример видео с YouTube",
      loadOnClick: true,
      description: "Короткое описание",
      ...overrides,
    },
  };
}

test("окно «Добавление видео из интернета» и вкладка инспектора без переполнения", async () => {
  await page.viewport(800, 600);
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);

  act(() => {
    root!.render(<WebVideoModal mode="insert" initialUrl="https://youtu.be/dQw4w9WgXcQ" onClose={vi.fn()} onSubmit={async () => null} />);
  });
  const dialog = host.querySelector<HTMLElement>(".web-video-dialog")!;
  const rect = dialog.getBoundingClientRect();
  expect(rect.width).toBeGreaterThanOrEqual(440);
  expect(rect.width).toBeLessThanOrEqual(480);
  expect(rect.height).toBeGreaterThanOrEqual(335);
  expect(rect.height).toBeLessThanOrEqual(355);
  expect(rect.right).toBeLessThanOrEqual(window.innerWidth);
  expect(rect.bottom).toBeLessThanOrEqual(window.innerHeight);
  const input = dialog.querySelector<HTMLInputElement>("input")!;
  expect(input.selectionStart).toBe(input.value.length);
  expect(input.selectionEnd).toBe(input.value.length);
  expect(dialog.textContent).toContain("Добавление видео из интернета");
  expect(dialog.textContent).toContain("YouTube");

  act(() => {
    root!.render(
      <aside className="inspector" style={{ width: 271, height: 500, position: "relative", display: "flex", flexDirection: "column" }}>
        <Tabs
          tabs={[
            ["webVideo", "Видео из интернета"],
            ["arrange", "Расстановка"],
          ] as const}
          value="webVideo"
          onChange={() => {}}
        />
        <Body>
          <WebVideoTab objects={[sampleWebVideo()]} />
        </Body>
      </aside>,
    );
  });
  const tab = host.querySelector<HTMLElement>(".inspector")!;
  const tabRect = tab.getBoundingClientRect();
  const replaceBtn = tab.querySelector<HTMLButtonElement>(".web-video-tab__replace")!;
  expect(replaceBtn.getBoundingClientRect().right).toBeLessThanOrEqual(tabRect.right + 1);
  const lastTabBtn = Array.from(tab.querySelectorAll<HTMLButtonElement>("[role='tab']")).at(-1)!;
  expect(lastTabBtn.getBoundingClientRect().right).toBeLessThanOrEqual(tabRect.right + 1);
  expect(tab.querySelector("textarea")).toBeNull();
  expect(tab.textContent).toContain("Пример видео с YouTube");
  expect(tab.textContent).toContain("Заголовок");
  expect(tab.textContent).toContain("Подпись");
  expect(tab.textContent).toContain("Загружать видео по нажатию");
  expect(tab.textContent).toContain("Для стороннего содержимого");
});

test("ShowMediaPlayer и MediaOverlay: песочный iframe в онлайне и постер/надпись в офлайне", () => {
  const layer = document.createElement("div");
  layer.style.cssText = "position: relative; width: 640px; height: 360px; background: #111;";
  document.body.append(layer);
  host = layer;

  const obj = sampleWebVideo({ provider: "vimeo", videoId: "76979871", url: "https://vimeo.com/76979871" });
  const slide: Slide = {
    id: "s1",
    layout: "blank",
    objects: [obj],
    builds: [],
    skipped: false,
    collapsed: false,
    indent: 0,
    notes: "",
    comments: [],
  };
  const player = new ShowMediaPlayer("doc1", () => {});
  player.mountSlide(0, slide, buildSchedule(slide), 0, layer, { width: 640, height: 360 });
  const playBtn = layer.querySelector<HTMLButtonElement>(".show-web-video-play")!;
  expect(playBtn).not.toBeNull();
  playBtn.click();

  const iframe = layer.querySelector<HTMLIFrameElement>("iframe.show-web-video-iframe")!;
  expect(iframe).not.toBeNull();
  expect(iframe.src).toBe("https://player.vimeo.com/video/76979871?dnt=1&autoplay=1");
  expect(iframe.getAttribute("sandbox")).toBe("allow-scripts allow-same-origin allow-presentation allow-popups");
  expect(iframe.getAttribute("referrerpolicy")).toBe("strict-origin-when-cross-origin");

  // Симулируем потерю сети в реальном браузере → iframe исчезает, появляется понятная офлайн-карточка.
  window.dispatchEvent(new Event("offline"));
  expect(layer.querySelector("iframe")).toBeNull();
  const card = layer.querySelector<HTMLElement>(".show-web-video-offline__card")!;
  expect(card).not.toBeNull();
  expect(card.textContent).toContain("Нет подключения к интернету");
  expect(card.getBoundingClientRect().height).toBeGreaterThan(60);

  player.stopAll();
  expect(layer.querySelector(".show-web-video-box")).toBeNull();

  // Проверить и холст редактора в офлайне.
  useDocument.setState({ doc: "doc1" });
  useMediaPlayback.setState({ playingId: "wv1", paused: false });
  root = createRoot(layer);
  act(() => {
    root!.render(<MediaOverlay objects={[obj]} selectedIds={["wv1"]} scale={1} frameOf={(o) => o.frame} />);
  });
  act(() => {
    window.dispatchEvent(new Event("offline"));
  });
  expect(layer.querySelector(".web-video-offline__card")?.textContent).toContain("Нет подключения к интернету");
});
