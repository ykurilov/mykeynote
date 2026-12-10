// @vitest-environment happy-dom
// Окно «Выбрать тему» на ⌘N, как у Keynote: документ появляется только по «Создать»;
// «Отменить» и Esc закрывают окно, ничего не создав.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

let memory = { recent: [] as string[], wide: true };
let mine: { id: string; name: string }[] = [];
const invoke = vi.fn(async (cmd: string, _args?: unknown) => {
  if (cmd === "editor_themes") return [{ id: "white", name: "Белая" }, { id: "black", name: "Чёрная" }, { id: "ocean", name: "Океан" }];
  if (cmd === "editor_theme_catalog") return [["Обычные", ["white", "black"]], ["Динамические", []], ["Минимализм", ["ocean"]]];
  if (cmd === "window_locale_sheet") return { systemLanguage: "русский", systemRegion: "Индонезия", languages: [{ code: "ru", name: "русский" }, { code: "en", name: "английский" }], regions: [], world: [], sample: ["", ""] };
  if (cmd === "window_new_theme_memory") return memory;
  if (cmd === "window_user_themes") return mine;
  return undefined;
});
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));
vi.mock("../editorApi", () => ({ editorApi: { themes: () => invoke("editor_themes"), themeCatalog: () => invoke("editor_theme_catalog"), userThemes: () => invoke("window_user_themes"), themePreviews: () => new Promise(() => {}) } }));

import { NewThemeWindow } from "./NewThemeWindow";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
const mount = async () => {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(NewThemeWindow)));
};
const button = (text: string) => [...document.querySelectorAll("button")].find((b) => b.textContent === text)!;
const commands = () => invoke.mock.calls.map(([c]) => c);

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  invoke.mockClear();
  memory = { recent: [], wide: true };
  mine = [];
});
const section = (title: string) => [...document.querySelectorAll("section")].find((s) => s.querySelector("h2")?.textContent === title);
const options = (title: string) => [...(section(title)?.querySelectorAll<HTMLElement>('[role="option"]') ?? [])];

