// @vitest-environment happy-dom
// Свои настройки переходов Keynote 14 в панели «Анимация»: «Отскок» у «Куба» и «Зеркально», «Внутрь/Наружу» у «Диафрагмы».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../../actions", () => ({ execute: () => Promise.resolve(), seal: () => undefined, previewBuilds: () => undefined, previewTransition: () => undefined }));

import { pickTransition, REVOLVE_CORNERS, SWOOSH_DIRECTIONS, TRANSITIONS, TransitionOptions, TwistTilt, transitionDurationTitle } from "./AnimatePanel";
import { defaultTransitionMs } from "../../logic/transitionDurations";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
async function mount(effect: Parameters<typeof TransitionOptions>[0]["effect"], onChange = vi.fn()) {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(TransitionOptions, { effect, onChange })));
  return onChange;
}
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

describe("настройки перехода", () => {
  it("«Куб»: флажок «Отскок» выключает отскок, направление остаётся", async () => {
    const onChange = await mount({ type: "cube", direction: "up", bounce: true });
    const box = document.querySelector<HTMLInputElement>("input[type=checkbox]")!;
    expect(box.checked).toBe(true);
    expect(document.body.textContent).toContain("Отскок");
    await act(async () => box.click());
    expect(onChange).toHaveBeenCalledWith({ type: "cube", direction: "up", bounce: false });
  });

  it("«Зеркально»: «Отскок» включается", async () => {
    const onChange = await mount({ type: "flip", direction: "left", bounce: false });
    await act(async () => document.querySelector<HTMLInputElement>("input[type=checkbox]")!.click());
    expect(onChange).toHaveBeenCalledWith({ type: "flip", direction: "left", bounce: true });
  });

  it("«Дверь-вертушка»: «Отскок» выключается, направление остаётся", async () => {
    const onChange = await mount({ type: "revolvingDoor", direction: "right", bounce: true });
    await act(async () => document.querySelector<HTMLInputElement>("input[type=checkbox]")!.click());
    expect(onChange).toHaveBeenCalledWith({ type: "revolvingDoor", direction: "right", bounce: false });
  });

  it("«Диафрагма»: «Наружу» по умолчанию, выбор «Внутрь»", async () => {
    const onChange = await mount({ type: "iris", inward: false });
    const select = document.querySelector<HTMLSelectElement>("select")!;
    expect(select.value).toBe("out");
    // Стрелка — отдельным значком, диктор читает только слово (R2).
    expect([...select.options].map((o) => o.getAttribute("aria-label"))).toEqual(["Внутрь", "Наружу"]);
    expect([...select.options].map((o) => o.dataset.icon)).toEqual(["⇤", "→]"]);
    await act(async () => {
      select.value = "in";
      select.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(onChange).toHaveBeenCalledWith({ type: "iris", inward: true });
  });

  it("«Масштаб»: направление «Вверх» по умолчанию из четырёх, как у Keynote 14 (замер K96), и «Отскок»", async () => {
    const onChange = await mount({ type: "zoom", motion: "up", bounce: false });
    const select = document.querySelector<HTMLSelectElement>("select")!;
    expect(select.value).toBe("up");
    expect([...select.options].map((o) => o.getAttribute("aria-label"))).toEqual(["Вверх", "Вниз", "Внутрь", "Наружу"]);
    // «Наружу» у Keynote — стрелка в скобку (K96-popup-zoom).
    expect([...select.options].map((o) => o.dataset.icon)).toEqual(["↑", "↓", "⇤", "→]"]);
    expect(select.closest(".popup")!.querySelector(".popup__face")!.textContent).toContain("Вверх");
    await act(async () => {
      select.value = "out";
      select.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(onChange).toHaveBeenCalledWith({ type: "zoom", motion: "out", bounce: false });
    const box = document.querySelector<HTMLInputElement>("input[type=checkbox]")!;
    expect(box.checked).toBe(false);
    await act(async () => box.click());
    expect(onChange).toHaveBeenCalledWith({ type: "zoom", motion: "up", bounce: true });
  });

  it("подпись «Длительность и направление» — у переходов со списком направлений, в том числе «Масштаб» (пара K97-s7 | M98)", () => {
    expect(transitionDurationTitle({ type: "zoom", motion: "down", bounce: true })).toBe("Длительность и направление");
    expect(transitionDurationTitle({ type: "iris", inward: false })).toBe("Длительность и направление");
    expect(transitionDurationTitle({ type: "cube", direction: "left", bounce: true })).toBe("Длительность и направление");
    expect(transitionDurationTitle({ type: "dissolve" })).toBe("Длительность");
  });

  it("«Конфетти»: «Невесомость» по умолчанию, выбор «Гравитация» (K101)", async () => {
    const onChange = await mount({ type: "confetti", gravity: false });
    const select = document.querySelector<HTMLSelectElement>("select")!;
    expect(select.value).toBe("float");
    expect([...select.options].map((o) => o.textContent)).toEqual(["Гравитация", "Невесомость"]);
    await act(async () => {
      select.value = "gravity";
      select.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(onChange).toHaveBeenCalledWith({ type: "confetti", gravity: true });
    expect(transitionDurationTitle({ type: "confetti", gravity: false })).toBe("Длительность и направление");
    expect(transitionDurationTitle({ type: "droplet" })).toBe("Длительность");
  });

  it("новые «Бельевая веревка», «Капля», «Конфетти», «Сетка» — настройки и длительности Keynote (K101)", () => {
    expect(pickTransition(undefined, "clothesline", "up")).toMatchObject({ effect: { type: "clothesline", direction: "left" }, durationMs: 3000 });
    expect(pickTransition(undefined, "droplet", "left")).toMatchObject({ effect: { type: "droplet" }, durationMs: 1000 });
    expect(pickTransition(undefined, "confetti", "left")).toMatchObject({ effect: { type: "confetti", gravity: false }, durationMs: 1500 });
    expect(pickTransition(undefined, "grid", "left")).toMatchObject({ effect: { type: "grid", direction: "right" }, durationMs: 1000 });
  });

  it("«Жалюзи», «Кручение», «Двери», «Перелистывание» — направления и длительности Keynote (K105)", () => {
    expect(pickTransition(undefined, "blinds", "up")).toMatchObject({ effect: { type: "blinds", direction: "left" }, durationMs: 1000 });
    expect(pickTransition(undefined, "twist", "up")).toMatchObject({ effect: { type: "twist", direction: "right", tilt: 3.3 }, durationMs: 1500 });
    expect(pickTransition(undefined, "doors", "left")).toMatchObject({ effect: { type: "doors" }, durationMs: 1500 });
    expect(pickTransition(undefined, "pageFlip", "up")).toMatchObject({ effect: { type: "pageFlip", direction: "left" }, durationMs: 1000 });
    expect(transitionDurationTitle({ type: "doors" })).toBe("Длительность");
    expect(transitionDurationTitle({ type: "twist", direction: "right", tilt: 3.3 })).toBe("Длительность и направление");
  });

  it("«Дверь-вертушка», «Зеркальное отображение», «Отражение», «Со свистом» — направления и длительности Keynote (K108)", () => {
    expect(pickTransition(undefined, "revolvingDoor", "up")).toMatchObject({ effect: { type: "revolvingDoor", direction: "left", bounce: true }, durationMs: 2000 });
    expect(pickTransition(undefined, "flop", "left")).toMatchObject({ effect: { type: "flop", direction: "down" }, durationMs: 1000 });
    expect(pickTransition(undefined, "reflection", "up")).toMatchObject({ effect: { type: "reflection", direction: "left" }, durationMs: 1500 });
    expect(pickTransition(undefined, "swoosh", "up")).toMatchObject({ effect: { type: "swoosh", direction: "left" }, durationMs: 1000 });
    expect(transitionDurationTitle({ type: "swoosh", direction: "center" })).toBe("Длительность и направление");
    // Стрелки «Со свистом» по смыслу как у Keynote: «По центру» — в обе стороны, «Слева» — вправо, «Справа» — влево.
    expect(SWOOSH_DIRECTIONS.map((d) => `${d.icon} ${d.label}`)).toEqual(["←•→ По центру", "→ Слева", "← Справа"]);
  });

  it("«Мозаика» и «Цветовые плоскости» — направления и длительности Keynote 14.5", () => {
    expect(pickTransition(undefined, "mosaic", "up")).toMatchObject({ effect: { type: "mosaic", direction: "left" }, durationMs: 1000 });
    expect(pickTransition(undefined, "colorPlanes", "up")).toMatchObject({ effect: { type: "colorPlanes", direction: "right" }, durationMs: 1000 });
    expect(transitionDurationTitle({ type: "mosaic", direction: "left" })).toBe("Длительность и направление");
    expect(transitionDurationTitle({ type: "colorPlanes", direction: "right" })).toBe("Длительность и направление");
  });

  it("у остальных переходов своих настроек нет", async () => {
    await mount({ type: "push", direction: "left" });
    expect(document.body.textContent).toBe("");
  });
});

describe("длительность перехода по умолчанию — своя у каждого, как у Keynote 14 (замер K100)", () => {
  it("числа из Keynote", () => {
    expect(defaultTransitionMs("push")).toBe(750);
    expect(defaultTransitionMs("iris")).toBe(750);
    expect(defaultTransitionMs("dissolve")).toBe(1500);
    expect(defaultTransitionMs("switch")).toBe(1000);
    expect(defaultTransitionMs("zoom")).toBe(500);
    expect(defaultTransitionMs("cube")).toBe(1500);
  });

  it("порядок и группы меню — как в списке Keynote 14 (лог K95), без переходов, которых у нас нет", () => {
    const keynote = [
      ["Волшебный сдвиг", undefined],
      ...["Бельевая веревка", "Выталкивание", "Выцветание и перемещение", "Диафрагма", "Капля", "Конфетти", "Наплыв", "Наплыв цветом", "Переключение", "Сброс", "Сдвиг", "Сетка", "Смещение внутрь", "Стирание"].map((l) => [l, "Появление и перемещение"]),
      ...["Вращение", "Двери", "Дверь-вертушка", "Жалюзи", "Зеркально", "Зеркальное отображение", "Кружение", "Кручение", "Куб", "Масштаб", "Мозаика", "Отражение", "Падение", "Перелистывание", "Смена", "Со свистом", "Цветовые плоскости"].map((l) => [l, "Перевернуть, повернуть и изменить масштаб"]),
      ["Качели", "Текст"],
    ];
    expect(TRANSITIONS.map((t) => [t.label, t.group])).toEqual(keynote);
  });

  it("«Вращение»: четыре угла Keynote 14 со стрелками, новый — «Сверху слева» (K102)", () => {
    expect(REVOLVE_CORNERS.map((c) => `${c.icon} ${c.label}`)).toEqual(["↘ Сверху слева", "↙ Сверху справа", "↗ Снизу слева", "↖ Снизу справа"]);
    expect(pickTransition(undefined, "revolve", "right").effect).toEqual({ type: "revolve", direction: "topLeft" });
    const fromRevolve = pickTransition(pickTransition(undefined, "revolve", "left"), "push", "left");
    expect(fromRevolve.effect).toEqual({ type: "push", direction: "left" });
  });

  it("таблица покрывает все переходы меню", () => {
    for (const t of TRANSITIONS) expect(defaultTransitionMs(t.value), t.label).toBeGreaterThan(0);
  });

  it("новый переход берёт свою длительность, смена эффекта сохраняет прежнюю, как «Изменить» у Keynote", () => {
    expect(pickTransition(undefined, "push", "left").durationMs).toBe(750);
    expect(pickTransition(undefined, "dissolve", "left").durationMs).toBe(1500);
    const old = pickTransition(undefined, "zoom", "left");
    const changed = pickTransition({ ...old, durationMs: 2000 }, "push", "left");
    expect(changed.durationMs).toBe(2000);
    expect(changed.effect.type).toBe("push");
  });

  it("«Кручение»: «Наклон» — ползунок и поле 1–10 с одним знаком, как у Keynote (K106); правка меняет только наклон", async () => {
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    const onChange = vi.fn();
    await act(async () => root!.render(createElement(TwistTilt, { effect: { type: "twist", direction: "left", tilt: 3.3 }, onChange })));
    expect(host.textContent).toContain("Наклон");
    const slider = host.querySelector<HTMLInputElement>('input[type="range"][aria-label="Наклон"]')!;
    expect([slider.min, slider.max, slider.value]).toEqual(["1", "10", "3.3"]);
    const field = host.querySelector<HTMLInputElement>('input[aria-label="Наклон"]:not([type="range"])')!;
    expect(field.value).toBe("3,3");
    await act(async () => {
      slider.value = "7";
      slider.dispatchEvent(new Event("input", { bubbles: true }));
      slider.dispatchEvent(new Event("pointerup", { bubbles: true }));
    });
    expect(onChange).toHaveBeenLastCalledWith({ type: "twist", direction: "left", tilt: 7 }, true);
  });
});
