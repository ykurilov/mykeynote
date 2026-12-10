// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Command } from "../../../bindings/Command";
import type { SlideObject } from "../../../bindings/SlideObject";
import { useDocument } from "../../../core/store";
import { useEditor } from "../../editorState";
import { MediaTab } from "./MediaTab";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const sent: Command[] = [];

vi.mock("../../actions", async () => {
  const actual = await vi.importActual<typeof import("../../actions")>("../../actions");
  return {
    ...actual,
    seal: vi.fn(async () => {}),
    execute: vi.fn(async (cmd: Command) => {
      sent.push(cmd);
      if (cmd.type === "setBuilds") {
        const st = useDocument.getState();
        const pres = st.presentation!;
        const slide = pres.slides[0];
        useDocument.setState({
          presentation: { ...pres, slides: [{ ...slide, builds: cmd.builds }] },
        });
      }
    }),
    updateObjects: vi.fn(async (f: (o: SlideObject) => SlideObject, opts?: { ids?: string[] }) => {
      const st = useDocument.getState();
      const pres = st.presentation!;
      const slide = pres.slides[0];
      const ids = opts?.ids ?? slide.objects.map((o) => o.id);
      const next = slide.objects.filter((o) => ids.includes(o.id)).map(f);
      const cmd: Command = { type: "updateObjects", slide: slide.id, objects: next };
      sent.push(cmd);
      const updated = slide.objects.map((o) => next.find((u) => u.id === o.id) ?? o);
      useDocument.setState({
        presentation: { ...pres, slides: [{ ...slide, objects: updated }] },
      });
    }),
  };
});

vi.mock("../../../core/api", () => ({
  core: {
    extractVideoPoster: vi.fn(async () => ({ id: "p_new", mime: "image/jpeg", byteLen: 100 })),
    addVideo: vi.fn(),
    addSlideAudio: vi.fn(),
  },
}));

vi.mock("../../editorApi", () => ({
  editorApi: {
    mediaInfo: vi.fn(async () => null),
    addMediaBytes: vi.fn(async () => null),
  },
}));

function makeVideo(): SlideObject {
  return {
    id: "v1",
    frame: { x: 100, y: 100, width: 640, height: 360, rotation: 0 },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: true,
    content: {
      type: "video",
      media: "m_vid",
      poster: "m_post",
      posterTimeMs: 0,
      durationMs: 4000,
      volume: 1,
      playAcrossSlides: false,
      repeat: "none",
      trimStartMs: 0,
      fileName: "demo.mp4",
      description: "",
    },
  };
}

function makeAudio(): SlideObject {
  return {
    id: "a1",
    frame: { x: 915, y: 495, width: 90, height: 90, rotation: 0 },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: false,
    content: {
      type: "audio",
      media: "m_aud",
      durationMs: 3975,
      volume: 0.8,
      playAcrossSlides: false,
      repeat: "none",
      trimStartMs: 0,
      fileName: "voice.m4a",
      description: "",
    },
  };
}

let root: Root | null = null;
let host: HTMLDivElement | null = null;

function mountWith(obj: SlideObject) {
  useDocument.setState({
    doc: "d1",
    currentSlide: "s1",
    presentation: {
      title: "T",
      slideSize: { width: 1920, height: 1080 },
      slides: [{ id: "s1", layout: "blank", objects: [obj], notes: "", builds: [], skipped: false, indent: 0, collapsed: false, comments: [] }],
    } as never,
  });
  useEditor.setState({ selectedObjects: [obj.id] });
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => {
    root!.render(createElement(MediaTab, { objects: [obj], kind: obj.content.type === "video" ? "video" : "audio" }));
  });
  return host;
}

function setInputValue(el: HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement, value: string) {
  const proto =
    el instanceof HTMLSelectElement
      ? HTMLSelectElement.prototype
      : el instanceof HTMLTextAreaElement
        ? HTMLTextAreaElement.prototype
        : HTMLInputElement.prototype;
  Object.getOwnPropertyDescriptor(proto, "value")?.set?.call(el, value);
  el.dispatchEvent(new Event("input", { bubbles: true }));
  el.dispatchEvent(new Event("change", { bubbles: true }));
}

beforeEach(() => {
  sent.length = 0;
});

afterEach(() => {
  if (root) {
    act(() => root!.unmount());
    root = null;
  }
  host?.remove();
  host = null;
});

