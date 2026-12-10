// Направление абзаца без своего в поле ввода — ответ ядра по тексту: набранная первая буква
// иврита уводит абзац (маркер, отступы, строку) к правому краю прямо при вводе, как у Keynote.
import { afterEach, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { setTextDirectionSource } from "../logic/textDirections";
import { testDirectionAnswer } from "../logic/testTextDirections";
import { TextEditor } from "./TextEditor";
import { textEditing } from "./textEditing";

const theme = JSON.parse(JSON.stringify(rendered.theme), (k, v) => (k === "fontFamily" ? "MyKeynote Inter" : v)) as Theme;
let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  root = host = null;
});

// Ответы ядра (TextDirection::of_text) на тексты теста; вопросы считаются.
const asked: string[] = [];
setTextDirectionSource(async (texts) => (asked.push(...texts), texts.map(testDirectionAnswer)));

function mount(): HTMLElement {
  const content = {
    body: { paragraphs: [{ runs: [{ text: "x", style: {} }], style: {}, level: 0 }] },
    role: "body",
    charStyle: { fontSize: 30 },
    paragraphStyle: { bullet: { type: "char", char: "•" }, bulletIndent: 10, textIndent: 30, align: "left", spaceAfter: 0, spaceBefore: 0 },
    insets: { top: 10, right: 10, bottom: 10, left: 10 },
    verticalAlign: "top",
    autofit: "none",
    columns: 1,
    columnGap: 18,
  } as unknown as TextContent;
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 800px; height: 400px;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() =>
    root!.render(
      <TextEditor frame={{ x: 0, y: 0, width: 600, height: 300, rotation: 0 }} content={content} theme={theme} scale={1} fitScale={1} selectAll onChange={() => {}} onExit={() => {}} />,
    ),
  );
  return host.querySelector<HTMLElement>(".text-editor")!;
}

const px = (v: string) => parseFloat(v);

test("первая буква иврита уводит абзац к правому краю при вводе, латиница — к левому", async () => {
  const field = mount();
  document.execCommand("insertText", false, "abc");
  document.execCommand("insertParagraph");
  document.execCommand("insertText", false, "ש");
  // Поле может пересобрать абзацы: каждый раз берём их заново.
  const para = (i: number) => field.children[i] as HTMLElement;
  await expect.poll(() => para(1).style.direction).toBe("rtl");
  expect(asked).toContain("ש");
  expect(para(0).style.direction).toBe("ltr");
  // Маркер и отступ текста — справа, слева — ничего.
  expect(para(1).style.getPropertyValue("--marker-side")).toBe("right");
  expect(px(getComputedStyle(para(1)).paddingRight)).toBeGreaterThan(0);
  expect(px(getComputedStyle(para(1)).paddingLeft)).toBe(0);
  expect(px(getComputedStyle(para(0)).paddingLeft)).toBeGreaterThan(0);

  // Смешанная строка: иврит, латиница и цифры — направление по первой букве, у ядра.
  document.execCommand("insertText", false, "לום abc 2026");
  await expect.poll(() => textEditing.content()?.body.paragraphs[1].runs.map((r) => r.text).join("")).toBe("שלום abc 2026");
  expect(para(1).style.direction).toBe("rtl");

  // Первая буква стёрта и набрана латинская — абзац возвращается к левому краю.
  const range = document.createRange();
  const letters = document.createTreeWalker(para(1), NodeFilter.SHOW_TEXT).nextNode()!;
  range.setStart(letters, 0);
  range.setEnd(letters, 4);
  getSelection()!.removeAllRanges();
  getSelection()!.addRange(range);
  document.execCommand("insertText", false, "Hi");
  await expect.poll(() => para(1).style.direction).toBe("ltr");
  expect(para(1).style.getPropertyValue("--marker-side")).toBe("left");
});
