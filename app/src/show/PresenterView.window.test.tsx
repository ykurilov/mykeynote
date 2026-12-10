// @vitest-environment happy-dom
// Экран докладчика «В окне» как у Keynote 14.5 (замеры 04.12, один экран): только таймер с точкой готовности,
// навигатор с полем «Перейти к слайду», полоса заметок «A A · Заметки: слайд N · Правка»,
// «Параметры экрана» из трёх пунктов, Esc при открытых параметрах закрывает только их.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { Presentation } from "../core/types";
import type { FrozenSlide, ShowState } from "./channel";
import { sendNav } from "./channel";
import { invoke } from "@tauri-apps/api/core";
import { DEFAULT_SHOW_SETTINGS } from "./navigation";
import { slide } from "./testSlides";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let stateCb: ((s: ShowState) => void) | null = null;

vi.mock("../core/api", () => ({
  core: {
    presentation: vi.fn(async (): Promise<Presentation> => ({
      version: 1,
      slideSize: { width: 1920, height: 1080 },
      themeId: "white",
      slides: [slide("s1", { notes: "Заметка к первому слайду." }), slide("s2"), slide("s3")],
      show: DEFAULT_SHOW_SETTINGS,
    }) as unknown as Presentation),
    renderSlideSvg: vi.fn(async (_doc: string, slideId: string) => `<svg data-slide="${slideId}"><rect width="1920" height="1080" fill="#fff"/></svg>`),
    execute: vi.fn(async () => undefined),
  },
}));

vi.mock("../core/events", () => ({
  onWorkspaceEvent: vi.fn(async () => () => {}),
}));

vi.mock("./channel", () => ({
  onState: vi.fn(async (cb: (s: ShowState) => void) => {
    stateCb = cb;
    return () => {
      stateCb = null;
    };
  }),
  onPresenter: vi.fn(async () => () => {}),
  onFrozen: vi.fn(async (_cb: (f: FrozenSlide) => void) => () => {}),
  sayHello: vi.fn(async () => undefined),
  sendNav: vi.fn(async () => undefined),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => undefined),
}));

vi.mock("@tauri-apps/api/webviewWindow", () => ({
  getCurrentWebviewWindow: () => ({
    listen: vi.fn(async () => () => {}),
  }),
}));

import { PresenterView } from "./PresenterView";

let host: HTMLDivElement | null = null;
let root: Root | null = null;

afterEach(() => {
  if (root) act(() => root!.unmount());
  host?.remove();
  root = null;
  host = null;
  stateCb = null;
  localStorage.clear();
  vi.mocked(sendNav).mockClear();
});

async function flush() {
  for (let i = 0; i < 6; i++) {
    await act(async () => {
      await Promise.resolve();
    });
  }
}

async function open(windowed: boolean) {
  window.history.replaceState(null, "", `/index.html?view=presenter&doc=doc-1${windowed ? "&windowed=1" : ""}`);
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(createElement(PresenterView, { doc: "doc-1" })));
  await flush();
  act(() => stateCb?.({ position: { slide: 0, step: 0 }, slideId: "s1", ended: false, startedAt: Date.now() }));
  await flush();
  return host;
}

const byLabel = (h: HTMLElement, label: string) => h.querySelector<HTMLElement>(`[aria-label="${label}"]`);
const texts = (h: HTMLElement, sel: string) => [...h.querySelectorAll(sel)].map((e) => e.textContent?.trim());
const press = async (key: string) => {
  act(() => {
    // Клавиша приходит от страницы, как в живом окне: цель — document.body.
    document.body.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));
  });
  await flush();
};

