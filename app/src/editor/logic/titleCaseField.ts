// «Для заголовков (англ. формат)» в поле ввода — как WordCaps в сцене (mk-model):
// CSS capitalize поднимает каждое слово, а служебные английские слова не в начале
// абзаца остаются строчными — обёртка снимает с них подъём. Текст в модели не меняется.
import type { Capitalization } from "../../bindings/Capitalization";

/** Как TITLE_CASE_MINOR в mk-model. */
export const TITLE_CASE_MINOR = new Set(["a", "an", "the", "and", "but", "or", "nor", "for", "so", "yet", "as", "at", "by", "in", "of", "off", "on", "per", "to", "up", "via", "vs"]);

const MARK = "data-tc-minor";
const alnum = (ch: string) => /[\p{L}\p{N}]/u.test(ch);
const alpha = (ch: string) => /\p{L}/u.test(ch);

/** Регистр текста узла: ближайший кусок с data-caps внутри поля, иначе регистр поля. */
function capsOf(node: Node, field: HTMLElement, fieldCaps: Capitalization): Capitalization {
  for (let el = node.parentElement; el && el !== field; el = el.parentElement) {
    const caps = el.getAttribute("data-caps");
    if (caps) return caps as Capitalization;
  }
  return fieldCaps;
}

/** Каретка как номер знака в поле — переживает перестройку узлов. */
function caretIndex(field: HTMLElement): [number, number] | null {
  const sel = field.ownerDocument.getSelection();
  if (!sel || sel.rangeCount === 0 || !field.contains(sel.anchorNode)) return null;
  const at = (node: Node, offset: number) => {
    const r = field.ownerDocument.createRange();
    r.selectNodeContents(field);
    r.setEnd(node, offset);
    return r.toString().length;
  };
  return [at(sel.anchorNode!, sel.anchorOffset), at(sel.focusNode!, sel.focusOffset)];
}

function setCaret(field: HTMLElement, [anchor, focus]: [number, number]) {
  const find = (index: number): [Node, number] => {
    const walker = field.ownerDocument.createTreeWalker(field, NodeFilter.SHOW_TEXT);
    let left = index;
    let last: Text | null = null;
    for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null) {
      if (left <= n.data.length) return [n, left];
      left -= n.data.length;
      last = n;
    }
    return last ? [last, last.data.length] : [field, field.childNodes.length];
  };
  const sel = field.ownerDocument.getSelection();
  if (!sel) return;
  const [an, ao] = find(anchor);
  const [fn, fo] = find(focus);
  sel.setBaseAndExtent(an, ao, fn, fo);
}

/** Поля, где идёт набор с подбором (японский, китайский, акценты): узлы трогать нельзя — подбор сорвётся. */
const composing = new WeakSet<HTMLElement>();
/** Последние параметры поля, отложенные до конца набора. */
const pending = new WeakMap<HTMLElement, Capitalization>();
let listening = false;

function listenComposition(doc: Document) {
  if (listening) return;
  listening = true;
  const fieldOf = (e: Event) => {
    const n = e.target as Node | null;
    const el = n && n.nodeType === Node.ELEMENT_NODE ? (n as Element) : (n?.parentElement ?? null);
    return el?.closest<HTMLElement>("[contenteditable]") ?? null;
  };
  doc.addEventListener("compositionstart", (e) => {
    const f = fieldOf(e);
    if (f) composing.add(f);
  }, true);
  doc.addEventListener("compositionend", (e) => {
    const f = fieldOf(e);
    if (!f) return;
    composing.delete(f);
    const caps = pending.get(f);
    pending.delete(f);
    if (caps) markTitleCaseMinors(f, caps);
  }, true);
}

/** Перемечает служебные слова во всех абзацах поля. Во время набора с подбором — после его конца. */
export function markTitleCaseMinors(field: HTMLElement, fieldCaps: Capitalization) {
  listenComposition(field.ownerDocument);
  if (composing.has(field)) {
    pending.set(field, fieldCaps);
    return;
  }
  const old = Array.from(field.querySelectorAll(`[${MARK}]`));
  const hasTitle = fieldCaps === "titleCase" || field.querySelector('[data-caps="titleCase"]') !== null;
  if (old.length === 0 && !hasTitle) return;
  const caret = caretIndex(field);
  for (const span of old) {
    const parent = span.parentNode!;
    while (span.firstChild) parent.insertBefore(span.firstChild, span);
    parent.removeChild(span);
    parent.normalize();
  }
  if (hasTitle) {
    const paragraphs = Array.from(field.children).filter((el) => el.tagName === "DIV");
    for (const p of paragraphs.length ? paragraphs : [field]) markParagraph(p as HTMLElement, field, fieldCaps);
  }
  if (caret) setCaret(field, caret);
}

function markParagraph(p: HTMLElement, field: HTMLElement, fieldCaps: Capitalization) {
  const walker = p.ownerDocument.createTreeWalker(p, NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  for (let n = walker.nextNode(); n; n = walker.nextNode()) nodes.push(n as Text);
  let wordStart = true;
  let firstWord = true;
  for (const node of nodes) {
    const text = node.data;
    const english = capsOf(node, field, fieldCaps) === "titleCase";
    const minors: [number, number][] = [];
    const chars = Array.from(text);
    let offset = 0;
    chars.forEach((ch, i) => {
      if (wordStart && alpha(ch)) {
        let word = "";
        for (let j = i; j < chars.length && alnum(chars[j]); j++) word += chars[j];
        if (english && !firstWord && TITLE_CASE_MINOR.has(word.toLowerCase())) minors.push([offset, word.length]);
        firstWord = false;
      }
      wordStart = !alnum(ch);
      offset += ch.length;
    });
    // С конца, чтобы смещения начала оставались верными.
    for (const [start, length] of minors.reverse()) {
      const word = node.splitText(start);
      word.splitText(length);
      const span = p.ownerDocument.createElement("span");
      span.setAttribute(MARK, "");
      span.style.textTransform = "none";
      word.parentNode!.insertBefore(span, word);
      span.appendChild(word);
    }
  }
}
