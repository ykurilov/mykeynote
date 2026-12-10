// Проверка «Видеотрансляции» в реальном WebKit:
// вкладка инспектора «Видеотрансляция» (274 px), вкладка «Стиль» («Стили фильма»),
// поповеры «Источник» и «Управление предпросмотром…», MediaOverlay и ShowMediaPlayer.
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";

import "../../styles.css";
import "../editor.css";
import "../../show/show.css";
import type { Theme } from "../../bindings/Theme";
import type { Slide, SlideObject } from "../../core/types";
import { useDocument } from "../../core/store";
import { buildSchedule } from "../../show/schedule";
import { ShowMediaPlayer } from "../../show/showMedia";
import { resetCameraPoolForTests, useLiveVideoPreview } from "../logic/liveVideoStream";
import { MediaOverlay } from "./MediaOverlay";
import { Body, Tabs } from "./inspector/common";
import { LiveVideoFooter, LiveVideoTab } from "./inspector/LiveVideoTab";
import { StyleTab } from "./inspector/StyleTab";
import "./inspector/table-cell.css";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLElement | null = null;

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  host?.remove();
  host = null;
  resetCameraPoolForTests();
  useLiveVideoPreview.setState({ enabled: false, devices: [], defaultDeviceLabel: null });
  useDocument.setState({ doc: null, presentation: null });
  vi.restoreAllMocks();
});

function sampleLiveVideo(
  overrides: Partial<Extract<SlideObject["content"], { type: "liveVideo" }>> = {},
): SlideObject {
  return {
    id: "lv1",
    frame: { x: 120, y: 80, width: 640, height: 360, rotation: 0 },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: true,
    content: {
      type: "liveVideo",
      scale: 1,
      mask: "ratio16x9",
      cornerRadius: 0,
      description: "",
      ...overrides,
    },
  };
}

function minimalTheme(): Theme {
  return {
    id: "basic-white",
    name: "Базовая белая",
    palette: {
      background: "#ffffff",
      text: "#000000",
      accents: ["#007aff", "#34c759", "#ff9500", "#ff3b30", "#af52de", "#5856d6"],
    },
    fonts: { heading: "Helvetica Neue", body: "Helvetica Neue" },
    shapeStyles: [],
    textBoxStyles: [],
    tableStyles: [],
    chartStyles: [],
    layouts: [],
  } as unknown as Theme;
}

test("вкладка «Видеотрансляция» и вкладка «Стиль» без переполнения и без serif-шрифтов", async () => {
  await page.viewport(800, 760);
  useLiveVideoPreview.setState({
    enabled: true,
    devices: [{ deviceId: "cam-facetime", label: "HD-камера FaceTime" }],
    defaultDeviceLabel: "HD-камера FaceTime",
  });
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: {
      enumerateDevices: vi.fn().mockResolvedValue([
        { kind: "videoinput", deviceId: "cam-facetime", label: "HD-камера FaceTime" },
      ]),
      getUserMedia: vi.fn().mockRejectedValue(Object.assign(new Error("no cam"), { name: "NotFoundError" })),
    },
  });

  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);

  const obj = sampleLiveVideo();
  await act(async () => {
    root!.render(
      <aside className="inspector" style={{ width: 274, height: 640, position: "relative", display: "flex", flexDirection: "column" }}>
        <div className="insp-tabs--table">
          <Tabs
            tabs={[
              ["style", "Стиль"],
              ["liveVideo", "Видеотрансляция"],
              ["arrange", "Расстановка"],
            ] as const}
            value="liveVideo"
            fit
            onChange={() => {}}
          />
        </div>
        <Body footer={<LiveVideoFooter />}>
          <LiveVideoTab objects={[obj]} />
        </Body>
      </aside>,
    );
    await Promise.resolve();
  });

  const insp = host.querySelector<HTMLElement>(".inspector")!;
  const inspRect = insp.getBoundingClientRect();
  for (const tabBtn of insp.querySelectorAll<HTMLButtonElement>("[role='tab']")) {
    expect(tabBtn.getBoundingClientRect().right).toBeLessThanOrEqual(inspRect.right + 1);
  }
  expect(insp.textContent).toContain("Источник");
  expect(insp.textContent).toContain("Камера по умолчанию");
  expect(insp.textContent).toContain("HD-камера FaceTime");
  expect(insp.textContent).toContain("Масштаб");
  expect(insp.textContent).toContain("Маска");
  expect(insp.textContent).toContain("Радиус угла");
  expect(insp.textContent).toContain("Фон");
  expect(insp.textContent).toContain("Управление предпросмотром…");

  // Точные 6 пунктов в списке «Маска».
  const maskSelect = insp.querySelector<HTMLSelectElement>('select[aria-label="Маска"]')!;
  const maskLabels = Array.from(maskSelect.options).map((o) => o.textContent);
  expect(maskLabels).toEqual(["16:9", "4:3", "2:3", "Квадрат", "Круг", "Настроить"]);

  // Ни один текстовый элемент не использует Times/serif.
  for (const el of insp.querySelectorAll<HTMLElement>("button, span, label, input, select, p")) {
    const ff = getComputedStyle(el).fontFamily.toLowerCase();
    expect(ff).not.toContain("times");
  }

  // Поповер «Управление предпросмотром…» переключает состояние.
  const footerBtn = insp.querySelector<HTMLButtonElement>(".live-video-footer__btn")!;
  act(() => footerBtn.click());
  const previewCheck = insp.querySelector<HTMLInputElement>(".live-video-preview-pop input[type='checkbox']")!;
  expect(previewCheck.checked).toBe(true);
  act(() => previewCheck.click());
  expect(useLiveVideoPreview.getState().enabled).toBe(false);

  // При маске «Круг» поле «Радиус угла» отключено.
  await act(async () => {
    root!.render(
      <aside className="inspector" style={{ width: 274, height: 640, position: "relative", display: "flex", flexDirection: "column" }}>
        <Body footer={<LiveVideoFooter />}>
          <LiveVideoTab objects={[sampleLiveVideo({ mask: "circle" })]} />
        </Body>
      </aside>,
    );
    await Promise.resolve();
  });
  const radiusInput = host.querySelector<HTMLInputElement>('input[aria-label="Радиус угла"]')!;
  expect(radiusInput.disabled).toBe(true);

  // Вкладка «Стиль» показывает 6 плиток «Стили фильма».
  useDocument.setState({
    doc: "doc1",
    presentation: {
      slideSize: { width: 1920, height: 1080 },
      theme: minimalTheme(),
      slides: [],
    } as unknown as Slide extends never ? never : ReturnType<typeof useDocument.getState>["presentation"],
  });
  await act(async () => {
    root!.render(
      <aside className="inspector" style={{ width: 274, height: 640, position: "relative", display: "flex", flexDirection: "column" }}>
        <div className="insp-tabs--table">
          <Tabs
            tabs={[
              ["style", "Стиль"],
              ["liveVideo", "Видеотрансляция"],
              ["arrange", "Расстановка"],
            ] as const}
            value="style"
            fit
            onChange={() => {}}
          />
        </div>
        <Body>
          <StyleTab objects={[obj]} />
        </Body>
      </aside>,
    );
    await Promise.resolve();
  });
  expect(host.textContent).toContain("Стили фильма");
  expect(host.querySelectorAll(".style-grid__thumb--video").length).toBe(6);
});