describe("экран докладчика «В окне» как у Keynote", () => {
  it("вверху только точка готовности и таймер: часов и полосы готовности нет", async () => {
    const h = await open(true);
    expect(h.querySelector(".presenter")?.classList.contains("presenter--window")).toBe(true);
    expect(h.querySelector(".presenter__clock")).toBeNull();
    expect(h.querySelector(".presenter__ready")).toBeNull();
    expect(h.querySelector(".presenter__dot")).not.toBeNull();
    expect(h.querySelector(".presenter__timer")?.textContent).toMatch(/^\d\d:\d\d:\d\d$/);
  });

  it("навигатор открыт сразу, поле «Перейти к слайду» без кнопки «Переход»", async () => {
    const h = await open(true);
    const search = h.querySelector<HTMLInputElement>(".presenter-nav__search");
    expect(search?.placeholder).toBe("Перейти к слайду");
    expect(texts(h, "button")).not.toContain("Переход");
    expect(byLabel(h, "Скрыть навигатор слайдов")).not.toBeNull();
  });

  it("скрытый навигатор помнится для окна и не трогает полноэкранный экран", async () => {
    let h = await open(true);
    act(() => byLabel(h, "Скрыть навигатор слайдов")!.click());
    await flush();
    expect(h.querySelector(".presenter-nav")).toBeNull();
    act(() => root!.unmount());
    root = null;
    h.remove();
    h = await open(true);
    expect(h.querySelector(".presenter-nav")).toBeNull();
    expect(byLabel(h, "Показать навигатор слайдов")).not.toBeNull();
    act(() => root!.unmount());
    root = null;
    h.remove();
    // Полноэкранный экран своей памятью: навигатор там закрыт, как у Keynote.
    h = await open(false);
    expect(h.querySelector(".presenter--full .presenter-nav")).toBeNull();
    expect(h.querySelector(".presenter")?.classList.contains("presenter--full")).toBe(true);
  });

  it("полоса заметок: A и A, «Заметки: слайд N», «Правка»; инверсии нет", async () => {
    const h = await open(true);
    expect(byLabel(h, "Уменьшить размер шрифта")).not.toBeNull();
    expect(byLabel(h, "Увеличить размер шрифта")).not.toBeNull();
    expect(h.querySelector(".presenter-notes__title")?.textContent?.trim()).toBe("Заметки: слайд 1");
    expect(texts(h, ".presenter-notes__bar button")).not.toContain("Инвертировать цвета");
    expect(texts(h, ".presenter-notes__bar button")).toContain("Правка");
    act(() => stateCb?.({ position: { slide: 1, step: 0 }, slideId: "s2", ended: false, startedAt: Date.now() }));
    await flush();
    expect(h.querySelector(".presenter-notes__title")?.textContent?.trim()).toBe("Заметки: слайд 2");
    // Пустые заметки — пустое поле, без надписи.
    expect(h.querySelector(".presenter-notes__text")?.textContent?.trim()).toBe("");
  });

  it("после последнего слайда справа подпись «Конец слайд-шоу» над пустым чёрным полем", async () => {
    const h = await open(true);
    act(() => stateCb?.({ position: { slide: 2, step: 0 }, slideId: "s3", ended: false, startedAt: Date.now() }));
    await flush();
    expect(h.querySelector(".presenter__pane--next figcaption")?.textContent?.trim()).toBe("Конец слайд-шоу");
    expect(h.querySelector(".presenter__pane--next .presenter__end")).not.toBeNull();
    expect(h.querySelector(".presenter__pane--next .presenter__end")?.textContent?.trim()).toBe("");
  });

  it("«Параметры экрана»: заголовок и три пункта, как у Keynote", async () => {
    const h = await open(true);
    act(() => byLabel(h, "Параметры экрана")!.click());
    await flush();
    const pop = h.querySelector<HTMLElement>(".presenter-options")!;
    expect(pop.querySelector(".presenter-options__title")?.textContent?.trim()).toBe("Параметры экрана");
    expect(texts(pop, "label")).toEqual(["Текущий слайд", "Следующий слайд", "Показать анимации и видео"]);
    expect(pop.textContent).toContain("Может повлиять на качество воспроизведения.");
  });

  it("Esc при открытых «Параметрах экрана» закрывает только их, показ идёт дальше", async () => {
    const h = await open(true);
    act(() => byLabel(h, "Параметры экрана")!.click());
    await flush();
    await press("Escape");
    expect(h.querySelector(".presenter-options")).toBeNull();
    expect(sendNav).not.toHaveBeenCalled();
    // Без открытых параметров Esc, как и раньше, завершает показ.
    await press("Escape");
    expect(sendNav).toHaveBeenCalledWith("end");
  });

  describe("разделитель между слайдами и заметками, как у Keynote", () => {
    const slideHeight = (h: HTMLElement) => h.querySelector<HTMLElement>(".presenter__slides")?.style.getPropertyValue("--pw-slide-h");
    const divider = (h: HTMLElement) => h.querySelector<HTMLElement>('.presenter__split[role="separator"]');
    const drag = async (h: HTMLElement, dy: number, release = true) => {
      act(() => {
        divider(h)!.dispatchEvent(new MouseEvent("mousedown", { button: 0, clientY: 300, bubbles: true }));
        window.dispatchEvent(new MouseEvent("mousemove", { buttons: 1, clientY: 300 + dy / 2, bubbles: true }));
        window.dispatchEvent(new MouseEvent("mousemove", { buttons: 1, clientY: 300 + dy, bubbles: true }));
      });
      if (release) act(() => window.dispatchEvent(new MouseEvent("mouseup", { clientY: 300 + dy, bubbles: true })));
      await flush();
    };

    it("стоит между слайдами и заметками; слайды по умолчанию 236 точек", async () => {
      const h = await open(true);
      const d = divider(h);
      expect(d).not.toBeNull();
      expect(d!.getAttribute("aria-orientation")).toBe("horizontal");
      expect(d!.previousElementSibling?.classList.contains("presenter__slides")).toBe(true);
      expect(d!.nextElementSibling?.classList.contains("presenter-notes")).toBe(true);
      expect(slideHeight(h)).toBe("236px");
    });

    it("тянешь вниз — слайды растут до 357, вверх — уменьшаются до 84", async () => {
      const h = await open(true);
      await drag(h, 64);
      expect(slideHeight(h)).toBe("300px");
      await drag(h, 500);
      expect(slideHeight(h)).toBe("357px");
      await drag(h, -300);
      expect(slideHeight(h)).toBe("84px");
    });

    it("у предела снизу курсор показывает, что тянуть можно только вверх; после отпускания курсор прежний", async () => {
      const h = await open(true);
      await drag(h, 500, false);
      // В WebKit нет курсора «только вверх» как у Keynote — свой рисунок.
      expect(document.documentElement.style.cursor).toContain("data:image/svg+xml");
      act(() => window.dispatchEvent(new MouseEvent("mouseup", { bubbles: true })));
      await flush();
      expect(document.documentElement.style.cursor).toBe("");
    });

    it("окно потеряло фокус посреди протяжки — протяжка кончается, курсор прежний", async () => {
      const h = await open(true);
      await drag(h, 64, false);
      act(() => window.dispatchEvent(new Event("blur")));
      await flush();
      expect(document.documentElement.style.cursor).toBe("");
      act(() => window.dispatchEvent(new MouseEvent("mousemove", { buttons: 1, clientY: 600, bubbles: true })));
      await flush();
      expect(slideHeight(h)).toBe("300px");
    });

    it("кнопку отпустили вне окна — следующее движение без кнопки кончает протяжку", async () => {
      const h = await open(true);
      await drag(h, 64, false);
      act(() => window.dispatchEvent(new MouseEvent("mousemove", { buttons: 0, clientY: 600, bubbles: true })));
      await flush();
      expect(document.documentElement.style.cursor).toBe("");
      expect(slideHeight(h)).toBe("300px");
    });

    it("показ кончился посреди протяжки — курсор не залипает", async () => {
      const h = await open(true);
      await drag(h, 64, false);
      act(() => root!.unmount());
      root = null;
      h.remove();
      expect(document.documentElement.style.cursor).toBe("");
    });

    it("узкое окно сжимает слайды по ширине", async () => {
      const spy = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
        return { width: this.classList.contains("presenter__main") ? 721 : 0, height: 0, x: 0, y: 0, top: 0, left: 0, right: 0, bottom: 0, toJSON: () => ({}) } as DOMRect;
      });
      try {
        const h = await open(true);
        act(() => window.dispatchEvent(new Event("resize")));
        await flush();
        expect(slideHeight(h)).toBe("189px");
      } finally {
        spy.mockRestore();
      }
    });

    it("тянешь почти до верха — слайды прячутся, как снятые флажки; включил снова — прежний размер", async () => {
      const h = await open(true);
      await drag(h, 64);
      await drag(h, -(343 - 63));
      expect(h.querySelector(".presenter__slides")).toBeNull();
      expect(divider(h)).toBeNull();
      const saved = JSON.parse(localStorage.getItem("mykeynote.presenterWindowLayout") ?? "{}");
      expect(saved.current).toBe(false);
      expect(saved.next).toBe(false);
      act(() => byLabel(h, "Параметры экрана")!.click());
      await flush();
      for (const name of ["Текущий слайд", "Следующий слайд"]) {
        const box = [...h.querySelectorAll<HTMLLabelElement>(".presenter-options label")].find((l) => l.textContent?.trim() === name)!.querySelector("input")!;
        act(() => box.click());
        await flush();
      }
      expect(slideHeight(h)).toBe("300px");
    });

    it("каждый показ начинается с размера по умолчанию, как у Keynote", async () => {
      let h = await open(true);
      await drag(h, 64);
      expect(slideHeight(h)).toBe("300px");
      act(() => root!.unmount());
      root = null;
      h.remove();
      h = await open(true);
      expect(slideHeight(h)).toBe("236px");
    });

    it("полноэкранный экран докладчика разделителя не получает", async () => {
      const h = await open(false);
      expect(divider(h)).toBeNull();
    });
  });

  describe("линия навигатора, как у Keynote", () => {
    const navLine = (h: HTMLElement) => h.querySelector<HTMLElement>('[role="separator"][aria-label="Ширина навигатора"]');
    const navWidth = (h: HTMLElement) => h.querySelector<HTMLElement>(".presenter")?.style.getPropertyValue("--pw-nav-w");
    const dragNav = async (h: HTMLElement, dx: number, release = true) => {
      act(() => {
        navLine(h)!.dispatchEvent(new MouseEvent("mousedown", { button: 0, clientX: 177, bubbles: true }));
        window.dispatchEvent(new MouseEvent("mousemove", { buttons: 1, clientX: 177 + dx / 2, bubbles: true }));
        window.dispatchEvent(new MouseEvent("mousemove", { buttons: 1, clientX: 177 + dx, bubbles: true }));
      });
      if (release) act(() => window.dispatchEvent(new MouseEvent("mouseup", { clientX: 177 + dx, bubbles: true })));
      await flush();
    };

    it("навигатор по умолчанию 178 точек; линию можно взять", async () => {
      const h = await open(true);
      expect(navWidth(h)).toBe("178px");
      expect(navLine(h)?.getAttribute("aria-orientation")).toBe("vertical");
    });

    it("тянешь вправо — навигатор шире, но не больше 302; ширина остаётся до следующего показа", async () => {
      let h = await open(true);
      await dragNav(h, 72);
      expect(navWidth(h)).toBe("250px");
      await dragNav(h, 400);
      expect(navWidth(h)).toBe("302px");
      await dragNav(h, -52);
      expect(navWidth(h)).toBe("250px");
      act(() => root!.unmount());
      root = null;
      h.remove();
      h = await open(true);
      expect(navWidth(h)).toBe("250px");
    });

    it("у правого предела курсор показывает, что тянуть можно только влево; после отпускания курсор прежний", async () => {
      const h = await open(true);
      await dragNav(h, 400, false);
      expect(document.documentElement.style.cursor).toContain("data:image/svg+xml");
      act(() => window.dispatchEvent(new MouseEvent("mouseup", { bubbles: true })));
      await flush();
      expect(document.documentElement.style.cursor).toBe("");
      expect(navLine(h)!.style.cursor).toContain("data:image/svg+xml");
    });

    it("тянешь почти до края — навигатор прячется, как кнопкой; «Показать навигатор» возвращает прежнюю ширину", async () => {
      const h = await open(true);
      await dragNav(h, 72);
      await dragNav(h, 88 - 250);
      expect(h.querySelector(".presenter-nav")).toBeNull();
      expect(navLine(h)).toBeNull();
      expect(JSON.parse(localStorage.getItem("mykeynote.presenterWindowLayout") ?? "{}").navigator).toBe(false);
      act(() => byLabel(h, "Показать навигатор слайдов")!.click());
      await flush();
      expect(h.querySelector(".presenter-nav")).not.toBeNull();
      expect(navWidth(h)).toBe("250px");
    });

    it("полноэкранный экран докладчика линии не получает", async () => {
      const h = await open(false);
      expect(navLine(h)).toBeNull();
    });
  });

  it("? открывает отдельное окно «Сочетания клавиш», как у Keynote, а не панель поверх докладчика", async () => {
    const h = await open(true);
    vi.mocked(invoke).mockClear();
    await press("?");
    expect(vi.mocked(invoke).mock.calls.map((c) => c[0])).toContain("show_shortcuts_toggle");
    expect(h.querySelector(".show-help")).toBeNull();
  });
});