describe("окно «Выбрать тему» новой презентации", () => {
  it("«Создать» создаёт презентацию с выбранной темой", async () => {
    await mount();
    await act(async () => (document.querySelectorAll('[role="option"]')[1] as HTMLElement).click());
    await act(async () => button("Создать").click());
    expect(invoke).toHaveBeenCalledWith("window_new_theme_create", { theme: "black", wide: true, language: null });
  });

  it("«Отменить» и Esc закрывают окно и ничего не создают", async () => {
    await mount();
    await act(async () => button("Отменить").click());
    await act(async () => {
      document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    expect(commands().filter((c) => c === "window_new_theme_cancel").length).toBeGreaterThan(0);
    expect(commands()).not.toContain("window_new_theme_create");
    expect(commands()).not.toContain("doc_new");
  });

  it("крупный заголовок «Выбрать тему» в окне, а не в строке окна", async () => {
    await mount();
    expect(document.querySelector("h1")?.textContent).toBe("Выбрать тему");
  });

  it("«Недавние» — последние выбранные темы, первая выбрана; под ними разделы тем по порядку Keynote", async () => {
    memory = { recent: ["ocean", "white"], wide: true };
    await mount();
    expect(options("Недавние").map((o) => o.textContent)).toEqual(["Океан", "Белая"]);
    expect([...document.querySelectorAll("section h2")].map((h) => h.textContent)).toEqual(["Недавние", "Обычные", "Минимализм"]);
    expect(options("Обычные").map((o) => o.textContent)).toEqual(["Белая", "Чёрная"]);
    expect(options("Минимализм").map((o) => o.textContent)).toEqual(["Океан"]);
    expect(options("Недавние")[0].getAttribute("aria-selected")).toBe("true");
    expect(options("Обычные").some((o) => o.getAttribute("aria-selected") === "true")).toBe(false);
  });

  it("без недавних раздела «Недавние» нет, выбрана первая тема", async () => {
    await mount();
    expect(section("Недавние")).toBeUndefined();
    expect(options("Обычные")[0].getAttribute("aria-selected")).toBe("true");
  });

  it("размер «Стандартные (4:3)» уходит в «Создать», запомненный размер выбран сразу", async () => {
    memory = { recent: [], wide: false };
    await mount();
    const size = document.querySelector<HTMLSelectElement>('select[aria-label="Размер слайда"]')!;
    expect(size.value).toBe("standard");
    await act(async () => button("Создать").click());
    expect(invoke).toHaveBeenCalledWith("window_new_theme_create", { theme: "white", wide: false, language: null });
  });

  it("в боковой панели «Недавние» показывает только недавние темы, крупным заголовком", async () => {
    memory = { recent: ["black"], wide: true };
    await mount();
    await act(async () => button("Недавние").click());
    expect(section("Обычные")).toBeUndefined();
    expect(document.querySelector("h1")?.textContent).toBe("Недавние");
    expect([...document.querySelectorAll('[role="option"]')].map((o) => o.textContent)).toEqual(["Чёрная"]);
  });

  it("свои темы — разделом «Мои темы» после встроенных, и в «Недавних» тоже", async () => {
    mine = [{ id: "user:Отчёт", name: "Отчёт" }];
    memory = { recent: ["user:Отчёт", "user:Пропала"], wide: true };
    await mount();
    expect([...document.querySelectorAll("section h2")].map((h) => h.textContent)).toEqual(["Недавние", "Обычные", "Минимализм", "Мои темы"]);
    expect(options("Мои темы").map((o) => o.textContent)).toEqual(["Отчёт"]);
    expect(options("Недавние").map((o) => o.textContent)).toEqual(["Отчёт"]);
    await act(async () => options("Мои темы")[0].click());
    await act(async () => button("Создать").click());
    expect(invoke).toHaveBeenCalledWith("window_new_theme_create", { theme: "user:Отчёт", wide: true, language: null });
  });

  it("«Мои темы» в боковой панели показывает только свои темы", async () => {
    mine = [{ id: "user:Отчёт", name: "Отчёт" }];
    memory = { recent: ["black"], wide: true };
    await mount();
    await act(async () => button("Мои темы").click());
    expect(document.querySelector("h1")?.textContent).toBe("Мои темы");
    expect([...document.querySelectorAll('[role="option"]')].map((o) => o.textContent)).toEqual(["Отчёт"]);
  });

  it("свои темы кончились (удалены в Finder) — «Мои темы» пустые, раздела во «Всех темах» нет", async () => {
    mine = [{ id: "user:Отчёт", name: "Отчёт" }];
    await mount();
    await act(async () => button("Мои темы").click());
    mine = [];
    await act(async () => window.dispatchEvent(new Event("focus")));
    expect(document.querySelectorAll('[role="option"]').length).toBe(0);
    await act(async () => button("Все темы").click());
    expect([...document.querySelectorAll("section h2")].map((h) => h.textContent)).toEqual(["Обычные", "Минимализм"]);
  });

  it("«Мои темы» в боковой панели есть всегда, как у Keynote; без своих тем раздела во «Всех темах» нет", async () => {
    await mount();
    expect(section("Мои темы")).toBeUndefined();
    expect([...document.querySelectorAll("nav button")].map((b) => b.textContent)).toEqual(["Все темы", "Недавние", "Обычные", "Минимализм", "Мои темы"]);
    await act(async () => button("Мои темы").click());
    expect(document.querySelector("h1")?.textContent).toBe("Мои темы");
    expect(document.querySelectorAll('[role="option"]').length).toBe(0);
  });

  it("ряды разделов во «Всех темах» без стрелок прокрутки, как у Keynote", async () => {
    await mount();
    expect(document.querySelector(".new-theme__row-arrow")).toBeNull();
    expect(document.querySelector('[aria-label="Вперёд"]')).toBeNull();
  });

  it("слева разделы тем в порядке Keynote, пустые не показываются; раздел — крупным заголовком и только его темы", async () => {
    mine = [{ id: "user:Отчёт", name: "Отчёт" }];
    await mount();
    expect([...document.querySelectorAll("nav button")].map((b) => b.textContent)).toEqual(["Все темы", "Недавние", "Обычные", "Минимализм", "Мои темы"]);
    await act(async () => button("Минимализм").click());
    expect(document.querySelector("h1")?.textContent).toBe("Минимализм");
    expect([...document.querySelectorAll('[role="option"]')].map((o) => o.textContent)).toEqual(["Океан"]);
    await act(async () => (document.querySelector('[role="option"]') as HTMLElement).click());
    await act(async () => button("Создать").click());
    expect(invoke).toHaveBeenCalledWith("window_new_theme_create", { theme: "ocean", wide: true, language: null });
  });

  it("открытый раздел, «Недавние» и «Мои темы» сразу выбирают свою первую тему, как у Keynote", async () => {
    memory = { recent: ["black"], wide: true };
    mine = [{ id: "user:Отчёт", name: "Отчёт" }];
    await mount();
    const selected = () => [...document.querySelectorAll('[role="option"][aria-selected="true"]')].map((o) => o.textContent);
    await act(async () => button("Обычные").click());
    expect(selected()).toEqual(["Белая"]);
    await act(async () => button("Минимализм").click());
    expect(selected()).toEqual(["Океан"]);
    await act(async () => button("Мои темы").click());
    expect(selected()).toEqual(["Отчёт"]);
    await act(async () => button("Недавние").click());
    expect(selected()).toEqual(["Чёрная"]);
    await act(async () => button("Создать").click());
    expect(invoke).toHaveBeenCalledWith("window_new_theme_create", { theme: "black", wide: true, language: null });
  });

  it("выбор языка внизу слева: по умолчанию язык и регион компьютера, выбранный язык уходит в «Создать»", async () => {
    await mount();
    const language = document.querySelector<HTMLSelectElement>('select[aria-label="Язык"]')!;
    expect(language.selectedOptions[0].textContent).toBe("русский (Индонезия)");
    expect([...language.options].map((o) => o.textContent)).toEqual(["английский", "русский", "русский (Индонезия)"]);
    await act(async () => {
      language.value = "en";
      language.dispatchEvent(new Event("change", { bubbles: true }));
    });
    await act(async () => button("Создать").click());
    expect(invoke).toHaveBeenCalledWith("window_new_theme_create", { theme: "white", wide: true, language: "en" });
  });
});
