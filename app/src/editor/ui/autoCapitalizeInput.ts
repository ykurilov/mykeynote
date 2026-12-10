// Заглавная в начале предложения прямо в поле ввода (правило — logic/autoCapitalize).
// Включается системной настройкой macOS, её читает приложение один раз.
import { invoke } from "@tauri-apps/api/core";

import { capitalizeIndex } from "../logic/autoCapitalize";

let enabled = false;
let loading: Promise<void> | null = null;

/** Узнать настройку macOS; до ответа заглавная не ставится. */
export function loadAutoCapitalize(): Promise<void> {
  loading ??= invoke<boolean>("editor_auto_capitalize")
    .then((on) => {
      enabled = on;
    })
    .catch(() => {});
  return loading;
}

/** Для тестов: включить или выключить без приложения. */
export function setAutoCapitalize(on: boolean) {
  enabled = on;
}

/**
 * После ввода знака в `root`: если закончено первое слово предложения со
 * строчной буквы — сделать её заглавной на месте. Курсор не сдвигается.
 */
export function autoCapitalize(root: HTMLElement, e: InputEvent): boolean {
  if (!enabled || e.inputType !== "insertText" || !e.data) return false;
  const sel = window.getSelection();
  if (!sel || !sel.isCollapsed || !sel.anchorNode || !root.contains(sel.anchorNode)) return false;
  let para: Node = sel.anchorNode;
  while (para.parentNode && para.parentNode !== root) para = para.parentNode;
  if (para.parentNode !== root) para = root;
  const before = document.createRange();
  before.selectNodeContents(para);
  before.setEnd(sel.anchorNode, sel.anchorOffset);
  const index = capitalizeIndex(before.toString());
  if (index === null) return false;
  const walker = document.createTreeWalker(para, NodeFilter.SHOW_TEXT);
  let left = index;
  for (let node = walker.nextNode() as Text | null; node; node = walker.nextNode() as Text | null) {
    if (left < node.length) {
      node.replaceData(left, 1, node.data[left].toUpperCase());
      return true;
    }
    left -= node.length;
  }
  return false;
}
