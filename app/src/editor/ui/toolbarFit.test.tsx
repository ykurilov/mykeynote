// @vitest-environment happy-dom
// Узкое окно: кнопки панели прячутся по очереди Keynote, справа встаёт ».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

let rowWidth = 2000;
class FakeResizeObserver {
  constructor(private cb: () => void) {}
  observe() {
    this.cb();
  }
  disconnect() {}
}
vi.stubGlobal("ResizeObserver", FakeResizeObserver);
Object.defineProperty(HTMLElement.prototype, "clientWidth", { configurable: true, get: () => rowWidth });

vi.mock("../../core/store", () => ({
  useDocument: (sel?: (s: unknown) => unknown) => {
    const state = { doc: null, presentation: null, currentSlide: null, layoutMode: false, documentPresentation: null };
    return sel ? sel(state) : state;
  },
}));
vi.mock("../commentActions", () => ({ addComment: vi.fn(), setCommentsHidden: vi.fn() }));
vi.mock("../../show", () => ({ startSlideshow: vi.fn(), useBehindWindowedShow: () => false }));
vi.mock("../actions", () => ({ addSlide: vi.fn(), insertImageFromDialog: vi.fn(), insertShape: vi.fn(), insertTable: vi.fn(), insertTextBox: vi.fn() }));
vi.mock("../navigatorView", () => ({ saveNavigatorView: vi.fn(), useNavigatorView: () => ({ hidden: false, width: 200 }) }));
vi.mock("../menuSync", () => ({ currentMenuState: () => ({ enabled: {} }) }));
vi.mock("../zoom", () => ({ setZoom: vi.fn(), useZoom: () => "fit", ZOOM_STEPS: [1] }));

import { DEFAULT_TOOLBAR } from "../logic/toolbarSet";
import { Toolbar, toolbarSlots } from "./Toolbar";
import { useToolbarSetup } from "../toolbarStore";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

function mount(width: number) {
  rowWidth = width;
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(createElement(Toolbar)));
}
const labels = () => [...document.querySelectorAll(".toolbar__row .tool__label")].map((l) => l.textContent);
// Масштаб 100 % — три цифры, кнопка «Масштаб» 73 пт.
const total = toolbarSlots(DEFAULT_TOOLBAR.items, "iconAndText", 73).reduce((s, x) => s + x.width, 0);

const overflow = () => document.querySelector('[aria-label="Другие кнопки"]');

// Ряд панели у нас начинается за навигатором (140 пт) с заходом на 3 пт: ширина ряда = окно − 137 пт
// (у Keynote — окно − 139 и 5 пт справа, итог тот же: кнопкам остаётся окно − 144).
const row = (window: number) => window - 137;
describe("ужатие панели инструментов по замеру Keynote", () => {
  it("всё помещается — все кнопки, без »", () => {
    mount(total + 7);
    expect(labels()).toContain("Масштаб");
    expect(labels()).toContain("Комментарий");
    expect(overflow()).toBeNull();
  });

  it("первым уходит «Комментарий», справа встаёт »", () => {
    mount(total + 6);
    expect(labels()).not.toContain("Комментарий");
    expect(labels()).toContain("Масштаб");
    expect(overflow()).not.toBeNull();
  });

  it("окно 910 пт, как на снимке экрана: спрятаны «Масштаб», «Комментарий», «Доступ»; «Диаграмма», «Анимация», «Документ» на месте", () => {
    mount(row(910));
    expect(labels()).not.toContain("Масштаб");
    expect(labels()).toEqual(["Вид", "Добавить слайд", "Пуск", "Таблица", "Диаграмма", "Текст", "Фигура", "Медиа", "Формат", "Анимация", "Документ"]);
  });

  it("окно 630 пт: остаются «Вид», «Добавить слайд», «Пуск» и тройка справа, как у Keynote", () => {
    mount(row(630));
    expect(labels()).toEqual(["Вид", "Добавить слайд", "Пуск", "Формат", "Анимация", "Документ"]);
  });

  it("окно 811 пт — «Фигура» на месте, 810 — уходит в », как у Keynote (замер s24)", () => {
    mount(row(811));
    expect(labels()).toContain("Фигура");
    act(() => root?.unmount());
    mount(row(810));
    expect(labels()).not.toContain("Фигура");
    expect(labels()).toContain("Текст");
  });

  it("совсем узкое окно — «Формат», «Анимация», «Документ» всё равно на месте", () => {
    mount(250);
    expect(labels()).toEqual(["Формат", "Анимация", "Документ"]);
  });
});

describe("набор панели из настроек, как у Keynote", () => {
  afterEach(() => useToolbarSetup.setState({ setup: DEFAULT_TOOLBAR, customizing: false }));

  it("добавленная кнопка встаёт в ряд; кнопка без функции у нас — серая", () => {
    useToolbarSetup.setState({ setup: { items: ["view", "group", "chart", "flexSpace", "inspector"], display: "iconAndText" } });
    mount(2000);
    expect(labels()).toEqual(["Вид", "Сгруппировать", "Диаграмма", "Формат", "Анимация", "Документ"]);
    const chart = [...document.querySelectorAll<HTMLButtonElement>(".toolbar__row .tool")].find((b) => b.textContent?.includes("Диаграмма"));
    expect(chart?.disabled).toBe(true);
  });

  it("в узком окне добавленные кнопки уходят в » раньше кнопок набора по умолчанию", () => {
    useToolbarSetup.setState({ setup: { items: [...DEFAULT_TOOLBAR.items.slice(0, 3), "group", ...DEFAULT_TOOLBAR.items.slice(3)], display: "iconAndText" } });
    // Место под » (26 пт) есть, под «Сгруппировать» — нет.
    mount(total + 7 + 26);
    expect(labels()).not.toContain("Сгруппировать");
    expect(labels()).toContain("Комментарий");
    expect(overflow()).not.toBeNull();
  });

  it("«Только значок» — без подписей (подписи прячет стиль)", () => {
    useToolbarSetup.setState({ setup: { items: DEFAULT_TOOLBAR.items, display: "icon" } });
    mount(2000);
    expect(document.querySelector(".toolbar")?.classList.contains("toolbar--icon")).toBe(true);
  });
});
