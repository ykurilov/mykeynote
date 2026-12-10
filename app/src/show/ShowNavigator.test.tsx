// @vitest-environment happy-dom
// Навигатор окна показа, как у Keynote 14.5 (запись 05.12): по цифре полоса появляется одним кадром
// уже со всеми миниатюрами, после «Переход» уезжает влево. У нас первый кадр был с чёрными
// миниатюрами, а закрытие — разом.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { makeDeck, DEFAULT_SHOW_SETTINGS } from "./navigation";
import { ShowNavigator } from "./ShowNavigator";
import { slide } from "./testSlides";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLElement | null = null;

/** Поле зрения миниатюр: закрытая полоса сдвинута за левый край на свою ширину (≈200 px). */
const margins: string[] = [];
beforeEach(() => {
  margins.length = 0;
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      constructor(
        private readonly cb: (e: Array<{ isIntersecting: boolean }>) => void,
        options: { rootMargin?: string },
      ) {
        margins.push(options.rootMargin ?? "0px");
      }
      observe() {
        const side = Number(margins.at(-1)!.split(" ").at(-1)!.replace("px", ""));
        this.cb([{ isIntersecting: side >= 200 }]);
      }
      disconnect() {}
    },
  );
});

afterEach(() => {
  vi.unstubAllGlobals();
  act(() => root?.unmount());
  host?.remove();
  root = null;
  host = null;
});

const deck = makeDeck([slide("a"), slide("b"), slide("c")], DEFAULT_SHOW_SETTINGS);
const svgOf = vi.fn(async (id: string) => `<svg data-slide="${id}"/>`);

async function render(open: boolean, field = "") {
  if (!host) {
    host = document.createElement("div");
    document.body.append(host);
    root = createRoot(host);
  }
  await act(async () => root!.render(createElement(ShowNavigator, { deck, svgOf, current: 0, field, open, onGo: vi.fn(), onClose: vi.fn() })));
  return host.querySelector<HTMLElement>(".show-nav")!;
}

const drawn = (nav: HTMLElement) => [...nav.querySelectorAll(".presenter-nav__thumb svg")].map((s) => s.getAttribute("data-slide"));

test("закрытый навигатор заранее рисует миниатюры: при открытии они уже на месте", async () => {
  const closed = await render(false);
  expect(closed.classList).toContain("show-nav--closed");
  expect(closed.getAttribute("aria-hidden")).toBe("true");
  expect(drawn(closed)).toEqual(["a", "b", "c"]);

  svgOf.mockClear();
  const opened = await render(true, "2");
  expect(opened).toBe(closed);
  expect(opened.classList).not.toContain("show-nav--closed");
  expect(opened.getAttribute("aria-hidden")).toBeNull();
  expect(drawn(opened)).toEqual(["a", "b", "c"]);
  expect(svgOf).not.toHaveBeenCalled();
});

test("после перехода полоса не исчезает из документа, а получает закрытый вид (уезжает влево)", async () => {
  await render(true, "2");
  const after = await render(false);
  expect(after.isConnected).toBe(true);
  expect(after.classList).toContain("show-nav--closed");
});

// Запись g3 05.12: по цифре Keynote 14.5 выводит полосу за 0,21–0,27 с, мы — за 0,28–0,42 с.
// Спрятанное через visibility WebKit не рисует: миниатюры с фото рисовались только при открытии.
test("закрытая полоса не спрятана, а лежит под чёрной подложкой: WebKit рисует её заранее", () => {
  const css = readFileSync(resolve(import.meta.dirname, "show.css"), "utf8");
  const rule = (selector: string) => css.match(new RegExp(`\\n${selector.replace(/[.:-]/g, (c) => `\\${c}`)} \\{([^}]*)\\}`))?.[1] ?? "";
  const closed = rule(".show-nav--closed");
  expect(closed).not.toMatch(/visibility|display:\s*none|opacity:\s*0/);
  expect(closed).toMatch(/z-index:\s*-1/);
  expect(rule(".show-root::before")).toMatch(/background:\s*#000/);
});

test("уезжает влево только после открытия: полоса, положенная заранее, не проезжает по экрану", async () => {
  const parked = await render(false);
  expect(parked.classList).not.toContain("show-nav--leaving");
  await render(true, "2");
  expect(parked.classList).not.toContain("show-nav--leaving");
  const left = await render(false);
  expect(left.classList).toContain("show-nav--leaving");
});
