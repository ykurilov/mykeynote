// @vitest-environment happy-dom
// Тесты «Видео из интернета»: окно ввода, вкладка инспектора, плеер на холсте и в показе,
// безопасность iframe (sandbox + nocookie/vimeo-only) и офлайн-заглушка с постером.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { Slide, SlideObject } from "../../core/types";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { stopMediaPlayback, useMediaPlayback } from "../mediaActions";
import { buildSchedule } from "../../show/schedule";
import { ShowMediaPlayer } from "../../show/showMedia";
import { MediaOverlay } from "./MediaOverlay";
import { WebVideoModal } from "./WebVideoModal";
import { WebVideoTab } from "./inspector/WebVideoTab";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLDivElement | null = null;

function mount(node: React.ReactElement) {
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(node));
  return host;
}

function setOnline(v: boolean) {
  Object.defineProperty(navigator, "onLine", { value: v, configurable: true });
}

function sampleWebVideo(overrides: Partial<Extract<SlideObject["content"], { type: "webVideo" }>> = {}): SlideObject {
  return {
    id: "wv1",
    frame: { x: 100, y: 80, width: 640, height: 360, rotation: 0 },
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
      title: "Пример ролика",
      poster: "poster_m1",
      loadOnClick: true,
      description: "Описание",
      ...overrides,
    },
  };
}

afterEach(() => {
  act(() => {
    root?.unmount();
  });
  root = null;
  host?.remove();
  host = null;
  stopMediaPlayback();
  setOnline(true);
  useDocument.setState({ doc: null });
  useEditor.setState({ webVideoModal: null, recordAudioOpen: false });
});

