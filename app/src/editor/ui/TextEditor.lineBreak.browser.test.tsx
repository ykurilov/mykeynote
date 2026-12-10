// «Вставить › Разрыв строки», как в Keynote: перенос внутри абзаца («\n» в куске),
// а не новый абзац — в поле и в документе; маркер и номер списка не прибавляются.
import { afterEach, expect, test } from "vitest";

// Подставляет vitest.browser.config.ts: система, на которой запущены тесты.
declare const __HOST_IS_MACOS__: boolean;
// WebKit на Linux — не движок приложения: шрифт поля там шире, и строка переносится раньше, чем на macOS.
const WEBKIT_OFF_MACOS = !/Chrome\//.test(navigator.userAgent) && !__HOST_IS_MACOS__;
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import { numberedBullet } from "../logic/listNumbering";
import rendered from "../logic/textGeometry/render-lines.json";
import { TextEditor } from "./TextEditor";
import { textEditing } from "./textEditing";

const theme = rendered.theme as unknown as Theme;
let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  root = host = null;
});

const texts = (c: TextContent) => c.body.paragraphs.map((p) => p.runs.map((r) => r.text).join(""));

function content(paragraphs: string[], bullet: TextContent["paragraphStyle"]["bullet"] = { type: "none" }): TextContent {
  return {
    body: { paragraphs: paragraphs.map((text) => ({ runs: [{ text, style: {} }], style: {}, level: 0 })) },
    role: "body",
    charStyle: { fontSize: 30 },
    paragraphStyle: { bullet, bulletIndent: 10, textIndent: 30, align: "left", spaceAfter: 0, spaceBefore: 0 },
    insets: { top: 10, right: 10, bottom: 10, left: 10 },
    verticalAlign: "top",
    autofit: "none",
    columns: 1,
    columnGap: 18,
  } as unknown as TextContent;
}

function mount(c: TextContent, changes: TextContent[] = []): HTMLElement {
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 800px; height: 400px;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() =>
    root!.render(
      <TextEditor frame={{ x: 0, y: 0, width: 600, height: 300, rotation: 0 }} content={c} theme={theme} scale={1} fitScale={1} selectAll onChange={(t) => changes.push(t)} onExit={() => {}} />,
    ),
  );
  return host.querySelector<HTMLElement>(".text-editor")!;
}

/** Выделить в поле символы [start, end) сплошного текста абзаца `p` (end = start — курсор). */
function select(field: HTMLElement, p: number, start: number, end = start) {
  const block = field.querySelectorAll<HTMLElement>("[data-p]")[p];
  const walker = document.createTreeWalker(block, NodeFilter.SHOW_TEXT);
  const at = (offset: number): [Node, number] => {
    let left = offset;
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const len = (n as Text).data.length;
      if (left <= len) return [n, left];
      left -= len;
    }
    throw new Error("нет такого места");
  };
  const r = document.createRange();
  r.setStart(...at(start));
  walker.currentNode = block;
  r.setEnd(...at(end));
  window.getSelection()!.removeAllRanges();
  window.getSelection()!.addRange(r);
  document.dispatchEvent(new Event("selectionchange"));
}

/** Текст поля до курсора (в абзаце курсора). */
function beforeCaret(field: HTMLElement): string {
  const sel = window.getSelection()!;
  const r = document.createRange();
  const block = (sel.anchorNode instanceof Element ? sel.anchorNode : sel.anchorNode!.parentElement)!.closest("[data-p]")!;
  expect(field.contains(block)).toBe(true);
  r.setStart(block, 0);
  r.setEnd(sel.anchorNode!, sel.anchorOffset);
  return r.toString().replace(/​/g, "");
}

const lines = (field: HTMLElement) => Math.round(field.querySelector<HTMLElement>("[data-p]")!.getBoundingClientRect().height / 30);

test("перенос в середине абзаца — «\\n» в том же абзаце, курсор после переноса, одна правка", () => {
  const changes: TextContent[] = [];
  const field = mount(content(["Улица Дом"]), changes);
  select(field, 0, 5);
  expect(textEditing.insertLineBreak()).toBe(true);
  expect(texts(changes.at(-1)!)).toEqual(["Улица\n Дом"]);
  expect(texts(textEditing.content()!)).toEqual(["Улица\n Дом"]);
  expect(changes).toHaveLength(1);
  expect(beforeCaret(field)).toBe("Улица\n");
  if (!WEBKIT_OFF_MACOS) expect(lines(field)).toBe(2);
  document.execCommand("insertText", false, "д.");
  expect(texts(textEditing.content()!)).toEqual(["Улица\nд. Дом"]);
});

