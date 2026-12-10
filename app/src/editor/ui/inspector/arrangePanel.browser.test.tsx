// Настоящая вёрстка браузера (WebKit — движок окна приложения): «Расстановка» картинки против замера Keynote k74.
// Серая «Распределить» — того же тона, что «Открепить» (текст 186 на 248), а не бледнее;
// «Исходный размер» — на 10 пт ниже флажка «Сохранять пропорции» и на 16 пт выше черты под блоком «Размер».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, it, vi } from "vitest";

import "../../../styles.css";
import "../../editor.css";
import type { SlideObject } from "../../../bindings/SlideObject";

// Подставляет vitest.browser.config.ts: система, на которой запущены тесты.
declare const __HOST_IS_MACOS__: boolean;

vi.mock("../../actions", () => ({
  alignSelection: vi.fn(), distributeSelection: vi.fn(), execute: vi.fn(() => Promise.resolve()), framesCommand: vi.fn(),
  groupSelection: vi.fn(), layer: vi.fn(), seal: vi.fn(), ungroupSelection: vi.fn(), updateObjects: vi.fn(() => Promise.resolve()),
  slideSize: () => ({ width: 1920, height: 1080 }),
}));
let slideObjects: SlideObject[] = [];
vi.mock("./common", async (orig) => ({ ...(await orig<typeof import("./common")>()), useSelection: () => ({ slide: { id: "s", objects: slideObjects } }) }));
vi.mock("./ImageTab", () => ({ useMediaInfo: () => ({ width: 1200, height: 800 }) }));
vi.mock("./LabelsSection", () => ({ LabelsSection: () => null }));

import { ArrangeTab } from "./ArrangeTab";
import { framesCommand } from "../../actions";
import { useAppSettings } from "../../../prefs/appSettings";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const image = {
  id: "i", name: null, frame: { x: -140, y: -60, width: 1200, height: 800, rotation: 0 }, locked: false, lockAspect: true, flipHorizontal: false, flipVertical: false,
  content: { type: "image", media: "m", fileName: "r72.png" },
} as unknown as SlideObject;

let root: Root | null = null;
afterEach(() => {
  useAppSettings.setState({ rulerUnits: "points" });
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

async function show() {
  slideObjects = [image];
  const host = document.createElement("div");
  host.className = "inspector";
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 260px;";
  document.body.append(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(ArrangeTab, { objects: [image] })));
}
const button = (text: string) => [...document.querySelectorAll("button")].find((b) => b.textContent?.trim() === text)!;

it("серая «Распределить» того же тона, что и серая «Открепить», — не бледнее", async () => {
  await show();
  const distribute = button("Распределить");
  expect(distribute.disabled).toBe(true);
  expect(getComputedStyle(distribute).opacity).toBe(getComputedStyle(button("Открепить")).opacity);
  expect(getComputedStyle(distribute).color).toBe(getComputedStyle(button("Открепить")).color);
});

// Пиксели Keynote меряются с системным шрифтом macOS; на Linux его нет, другой шрифт сдвигает строки, поэтому там пропуск.
it.skipIf(!__HOST_IS_MACOS__)("«Исходный размер» стоит на 10 пт ниже флажка и на 16 пт выше черты блока, как в Keynote", async () => {
  await show();
  const original = button("Исходный размер").getBoundingClientRect();
  const box = document.querySelector<HTMLInputElement>(".insp-lock-aspect input")!.getBoundingClientRect();
  const section = button("Исходный размер").closest(".insp-section")!.getBoundingClientRect();
  expect({ underBox: Math.round(original.top - box.bottom), aboveLine: Math.round(section.bottom - 1 - original.bottom) }).toEqual({ underBox: 10, aboveLine: 16 });
});

// Замер k87: «Единицы линейки» в настройках меняют поля размера и позиции («7,06 см», «2,78″»); ввод — в тех же единицах.
it("размер и позиция в сантиметрах; ввод «10» в ширину — 10 см", async () => {
  useAppSettings.setState({ rulerUnits: "centimetres" });
  await show();
  const field = (label: string) => document.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)!;
  expect(field("Ширина").value).toBe("42,33 см");
  expect(field("X").value).toBe("-4,94 см");
  const width = field("Ширина");
  await act(async () => {
    width.focus();
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
    set.call(width, "10");
    width.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await act(async () => width.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true })));
  const frames = vi.mocked(framesCommand).mock.calls.at(-1)![1] as { frame: { width: number } }[];
  expect(frames[0].frame.width).toBeCloseTo(283.46, 1);
});
