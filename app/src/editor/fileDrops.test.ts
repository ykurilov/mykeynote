// @vitest-environment happy-dom
// Картинка, брошенная из Finder, встаёт центром в точку отпускания, как в Keynote 14.5.
// Tauri на macOS отдаёт эту точку уже в пунктах окна, хотя тип — PhysicalPosition.
// Живой замер на Retina: делили на devicePixelRatio, и снимок вставал вдвое ближе к углу окна.
import { beforeEach, expect, it, vi } from "vitest";

import { useDocument } from "../core/store";
import type { Presentation } from "../core/types";
import { useEditor } from "./editorState";
import { listenFileDrops } from "./fileDrops";
import { dropMediaFiles } from "./mediaActions";

type DropHandler = (event: { payload: { type: string; paths: string[]; position: { x: number; y: number } } }) => void;
const drop = vi.hoisted(() => ({ handler: null as null | DropHandler }));

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async (h: DropHandler) => void (drop.handler = h) }),
}));
vi.mock("./mediaActions", () => ({ dropMediaFiles: vi.fn(async () => undefined) }));
const slide = vi.hoisted(() => ({ id: "s", objects: [] as { id: string; placeholder?: string; frame: { x: number; y: number; width: number; height: number } }[] }));
vi.mock("./actions", () => ({
  currentSlide: () => slide,
  mediaPlaceholderAt: (objects: typeof slide.objects, p: { x: number; y: number }) =>
    objects.find((o) => o.placeholder === "media" && p.x >= o.frame.x && p.x <= o.frame.x + o.frame.width && p.y >= o.frame.y && p.y <= o.frame.y + o.frame.height)?.id,
}));
vi.mock("../core/files", () => ({ openPresentationPath: vi.fn() }));

beforeEach(async () => {
  vi.mocked(dropMediaFiles).mockClear();
  slide.objects = [];
  useDocument.setState({ presentation: { slideSize: { width: 1920, height: 1080 }, slides: [{ id: "s", objects: [] }] } as unknown as Presentation });
  document.body.innerHTML = '<div class="stage"></div>';
  // Слайд на экране, как в окне на Mac: левый верхний угол (140, 217), ширина 960 пунктов.
  document.querySelector(".stage")!.getBoundingClientRect = () => ({ left: 140, top: 217, right: 1100, bottom: 757, width: 960, height: 540, x: 140, y: 217, toJSON: () => ({}) });
  await listenFileDrops();
});

it("на экране Retina картинка встаёт в точку отпускания, а не вдвое ближе к углу окна", () => {
  vi.stubGlobal("devicePixelRatio", 2);
  drop.handler!({ payload: { type: "drop", paths: ["/x/photo.jpg"], position: { x: 620, y: 487 } } });
  expect(dropMediaFiles).toHaveBeenCalledWith(["/x/photo.jpg"], { x: 960, y: 540 });
  vi.unstubAllGlobals();
});

it("файл над образцом фото — голубая рамка по образцу, как у Keynote 14.5 (кадр 05.12); над пустым местом слайда — ничего, пунктира нет", () => {
  slide.objects = [{ id: "ph", placeholder: "media", frame: { x: 480, y: 270, width: 960, height: 540 } }];
  const over = (x: number, y: number) => drop.handler!({ payload: { type: "over", paths: ["/x/photo.jpg"], position: { x, y } } });
  const ring = () => document.querySelector<HTMLElement>(".drop-placeholder");
  over(620, 487);
  expect(document.body.classList.contains("drop-target")).toBe(false);
  expect([ring()?.style.left, ring()?.style.top, ring()?.style.width, ring()?.style.height]).toEqual(["380px", "352px", "480px", "270px"]);
  over(150, 227);
  expect(ring()).toBeNull();
  over(620, 487);
  drop.handler!({ payload: { type: "leave", paths: [], position: { x: 0, y: 0 } } });
  expect(ring()).toBeNull();
  over(620, 487);
  drop.handler!({ payload: { type: "drop", paths: ["/x/photo.jpg"], position: { x: 620, y: 487 } } });
  expect(ring()).toBeNull();
});

it("фото, брошенное на слайд при фокусе в ленте, переводит фокус на холст: подсветка слайда в ленте серая, как у Keynote 14.5 (кадр 05.12)", () => {
  useEditor.setState({ focus: "navigator" });
  drop.handler!({ payload: { type: "drop", paths: ["/x/photo.jpg"], position: { x: 620, y: 487 } } });
  expect(useEditor.getState().focus).toBe("canvas");
});
