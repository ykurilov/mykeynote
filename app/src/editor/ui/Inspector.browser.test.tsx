// Память вкладки «Формата» в собранном инспекторе, как у Keynote 14.5 (замеры k111–k114):
// «Расстановка», выбранная у картинки, открыта и у фигуры; только что вставленный текстовый блок — на «Тексте».
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

// Содержимое вкладок здесь не важно — только их переключение.
vi.mock("./inspector/AnimatePanel", () => ({ AnimatePanel: () => null }));
vi.mock("./inspector/ArrangeTab", () => ({ ArrangeTab: () => null }));
vi.mock("./inspector/StyleTab", () => ({ StyleTab: () => null }));
vi.mock("./inspector/ImageTab", () => ({ ImageTab: () => null }));
vi.mock("./inspector/TextTab", () => ({ TextTab: () => null }));
vi.mock("./inspector/DocumentPanel", () => ({ DocumentPanel: () => null }));
vi.mock("./inspector/ImageAdjustWindow", () => ({ ImageAdjustWindow: () => null }));
vi.mock("./inspector/ChartDataWindow", () => ({ ChartDataWindow: () => null }));
vi.mock("./inspector/FunctionBrowser", () => ({ FunctionBrowser: () => null }));

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { Inspector } from "./Inspector";

const at = (id: string, content: object) => ({ id, frame: { x: 0, y: 0, width: 100, height: 100, rotation: 0 }, opacity: 1, content }) as unknown as SlideObject;
const picture = at("pic", { type: "image", media: "m1", crop: { left: 0, top: 0, right: 1, bottom: 1 } });
const rect = at("rect", { type: "shape", geometry: { type: "rectangle" } });
const box = at("box", { type: "text", text: { role: "textBox" } });

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  useEditor.setState({ formatTabs: [], insertedTextBox: null, selectedObjects: [], inspector: "format" });
});

const shownTab = () => host!.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')?.textContent;
const select = (...ids: string[]) => flushSync(() => useEditor.setState({ selectedObjects: ids }));
const clickTab = (name: string) =>
  flushSync(() => [...host!.querySelectorAll<HTMLElement>('[role="tab"]')].find((t) => t.textContent === name)!.click());

function mount() {
  useDocument.setState({ presentation: { slides: [{ id: "s1", objects: [picture, rect, box] }] }, currentSlide: "s1", layoutMode: false } as never);
  useEditor.setState({ inspector: "format", selectedObjects: ["pic"] });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<Inspector />));
}

test("«Расстановка» у картинки — выделил фигуру, открыта «Расстановка»; переживает «Анимацию»", () => {
  mount();
  expect(shownTab()).toBe("Стиль");
  clickTab("Расстановка");
  select("rect");
  expect(shownTab()).toBe("Расстановка");
  flushSync(() => useEditor.setState({ inspector: "animate" }));
  flushSync(() => useEditor.setState({ inspector: "format" }));
  select("pic");
  expect(shownTab()).toBe("Расстановка");
});

test("только что вставленный блок — на «Тексте», память при этом прежняя", () => {
  mount();
  clickTab("Расстановка");
  flushSync(() => useEditor.setState({ selectedObjects: ["box"], insertedTextBox: "box" }));
  expect(shownTab()).toBe("Текст");
  select("rect");
  expect(shownTab()).toBe("Расстановка");
  select("box");
  expect(shownTab()).toBe("Расстановка");
});

test("вставленный блок на «Тексте», даже если выделение пришло раньше, чем блок в документе", () => {
  mount();
  const fresh = at("fresh", { type: "text", text: { role: "textBox" } });
  flushSync(() => useEditor.setState({ selectedObjects: ["fresh"], insertedTextBox: "fresh" }));
  flushSync(() => useDocument.setState({ presentation: { slides: [{ id: "s1", objects: [picture, rect, box, fresh] }] } } as never));
  expect(shownTab()).toBe("Текст");
});
