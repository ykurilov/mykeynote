// @vitest-environment happy-dom
// Кнопка «Направляющие» на панели, как у Keynote 14.5 (k107): переключает «Вид › Скрыть/Показать направляющие»,
// подпись и подсказка — название пункта меню, доступна и без своих направляющих.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

class FakeResizeObserver {
  constructor(private cb: () => void) {}
  observe() {
    this.cb();
  }
  disconnect() {}
}
vi.stubGlobal("ResizeObserver", FakeResizeObserver);
Object.defineProperty(HTMLElement.prototype, "clientWidth", { configurable: true, get: () => 3000 });

const state = {
  doc: null,
  presentation: { theme: {} },
  currentSlide: null,
  layoutMode: false,
  documentPresentation: { view: { guidesHidden: false } as { guidesHidden?: boolean } },
};
vi.mock("../../core/store", () => ({
  useDocument: (sel?: (s: unknown) => unknown) => (sel ? sel(state) : state),
}));
const toggleGuides = vi.fn();
vi.mock("../guideActions", () => ({ toggleGuides: () => toggleGuides() }));
vi.mock("../commentActions", () => ({ addComment: vi.fn(), setCommentsHidden: vi.fn() }));
vi.mock("../../show", () => ({ startSlideshow: vi.fn(), useBehindWindowedShow: () => false }));
vi.mock("../actions", () => ({ addSlide: vi.fn(), insertImageFromDialog: vi.fn(), insertShape: vi.fn(), insertTable: vi.fn(), insertTextBox: vi.fn() }));
vi.mock("../navigatorView", () => ({ saveNavigatorView: vi.fn(), useNavigatorView: () => ({ hidden: false, width: 200 }) }));
vi.mock("../menuSync", () => ({ currentMenuState: () => ({ enabled: {} }) }));
vi.mock("../zoom", () => ({ setZoom: vi.fn(), useZoom: () => "fit", ZOOM_STEPS: [1] }));

import { DEFAULT_TOOLBAR } from "../logic/toolbarSet";
import { Toolbar } from "./Toolbar";
import { useToolbarSetup } from "../toolbarStore";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
beforeEach(() => useToolbarSetup.setState({ setup: { items: ["view", "guides", "flexSpace", "inspector"], display: "iconAndText" } }));
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  useToolbarSetup.setState({ setup: DEFAULT_TOOLBAR, customizing: false });
  toggleGuides.mockClear();
});

function mount() {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(createElement(Toolbar)));
}
const guidesButton = () =>
  [...document.querySelectorAll<HTMLButtonElement>(".toolbar__row button.tool")].find((b) => b.textContent?.includes("направляющие"));

describe("кнопка «Направляющие» на панели (k107)", () => {
  it("видны — «Скрыть направляющие», доступна и без своих линий; щелчок переключает", () => {
    state.documentPresentation.view = {};
    mount();
    const b = guidesButton();
    expect(b?.querySelector(".tool__label")?.textContent).toBe("Скрыть направляющие");
    expect(b?.title).toBe("Скрыть направляющие.");
    expect(b?.disabled).toBe(false);
    act(() => b!.click());
    expect(toggleGuides).toHaveBeenCalledTimes(1);
  });

  it("скрыты — «Показать направляющие»", () => {
    state.documentPresentation.view = { guidesHidden: true };
    mount();
    const b = guidesButton();
    expect(b?.querySelector(".tool__label")?.textContent).toBe("Показать направляющие");
    expect(b?.title).toBe("Показать направляющие.");
  });
});
