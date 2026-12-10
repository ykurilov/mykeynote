// Индекс в поле ввода стоит там же, где его ставит ядро (TextScript::metrics), и после смены
// через меню: «Надстрочная» → «По умолчанию» → «Подстрочная» не складывает сдвиги кусков.
import { afterEach, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { TextContent } from "../../bindings/TextContent";
import type { TextScript } from "../../bindings/TextScript";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { scriptMetrics } from "../logic/textHtml";
import { formatChar } from "../textFormat";
import { TextEditor } from "./TextEditor";
import { textEditing } from "./textEditing";

const theme = JSON.parse(JSON.stringify(rendered.theme), (k, v) => (k === "fontFamily" ? "MyKeynote Inter" : v)) as Theme;
const SIZE = 100;
let root: Root | null = null;
let host: HTMLElement | null = null;

afterEach(() => {
  root?.unmount();
  host?.remove();
  root = host = null;
});

const tick = (ms = 50) => new Promise((r) => setTimeout(r, ms));

async function mount(runs: { text: string; style: object }[]): Promise<HTMLElement> {
  await document.fonts.load(`normal 400 40px "MyKeynote Inter"`);
  const content = {
    body: { paragraphs: [{ runs, style: {}, level: 0 }] },
    role: "body",
    charStyle: { fontSize: SIZE },
    paragraphStyle: { bullet: { type: "none" }, align: "left" },
    insets: { top: 4, right: 4, bottom: 4, left: 4 },
    verticalAlign: "top",
    autofit: "none",
    columns: 1,
    columnGap: 18,
  } as unknown as TextContent;
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 800px; height: 300px;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() =>
    root!.render(
      <TextEditor frame={{ x: 0, y: 0, width: 800, height: 300, rotation: 0 }} content={content} theme={theme} scale={1} fitScale={1} onChange={() => {}} onExit={() => {}} />,
    ),
  );
  await document.fonts.ready;
  return host.querySelector<HTMLElement>(".text-editor")!;
}

/** Насколько базовая линия последней буквы ниже базовой линии строки, в пикселях. */
function lastLetterDrop(field: HTMLElement): number {
  const probe = () => {
    const p = document.createElement("span");
    p.style.cssText = "font-size: 0; line-height: 0; padding: 0; margin: 0; border: 0; position: static; top: auto;";
    return p;
  };
  const div = field.querySelector("div")!;
  const outer = div.querySelector(":scope > span")!;
  let inner: Element = outer;
  while (inner.firstElementChild) inner = inner.firstElementChild;
  const line = probe();
  div.insertBefore(line, outer);
  const letter = probe();
  inner.append(letter);
  return letter.getBoundingClientRect().top - line.getBoundingClientRect().top;
}

const expectedDrop = (s: TextScript) => -scriptMetrics(s)[1] * SIZE;

test("индекс из модели: сдвиг как у ядра", async () => {
  for (const script of ["subscript", "superscript"] as TextScript[]) {
    const field = await mount([{ text: "hx", style: {} }, { text: "x", style: { script } }]);
    expect(lastLetterDrop(field)).toBeCloseTo(expectedDrop(script), 0);
    root!.unmount();
    host!.remove();
  }
  root = host = null;
});

test("смена индекса через меню не складывает сдвиги", async () => {
  for (const last of ["subscript", "superscript"] as TextScript[]) {
    const field = await mount([{ text: "hxx", style: {} }]);
    field.focus();
    const range = document.createRange();
    range.setStart(field.querySelector("div")!.firstChild!, 2);
    range.setEnd(field.querySelector("div")!.firstChild!, 3);
    window.getSelection()!.removeAllRanges();
    window.getSelection()!.addRange(range);
    await tick();
    for (const script of ["superscript", "none", last] as TextScript[]) {
      formatChar({ script });
      await tick();
    }
    // Галочка в меню «Базовая линия» — по выделенному куску, как у Keynote.
    expect(textEditing.rangeScript("none")).toBe(last);
    expect(lastLetterDrop(field)).toBeCloseTo(expectedDrop(last), 0);
    root!.unmount();
    host!.remove();
  }
  root = host = null;
});

test("индекс выделенного куска для меню: свой, обычный, смешанный и у курсора", async () => {
  const field = await mount([{ text: "hx", style: {} }, { text: "x", style: { script: "subscript" } }]);
  field.focus();
  const [plain, sub] = [field.querySelector("div")!.firstChild as Text, field.querySelector("span[data-script]")!.firstChild as Text];
  const select = async (a: Text, from: number, b: Text, to: number) => {
    const r = document.createRange();
    r.setStart(a, from);
    r.setEnd(b, to);
    window.getSelection()!.removeAllRanges();
    window.getSelection()!.addRange(r);
    await tick();
  };
  await select(plain, 0, plain, 2);
  expect(textEditing.rangeScript("none")).toBe("none");
  await select(plain, 0, sub, 1);
  expect(textEditing.rangeScript("none")).toBe("mixed");
  await select(sub, 1, sub, 1);
  expect(textEditing.rangeScript("none")).toBe("subscript");
  await select(plain, 1, plain, 1);
  expect(textEditing.rangeScript("none")).toBe("none");
});