describe("MediaTab (вкладки «Фильм» и «Аудио» по замеру Keynote 14)", () => {
  it("для фильма показывает все разделы Keynote: файл, управление, громкость, обрезку, заставку, повтор, флажки и описание", () => {
    const el = mountWith(makeVideo());
    expect(el.textContent).toContain("demo.mp4");
    expect(el.textContent).toContain("Заменить");
    expect(el.querySelector('button[aria-label="Перемотать назад"]')).toBeTruthy();
    expect(el.querySelector('button[aria-label="Воспроизвести"]')).toBeTruthy();
    expect(el.querySelector('button[aria-label="Перемотать вперёд"]')).toBeTruthy();
    expect(el.querySelector('input[aria-label="Громкость"]')).toBeTruthy();
    expect(el.textContent).toContain("Редактирование фильма");
    expect((el.querySelector('input[aria-label="Начало обрезки"]') as HTMLInputElement)?.value).toBe("00:00:00,000");
    expect((el.querySelector('input[aria-label="Конец обрезки"]') as HTMLInputElement)?.value).toBe("00:00:04,000");
    expect((el.querySelector('input[aria-label="Время заставки"]') as HTMLInputElement)?.value).toBe("00:00:00,000");
    expect(el.querySelector('select[aria-label="Повторять"]')).toBeTruthy();
    expect(el.textContent).toContain("Начинать воспроизведение фильма по нажатию");
    expect(el.textContent).toContain("Воспроизвести фильм на нескольких слайдах");
    expect(el.querySelector('textarea[aria-label="Описание фильма"]')).toBeTruthy();
  });

  it("для аудио сворачивает «Редактировать звук» по умолчанию, раскрывает по клику, скрывает «Заставку» и использует подписи Keynote", () => {
    const el = mountWith(makeAudio());
    expect(el.textContent).toContain("voice.m4a");
    expect(el.textContent).toContain("Редактировать звук");
    // Как в Keynote 14 (drawables.editAudio = 0): блок «Редактировать звук» свёрнут по умолчанию.
    expect(el.querySelector('input[aria-label="Начало обрезки"]')).toBeNull();
    const toggle = el.querySelector<HTMLButtonElement>('button[aria-label="Развернуть «Редактировать звук»"]');
    expect(toggle).toBeTruthy();
    expect(toggle!.getAttribute("aria-expanded")).toBe("false");
    act(() => {
      toggle!.click();
    });
    expect((el.querySelector('input[aria-label="Начало обрезки"]') as HTMLInputElement)?.value).toBe("00:00:00,000");
    expect((el.querySelector('input[aria-label="Конец обрезки"]') as HTMLInputElement)?.value).toBe("00:00:03,975");
    expect(el.querySelector('input[aria-label="Время заставки"]')).toBeNull();
    expect(el.textContent).toContain("Начинать воспроизведение звука по нажатию");
    expect(el.textContent).toContain("Воспроизвести аудио на нескольких слайдах");
    expect(el.querySelector('textarea[aria-label="Описание аудио"]')).toBeTruthy();
  });

  it("меняет повтор, флажки, обрезку и описание через updateObjects", async () => {
    const el = mountWith(makeVideo());

    await act(async () => {
      setInputValue(el.querySelector('select[aria-label="Повторять"]') as HTMLSelectElement, "loopBackAndForth");
    });
    const checkboxes = el.querySelectorAll<HTMLInputElement>('input[type="checkbox"]');
    expect(checkboxes.length).toBe(2);
    await act(async () => {
      checkboxes[0].click();
      checkboxes[1].click();
    });

    const trimStart = el.querySelector('input[aria-label="Начало обрезки"]') as HTMLInputElement;
    await act(async () => {
      trimStart.focus();
      setInputValue(trimStart, "00:00:01,000");
      trimStart.blur();
    });

    const trimEnd = el.querySelector('input[aria-label="Конец обрезки"]') as HTMLInputElement;
    await act(async () => {
      trimEnd.focus();
      setInputValue(trimEnd, "00:00:03,000");
      trimEnd.blur();
    });

    const desc = el.querySelector('textarea[aria-label="Описание фильма"]') as HTMLTextAreaElement;
    await act(async () => {
      desc.focus();
      setInputValue(desc, "Демо-ролик");
      desc.blur();
    });

    await new Promise((r) => setTimeout(r, 30));
    const slide0 = useDocument.getState().presentation!.slides[0];
    const cur = slide0.objects[0];
    expect(cur.content.type).toBe("video");
    if (cur.content.type === "video") {
      expect(cur.content.repeat).toBe("loopBackAndForth");
      expect(cur.content.playAcrossSlides).toBe(true);
      expect(cur.content.trimStartMs).toBe(1000);
      expect(cur.content.trimEndMs).toBe(3000);
      expect(cur.content.description).toBe("Демо-ролик");
    }
    // Снятие галки «Начинать воспроизведение фильма по нажатию» создаёт сборку StartMovie («После перехода»).
    expect(slide0.builds).toHaveLength(1);
    expect(slide0.builds[0].effect).toEqual({ type: "startMovie" });
    expect(slide0.builds[0].trigger).toEqual({ type: "afterPrevious", delayMs: 0 });
  });
});
