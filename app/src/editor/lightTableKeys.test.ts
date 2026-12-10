// @vitest-environment happy-dom
// Клавиши на световом столе (фокус на нём): стрелки ходят по сетке — ←→ на слайд, ↑↓ на ряд,
// скрытые пропущенные минуют; Delete удаляет выбранные слайды, ⌘C копирует их.
import { beforeEach, describe, expect, it, vi } from "vitest";

const actions = vi.hoisted(() => ({
  goToSlide: vi.fn(),
  deleteSelection: vi.fn(async () => {}),
  copySelection: vi.fn(() => true),
}));
vi.mock("./actions", () => ({
  ...actions,
  currentSlide: () => null,
  selectedObjects: () => [],
}));
vi.mock("./ui/ChartReferenceLines", () => ({ deleteSelectedReferenceLine: async () => false }));
vi.mock("./EditorWindow", () => ({ EditorWindow: () => null }));
vi.mock("@tauri-apps/api/webview", () => ({ getCurrentWebview: () => ({}) }));

import { useDocument } from "../core/store";
import { useEditor } from "./editorState";
import { onKeyDown } from "./index";
import { setLightTableColumns } from "./lightTableView";

const press = (key: string, mods: KeyboardEventInit = {}) => {
  const e = new KeyboardEvent("keydown", { key, cancelable: true, ...mods, ...(key === "c" ? { code: "KeyC" } : {}) });
  onKeyDown(e);
  return e;
};

const slides = (skipped: number[] = []) =>
  Array.from({ length: 9 }, (_, i) => ({ id: `s${i}`, layout: "l", indent: 0, collapsed: false, skipped: skipped.includes(i), objects: [] }));

function table(current: string, view: Record<string, unknown> = {}, skipped: number[] = []) {
  useDocument.setState({ presentation: { slides: slides(skipped) }, currentSlide: current, documentPresentation: { view: { navigatorHidden: false, lightTable: true, ...view } }, layoutMode: false } as never);
}

beforeEach(() => {
  Object.values(actions).forEach((f) => f.mockClear());
  useEditor.setState({ focus: "navigator", selectedObjects: [], selectedSlides: [], editing: null, activeCell: null, layoutDialog: null } as never);
  setLightTableColumns(4);
});

const went = () => actions.goToSlide.mock.calls.map((c) => c[0]);

describe("стрелки на световом столе", () => {
  it("← → — соседний слайд, ↑ ↓ — тот же столбец на ряд выше или ниже", () => {
    table("s5");
    for (const k of ["ArrowRight", "ArrowLeft", "ArrowUp"]) expect(press(k).defaultPrevented).toBe(true);
    expect(went()).toEqual(["s6", "s4", "s1"]);
    table("s1");
    press("ArrowDown");
    expect(went()).toEqual(["s6", "s4", "s1", "s5"]);
    expect(useEditor.getState().focus).toBe("navigator");
  });

  it("за краем сетки ↑ ↓ никуда не ведут, ← → упираются в первый и последний", () => {
    table("s6");
    press("ArrowDown");
    table("s2");
    press("ArrowUp");
    table("s0");
    press("ArrowLeft");
    table("s8");
    press("ArrowRight");
    expect(went()).toEqual([]);
  });

  it("скрытые пропущенные слайды стрелки минуют", () => {
    table("s0", { skippedHidden: true }, [1, 2]);
    press("ArrowRight");
    press("ArrowDown");
    // Видны s0 s3 s4 s5 | s6 s7 s8: вниз от s0 — s6.
    expect(went()).toEqual(["s3", "s6"]);
  });

  it("вне стола ↑ ↓ в ленте — по одному слайду, как раньше", () => {
    useDocument.setState({ documentPresentation: { view: { navigatorHidden: false } } } as never);
    useDocument.setState({ currentSlide: "s5" } as never);
    press("ArrowDown");
    expect(went()).toEqual(["s6"]);
  });
});

describe("Delete и ⌘C на световом столе", () => {
  it("Delete — удаление выбранного (слайдов: фокус на столе), ⌘C — копирование", async () => {
    table("s3");
    useEditor.setState({ selectedSlides: ["s3", "s4"] });
    expect(press("Delete").defaultPrevented).toBe(true);
    await vi.waitFor(() => expect(actions.deleteSelection).toHaveBeenCalledTimes(1));
    expect(useEditor.getState().focus).toBe("navigator");
    press("c", { metaKey: true });
    expect(actions.copySelection).toHaveBeenCalledWith(null);
  });
});
