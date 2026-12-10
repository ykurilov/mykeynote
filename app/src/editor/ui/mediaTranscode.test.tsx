// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

const listeners = new Map<string, (ev: { payload: unknown }) => void>();

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, cb: (ev: { payload: unknown }) => void) => {
    listeners.set(name, cb);
    return () => {
      listeners.delete(name);
    };
  }),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  message: vi.fn(async () => {}),
  open: vi.fn(async () => null),
}));

import { message } from "@tauri-apps/plugin-dialog";
import { core } from "../../core/api";
import { useDocument } from "../../core/store";
import { insertVideosFromPaths, optimizeSelectedMovies } from "../mediaActions";
import {
  cancelActiveMediaTranscode,
  finishMediaTranscode,
  startMediaTranscode,
  updateMediaTranscode,
  useMediaTranscode,
} from "../mediaTranscodeState";
import { MediaTranscodeModal, MediaTranscodeModalHost } from "./MediaTranscodeModal";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  listeners.clear();
  useMediaTranscode.setState({ job: null, onCancel: null });
  useDocument.setState({ doc: null, presentation: null, error: null });
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function mount(node: React.ReactElement) {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(node));
  return host;
}

describe("MediaTranscodeModal", () => {
  it("показывает заголовок, полосу прогресса без процентов и отменяется по кнопке и Escape", () => {
    const onCancel = vi.fn();
    const host = mount(
      createElement(MediaTranscodeModal, {
        title: "Преобразование «clip.mov» в H.264…",
        progress: 0.42,
        cancelling: false,
        onCancel,
      }),
    );

    const bar = host.querySelector("[role='progressbar']") as HTMLElement;
    expect(bar.getAttribute("aria-valuenow")).toBe("42");
    expect(host.textContent).toContain("Преобразование «clip.mov» в H.264…");
    expect(host.textContent).not.toContain("%");

    const btn = host.querySelector("button") as HTMLButtonElement;
    expect(btn.disabled).toBe(false);
    expect(btn.textContent).toBe("Отменить");
    act(() => btn.click());
    expect(onCancel).toHaveBeenCalledTimes(1);

    act(() => {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    expect(onCancel).toHaveBeenCalledTimes(2);
  });

  it("в состоянии отмены блокирует кнопку и не шлёт повторные отмены по Escape", () => {
    const onCancel = vi.fn();
    const host = mount(
      createElement(MediaTranscodeModal, {
        title: "Преобразование «clip.mov» в H.264…",
        progress: 0.65,
        cancelling: true,
        onCancel,
      }),
    );

    const btn = host.querySelector("button") as HTMLButtonElement;
    expect(btn.disabled).toBe(true);
    expect(btn.textContent).toBe("Отмена…");
    act(() => {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    expect(onCancel).not.toHaveBeenCalled();
  });

  it("не мигает на быстрых файлах и сразу открывается по событию прогресса", () => {
    vi.useFakeTimers();
    const onCancel = vi.fn();
    const host = mount(createElement(MediaTranscodeModalHost));

    act(() => startMediaTranscode("j1", "Преобразование «demo.mov» в H.264…", onCancel, 250));
    expect(host.querySelector("[role='dialog']")).toBeNull();

    act(() => updateMediaTranscode("j1", { progress: 0.25 }));
    expect(host.querySelector("[role='dialog']")).not.toBeNull();
    expect(host.querySelector("[role='progressbar']")?.getAttribute("aria-valuenow")).toBe("25");

    act(() => cancelActiveMediaTranscode());
    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(useMediaTranscode.getState().job?.cancelling).toBe(true);

    act(() => finishMediaTranscode("j1"));
    expect(host.querySelector("[role='dialog']")).toBeNull();
  });

  it("insertVideosFromPaths передаёт jobId, обновляет прогресс и при отмене не вставляет файл и не пишет ошибку", async () => {
    useDocument.setState({ doc: "d1", error: null } as never);
    let rejectAdd!: (err: unknown) => void;
    const addSpy = vi.spyOn(core, "addVideo").mockImplementation(
      () =>
        new Promise((_, reject) => {
          rejectAdd = reject;
        }),
    );
    const cancelSpy = vi.spyOn(core, "cancelMediaTranscode").mockResolvedValue(true);

    const pending = insertVideosFromPaths(["/tmp/heavy_prores.mov"]);
    await vi.waitFor(() => expect(addSpy).toHaveBeenCalledTimes(1));
    const jobId = addSpy.mock.calls[0][3] as string;
    expect(typeof jobId).toBe("string");

    const cb = listeners.get("media-transcode-progress");
    expect(cb).toBeDefined();
    act(() => cb!({ payload: { jobId, progress: 0.5 } }));
    expect(useMediaTranscode.getState().job?.visible).toBe(true);
    expect(useMediaTranscode.getState().job?.progress).toBeCloseTo(0.5, 4);

    act(() => cancelActiveMediaTranscode());
    expect(cancelSpy).toHaveBeenCalledWith(jobId);

    rejectAdd({ code: "cancelled", message: "операция отменена" });
    await pending;

    expect(useMediaTranscode.getState().job).toBeNull();
    expect(useDocument.getState().error).toBeNull();
  });

  it("поздняя отмена не отбрасывает уже успешную вставку видео (не оставляет медиа без объекта)", async () => {
    useDocument.setState({
      doc: "d1",
      currentSlide: "s1",
      error: null,
      presentation: {
        slideSize: { width: 1920, height: 1080 },
        slides: [{ id: "s1", layoutId: "l1", objects: [], skipped: false }],
      },
    } as never);
    let resolveAdd!: (val: unknown) => void;
    const addSpy = vi.spyOn(core, "addVideo").mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveAdd = resolve;
        }) as never,
    );
    const executeSpy = vi.spyOn(core, "execute").mockResolvedValue({} as never);
    vi.spyOn(core, "cancelMediaTranscode").mockResolvedValue(false);

    const pending = insertVideosFromPaths(["/tmp/finished_just_in_time.mov"]);
    await vi.waitFor(() => expect(addSpy).toHaveBeenCalledTimes(1));

    // Пользователь нажал «Отменить» в последний момент, но ядро уже успело вернуть успех.
    act(() => cancelActiveMediaTranscode());
    resolveAdd({
      media: { id: "m-new", mime: "video/mp4", pixelSize: [1280, 720], durationMs: 3000 },
      poster: { id: "p-new", mime: "image/jpeg", pixelSize: [1280, 720] },
    });
    await pending;

    expect(executeSpy).toHaveBeenCalledTimes(1);
    expect(useMediaTranscode.getState().job).toBeNull();
    expect(useDocument.getState().error).toBeNull();
  });

  it("в пачке из двух видео отмена на втором останавливает пачку и не вставляет объекты", async () => {
    useDocument.setState({
      doc: "d1",
      currentSlide: "s1",
      error: null,
      presentation: {
        slideSize: { width: 1920, height: 1080 },
        slides: [{ id: "s1", layoutId: "l1", objects: [], skipped: false }],
      },
    } as never);
    let rejectSecond!: (err: unknown) => void;
    const addSpy = vi
      .spyOn(core, "addVideo")
      .mockResolvedValueOnce({
        media: { id: "m-1", mime: "video/mp4", pixelSize: [1280, 720], durationMs: 2000 },
        poster: { id: "p-1", mime: "image/jpeg", pixelSize: [1280, 720] },
      } as never)
      .mockImplementationOnce(
        () =>
          new Promise((_, reject) => {
            rejectSecond = reject;
          }) as never,
      );
    const executeSpy = vi.spyOn(core, "execute").mockResolvedValue({} as never);
    vi.spyOn(core, "cancelMediaTranscode").mockResolvedValue(true);

    const pending = insertVideosFromPaths(["/tmp/first.mov", "/tmp/second.mov"]);
    await vi.waitFor(() => expect(addSpy).toHaveBeenCalledTimes(2));

    act(() => cancelActiveMediaTranscode());
    rejectSecond({ code: "cancelled", message: "операция отменена" });
    await pending;

    expect(executeSpy).not.toHaveBeenCalled();
    expect(useMediaTranscode.getState().job).toBeNull();
    expect(useDocument.getState().error).toBeNull();
  });

  it("optimizeSelectedMovies реагирует на прогресс и чисто завершается при отмене", async () => {
    const videoObj = {
      id: "v1",
      frame: { x: 0, y: 0, width: 320, height: 180, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: true,
      content: {
        type: "video",
        media: "m1",
        fileName: "media1.mov",
        posterTimeMs: 0,
        trimStartMs: 0,
        volume: 1,
        repeat: "none",
        playAcrossSlides: false,
      },
    };
    useDocument.setState({
      doc: "d1",
      currentSlide: "s1",
      error: null,
      presentation: {
        slideSize: { width: 1920, height: 1080 },
        slides: [{ id: "s1", layoutId: "l1", objects: [videoObj], skipped: false }],
      },
    } as never);
    const { useEditor } = await import("../editorState");
    useEditor.setState({ selectedObjects: ["v1"] } as never);

    let rejectOpt!: (err: unknown) => void;
    const optSpy = vi.spyOn(core, "optimizeMovies").mockImplementation(
      () =>
        new Promise((_, reject) => {
          rejectOpt = reject;
        }),
    );
    const cancelSpy = vi.spyOn(core, "cancelMediaTranscode").mockResolvedValue(true);

    const pending = optimizeSelectedMovies();
    await vi.waitFor(() => expect(optSpy).toHaveBeenCalledTimes(1));
    const jobId = optSpy.mock.calls[0][2] as string;
    expect(typeof jobId).toBe("string");

    const cb = listeners.get("media-transcode-progress");
    act(() => cb!({ payload: { jobId, progress: 0.7 } }));
    expect(useMediaTranscode.getState().job?.title).toBe("Преобразование «media1.mov» в H.264…");
    expect(useMediaTranscode.getState().job?.progress).toBeCloseTo(0.7, 4);

    act(() => cancelActiveMediaTranscode());
    expect(cancelSpy).toHaveBeenCalledWith(jobId);

    rejectOpt({ code: "cancelled", message: "операция отменена" });
    await pending;

    expect(useMediaTranscode.getState().job).toBeNull();
    expect(useDocument.getState().error).toBeNull();
  });

  it("поздняя отмена в optimizeSelectedMovies после успеха ядра применяет итог как успех", async () => {
    const videoObj = {
      id: "v1",
      frame: { x: 0, y: 0, width: 320, height: 180, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: true,
      content: {
        type: "video",
        media: "m1",
        fileName: "media1.mov",
        posterTimeMs: 0,
        trimStartMs: 0,
        volume: 1,
        repeat: "none",
        playAcrossSlides: false,
      },
    };
    useDocument.setState({
      doc: "d1",
      currentSlide: "s1",
      error: null,
      presentation: {
        slideSize: { width: 1920, height: 1080 },
        slides: [{ id: "s1", layoutId: "l1", objects: [videoObj], skipped: false }],
      },
    } as never);
    const { useEditor } = await import("../editorState");
    useEditor.setState({ selectedObjects: ["v1"] } as never);

    let resolveOpt!: (val: unknown) => void;
    const optSpy = vi.spyOn(core, "optimizeMovies").mockImplementation(
      () =>
        new Promise((resolve) => {
          resolveOpt = resolve;
        }) as never,
    );
    vi.spyOn(core, "cancelMediaTranscode").mockResolvedValue(false);
    vi.mocked(message).mockClear();

    const pending = optimizeSelectedMovies();
    await vi.waitFor(() => expect(optSpy).toHaveBeenCalledTimes(1));

    act(() => cancelActiveMediaTranscode());
    resolveOpt({ optimized: 1, alreadyOptimal: 0, failed: 0, notes: [] });
    await pending;

    expect(message).toHaveBeenCalledWith("Фильм оптимизирован для iPhone и iPad (H.264).", {
      title: "MyKeynote",
      kind: "info",
    });
    expect(useMediaTranscode.getState().job).toBeNull();
  });
});
