// Как у Keynote 14.5: Return у выбранной фигуры без текста — ввод, набранные буквы остаются с курсором после них.
// Первая буква даёт фигуре текст; поле ввода при этом не пересоздаётся и не выделяет набранное заново.
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";

vi.mock("../../core/api", () => ({
  core: new Proxy({}, { get: (_, key) => (typeof key === "symbol" || key === "then" ? undefined : async () => "<svg xmlns='http://www.w3.org/2000/svg'/>") }),
}));

import { SlideCanvas } from "./SlideCanvas";
import type { Presentation } from "../../bindings/Presentation";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { plainText } from "../logic/objects";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
});

const shape = (text?: string) =>
  ({
    id: "f",
    frame: { x: 400, y: 300, width: 300, height: 300, rotation: 0 },
    opacity: 1,
    locked: false,
    content: { type: "shape", geometry: { type: "rectangle" }, fill: { type: "solid", color: "#0a84ff" }, ...(text === undefined ? {} : { text: { ...plainText("label", text), verticalAlign: "middle" } }) },
  }) as unknown as SlideObject;

function show(o: SlideObject) {
  const presentation = { slideSize: { width: 1920, height: 1080 }, theme: rendered.theme as unknown as Theme, slides: [{ id: "s1", layout: "", objects: [o], notes: "", builds: [], skipped: false, indent: 0, collapsed: false }] } as unknown as Presentation;
  useDocument.setState({ doc: "d1", presentation, currentSlide: "s1", svgs: { s1: "<svg xmlns='http://www.w3.org/2000/svg'/>" }, execute: vi.fn(async () => null) } as never);
}

const frames = (n: number) => new Promise<void>((r) => { const step = (k: number) => (k ? requestAnimationFrame(() => step(k - 1)) : r()); step(n); });

test("Return у пустой фигуры: после первой буквы поле то же, курсор после набранного", async () => {
  show(shape());
  useEditor.setState({ selectedObjects: ["f"], focus: "canvas", editing: { kind: "text", object: "f", selectAll: true } } as never);
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 960px; height: 540px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideCanvas />));
  const field = await vi.waitUntil(() => host!.querySelector<HTMLElement>("[contenteditable]"));
  field.focus();
  document.execCommand("insertText", false, "QQ");
  // Ядро сохранило набранное: у фигуры появился текст.
  show(shape("QQ"));
  await frames(6);
  expect(host.querySelector("[contenteditable]"), "поле ввода не пересоздано").toBe(field);
  expect(field.textContent).toBe("QQ");
  expect(window.getSelection()?.isCollapsed, "набранное не выделено заново").toBe(true);
});

test("Return у пустой фигуры: набранное — стилем «Надпись», цвета надписи темы, как у Keynote", async () => {
  show(shape());
  useEditor.setState({ selectedObjects: ["f"], focus: "canvas", editing: { kind: "text", object: "f", selectAll: true } } as never);
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 960px; height: 540px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideCanvas />));
  const field = await vi.waitUntil(() => host!.querySelector<HTMLElement>("[contenteditable]"));
  field.focus();
  document.execCommand("insertText", false, "QQ");
  const execute = useDocument.getState().execute as unknown as ReturnType<typeof vi.fn>;
  await vi.waitUntil(() => execute.mock.calls.length > 0);
  // Ввод — один шаг отмены «ввод текста»: batch с updateObjects внутри.
  const batch = execute.mock.calls[0][0] as { commands: { objects: SlideObject[] }[] };
  const saved = batch.commands[0].objects[0].content as { text: { paragraphStyle: { styleName?: string } } };
  expect(saved.text.paragraphStyle.styleName).toBe("Надпись");
  // В «Белой» теме «Надпись» белая (у роли label — чёрная): на чёрной фигуре набранное видно.
  const span = [...field.querySelectorAll<HTMLElement>("*")].find((e) => e.textContent === "QQ" && !e.children.length) ?? field;
  // Документ рисуется в цветах Display P3: белый — «color(display-p3 1 1 1)».
  expect(getComputedStyle(span).color).toMatch(/^(rgb\(255, 255, 255\)|color\(display-p3 1 1 1\))$/);
});

test("ввод в фигуре: ручек и рамки выбора нет, как у Keynote 14.5 (у текстового блока они остаются)", async () => {
  show(shape("Abc"));
  useEditor.setState({ selectedObjects: ["f"], focus: "canvas", editing: { kind: "text", object: "f", selectAll: true } } as never);
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 960px; height: 540px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideCanvas />));
  await vi.waitUntil(() => host!.querySelector("[contenteditable]"));
  expect(host.querySelectorAll(".handle").length).toBe(0);
  expect(host.querySelector(".selection")).toBeNull();
});
