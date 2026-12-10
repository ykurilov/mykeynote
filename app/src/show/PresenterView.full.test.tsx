// @vitest-environment happy-dom
// Полноэкранный экран докладчика как у Keynote 14.5 («Опробовать», «Настроить экран докладчика…», замеры 04–05.12):
// зелёная полоса готовности во всю ширину, крупные часы, «Показать навигатор», справа «?», раскладка и «×»;
// значок раскладки — список флажков с кнопкой «Настройка экрана докладчика» (замер 05.12, kpr11);
// правка раскладки — панель «Настройка экрана докладчика» с флажками, «Автоматический макет», «Отменить», «ОК».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { Presentation } from "../core/types";
import type { FrozenSlide, ShowState } from "./channel";
import { sendNav } from "./channel";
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

async function open(query = "&rehearse=1") {
  window.history.replaceState(null, "", `/index.html?view=presenter&doc=doc-1${query}`);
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

const panel = (h: HTMLElement) => h.querySelector<HTMLElement>("[role='dialog'][aria-label='Настройка экрана докладчика']");
const button = (h: HTMLElement, text: string) => [...h.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === text) ?? null;
const box = (h: HTMLElement, label: string) =>
  [...h.querySelectorAll<HTMLLabelElement>("label")].find((l) => l.textContent?.trim() === label)?.querySelector<HTMLInputElement>("input") ?? null;
const popover = (h: HTMLElement) => h.querySelector<HTMLElement>("[role='dialog'][aria-label='Параметры экрана']");
const customize = async (h: HTMLElement) => {
  act(() => byLabel(h, "Настроить экран докладчика")!.click());
  await flush();
  act(() => button(popover(h)!, "Настройка экрана докладчика")!.click());
  await flush();
};

describe("полноэкранный экран докладчика как у Keynote", () => {
  it("тёмный экран: полоса готовности во всю ширину, часы, «Показать навигатор», «?», раскладка и «×»", async () => {
    const h = await open();
    const root = h.querySelector(".presenter")!;
    expect(root.classList.contains("presenter--full")).toBe(true);
    expect(root.classList.contains("presenter--window")).toBe(false);
    expect(h.querySelector(".presenter__ready-bar")).not.toBeNull();
    expect(h.querySelector(".presenter__clock")?.textContent).toMatch(/^\d\d:\d\d:\d\d$/);
    expect(button(h, "Показать навигатор")).not.toBeNull();
    expect(byLabel(h, "Справка по клавишам")).not.toBeNull();
    expect(byLabel(h, "Настроить экран докладчика")).not.toBeNull();
    expect(byLabel(h, "Завершить слайд-шоу")).not.toBeNull();
  });

  it("у нового пользователя заметок и таймера нет, как у Keynote", async () => {
    const h = await open();
    expect(h.querySelector(".presenter-notes")).toBeNull();
    expect(h.querySelector(".presenter__timer")).toBeNull();
    expect(h.querySelector(".presenter__pane--current figcaption")?.textContent?.trim()).toBe("Текущий: слайд 1 из 3");
    expect(h.querySelector(".presenter__pane--next figcaption")?.textContent?.trim()).toBe("Следующий: слайд 2 из 3");
  });

  it("«×» завершает показ; навигатор встаёт поверх слева со стрелкой «Скрыть» и кнопкой «Переход»", async () => {
    const h = await open();
    act(() => button(h, "Показать навигатор")!.click());
    await flush();
    expect(h.querySelector(".presenter-nav")).not.toBeNull();
    expect(button(h, "Показать навигатор")).toBeNull();
    expect(button(h, "Переход")).not.toBeNull();
    act(() => byLabel(h, "Скрыть навигатор")!.click());
    await flush();
    expect(h.querySelector(".presenter-nav")).toBeNull();
    expect(button(h, "Показать навигатор")).not.toBeNull();
    act(() => byLabel(h, "Завершить слайд-шоу")!.click());
    await flush();
    expect(sendNav).toHaveBeenCalledWith("end");
  });

  it("значок раскладки открывает список флажков Keynote; флажок действует сразу и запоминается", async () => {
    const h = await open();
    act(() => byLabel(h, "Настроить экран докладчика")!.click());
    await flush();
    const p = popover(h)!;
    expect(texts(p, "label")).toEqual([
      "Текущий слайд",
      "Следующий слайд",
      "Заметки докладчика",
      "Сигнал при готовности продолжить",
      "Часы",
      "Таймер",
      "Прошло",
      "Осталось",
      "Всегда показывать видеотрансляцию",
      "Показать анимации и видео",
    ]);
    expect(p.textContent).toContain("Может повлиять на качество воспроизведения.");
    expect(texts(p, "button")).toEqual(["Настройка экрана докладчика"]);
    expect(byLabel(p, "Длительность")!.getAttribute("value") ?? (byLabel(p, "Длительность") as HTMLInputElement).value).toBe("00:00");
    act(() => box(p, "Заметки докладчика")!.click());
    await flush();
    expect(h.querySelector(".presenter-notes")).not.toBeNull();
    expect(JSON.parse(localStorage.getItem("mykeynote.presenterLayout")!)).toMatchObject({ notes: true });
    await press("Escape");
    expect(popover(h)).toBeNull();
    expect(sendNav).not.toHaveBeenCalled();
  });

  it("заметки во весь экран как у Keynote: светлые с заголовком «Заметки докладчика», «Инвертировать цвета» делает тёмными", async () => {
    localStorage.setItem("mykeynote.presenterLayout", JSON.stringify({ notes: true }));
    const h = await open();
    const notes = h.querySelector(".presenter-notes")!;
    expect(notes.classList.contains("presenter-notes--light")).toBe(true);
    expect(notes.querySelector(".presenter-notes__heading")?.textContent).toBe("Заметки докладчика");
    act(() => button(h, "Инвертировать цвета")!.click());
    await flush();
    expect(h.querySelector(".presenter-notes")!.classList.contains("presenter-notes--light")).toBe(false);
  });

  it("«Настройка экрана докладчика» в списке открывает правку раскладки с флажками Keynote", async () => {
    const h = await open();
    await customize(h);
    expect(popover(h)).toBeNull();
    expect(h.querySelector(".presenter")?.classList.contains("presenter--customizing")).toBe(true);
    const p = panel(h)!;
    expect(p.textContent).toContain("Для настройки Вашего макета переместите объекты и измените их размер.");
    expect(texts(p, "label")).toEqual([
      "Текущий слайд",
      "Следующий слайд",
      "Заметки докладчика",
      "Всегда показывать видеотрансляцию",
      "Сигнал готовности продолжить",
      "Часы",
      "Таймер",
      "Прошло",
      "Осталось",
      "Показать анимации и видео",
    ]);
    expect(p.textContent).toContain("Может повлиять на качество воспроизведения.");
    expect(texts(p, "button")).toEqual(["Автоматический макет", "Отменить", "ОК"]);
    // Раскладка уже автоматическая — кнопка бледная, как у Keynote.
    expect(button(p, "Автоматический макет")!.disabled).toBe(true);
  });

  it("в правке раскладки ручки только у выбранного блока, под слайдами «0 источников», как у Keynote", async () => {
    const h = await open();
    await customize(h);
    const handlesOf = (k: string) => h.querySelectorAll(`.presenter__frame--${k} .presenter__handle`).length;
    expect(handlesOf("current")).toBe(8);
    expect(handlesOf("next")).toBe(0);
    expect(texts(h, ".presenter__sources")).toEqual(["0 источников", "0 источников"]);
    act(() => {
      h.querySelector(".presenter__pane--next")!.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, clientX: 10, clientY: 10, button: 0 }));
      window.dispatchEvent(new MouseEvent("mouseup", { bubbles: true }));
    });
    await flush();
    expect(handlesOf("current")).toBe(0);
    expect(handlesOf("next")).toBe(8);
  });

  it("без текущего слайда заголовок заметок с номером слайда, как у Keynote", async () => {
    localStorage.setItem("mykeynote.presenterLayout", JSON.stringify({ notes: true, current: false }));
    const h = await open();
    expect(h.querySelector(".presenter-notes__heading")?.textContent).toBe("Заметки докладчика: слайд 1");
  });

  it("«Настроить экран докладчика…» из меню открывает экран сразу в правке раскладки", async () => {
    const h = await open("&rehearse=1&customize=1");
    expect(panel(h)).not.toBeNull();
  });

  it("«Отменить» отбрасывает правку, «ОК» оставляет и запоминает", async () => {
    const h = await open();
    await customize(h);
    act(() => box(h, "Заметки докладчика")!.click());
    await flush();
    expect(h.querySelector(".presenter-notes")).not.toBeNull();
    act(() => button(h, "Отменить")!.click());
    await flush();
    expect(panel(h)).toBeNull();
    expect(h.querySelector(".presenter-notes")).toBeNull();

    await customize(h);
    act(() => box(h, "Заметки докладчика")!.click());
    act(() => box(h, "Таймер")!.click());
    await flush();
    act(() => button(h, "ОК")!.click());
    await flush();
    expect(panel(h)).toBeNull();
    expect(h.querySelector(".presenter-notes")).not.toBeNull();
    expect(h.querySelector(".presenter__timer")).not.toBeNull();
    expect(JSON.parse(localStorage.getItem("mykeynote.presenterLayout")!)).toMatchObject({ notes: true, timer: true });
  });

  it("Esc в правке раскладки отменяет её и не завершает показ", async () => {
    const h = await open();
    await customize(h);
    act(() => box(h, "Следующий слайд")!.click());
    await flush();
    await press("Escape");
    expect(panel(h)).toBeNull();
    expect(h.querySelector(".presenter__pane--next")).not.toBeNull();
    expect(sendNav).not.toHaveBeenCalled();
  });

  it("Esc посреди перетаскивания блока отменяет правку, и мышь больше ничего не двигает и не запоминает", async () => {
    const h = await open();
    await customize(h);
    const pane = () => h.querySelector<HTMLElement>(".presenter__pane--current")!;
    const before = pane().style.left;
    act(() => {
      pane().dispatchEvent(new MouseEvent("mousedown", { bubbles: true, clientX: 300, clientY: 300, button: 0 }));
    });
    await press("Escape");
    expect(panel(h)).toBeNull();
    act(() => {
      window.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, clientX: 500, clientY: 400 }));
      window.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, clientX: 500, clientY: 400 }));
    });
    await flush();
    expect(pane().style.left).toBe(before);
    expect(JSON.parse(localStorage.getItem("mykeynote.presenterLayout") ?? "{}").boxes ?? null).toBeNull();
  });

  it("блок слайда перетаскивается мышью; «Автоматический макет» возвращает место", async () => {
    const h = await open();
    await customize(h);
    const pane = () => h.querySelector<HTMLElement>(".presenter__pane--current")!;
    const before = pane().style.left;
    act(() => {
      pane().dispatchEvent(new MouseEvent("mousedown", { bubbles: true, clientX: 300, clientY: 300, button: 0 }));
      window.dispatchEvent(new MouseEvent("mousemove", { bubbles: true, clientX: 400, clientY: 350 }));
      window.dispatchEvent(new MouseEvent("mouseup", { bubbles: true, clientX: 400, clientY: 350 }));
    });
    await flush();
    expect(pane().style.left).not.toBe(before);
    expect(button(h, "Автоматический макет")!.disabled).toBe(false);
    act(() => button(h, "Автоматический макет")!.click());
    await flush();
    expect(pane().style.left).toBe(before);
  });
});

describe("«В окне» остаётся своим", () => {
  it("windowed=1 без репетиции — облик окна, а не полноэкранный", async () => {
    const h = await open("&windowed=1");
    expect(h.querySelector(".presenter")?.classList.contains("presenter--full")).toBe(false);
    expect(h.querySelector(".presenter")?.classList.contains("presenter--window")).toBe(true);
  });
});
