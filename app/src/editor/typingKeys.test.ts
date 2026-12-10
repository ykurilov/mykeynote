// @vitest-environment happy-dom
// Ветки onKeyDown вокруг набора без выделения (Keynote, замеры 30.11).
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { SlideObject } from "../bindings/SlideObject";
import { plainText } from "./logic/objects";

const slide = vi.hoisted(() => ({ objects: [] as unknown[] }));
vi.mock("./actions", () => ({
  currentSlide: () => ({ id: "s1", objects: slide.objects }),
  selectedObjects: () => slide.objects.filter((o) => (o as { id: string }).id === "body"),
}));
vi.mock("./EditorWindow", () => ({ EditorWindow: () => null }));
vi.mock("@tauri-apps/api/webview", () => ({ getCurrentWebview: () => ({}) }));

import { useDocument } from "../core/store";
import { useEditor } from "./editorState";
import { onKeyDown } from "./index";

const text = (id: string, body: string, placeholder?: "title" | "body"): SlideObject => ({
  id,
  frame: { x: 0, y: 0, width: 100, height: 50, rotation: 0 },
  opacity: 1,
  locked: false,
  flipHorizontal: false,
  flipVertical: false,
  lockAspect: false,
  ...(placeholder ? { placeholder } : {}),
  content: { type: "text", text: plainText("body", body), fill: { type: "none" } },
});

const press = (key: string, mods: KeyboardEventInit = {}) => {
  const e = new KeyboardEvent("keydown", { key, cancelable: true, ...mods });
  onKeyDown(e);
  return e;
};

beforeEach(() => {
  slide.objects = [text("title", "Итоги", "title"), text("body", "Пункт", "body")];
  useEditor.setState({ focus: "canvas", selectedObjects: [], editing: null, activeCell: null, layoutDialog: null } as never);
  useDocument.setState({ layoutMode: false } as never);
});

describe("набор без выделения", () => {
  it("буква уходит в заголовок слайда и заменяет его текст", () => {
    const e = press("Ш");
    expect(e.defaultPrevented).toBe(true);
    expect(useEditor.getState().selectedObjects).toEqual(["title"]);
    expect(useEditor.getState().editing).toEqual({ kind: "text", object: "title", selectAll: true, typed: "Ш" });
  });

  it("выбран объект — буква заменяет его текст, а не заголовок (прежняя ветка)", () => {
    useEditor.setState({ selectedObjects: ["body"] });
    press("Ш");
    expect(useEditor.getState().editing).toEqual({ kind: "text", object: "body", selectAll: true, typed: "Ш" });
  });

  it("не перехватывается: ⌘, ⌥, идёт правка текста, правка макетов, фокус в ленте слайдов", () => {
    const untouched = (e: KeyboardEvent) => {
      expect(e.defaultPrevented).toBe(false);
      expect(useEditor.getState().selectedObjects).toEqual([]);
    };
    untouched(press("ш", { metaKey: true }));
    untouched(press("ш", { altKey: true }));
    expect(useEditor.getState().editing).toBeNull();

    const editing = { kind: "text", object: "body", selectAll: false } as const;
    useEditor.setState({ editing });
    untouched(press("ш"));
    expect(useEditor.getState().editing).toBe(editing);

    useEditor.setState({ editing: null });
    useDocument.setState({ layoutMode: true } as never);
    untouched(press("ш"));
    useDocument.setState({ layoutMode: false } as never);

    useEditor.setState({ focus: "navigator" });
    untouched(press("ш"));
    expect(useEditor.getState().editing).toBeNull();
  });
});
