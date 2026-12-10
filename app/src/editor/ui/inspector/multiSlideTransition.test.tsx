// @vitest-environment happy-dom
// Как в Keynote 14.5: кнопки «Применить ко всем слайдам» нет; переход, длительность,
// направление, параметры и запуск применяются сразу ко всем слайдам, выделенным в навигаторе.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

const executeMock = vi.fn((..._args: unknown[]) => Promise.resolve());
const sealMock = vi.fn();
const previewTransitionMock = vi.fn();

vi.mock("../../actions", () => ({
  execute: (...args: unknown[]) => executeMock(...args),
  seal: () => sealMock(),
  previewBuilds: () => undefined,
  previewTransition: (...args: unknown[]) => previewTransitionMock(...args),
}));

import { useDocument } from "../../../core/store";
import { useEditor } from "../../editorState";
import { testTheme } from "../../logic/testTheme";
import type { Transition } from "../../../bindings/Transition";
import { AnimatePanel } from "./AnimatePanel";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;

async function mountPanel(slides: { id: string; transition?: Transition }[], selectedSlides: string[], currentSlide = slides[0].id) {
  executeMock.mockClear();
  sealMock.mockClear();
  previewTransitionMock.mockClear();
  useDocument.setState({
    doc: "doc1",
    currentSlide,
    presentation: {
      slides: slides.map((s) => ({ id: s.id, objects: [], transition: s.transition })),
      theme: { ...testTheme, imageStyles: [] },
    },
  } as never);
  useEditor.setState({ selectedSlides, selectedObjects: [] } as never);
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(AnimatePanel)));
  return host;
}

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

