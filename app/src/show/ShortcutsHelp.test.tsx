// @vitest-environment happy-dom
// Окно «Сочетания клавиш» как у Keynote 14.5 (кадр 05.12): «×» слева вверху, две колонки разделов,
// плашки клавиш перед описанием; длинные плашки («Shift», «Home», «ESC») шире, как у Keynote.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import { ShortcutsHelp } from "./ShortcutsHelp";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLElement | null = null;

function open(onClose = vi.fn()) {
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  act(() => root!.render(createElement(ShortcutsHelp, { onClose })));
  return { dialog: host.querySelector<HTMLElement>(".show-help")!, onClose };
}

afterEach(() => {
  act(() => root?.unmount());
  host?.remove();
  root = null;
  host = null;
});

const rowOf = (dialog: HTMLElement, label: string) =>
  [...dialog.querySelectorAll<HTMLElement>(".show-help__row")].find((r) => r.lastElementChild?.textContent === label)!;

describe("Сочетания клавиш как у Keynote", () => {
  it("две колонки: слева «Навигация» и «Другие», справа «Навигатор слайдов» и «Экран докладчика»", () => {
    const { dialog } = open();
    const columns = [...dialog.querySelectorAll(".show-help__column")].map((c) => [...c.querySelectorAll("h3")].map((h) => h.textContent));
    expect(columns).toEqual([
      ["Навигация", "Другие"],
      ["Навигатор слайдов", "Экран докладчика"],
    ]);
  });

  it("плашки стоят перед описанием; длинные плашки широкие, одиночные знаки — квадратные", () => {
    const { dialog } = open();
    const next = rowOf(dialog, "Вперед, к следующему слайду");
    expect(next.firstElementChild?.className).toBe("show-help__keys");
    const caps = [...next.querySelectorAll("kbd")];
    expect(caps.map((k) => [k.textContent, k.classList.contains("show-help__cap--wide")])).toEqual([
      ["Shift", true],
      ["↓", false],
    ]);
    expect(rowOf(dialog, "Завершить режим презентации").querySelector("kbd")?.classList.contains("show-help__cap--wide")).toBe(true);
  });

  it("круглая «×» закрывает окно", () => {
    const { dialog, onClose } = open();
    act(() => dialog.querySelector<HTMLButtonElement>(".show-help__close")!.click());
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
