// Заглавная в поле ввода: буква меняется на месте, курсор остаётся после пробела.
import { afterEach, expect, test } from "vitest";

import { autoCapitalize, setAutoCapitalize } from "./autoCapitalizeInput";

let root: HTMLElement | null = null;
afterEach(() => {
  root?.remove();
  setAutoCapitalize(false);
});

function field(html: string, caretText: string, caretOffset: number) {
  root = document.createElement("div");
  root.contentEditable = "true";
  root.innerHTML = html;
  document.body.append(root);
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  let node = walker.nextNode() as Text | null;
  while (node && node.data !== caretText) node = walker.nextNode() as Text | null;
  const r = document.createRange();
  r.setStart(node!, caretOffset);
  r.collapse(true);
  window.getSelection()!.removeAllRanges();
  window.getSelection()!.addRange(r);
  return root;
}

const typed = (data: string) => new InputEvent("input", { inputType: "insertText", data });

test("первое слово абзаца получает заглавную, курсор на месте", () => {
  setAutoCapitalize(true);
  const el = field("<div>Первый абзац.</div><div>helo </div>", "helo ", 5);
  expect(autoCapitalize(el, typed(" "))).toBe(true);
  expect(el.children[1].textContent).toBe("Helo ");
  const sel = window.getSelection()!;
  expect(sel.anchorNode?.textContent).toBe("Helo ");
  expect(sel.anchorOffset).toBe(5);
});

test("буква в другом куске текста (жирное начало слова)", () => {
  setAutoCapitalize(true);
  const el = field("<div><b>he</b>lo </div>", "lo ", 3);
  expect(autoCapitalize(el, typed(" "))).toBe(true);
  expect(el.textContent).toBe("Helo ");
  expect(el.querySelector("b")?.textContent).toBe("He");
});

test("настройка macOS выключена — текст не меняется", () => {
  const el = field("<div>helo </div>", "helo ", 5);
  expect(autoCapitalize(el, typed(" "))).toBe(false);
  expect(el.textContent).toBe("helo ");
});