describe("переход для нескольких выделенных слайдов (как в Keynote 14.5)", () => {
  it("кнопки «Применить ко всем слайдам» в инспекторе нет", async () => {
    const tr: Transition = { effect: { type: "dissolve" }, durationMs: 1500, trigger: { type: "onClick" } };
    await mountPanel([{ id: "s1", transition: tr }, { id: "s2" }], ["s1"]);
    expect(document.body.textContent).not.toContain("Применить ко всем");
  });

  it("выделено несколько слайдов с одним эффектом: направление, параметры, длительность и запуск меняются у всех одним шагом", async () => {
    const t1: Transition = { effect: { type: "cube", direction: "left", bounce: true }, durationMs: 1500, trigger: { type: "onClick" } };
    const t2: Transition = { effect: { type: "cube", direction: "left", bounce: true }, durationMs: 2000, trigger: { type: "automatic", delayMs: 300 } };
    await mountPanel([{ id: "s1", transition: t1 }, { id: "s2", transition: t2 }, { id: "s3" }], ["s1", "s2"]);

    // Направление меняется у обоих выделенных слайдов, сохраняя их собственные длительности и запуск.
    const dirSelect = document.querySelector<HTMLSelectElement>('select[aria-label="Направление перехода"]')!;
    await act(async () => {
      dirSelect.value = "right";
      dirSelect.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(executeMock).toHaveBeenLastCalledWith(
      {
        type: "batch",
        label: "параметры перехода",
        commands: [
          { type: "setTransition", slide: "s1", transition: { ...t1, effect: { type: "cube", direction: "right", bounce: true } } },
          { type: "setTransition", slide: "s2", transition: { ...t2, effect: { type: "cube", direction: "right", bounce: true } } },
        ],
      },
      undefined,
    );

    // Флажок «Отскок» выключается у обоих выделенных слайдов.
    const bounceBox = document.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
    await act(async () => bounceBox.click());
    expect(executeMock).toHaveBeenLastCalledWith(
      {
        type: "batch",
        label: "параметры перехода",
        commands: [
          { type: "setTransition", slide: "s1", transition: { ...t1, effect: { type: "cube", direction: "left", bounce: false } } },
          { type: "setTransition", slide: "s2", transition: { ...t2, effect: { type: "cube", direction: "left", bounce: false } } },
        ],
      },
      undefined,
    );

    // Разные длительности: поле в смешанном виде (курсивная подсказка ведущего слайда), ввод обновляет оба слайда.
    const durInput = document.querySelector<HTMLInputElement>('input[aria-label="Длительность перехода"]:not([type="range"])')!;
    expect(durInput.value).toBe("");
    expect(durInput.placeholder).toBe("1,5 с");
    expect(durInput.classList.contains("num-field__hint")).toBe(true);

    const setNative = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
    await act(async () => {
      durInput.focus();
      setNative.call(durInput, "2,5");
      durInput.dispatchEvent(new Event("input", { bubbles: true }));
      durInput.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
      durInput.blur();
    });
    expect(executeMock).toHaveBeenLastCalledWith(
      {
        type: "batch",
        label: "длительность перехода",
        commands: [
          { type: "setTransition", slide: "s1", transition: { ...t1, durationMs: 2500 } },
          { type: "setTransition", slide: "s2", transition: { ...t2, durationMs: 2500 } },
        ],
      },
      "transitionDuration:s1,s2",
    );

    // Разный запуск («По нажатию» vs «Авто»): в списке «Несколько значений», «Задержка» неактивна с подсказкой 0,50 с.
    const startSelect = document.querySelector<HTMLSelectElement>('select[aria-label="Начало перехода"]')!;
    expect(startSelect.selectedOptions[0]?.textContent).toBe("Несколько значений");
    const delayInput = document.querySelector<HTMLInputElement>('input[aria-label="Задержка перехода"]')!;
    expect(delayInput.disabled).toBe(true);
    expect(delayInput.placeholder).toBe("0,50 с");
    expect(delayInput.classList.contains("num-field__hint")).toBe(true);

    // Выбор «Авто» ставится на оба выделенных слайда.
    await act(async () => {
      startSelect.value = "automatic";
      startSelect.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(executeMock).toHaveBeenLastCalledWith(
      {
        type: "batch",
        label: "запуск перехода",
        commands: [
          { type: "setTransition", slide: "s1", transition: { ...t1, trigger: { type: "automatic", delayMs: 500 } } },
          { type: "setTransition", slide: "s2", transition: { ...t2, trigger: { type: "automatic", delayMs: 500 } } },
        ],
      },
      undefined,
    );
  });

  it("одинаковый эффект с разными направлением и «Отскоком»: «Несколько направлений», смешанный флажок, правка не затирает чужие поля", async () => {
    const t1: Transition = { effect: { type: "cube", direction: "left", bounce: true }, durationMs: 1000, trigger: { type: "onClick" } };
    const t2: Transition = { effect: { type: "cube", direction: "right", bounce: false }, durationMs: 2000, trigger: { type: "onClick" } };
    await mountPanel([{ id: "s1", transition: t1 }, { id: "s2", transition: t2 }], ["s1", "s2"], "s2");

    const dirSelect = document.querySelector<HTMLSelectElement>('select[aria-label="Направление перехода"]')!;
    expect(dirSelect.selectedOptions[0]?.textContent).toBe("Несколько направлений");
    const bounceBox = document.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
    expect(bounceBox.indeterminate).toBe(true);

    // «Просмотреть» при одинаковом эффекте активна и проигрывает переход ведущего слайда (lead = s2).
    const previewBtn = [...document.querySelectorAll("button")].find((b) => b.textContent?.includes("Просмотреть"))!;
    expect(previewBtn.disabled).toBe(false);
    await act(async () => previewBtn.click());
    expect(previewTransitionMock).toHaveBeenCalledWith("s2");

    // Клик по смешанному «Отскоку» меняет только bounce у каждого слайда, сохраняя их разные направления.
    await act(async () => bounceBox.click());
    expect(executeMock).toHaveBeenLastCalledWith(
      {
        type: "batch",
        label: "параметры перехода",
        commands: [
          { type: "setTransition", slide: "s1", transition: { ...t1, effect: { type: "cube", direction: "left", bounce: true } } },
          { type: "setTransition", slide: "s2", transition: { ...t2, effect: { type: "cube", direction: "right", bounce: true } } },
        ],
      },
      undefined,
    );
  });

  it("выделено несколько слайдов с разными эффектами: значок из трёх точек, «Несколько эффектов», «Просмотреть» неактивна, «Изменить» сохраняет длительность каждого слайда", async () => {
    const t1: Transition = { effect: { type: "dissolve" }, durationMs: 2000, trigger: { type: "automatic", delayMs: 300 } };
    await mountPanel([{ id: "s1", transition: t1 }, { id: "s2" }], ["s1", "s2"]);

    expect(document.querySelector('[data-effect="multiple"]')).not.toBeNull();
    expect(document.body.textContent).toContain("Несколько эффектов");
    expect(document.querySelector('input[aria-label="Длительность перехода"]')).toBeNull();

    const changeBtn = [...document.querySelectorAll("button")].find((b) => b.textContent?.includes("Изменить"))!;
    const previewBtn = [...document.querySelectorAll("button")].find((b) => b.textContent?.includes("Просмотреть"))!;
    expect(changeBtn.disabled).toBe(false);
    expect(previewBtn.disabled).toBe(true);

    // Открываем меню «Изменить» и выбираем «Выталкивание»: у s1 сохраняются его 2000 мс и «Авто», у s2 — 750 мс по умолчанию.
    await act(async () => changeBtn.click());
    const pushItem = [...document.querySelectorAll<HTMLElement>('[role="option"]')].find((b) => b.textContent?.trim() === "Выталкивание")!;
    await act(async () => pushItem.click());
    expect(executeMock).toHaveBeenLastCalledWith(
      {
        type: "batch",
        label: "переход выбранных слайдов",
        commands: [
          { type: "setTransition", slide: "s1", transition: { effect: { type: "push", direction: "left" }, durationMs: 2000, trigger: { type: "automatic", delayMs: 300 } } },
          { type: "setTransition", slide: "s2", transition: { effect: { type: "push", direction: "left" }, durationMs: 750, trigger: { type: "onClick" } } },
        ],
      },
      undefined,
    );
  });

  it("при одном выделенном слайде отправляется одиночная команда setTransition без batch", async () => {
    const t1: Transition = { effect: { type: "push", direction: "left" }, durationMs: 750, trigger: { type: "onClick" } };
    await mountPanel([{ id: "s1", transition: t1 }, { id: "s2" }], ["s1"]);
    const dirSelect = document.querySelector<HTMLSelectElement>('select[aria-label="Направление перехода"]')!;
    await act(async () => {
      dirSelect.value = "down";
      dirSelect.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(executeMock).toHaveBeenLastCalledWith(
      { type: "setTransition", slide: "s1", transition: { ...t1, effect: { type: "push", direction: "down" } } },
      undefined,
    );
  });
});