test("перенос в конце абзаца виден сразу, набранное идёт на новую строку", () => {
  const changes: TextContent[] = [];
  const field = mount(content(["Улица"]), changes);
  select(field, 0, 5);
  textEditing.insertLineBreak();
  expect(texts(changes.at(-1)!)).toEqual(["Улица\n"]);
  if (!WEBKIT_OFF_MACOS) expect(lines(field)).toBe(2);
  expect(beforeCaret(field)).toBe("Улица\n");
  document.execCommand("insertText", false, "Дом");
  expect(texts(textEditing.content()!)).toEqual(["Улица\nДом"]);
  if (!WEBKIT_OFF_MACOS) expect(lines(field)).toBe(2);
});

test("перенос из документа снова открывается переносом: «\\n» в конце абзаца — тоже видимая строка", () => {
  const field = mount(content(["Улица\n", "Город"]));
  if (!WEBKIT_OFF_MACOS) expect(lines(field)).toBe(2);
  expect(texts(textEditing.content()!)).toEqual(["Улица\n", "Город"]);
});

test("в списке перенос не прибавляет пункт и номер", () => {
  for (const bullet of [{ type: "char", char: "•" }, numberedBullet()] as TextContent["paragraphStyle"]["bullet"][]) {
    const changes: TextContent[] = [];
    const field = mount(content(["Раз", "Два"], bullet), changes);
    select(field, 0, 3);
    textEditing.insertLineBreak();
    const c = changes.at(-1)!;
    expect(texts(c)).toEqual(["Раз\n", "Два"]);
    expect(c.body.paragraphs.map((p) => p.level)).toEqual([0, 0]);
    root!.unmount();
    host!.remove();
  }
});

test("выделенный текст заменяется переносом, как в Keynote", () => {
  const changes: TextContent[] = [];
  const field = mount(content(["Улица Дом"]), changes);
  select(field, 0, 5, 6);
  textEditing.insertLineBreak();
  expect(texts(changes.at(-1)!)).toEqual(["Улица\nДом"]);
  expect(beforeCaret(field)).toBe("Улица\n");
});

test("Delete после переноса в конце абзаца: «\\n» остаётся и строка по-прежнему видна", () => {
  const field = mount(content(["Улица"]));
  select(field, 0, 5);
  textEditing.insertLineBreak();
  document.execCommand("forwardDelete");
  expect(texts(textEditing.content()!)).toEqual(["Улица\n"]);
  if (!WEBKIT_OFF_MACOS) expect(lines(field)).toBe(2);
});

test("копирование и вырезание: невидимый символ после переноса в буфер не попадает", () => {
  const changes: TextContent[] = [];
  const field = mount(content(["Улица\n"]), changes);
  const r = document.createRange();
  r.selectNodeContents(field.querySelector("[data-p]")!);
  window.getSelection()!.removeAllRanges();
  window.getSelection()!.addRange(r);
  const copy = new ClipboardEvent("copy", { clipboardData: new DataTransfer(), bubbles: true, cancelable: true });
  field.dispatchEvent(copy);
  expect(copy.defaultPrevented).toBe(true);
  expect(copy.clipboardData!.getData("text/plain")).toBe("Улица\n");
  expect(copy.clipboardData!.getData("text/html")).not.toContain("\u200B");
  const cut = new ClipboardEvent("cut", { clipboardData: new DataTransfer(), bubbles: true, cancelable: true });
  field.dispatchEvent(cut);
  expect(cut.clipboardData!.getData("text/plain")).toBe("Улица\n");
  expect(texts(changes.at(-1)!)).toEqual([""]);
});

test("курсор в самом конце пустой строки после переноса (за невидимым символом): набор идёт туда же", () => {
  const field = mount(content(["Улица"]));
  select(field, 0, 5);
  textEditing.insertLineBreak();
  const block = field.querySelector("[data-p]")!;
  const r = document.createRange();
  r.selectNodeContents(block);
  r.collapse(false);
  window.getSelection()!.removeAllRanges();
  window.getSelection()!.addRange(r);
  document.dispatchEvent(new Event("selectionchange"));
  document.execCommand("insertText", false, "x");
  expect(beforeCaret(field)).toBe("Улица\nx");
  expect(texts(textEditing.content()!)).toEqual(["Улица\nx"]);
  if (!WEBKIT_OFF_MACOS) expect(lines(field)).toBe(2);
});