test("MediaOverlay и ShowMediaPlayer: живой поток камеры и чистый release трека", async () => {
  const stopTrack = vi.fn();
  const makeStream = () => {
    const stream = new MediaStream();
    const track = {
      kind: "video",
      label: "HD-камера FaceTime",
      readyState: "live",
      stop: () => {
        track.readyState = "ended";
        stopTrack();
      },
    };
    Object.defineProperty(stream, "getTracks", { value: () => [track] });
    Object.defineProperty(stream, "getVideoTracks", { value: () => [track] });
    return stream;
  };
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: {
      getUserMedia: vi.fn().mockImplementation(async () => makeStream()),
      enumerateDevices: vi.fn().mockResolvedValue([]),
    },
  });

  useDocument.setState({ doc: "doc1" });
  host = document.createElement("div");
  host.style.cssText = "position: relative; width: 640px; height: 360px;";
  document.body.append(host);
  root = createRoot(host);

  const obj = sampleLiveVideo({ scale: 1.5, mask: "circle" });
  // По умолчанию предпросмотр выключен: рендер объекта не запрашивает камеру.
  await act(async () => {
    root!.render(<MediaOverlay objects={[obj]} selectedIds={[obj.id]} scale={0.5} frameOf={(o) => o.frame} />);
    await Promise.resolve();
  });
  const toggleBtn = host.querySelector<HTMLButtonElement>(".live-video-canvas__toggle")!;
  expect(toggleBtn).not.toBeNull();
  expect(host.querySelector("video.live-video-canvas__video")).toBeNull();

  // Включаем предпросмотр кликом по кнопке камеры на слайде → появляется живое <video>.
  await act(async () => {
    toggleBtn.click();
    await Promise.resolve();
    await Promise.resolve();
  });
  await vi.waitFor(() => {
    expect(host!.querySelector("video.live-video-canvas__video")).not.toBeNull();
  });

  // Выключаем предпросмотр кнопкой на слайде → поток освобождается и трек останавливается.
  await act(async () => {
    toggleBtn.click();
    await Promise.resolve();
  });
  expect(stopTrack).toHaveBeenCalledTimes(1);

  // ShowMediaPlayer в показе запускает поток и чисто освобождает его при stopAll().
  const showLayer = document.createElement("div");
  showLayer.style.cssText = "position: relative; width: 640px; height: 360px;";
  document.body.append(showLayer);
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
  player.mountSlide(0, slide, buildSchedule(slide), 0, showLayer, { width: 640, height: 360 });
  await vi.waitFor(() => {
    const v = showLayer.querySelector<HTMLVideoElement>("video.live-video-canvas__video");
    expect(v?.srcObject).not.toBeNull();
  });
  player.stopAll();
  expect(stopTrack).toHaveBeenCalledTimes(2);
  showLayer.remove();
});