describe("WebVideoModal", () => {
  it("отклоняет чужие домены сообщением Keynote и принимает только YouTube/Vimeo", async () => {
    const onClose = vi.fn();
    const onSubmit = vi.fn(async () => null);
    const el = mount(createElement(WebVideoModal, { mode: "insert", onClose, onSubmit }));

    const input = el.querySelector("input") as HTMLInputElement;
    const submitBtn = el.querySelector('button[type="submit"]') as HTMLButtonElement;
    expect(submitBtn.disabled).toBe(true);

    // Чужой домен — ошибка и заблокированная кнопка «Вставить».
    act(() => {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
      setter.call(input, "https://evil.example.com/watch?v=dQw4w9WgXcQ");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    expect(submitBtn.disabled).toBe(true);
    expect(el.textContent).toContain("Вы не ввели действительный URL-адрес видео на YouTube или Vimeo.");

    // Валидный YouTube — бейдж YouTube и активная кнопка «Вставить».
    act(() => {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
      setter.call(input, "https://youtu.be/dQw4w9WgXcQ");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    expect(submitBtn.disabled).toBe(false);
    expect(el.textContent).toContain("YouTube");

    await act(async () => {
      el.querySelector("form")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    });
    expect(onSubmit).toHaveBeenCalledWith("https://youtu.be/dQw4w9WgXcQ");
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("показывает «Не удалось найти видео.» и блокирует «Вставить» до правки ссылки", async () => {
    const onClose = vi.fn();
    const onSubmit = vi.fn(async () => "Не удалось найти видео.");
    const el = mount(
      createElement(WebVideoModal, {
        mode: "insert",
        initialUrl: "https://www.youtube.com/watch?v=00000000000",
        onClose,
        onSubmit,
      }),
    );
    const input = el.querySelector("input") as HTMLInputElement;
    // Курсор в конце строки без выделения текста, как в Keynote 14.5.
    expect(input.selectionStart).toBe(input.value.length);
    expect(input.selectionEnd).toBe(input.value.length);
    const submitBtn = el.querySelector('button[type="submit"]') as HTMLButtonElement;
    expect(submitBtn.disabled).toBe(false);

    await act(async () => {
      el.querySelector("form")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));
    });
    expect(onClose).not.toHaveBeenCalled();
    expect(el.textContent).toContain("Не удалось найти видео.");
    expect(submitBtn.disabled).toBe(true);
  });
});

describe("WebVideoTab", () => {
  it("показывает шапку Keynote 14.5 с автором, Заголовок/Подпись, Загружать по нажатию и без поля Описание", () => {
    const obj = sampleWebVideo({ author: "Rick Astley" });
    const el = mount(createElement(WebVideoTab, { objects: [obj] }));
    expect(el.textContent).toContain("Пример ролика");
    expect(el.textContent).toContain("Rick Astley");
    expect(el.textContent).toContain("https://www.youtube.com/watch?v=dQw4w9WgXcQ");
    expect(el.textContent).toContain("Заменить");
    expect(el.textContent).toContain("Для стороннего содержимого и служб могут действовать дополнительные положения и условия.");
    expect(el.textContent).toContain("Заголовок");
    expect(el.textContent).toContain("Подпись");
    expect(el.textContent).toContain("Загружать видео по нажатию");
    expect(el.querySelector("textarea")).toBeNull();

    const loadCb = Array.from(el.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')).at(-1)!;
    expect(loadCb.checked).toBe(true);

    const btn = el.querySelector("button.web-video-tab__replace") as HTMLButtonElement;
    act(() => btn.click());
    expect(useEditor.getState().webVideoModal).toEqual({ mode: "replace", objectId: "wv1" });
  });
});

describe("MediaOverlay: веб-видео на холсте (песочница и офлайн)", () => {
  it("в онлайне открывает песочный iframe youtube-nocookie без allow-top-navigation", () => {
    setOnline(true);
    useDocument.setState({ doc: "doc1" });
    const obj = sampleWebVideo();
    const el = mount(
      createElement(MediaOverlay, {
        objects: [obj],
        selectedIds: ["wv1"],
        scale: 1,
        frameOf: (o) => o.frame,
      }),
    );

    const playBtn = el.querySelector(".media-play-btn") as HTMLButtonElement;
    expect(playBtn).not.toBeNull();
    act(() => {
      playBtn.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
    });

    const iframe = el.querySelector("iframe") as HTMLIFrameElement;
    expect(iframe).not.toBeNull();
    expect(iframe.src).toBe("https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?rel=0&modestbranding=1&playsinline=1&autoplay=1");
    expect(iframe.getAttribute("sandbox")).toContain("allow-scripts");
    expect(iframe.getAttribute("sandbox")).not.toContain("allow-top-navigation");
    expect(iframe.getAttribute("referrerpolicy")).toBe("strict-origin-when-cross-origin");
  });

  it("в офлайне показывает постер и понятную надпись вместо пустого iframe", () => {
    setOnline(false);
    useDocument.setState({ doc: "doc1" });
    useMediaPlayback.setState({ playingId: "wv1", paused: false });
    const obj = sampleWebVideo();
    const el = mount(
      createElement(MediaOverlay, {
        objects: [obj],
        selectedIds: ["wv1"],
        scale: 1,
        frameOf: (o) => o.frame,
      }),
    );

    expect(el.querySelector("iframe")).toBeNull();
    expect(el.textContent).toContain("Нет подключения к интернету");
    expect(el.textContent).toContain("недоступно без сети");
    const poster = el.querySelector("img.web-video-offline__poster") as HTMLImageElement;
    expect(poster?.src).toContain("mkmedia://localhost/doc1/poster_m1");
  });
});

describe("ShowMediaPlayer: веб-видео в окне показа", () => {
  const slideWith = (obj: SlideObject): Slide => ({
    id: "s1",
    layout: "blank",
    objects: [obj],
    builds: [],
    skipped: false,
    collapsed: false,
    indent: 0,
    notes: "",
    comments: [],
  });

  it("в офлайне показывает постер и надпись, в онлайне — песочный iframe, при stopAll убирает DOM", () => {
    const layer = document.createElement("div");
    document.body.appendChild(layer);
    const obj = sampleWebVideo({ provider: "vimeo", videoId: "76979871", url: "https://vimeo.com/76979871" });
    const slide = slideWith(obj);
    const player = new ShowMediaPlayer("doc1", () => {});

    setOnline(false);
    player.mountSlide(0, slide, buildSchedule(slide), 0, layer, { width: 1920, height: 1080 });
    const play = layer.querySelector(".show-web-video-play") as HTMLButtonElement;
    expect(play).not.toBeNull();
    play.click();
    expect(layer.querySelector("iframe")).toBeNull();
    expect(layer.textContent).toContain("Нет подключения к интернету");
    expect(layer.querySelector("img.show-web-video-offline__poster")?.getAttribute("src")).toContain("poster_m1");

    // Сеть появилась, а ссылка подменена на недопустимую → iframe не создаётся.
    setOnline(true);
    const badSlide = slideWith(sampleWebVideo({ videoId: "../../evil" }));
    player.mountSlide(0, badSlide, buildSchedule(badSlide), 0, layer, { width: 1920, height: 1080 });
    (layer.querySelector(".show-web-video-play") as HTMLButtonElement).click();
    expect(layer.querySelector("iframe")).toBeNull();
    expect(layer.textContent).toContain("Недопустимая ссылка видео");

    player.stopAll();
    expect(layer.querySelector(".show-web-video-box")).toBeNull();

    // loadOnClick: false — загружается сразу при входе на слайд без нажатия Play.
    setOnline(false);
    const autoSlide = slideWith(sampleWebVideo({ loadOnClick: false }));
    player.mountSlide(0, autoSlide, buildSchedule(autoSlide), 0, layer, { width: 1920, height: 1080 });
    expect(layer.querySelector(".show-web-video-play")).toBeNull();
    expect(layer.textContent).toContain("Нет подключения к интернету");
    player.stopAll();
    layer.remove();
  });
});
