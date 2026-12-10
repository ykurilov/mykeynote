// @vitest-environment happy-dom
// Значки эффектов сборки в панели «Анимация»: свой рисунок у каждого эффекта, как у Keynote (снимки KI), рисуем сами.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it } from "vitest";
import { BUILDS } from "../../logic/buildOrder";
import { EffectBlock, TRANSITIONS } from "./AnimatePanel";
import { BUILD_ICONS, TRANSITION_ICONS } from "./effectIcons";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
async function mount(current: string, place: "build" | "transition") {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  const props = { empty: "", current, options: BUILDS, onPick: () => undefined, onRemove: () => undefined, place };
  await act(async () => root!.render(createElement(EffectBlock<string>, props)));
}
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

describe("значки эффектов сборки", () => {
  it("у эффектов, снятых с Keynote, свой рисунок", () => {
    for (const k of ["fadeAndScale", "fadeAndMove", "iris", "driftAndScale", "compress", "shimmer", "blur", "drop", "moveIn", "sparkle", "wipe", "pivot", "twirl", "spin", "scale", "expand", "skid", "squish"]) expect(BUILD_ICONS[k as keyof typeof BUILD_ICONS]).toBeDefined();
  });

  it("на вкладке «Сборка» блок показывает рисунок эффекта вместо общего квадрата", async () => {
    await mount("iris", "build");
    const icon = document.querySelector(".effect-block__icon");
    expect(icon?.tagName.toLowerCase()).toBe("svg");
    expect(icon?.classList.contains("effect-block__icon--drawn")).toBe(true);
    expect(icon?.getAttribute("data-effect")).toBe("iris");
  });

  it("у эффекта сборки без рисунка — прежний значок", async () => {
    await mount("appear", "build");
    expect(document.querySelector(".effect-block__icon")?.tagName.toLowerCase()).toBe("span");
  });
});

describe("значки переходов", () => {
  it("свой рисунок у каждого перехода из меню", () => {
    for (const t of TRANSITIONS) expect(TRANSITION_ICONS[t.value], t.label).toBeDefined();
  });

  it("блок перехода показывает рисунок своего перехода, рисунки у переходов разные", async () => {
    await mount("iris", "transition");
    const icon = document.querySelector(".effect-block__icon");
    expect(icon?.tagName.toLowerCase()).toBe("svg");
    expect(icon?.getAttribute("data-effect")).toBe("iris");
    const drawn = new Set<string>();
    for (const t of TRANSITIONS) {
      act(() => root?.unmount());
      document.body.innerHTML = "";
      await mount(t.value, "transition");
      drawn.add(document.querySelector(".effect-block__icon")!.innerHTML.replace(/fx[\w-]+/g, "id"));
    }
    expect(drawn.size).toBe(TRANSITIONS.length);
  });
});
