// «Удалить фон» в окне: отказ виден человеку, повторное нажатие во время вырезания не запускает второе.
import { afterEach, beforeEach, expect, test, vi } from "vitest";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("./actions", () => ({ IMAGE_EXTENSIONS: [], seal: vi.fn(), selectedObjects: vi.fn(() => []), updateObjects: vi.fn(() => Promise.resolve()) }));
vi.mock("./editorApi", () => ({ editorApi: { imageRemoveBackground: vi.fn(), backgroundRemovalAvailable: vi.fn() } }));

import type { SlideObject } from "../bindings/SlideObject";
import { useDocument } from "../core/store";
import { editorApi } from "./editorApi";
import { loadBackgroundRemoval, removeBackground, useImageMode } from "./imageActions";

const picture = { id: "pic", content: { type: "image", media: "m1" } } as unknown as SlideObject;

beforeEach(() => {
  useDocument.setState({ doc: "d1", error: null } as never);
  useImageMode.setState({ mode: null });
});
afterEach(() => vi.mocked(editorApi.imageRemoveBackground).mockReset());

test("отказ вырезания показан сообщением, как другие ошибки окна", async () => {
  vi.mocked(editorApi.imageRemoveBackground).mockRejectedValue("Нельзя удалить фон: на картинке не найден предмет.");
  await removeBackground(picture);
  expect(useDocument.getState().error).toBe("Нельзя удалить фон: на картинке не найден предмет.");
  expect(useImageMode.getState().mode).toEqual({ kind: "instantAlpha", object: "pic" });
});

test("второе нажатие, пока идёт первое вырезание, отсекается", async () => {
  let finish!: (v: { id: string }) => void;
  vi.mocked(editorApi.imageRemoveBackground).mockReturnValue(new Promise((r) => (finish = r)) as never);
  const first = removeBackground(picture);
  await removeBackground(picture);
  finish({ id: "cut" });
  await first;
  expect(editorApi.imageRemoveBackground).toHaveBeenCalledTimes(1);
  // После конца первого можно снова.
  vi.mocked(editorApi.imageRemoveBackground).mockResolvedValue({ id: "cut2" } as never);
  await removeBackground(picture);
  expect(editorApi.imageRemoveBackground).toHaveBeenCalledTimes(2);
});

test("доступность «Удалить фон» берётся у окна; сбой проверки — выключено", async () => {
  vi.mocked(editorApi.backgroundRemovalAvailable).mockResolvedValue(true);
  await loadBackgroundRemoval();
  expect(useImageMode.getState().backgroundRemoval).toBe(true);
  vi.mocked(editorApi.backgroundRemovalAvailable).mockRejectedValue(new Error("нет команды"));
  await loadBackgroundRemoval();
  expect(useImageMode.getState().backgroundRemoval).toBe(false);
});
