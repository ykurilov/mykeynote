// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Build } from "../../../bindings/Build";
import type { SlideObject } from "../../../bindings/SlideObject";
import { useDocument } from "../../../core/store";
import { useEditor } from "../../editorState";
import { execute } from "../../actions";
import { docColorCss } from "../../logic/docColor";
import { useAnimatePhase } from "./animatePhase";
import { BuildOrderWindow, useBuildOrderWindow } from "./BuildOrderWindow";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const previewBuildsMock = vi.fn();
const toggleMediaPlayMock = vi.fn();

vi.mock("../../actions", async () => {
  const actual = await vi.importActual<typeof import("../../actions")>("../../actions");
  return {
    ...actual,
    execute: vi.fn(async () => {}),
    previewBuilds: (...args: unknown[]) => previewBuildsMock(...args),
  };
});

vi.mock("../../mediaActions", async () => {
  const actual = await vi.importActual<typeof import("../../mediaActions")>("../../mediaActions");
  return {
    ...actual,
    toggleMediaPlay: (...args: unknown[]) => toggleMediaPlayMock(...args),
  };
});

function makeSlideObjects(): SlideObject[] {
  return [
    {
      id: "v1",
      frame: { x: 100, y: 100, width: 640, height: 360, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: true,
      content: {
        type: "video",
        media: "m_v1",
        poster: "m_p1",
        posterTimeMs: 0,
        volume: 1,
        playAcrossSlides: false,
        repeat: "none",
        trimStartMs: 0,
        fileName: "media1.mp4",
        description: "demo_video.mp4",
      },
    },
    {
      id: "a1",
      frame: { x: 800, y: 200, width: 120, height: 120, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: false,
      content: {
        type: "audio",
        media: "m_a1",
        volume: 1,
        playAcrossSlides: false,
        repeat: "none",
        trimStartMs: 0,
        fileName: "media2.m4a",
        description: "demo_audio.m4a",
      },
    },
    {
      id: "sh1",
      frame: { x: 50, y: 50, width: 200, height: 100, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: false,
      content: {
        type: "shape",
        geometry: { type: "rectangle" },
        fill: { type: "solid", color: "#3366ff" },
      },
    },
    {
      id: "sh2",
      frame: { x: 300, y: 300, width: 100, height: 100, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: false,
      content: { type: "shape", geometry: { type: "ellipse" }, fill: { type: "none" } },
    },
    {
      id: "img1",
      frame: { x: 300, y: 300, width: 100, height: 100, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: false,
      content: { type: "image", media: "m_i1", description: "" },
    },
    {
      id: "st1",
      frame: { x: 300, y: 300, width: 100, height: 100, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: false,
      content: { type: "shape", geometry: { type: "rectangle" }, fill: { type: "solid", color: "#ff0000" }, text: { body: { paragraphs: [{ runs: [{ text: "Привет" }] }] } } } as never,
    },
    {
      id: "nm1",
      name: "Логотип",
      frame: { x: 300, y: 300, width: 100, height: 100, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: false,
      content: { type: "shape", geometry: { type: "rectangle" }, fill: { type: "solid", color: "#00ff00" } },
    },
    {
      id: "gal1",
      frame: { x: 300, y: 300, width: 300, height: 200, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: false,
      content: {
        type: "gallery",
        images: [
          { media: "m1", description: "", fileName: "1_r.png" },
          { media: "m2", description: "", fileName: "2_b.png" },
          { media: "m3", description: "", fileName: "3_g.png" },
        ],
        current: 1,
        captionPerImage: true,
        transition: { type: "dissolve", durationMs: 500 },
      },
    } as never,
    {
      id: "t1",
      frame: { x: 300, y: 300, width: 100, height: 100, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: false,
      content: { type: "text", text: { body: { paragraphs: [{ runs: [{ text: "Заголовок" }] }] } } } as never,
    },
  ];
}

let root: Root | null = null;
let host: HTMLDivElement | null = null;

function mountOrder(builds: Build[], selectedObjects: string[] = []) {
  useDocument.setState({
    doc: "d1",
    currentSlide: "s1",
    presentation: {
      title: "T",
      slideSize: { width: 1920, height: 1080 },
      slides: [
        {
          id: "s1",
          layout: "blank",
          objects: makeSlideObjects(),
          notes: "",
          builds,
          skipped: false,
          indent: 0,
          collapsed: false,
          comments: [],
        },
      ],
    } as never,
  });
  useEditor.setState({ selectedObjects });
  useBuildOrderWindow.setState({ open: true });
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => {
    root!.render(createElement(BuildOrderWindow));
  });
  return document.body.querySelector<HTMLElement>('[role="dialog"][aria-label="Порядок"]')!;
}

beforeEach(() => {
  previewBuildsMock.mockClear();
  toggleMediaPlayMock.mockClear();
});

afterEach(() => {
  if (root) {
    act(() => root!.unmount());
    root = null;
  }
  host?.remove();
  host = null;
  useBuildOrderWindow.setState({ open: false });
});

describe("BuildOrderWindow (окно «Порядок» как в Keynote 14.5)", () => {
  it("подсвечивает все строки сборок выбранного объекта (Начать + Остановить) и показывает «После перехода» на строке 1", () => {
    const builds: Build[] = [
      { id: "b1", object: "v1", phase: "in", effect: { type: "startMovie" }, trigger: { type: "afterPrevious", delayMs: 0 }, durationMs: 0, delivery: "allAtOnce" },
      { id: "b2", object: "a1", phase: "in", effect: { type: "startAudio" }, trigger: { type: "onClick" }, durationMs: 0, delivery: "allAtOnce" },
      { id: "b3", object: "a1", phase: "out", effect: { type: "stopAudio" }, trigger: { type: "afterPrevious", delayMs: 500 }, durationMs: 0, delivery: "allAtOnce" },
    ];
    const dlg = mountOrder(builds, ["a1"]);
    const rows = [...dlg.querySelectorAll<HTMLLIElement>(".build-order__row")];
    expect(rows).toHaveLength(3);
    // У аудио выделены обе строки: «Запустить аудио» и «Остановить аудио» (как в Keynote 14.5).
    expect(rows[0].classList.contains("build-order__row--on")).toBe(false);
    expect(rows[1].classList.contains("build-order__row--on")).toBe(true);
    expect(rows[2].classList.contains("build-order__row--on")).toBe(true);
    // Строка 1 показывает миниатюру видео-заставки.
    expect(rows[0].querySelector(".build-order__icon--thumb img")).toBeTruthy();

    // Клик по строке 1 переводит подсветку только на видео и показывает «После перехода».
    act(() => rows[0].click());
    expect(rows[0].classList.contains("build-order__row--on")).toBe(true);
    expect(rows[1].classList.contains("build-order__row--on")).toBe(false);
    expect(rows[2].classList.contains("build-order__row--on")).toBe(false);
    const startSelect = dlg.querySelector<HTMLSelectElement>('select[aria-label="Начало сборки"]')!;
    expect(startSelect.value).toBe("afterPrevious");
    expect([...startSelect.options].find((o) => o.value === "afterPrevious")?.textContent).toBe("После перехода");
  });

  it("кнопка «Просмотреть» в подвале запускает просмотр визуальной сборки и воспроизведение медиа-сборки", () => {
    const builds: Build[] = [
      { id: "b1", object: "v1", phase: "in", effect: { type: "startMovie" }, trigger: { type: "afterPrevious", delayMs: 0 }, durationMs: 0, delivery: "allAtOnce" },
      { id: "b2", object: "sh1", phase: "in", effect: { type: "dissolve" }, trigger: { type: "onClick" }, durationMs: 600, delivery: "allAtOnce" },
    ];
    const dlg = mountOrder(builds, ["v1"]);
    const previewBtn = dlg.querySelector<HTMLButtonElement>(".build-order__preview-btn")!;
    expect(previewBtn).toBeTruthy();
    expect(previewBtn.disabled).toBe(false);
    expect(previewBtn.textContent).toContain("Просмотреть");

    act(() => previewBtn.click());
    expect(toggleMediaPlayMock).toHaveBeenCalledWith("v1");
    expect(previewBuildsMock).not.toHaveBeenCalled();

    const rows = [...dlg.querySelectorAll<HTMLLIElement>(".build-order__row")];
    act(() => rows[1].click());
    act(() => previewBtn.click());
    expect(previewBuildsMock).toHaveBeenCalledWith("s1", ["b2"]);
  });

  it("кнопка «Просмотреть» неактивна, когда на слайде нет сборок", () => {
    const dlg = mountOrder([]);
    const previewBtn = dlg.querySelector<HTMLButtonElement>(".build-order__preview-btn")!;
    expect(previewBtn.disabled).toBe(true);
  });
});

describe("окно «Порядок»: имена и миниатюры объектов, как у Keynote 14", () => {
  const dissolve = (id: string, object: string): Build => ({ id, object, phase: "in", effect: { type: "dissolve" }, trigger: { type: "onClick" }, durationMs: 1000, delivery: "allAtOnce" });
  const rowsOf = (dlg: HTMLElement) => [...dlg.querySelectorAll<HTMLLIElement>(".build-order__row")];
  const nameOf = (row: HTMLElement) => row.querySelector(".build-order__name")!.textContent;

  it("у безымянной фигуры — её название из библиотеки фигур, без номера (замер K96)", () => {
    const dlg = mountOrder([dissolve("b1", "sh2"), dissolve("b2", "sh1"), dissolve("b3", "img1"), dissolve("b4", "nm1")]);
    expect(rowsOf(dlg).map(nameOf)).toEqual(["Кружок", "Квадрат", "Изображение", "Логотип"]);
  });

  it("у фигуры с текстом и надписи имя — их текст", () => {
    const dlg = mountOrder([dissolve("b1", "st1"), dissolve("b2", "t1")]);
    expect(rowsOf(dlg).map(nameOf)).toEqual(["Привет", "Заголовок"]);
  });

  it("у фигуры — миниатюра её формы с её заливкой, у картинки — сама картинка, у надписи — значок текста", () => {
    const dlg = mountOrder([dissolve("b1", "sh1"), dissolve("b2", "sh2"), dissolve("b3", "img1"), dissolve("b4", "t1")]);
    const [rect, oval, image, text] = rowsOf(dlg);
    const rectPath = rect.querySelector(".build-order__icon--shape svg path")!;
    expect(rectPath.getAttribute("fill")).toBe(docColorCss("#3366ff"));
    const ovalPath = oval.querySelector(".build-order__icon--shape svg path")!;
    expect(ovalPath.getAttribute("d")).not.toBe(rectPath.getAttribute("d"));
    expect(image.querySelector(".build-order__icon--thumb img")!.getAttribute("src")).toContain("m_i1");
    expect(text.querySelector(".build-order__icon--text")).toBeTruthy();
  });

  it("в миниатюре фигуры с текстом виден её текст", () => {
    const dlg = mountOrder([dissolve("b1", "st1")]);
    expect(rowsOf(dlg)[0].querySelector(".build-order__icon--shape svg text")?.textContent).toBe("Привет");
  });
});

describe("окно «Порядок»: строки кадров галереи и Delete, как у Keynote 14.5", () => {
  const step = (id: string): Build => ({ id, object: "gal1", phase: "action", effect: { type: "dissolve" }, trigger: { type: "onClick" }, durationMs: 500, delivery: "allAtOnce" });
  const shapeIn: Build = { id: "bs", object: "sh1", phase: "in", effect: { type: "appear" }, trigger: { type: "onClick" }, durationMs: 0, delivery: "allAtOnce" };
  const on = (dialog: HTMLElement) => [...dialog.querySelectorAll(".build-order__row")].map((r) => r.classList.contains("build-order__row--on"));
  const pressDelete = (dialog: HTMLElement) => {
    const ev = new KeyboardEvent("keydown", { key: "Backspace", bubbles: true, cancelable: true });
    act(() => {
      dialog.dispatchEvent(ev);
    });
    return ev;
  };
  beforeEach(() => vi.mocked(execute).mockClear());

  it("галерея выделена на холсте (виден 2-й кадр) — подсвечена только его строка, в миниатюрах всегда 1-й кадр", () => {
    const dialog = mountOrder([step("g1"), step("g2"), shapeIn], ["gal1"]);
    expect(on(dialog)).toEqual([false, true, false]);
    const thumbs = [...dialog.querySelectorAll(".build-order__row")].slice(0, 2).map((r) => r.querySelector("img")!.getAttribute("src"));
    expect(thumbs.every((src) => src!.includes("m1"))).toBe(true);
  });

  it("Delete на строке кадра убирает всё действие галереи, ставит переход «Нет» одной отменой и открывает «Сборку»", () => {
    useAnimatePhase.setState({ phase: "action" });
    const dialog = mountOrder([step("g1"), step("g2"), shapeIn], ["gal1"]);
    const ev = pressDelete(dialog);
    expect(ev.defaultPrevented).toBe(true);
    const cmd = vi.mocked(execute).mock.calls[0][0] as { type: string; commands: { type: string; builds?: Build[]; objects?: SlideObject[] }[] };
    expect(cmd.type).toBe("batch");
    const setBuilds = cmd.commands.find((c) => c.type === "setBuilds")!;
    expect(setBuilds.builds).toEqual([shapeIn]);
    const updated = cmd.commands.find((c) => c.type === "updateObjects")!.objects![0];
    expect((updated.content as { transition?: unknown }).transition).toEqual({ type: "none" });
    expect(useAnimatePhase.getState().phase).toBe("in");
  });

  it("Delete на обычной строке убирает только её", () => {
    const dialog = mountOrder([step("g1"), step("g2"), shapeIn], ["sh1"]);
    pressDelete(dialog);
    const cmd = vi.mocked(execute).mock.calls[0][0] as { commands: { type: string; builds?: Build[] }[] };
    expect(cmd.commands).toEqual([{ type: "setBuilds", slide: "s1", builds: [step("g1"), step("g2")] }]);
  });

  it("без выделенной строки Delete ничего не делает", () => {
    const dialog = mountOrder([step("g1"), step("g2"), shapeIn], []);
    pressDelete(dialog);
    expect(vi.mocked(execute)).not.toHaveBeenCalled();
    const delay = dialog.querySelector<HTMLInputElement>('input[aria-label="Задержка сборки"]');
    expect(delay?.value).toBe("");
  });
});
