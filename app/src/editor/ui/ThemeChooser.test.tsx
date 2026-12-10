// @vitest-environment happy-dom
// Лист «Изменить тему…», как у Keynote 14.5 (замер 05.12): боковая панель разделов, сверху
// «Выбрать тему» и размер слайда, внизу «Сохранить изменения стиля» (включено при каждом
// открытии), «Отменить» и «Выбрать». Заранее выбрана первая тема «Недавних».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, it, vi } from "vitest";

const changeTheme = vi.hoisted(() => vi.fn(async () => {}));
vi.mock("../editorApi", () => ({
  editorApi: {
    themePreviews: () => new Promise(() => {}),
    userThemes: async () => [],
    themes: async () => [
      { id: "white", name: "Белая" },
      { id: "black", name: "Черная" },
      { id: "ocean", name: "Океан" },
    ],
    themeCatalog: async () => [
      ["Обычные", ["white", "black"]],
      ["Динамические", ["ocean"]],
    ],
    changeTheme,
  },
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: async (cmd: string) => (cmd === "window_new_theme_memory" ? { recent: ["ocean", "white"], wide: true } : null) }));

import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { ThemeChooser } from "./ThemeChooser";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  changeTheme.mockClear();
});

async function open(size = { width: 1920, height: 1080 }) {
  useDocument.setState({ doc: "d1" } as never);
  useEditor.setState({ selectedObjects: ["o1"], editing: null, activeCell: null } as never);
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(ThemeChooser, { current: "white", size, onClose: () => {} })));
  await act(async () => {});
}

const button = (text: string) => [...document.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent?.trim() === text)!;
const tile = (name: string, section: string) => {
  const box = [...document.querySelectorAll<HTMLElement>("section")].find((s) => s.querySelector("h2")?.textContent === section)!;
  return [...box.querySelectorAll<HTMLButtonElement>("[role=option]")].find((b) => b.textContent?.includes(name))!;
};
const keep = () => document.querySelector<HTMLInputElement>("input[type=checkbox]")!;
const sizeSelect = () => document.querySelector<HTMLSelectElement>("select[aria-label='Размер слайда']")!;

it("как у Keynote: боковая панель разделов, «Выбрать тему», размер, флажок включён, выбрана первая из «Недавних»", async () => {
  await open();
  const nav = [...document.querySelectorAll("nav button")].map((b) => b.textContent);
  expect(nav).toEqual(["Все темы", "Недавние", "Обычные", "Динамические", "Мои темы"]);
  expect(document.querySelector("[role=dialog]")?.getAttribute("aria-label")).toBe("Выбрать тему");
  expect(sizeSelect().value).toBe("wide");
  expect(keep().checked).toBe(true);
  expect(keep().closest("label")?.textContent).toBe("Сохранить изменения стиля");
  expect(tile("Океан", "Недавние").getAttribute("aria-selected")).toBe("true");
  expect(button("Отменить")).toBeTruthy();
});

it("«Выбрать» другую тему снимает выделение и сохраняет правки стиля, размер прежний", async () => {
  await open();
  act(() => tile("Черная", "Обычные").click());
  act(() => button("Выбрать").click());
  expect(changeTheme).toHaveBeenCalledWith("d1", "black", { keepStyleChanges: true, wide: null });
  expect(useEditor.getState().selectedObjects).toEqual([]);
});

it("снятый флажок и «Стандартные (4:3)» уходят в смену темы", async () => {
  await open();
  act(() => keep().click());
  await act(async () => {
    sizeSelect().value = "standard";
    sizeSelect().dispatchEvent(new Event("change", { bubbles: true }));
  });
  act(() => tile("Черная", "Обычные").click());
  act(() => button("Выбрать").click());
  expect(changeTheme).toHaveBeenCalledWith("d1", "black", { keepStyleChanges: false, wide: false });
});

it("у презентации 4:3 список размера стоит на «Стандартные (4:3)»", async () => {
  await open({ width: 1024, height: 768 });
  expect(sizeSelect().value).toBe("standard");
});
