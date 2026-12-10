// @vitest-environment happy-dom
// Образцы «Динамического» фона листаются страницами по 6, как у Keynote: точки страниц
// и стрелки по бокам; стрелки ходят по кругу; открыта страница выбранного образца.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { DynamicFill } from "../../logic/dynamicBackground";

const fill = (i: number): DynamicFill => ({
  type: "dynamic",
  style: "blur",
  stops: [
    { offset: 0, color: `#0000${(i + 16).toString(16)}` },
    { offset: 1, color: "#ffffff" },
  ],
  angle: 0,
  scale: 1,
  speed: 10,
});
const presets = Array.from({ length: 14 }, (_, i) => ({ id: `p${i}`, name: `Образец ${i + 1}`, fill: fill(i), svg: "<svg></svg>" }));
vi.mock("../../../core/api", () => ({ core: { dynamicBackgrounds: async () => presets, dynamicBackgroundSvg: async () => "<svg></svg>" } }));

import { DynamicBackground } from "./DynamicBackground";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  localStorage.clear();
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

async function mount(current: DynamicFill) {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(DynamicBackground, { fill: current, onChange: vi.fn() })));
}
const shown = () => [...document.querySelectorAll(".dyn-presets__item")].map((b) => b.getAttribute("aria-label"));
const dots = () => [...document.querySelectorAll<HTMLButtonElement>(".dyn-presets__dot")];
const click = (label: string) => act(() => (document.querySelector(`[aria-label="${label}"]`) as HTMLButtonElement).click());

describe("страницы образцов «Динамического» фона", () => {
  it("по 6 на странице, по точке на страницу; открыта страница выбранного образца", async () => {
    await mount(presets[7].fill);
    expect(dots().map((d) => d.getAttribute("aria-label"))).toEqual(["Страница 1", "Страница 2", "Страница 3", "Страница 4"]);
    expect(dots().map((d) => d.getAttribute("aria-pressed"))).toEqual(["false", "true", "false", "false"]);
    expect(shown()).toEqual(["Образец 7", "Образец 8", "Образец 9", "Образец 10", "Образец 11", "Образец 12"]);
  });

  it("стрелки листают по кругу, точка открывает свою страницу", async () => {
    await mount(presets[0].fill);
    expect(shown()[0]).toBe("Образец 1");
    click("Предыдущие образцы");
    expect(shown()).toEqual(["Сохранить текущий фон", "Пустая ячейка 1", "Пустая ячейка 2", "Пустая ячейка 3", "Пустая ячейка 4", "Пустая ячейка 5"]);
    click("Предыдущие образцы");
    expect(shown()).toEqual(["Образец 13", "Образец 14"]);
    click("Следующие образцы");
    click("Следующие образцы");
    expect(shown()[0]).toBe("Образец 1");
    click("Следующие образцы");
    expect(shown()[0]).toBe("Образец 7");
    click("Страница 3");
    expect(shown()[0]).toBe("Образец 13");
    expect((document.querySelector('[aria-label="Предыдущие образцы"]') as HTMLButtonElement).disabled).toBe(false);
  });

  it("страница «Свои»: «+» сохраняет текущий фон в первую ячейку, щелчок ставит его", async () => {
    const own = { ...fill(40), speed: 77 };
    await mount(own);
    expect(dots().map((d) => d.getAttribute("aria-pressed"))).toEqual(["true", "false", "false", "false"]);
    click("Страница 4");
    click("Сохранить текущий фон");
    expect(shown()).toEqual(["Сохранить текущий фон", "Свой фон 1", "Пустая ячейка 2", "Пустая ячейка 3", "Пустая ячейка 4", "Пустая ячейка 5"]);
    expect(document.querySelector('[aria-label="Свой фон 1"]')?.getAttribute("aria-pressed")).toBe("true");
    expect(JSON.parse(localStorage.getItem("mykeynote.customDynamicBackgrounds") ?? "[]")).toEqual([own]);
  });
});
