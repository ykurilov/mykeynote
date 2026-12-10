// «Скопировать стиль» и «Вставить стиль» во время ввода, как у Keynote: стиль буквы перед курсором
// ложится на выделенный кусок целиком, прежний стиль куска уходит.
import { afterEach, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { TextEditor } from "./TextEditor";
import { textEditing } from "./textEditing";

const theme = JSON.parse(JSON.stringify(rendered.theme), (k, v) => (k === "fontFamily" ? "MyKeynote Inter" : v)) as Theme;
let root: Root | null = null;
let host: HTMLElement | null = null;
let last: TextContent | null = null;

afterEach(() => {
  root?.unmount();
  host?.remove();
  root = host = null;
  last = null;
});

function mount(runs: { text: string; style: object }[]): HTMLElement {
  const content = {
    body: { paragraphs: [{ runs, style: {}, level: 0 }] },
    role: "body",
    charStyle: { fontSize: 40 },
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
      <TextEditor
        frame={{ x: 0, y: 0, width: 800, height: 300, rotation: 0 }}
        content={content}
        theme={theme}
        scale={1}
        fitScale={1}
        onChange={(c) => (last = c)}
        onExit={() => {}}
      />,
    ),
  );
  return host.querySelector<HTMLElement>(".text-editor")!;
}

/** Текстовые узлы поля по порядку. */
const texts = (field: HTMLElement) => {
  const out: Text[] = [];
  const w = document.createTreeWalker(field, NodeFilter.SHOW_TEXT);
  for (let t = w.nextNode(); t; t = w.nextNode()) out.push(t as Text);
  return out;
};

const select = (node: Text, from: number, to = from) => {
  const r = document.createRange();
  r.setStart(node, from);
  r.setEnd(node, to);
  const sel = window.getSelection()!;
  sel.removeAllRanges();
  sel.addRange(r);
  document.dispatchEvent(new Event("selectionchange"));
};

test("стиль буквы перед курсором копируется и ложится на выделенный кусок целиком", () => {
  const field = mount([
    { text: "Жир", style: { fontWeight: 700, color: "#ff0000", underline: true } },
    { text: " обычный", style: { italic: true } },
  ]);
  const [bold, plain] = texts(field);
  select(bold, 2);
  const at = textEditing.caretStyle()!;
  expect(at.paragraph).toBe(0);
  expect(at.style).toMatchObject({ fontWeight: 700, color: "#ff0000", underline: true });

  select(plain, 1, plain.data.length);
  textEditing.pasteRunStyle({ ...at.style, italic: false });
  const runs = last!.body.paragraphs[0].runs;
  const pasted = runs.find((r) => r.text === "обычный")!;
  expect(pasted.style).toMatchObject({ fontWeight: 700, color: "#ff0000", underline: true, italic: false });
  expect(runs.map((r) => r.text).join("")).toBe("Жир обычный");
});

test("курсор в начале абзаца берёт стиль первой буквы", () => {
  const field = mount([{ text: "Красный", style: { color: "#ff0000" } }, { text: " текст", style: {} }]);
  select(texts(field)[0], 0);
  expect(textEditing.caretStyle()!.style).toMatchObject({ color: "#ff0000" });
});
