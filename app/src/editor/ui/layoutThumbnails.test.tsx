// @vitest-environment happy-dom
// Миниатюры окна «Добавление слайда» — настоящие мини-слайды, как у Keynote:
// их рисует ядро тем же рендером, что и слайды (с текстом заполнителей).
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

const renderSlideSvg = vi.fn(async (_doc: string, id: string, _prefix?: string, _hidden?: string[]) => `<svg data-id="${id}"></svg>`);
vi.mock("../../core/api", () => ({ core: { renderSlideSvg: (...a: [string, string, string?, string[]?]) => renderSlideSvg(...a) } }));

import type { Theme } from "../../bindings/Theme";
import { LayoutPicture, LayoutThumbnails } from "./LayoutThumbnails";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  renderSlideSvg.mockClear();
});

const theme = (ids: string[]) => ({ layouts: ids.map((id) => ({ id, name: id, objects: [] })) }) as unknown as Theme;

async function mount(doc: string, t: Theme) {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(LayoutThumbnails, { doc, theme: t, onPick: () => {} })));
}

describe("миниатюры макетов", () => {
  it("каждый макет — картинка ядра с его поверхности", async () => {
    await mount("d1", theme(["title", "blank"]));
    expect(renderSlideSvg.mock.calls.map((c) => c[1])).toEqual(["layout:title", "layout:blank"]);
    const shown = [...document.querySelectorAll(".layout-picker__item svg")].map((s) => s.getAttribute("data-id"));
    expect(shown).toEqual(["layout:title", "layout:blank"]);
    // Название кнопки — имя макета, а не текст картинки.
    expect([...document.querySelectorAll(".layout-picker__item")].map((b) => b.getAttribute("aria-label"))).toEqual(["title", "blank"]);
  });

  it("та же тема — картинки из памяти, без повторного рисования", async () => {
    const t = theme(["title"]);
    await mount("d2", t);
    act(() => root!.unmount());
    renderSlideSvg.mockClear();
    await mount("d2", t);
    expect(renderSlideSvg).not.toHaveBeenCalled();
    expect(document.querySelector(".layout-picker__item svg")?.getAttribute("data-id")).toBe("layout:title");
  });

  it("карточка «Макет слайда» в инспекторе — та же миниатюра макета, а не снимок слайда", async () => {
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(LayoutPicture, { doc: "d3", theme: theme(["title", "photo"]), layout: "photo", className: "layout-card__thumb" })));
    expect(document.querySelector(".layout-card__thumb svg")?.getAttribute("data-id")).toBe("layout:photo");
  });

  it("номер слайда «#» на миниатюрах не виден, как у Keynote", async () => {
    const t = { layouts: [{ id: "title", name: "title", objects: [{ id: "n1", placeholder: "slideNumber" }, { id: "t1", placeholder: "title" }] }] } as unknown as Theme;
    await mount("d4", t);
    expect(renderSlideSvg.mock.calls[0][3]).toEqual(["n1"]);
  });
});
