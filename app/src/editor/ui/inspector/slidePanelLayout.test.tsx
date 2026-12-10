// @vitest-environment happy-dom
// Карточка «Макет слайда» в инспекторе открывает окно «Выбор макета» с миниатюрами, как у Keynote 14.5
// (сверка 05.12), а не текстовое меню.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

const executed: unknown[] = [];
vi.mock("../../actions", () => ({
  execute: (cmd: unknown) => {
    executed.push(cmd);
    return Promise.resolve();
  },
  enterLayoutEditing: () => undefined,
}));
vi.mock("../../../core/api", () => ({ core: { renderSlideSvg: async (_d: string, id: string) => `<svg data-id="${id}"></svg>` } }));
vi.mock("./SlideDecor", () => ({ SlideDecor: () => null }));
vi.mock("./SlideBackground", () => ({ SlideBackground: () => null }));

const theme = { layouts: [{ id: "title", name: "Заголовок", objects: [] }, { id: "photo", name: "Фото", objects: [] }] };
const presentation = { theme, slides: [{ id: "s1", layout: "title" }] };
vi.mock("./common", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./common")>()),
  useSelection: () => ({ presentation, slide: presentation.slides[0] }),
}));

import { useDocument } from "../../../core/store";
import { SlidePanel } from "./SlidePanel";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  executed.length = 0;
});

async function mount() {
  useDocument.setState({ doc: "d1" } as never);
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(SlidePanel)));
}

describe("карточка «Макет слайда»", () => {
  it("открывает окно «Выбор макета» с миниатюрами макетов", async () => {
    await mount();
    await act(async () => (document.querySelector(".layout-card") as HTMLButtonElement).click());
    const picker = document.querySelector(".layout-picker");
    expect(picker?.querySelector(".popover__title")?.textContent).toBe("Выбор макета");
    expect([...document.querySelectorAll(".layout-picker__item")].map((b) => b.getAttribute("aria-label"))).toEqual(["Заголовок", "Фото"]);
  });

  it("щелчок по миниатюре меняет макет слайда и закрывает окно", async () => {
    await mount();
    await act(async () => (document.querySelector(".layout-card") as HTMLButtonElement).click());
    await act(async () => (document.querySelector('.layout-picker__item[aria-label="Фото"]') as HTMLButtonElement).click());
    expect(executed).toEqual([{ type: "setSlideLayout", slide: "s1", layout: "photo" }]);
    expect(document.querySelector(".layout-picker")).toBeNull();
  });
});
