// Щелчок по тексту открывает ввод, как в Keynote: одиночный ставит курсор в
// точку щелчка, двойной выделяет слово под указателем (набранное заменяет его).
import { afterEach, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import cases from "../logic/textGeometry/cases.json";
import rendered from "../logic/textGeometry/render-lines.json";
import type { TextPoint } from "../editorState";
import { TextEditor } from "./TextEditor";

const theme = rendered.theme as unknown as Theme;
let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  root = null;
});

// Один абзац: «Съешь же ещё этих мягких французских булок…». Пример ищется по
// содержанию, а не по номеру: набор примеров геометрии пополняется.
const sample = cases.find((c) => {
  const paragraphs = (c.content as unknown as TextContent).body.paragraphs;
  return paragraphs.length === 1 && paragraphs[0].runs.map((r) => r.text).join("").startsWith("Съешь же ещё");
})!;
const content = sample.content as unknown as TextContent;

function mount(at?: TextPoint): HTMLElement {
  if (!root) {
    host = document.createElement("div");
    host.style.cssText = `position: absolute; left: 0; top: 0; width: ${sample.width}px; height: ${sample.height}px;`;
    document.body.append(host);
    root = createRoot(host);
  }
  flushSync(() =>
    root!.render(
      <TextEditor
        frame={{ x: 0, y: 0, width: sample.width, height: sample.height, rotation: 0 }}
        content={content}
        theme={theme}
        scale={1}
        at={at}
        onChange={() => {}}
        onExit={() => {}}
      />,
    ),
  );
  return host!.querySelector<HTMLElement>(".text-editor")!;
}

/** Точка над буквой номер `index` в поле (`dx` — доля ширины буквы), в координатах окна. */
function letterPoint(field: HTMLElement, index: number, dx = 0.5): { x: number; y: number } {
  const walker = document.createTreeWalker(field, NodeFilter.SHOW_TEXT);
  const node = walker.nextNode() as Text;
  expect(node.data.slice(9, 12)).toBe("ещё");
  const r = document.createRange();
  r.setStart(node, index);
  r.setEnd(node, index + 1);
  const box = r.getBoundingClientRect();
  return { x: box.left + box.width * dx, y: box.top + box.height / 2 };
}

function caretOffset(): number {
  const sel = window.getSelection()!;
  expect(sel.isCollapsed).toBe(true);
  return sel.anchorOffset;
}

test("двойной щелчок по третьему слову выделяет его", () => {
  const field = mount();
  mount({ ...letterPoint(field, 10), word: true });
  expect(window.getSelection()?.toString()).toBe("ещё");
});

test("одиночный щелчок ставит курсор перед буквой под указателем", () => {
  const field = mount();
  mount({ ...letterPoint(field, 10, 0.2), word: false });
  expect(caretOffset()).toBe(10);
});

test("второй щелчок двойного при уже открытом поле выделяет слово", () => {
  const field = mount();
  const point = letterPoint(field, 10, 0.2);
  mount({ ...point, word: false });
  expect(caretOffset()).toBe(10);
  mount({ ...point, word: true });
  expect(window.getSelection()?.toString()).toBe("ещё");
});

test("без точки щелчка курсор в конце текста, как раньше", () => {
  mount();
  expect(caretOffset()).toBeGreaterThan(0);
  expect(window.getSelection()?.toString()).toBe("");
});

test("буква, набранная у выбранного блока, заменяет весь его текст, как в Keynote", async () => {
  host = document.createElement("div");
  host.style.cssText = `position: absolute; left: 0; top: 0; width: ${sample.width}px; height: ${sample.height}px;`;
  document.body.append(host);
  root = createRoot(host);
  const seen: string[] = [];
  flushSync(() =>
    root!.render(
      <TextEditor
        frame={{ x: 0, y: 0, width: sample.width, height: sample.height, rotation: 0 }}
        content={content}
        theme={theme}
        scale={1}
        selectAll
        typed="x"
        onChange={(c) => seen.push(c.body.paragraphs.map((p) => p.runs.map((r) => r.text).join("")).join("\n"))}
        onExit={() => {}}
      />,
    ),
  );
  const field = host.querySelector<HTMLElement>(".text-editor")!;
  await expect.poll(() => field.textContent).toBe("x");
  await expect.poll(() => seen.at(-1)).toBe("x");
});
