// Набранные в поле абзацы уходят в документ без лишнего пустого абзаца —
// и после правки стиля абзаца из панели во время ввода (иначе блок,
// растущий по тексту, получает высоту лишней строки, замер Q25).
import { afterEach, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { plainText } from "../logic/objects";
import { applyParagraphStyle } from "../logic/textStyle";
import { TextEditor } from "./TextEditor";
import { textEditing } from "./textEditing";

const theme = rendered.theme as unknown as Theme;
let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  root = null;
});

const texts = (c: TextContent) => c.body.paragraphs.map((p) => p.runs.map((r) => r.text).join(""));

function typeTwoParagraphs(changes: TextContent[]) {
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 400px; height: 200px;";
  document.body.append(host);
  root = createRoot(host);
  const content = plainText("textBox", "Текст");
  content.autofit = "growHeight";
  flushSync(() =>
    root!.render(
      <TextEditor
        frame={{ x: 0, y: 0, width: 400, height: 80, rotation: 0 }}
        content={content}
        theme={theme}
        scale={1}
        selectAll
        onChange={(t) => changes.push(t)}
        onExit={() => {}}
      />,
    ),
  );
  document.execCommand("insertText", false, "Раз");
  document.execCommand("insertParagraph");
  document.execCommand("insertText", false, "Два");
}

/** Сколько ждать перерисовки: в полном прогоне на Mac браузеры делят ядра, обычной секунды мало. */
const SETTLE = { timeout: 10_000, interval: 20 };

test("набранные «Раз ⏎ Два» — два абзаца", () => {
  const changes: TextContent[] = [];
  typeTwoParagraphs(changes);
  expect(texts(textEditing.content()!)).toEqual(["Раз", "Два"]);
});

test("правка «Перед абзацем» во время ввода не добавляет абзац", () => {
  const changes: TextContent[] = [];
  typeTwoParagraphs(changes);
  textEditing.applyContent((c) => applyParagraphStyle(c, { spaceBefore: 20 }));
  expect(texts(changes.at(-1)!)).toEqual(["Раз", "Два"]);
  expect(texts(textEditing.content()!)).toEqual(["Раз", "Два"]);
});

test("правка из панели оставляет выделение и фокус в поле панели", () => {
  const changes: TextContent[] = [];
  typeTwoParagraphs(changes);
  const field = host!.querySelector<HTMLElement>(".text-editor")!;
  const all = document.createRange();
  all.selectNodeContents(field);
  window.getSelection()!.removeAllRanges();
  window.getSelection()!.addRange(all);
  document.dispatchEvent(new Event("selectionchange"));
  const input = document.createElement("input");
  host!.append(input);
  input.focus();
  textEditing.applyContent((c) => applyParagraphStyle(c, { spaceBefore: 20 }));
  expect(document.activeElement).toBe(input);
  expect(textEditing.hasRange()).toBe(true);
  textEditing.refocus();
  input.blur();
  textEditing.refocus();
  expect(window.getSelection()!.toString().replace(/\s+/g, " ").trim()).toBe("Раз Два");
});

test("выделенное слово после правки из панели остаётся выделенным", () => {
  const changes: TextContent[] = [];
  typeTwoParagraphs(changes);
  const field = host!.querySelector<HTMLElement>(".text-editor")!;
  const second = field.children[1].firstChild!;
  const word = document.createRange();
  word.setStart(second.nodeType === Node.TEXT_NODE ? second : second.firstChild!, 0);
  word.setEnd(word.startContainer, 3);
  window.getSelection()!.removeAllRanges();
  window.getSelection()!.addRange(word);
  textEditing.applyContent((c) => applyParagraphStyle(c, { spaceBefore: 20 }));
  expect(window.getSelection()!.toString()).toBe("Два");
});

test("выделение как у Keynote: голубое в поле и серое при фокусе в панели, без просветов и с «¶» у конца первого абзаца", async () => {
  const changes: TextContent[] = [];
  typeTwoParagraphs(changes);
  const field = host!.querySelector<HTMLElement>(".text-editor")!;
  const all = document.createRange();
  all.selectNodeContents(field);
  window.getSelection()!.removeAllRanges();
  window.getSelection()!.addRange(all);
  document.dispatchEvent(new Event("selectionchange"));
  const band = () => host!.querySelector(".selection-highlight > div");
  const background = () => (band() ? getComputedStyle(band()!).backgroundColor : null);
  await expect.poll(background, { message: "поле в фокусе — голубая заливка", ...SETTLE }).toBe("rgb(186, 214, 251)");
  await expect.poll(() => host!.querySelectorAll(".selection-highlight__pilcrow").length, SETTLE).toBe(1);
  const input = document.createElement("input");
  host!.append(input);
  input.focus();
  textEditing.applyContent((c) => applyParagraphStyle(c, { spaceBefore: 20 }));
  await expect.poll(background, SETTLE).toBe("rgb(220, 220, 220)");
  // Ждём не пару кадров, а саму перестройку: «Перед абзацем» сдвинул строки, полосы должны лечь на новые места.
  // В полном прогоне (много браузеров разом) заливка перерисовывается позже — на старых местах тест и падал.
  await expect
    .poll(() => {
      const bs = Array.from(host!.querySelectorAll<HTMLElement>(".selection-highlight > div")).map((d) => d.getBoundingClientRect());
      return bs.length === 2 && Math.abs(bs[0].top - field.children[0].getBoundingClientRect().top) < 0.5 && Math.abs(bs[1].bottom - field.children[1].getBoundingClientRect().bottom) < 0.5;
    }, { message: "полосы заливки — на перестроенных строках", ...SETTLE })
    .toBe(true);
  const overlay = host!.querySelector<HTMLElement>(".selection-highlight")!;
  expect(overlay).not.toBeNull();
  const bands = Array.from(overlay.querySelectorAll<HTMLElement>(":scope > div")).map((d) => d.getBoundingClientRect());
  expect(bands).toHaveLength(2);
  expect(bands[1].top).toBeCloseTo(bands[0].bottom, 0);
  const marks = overlay.querySelectorAll<HTMLElement>(".selection-highlight__pilcrow");
  expect(marks).toHaveLength(1);
  const first = field.children[0].getBoundingClientRect();
  const mark = marks[0].getBoundingClientRect();
  expect(mark.top).toBeGreaterThan(first.top);
  expect(mark.bottom).toBeLessThan(bands[0].bottom);
  expect(bands[0].right).toBeGreaterThan(mark.left);
  // Заливка по перестроенному полю: «Перед абзацем» сдвинул строки — полосы на них, а не на старом месте.
  // Полоса — на всю высоту строки, как у Keynote: низ последней строки — низ абзаца, не букв.
  const text = document.createRange();
  text.selectNodeContents(field.children[1]);
  const lines = text.getClientRects();
  expect(bands[1].bottom).toBeCloseTo(field.children[1].getBoundingClientRect().bottom, 0);
  expect(bands[1].bottom).toBeGreaterThanOrEqual(lines[lines.length - 1].bottom - 0.5);
  expect(bands[0].top).toBeCloseTo(field.children[0].getBoundingClientRect().top, 0);
  input.blur();
  field.focus();
  await expect.poll(() => host!.querySelector(".selection-highlight"), { message: "фокус вернулся в поле кареткой — подсветки нет", ...SETTLE }).toBeNull();
});
