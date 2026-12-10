// Связь инспектора и поля ввода: пока идёт ввод текста, кнопки «Ж», «К»,
// кегль и цвет применяются к выделенному куску текста, а не ко всему объекту.
// Выделение запоминается: щелчок по инспектору уводит фокус из поля.

import type { CharStyle } from "../../bindings/CharStyle";
import type { TextAlign } from "../../bindings/TextAlign";
import type { TextContent } from "../../bindings/TextContent";
import { cssAlign } from "../logic/autoAlign";
import { charStyleCss, charStyleData, styleFromElements } from "../logic/textHtml";

export interface FieldHandlers {
  scale: number;
  /** Сохранить текст поля (ввод продолжается). */
  commit(): void;
  /** Поменять стиль всего текста (объект, абзацы) и перерисовать поле. */
  applyContent(patch: (c: TextContent) => TextContent): void;
  /** Текст поля сейчас, со всеми правками ввода. */
  read(): TextContent;
}

/** Свойства CSS и data-атрибуты, которыми поле хранит стиль куска (textHtml). */
const CHAR_STYLE_PROPS = [
  "font-family", "font-size", "font-weight", "font-style", "text-decoration", "text-decoration-line", "color",
  "letter-spacing", "position", "top", "text-transform", "font-variant-caps", "font-variant-ligatures",
  "-webkit-text-stroke", "text-shadow", "background-color",
  "data-fw", "data-bl", "data-caps", "data-script", "data-lig", "data-ol", "data-tsh", "data-hl", "data-cs", "data-inh",
];

let field: HTMLElement | null = null;
let handlers: FieldHandlers | null = null;
let savedRange: Range | null = null;
const rangeListeners = new Set<() => void>();
const rangeChanged = () => rangeListeners.forEach((f) => f());

function onSelectionChange() {
  const sel = window.getSelection();
  if (!field || !sel || sel.rangeCount === 0) return;
  const r = sel.getRangeAt(0);
  if (field.contains(r.commonAncestorContainer)) {
    savedRange = r.cloneRange();
    rangeChanged();
  }
}

function restore(): boolean {
  if (!field) return false;
  field.focus({ preventScroll: true });
  if (savedRange) {
    const sel = window.getSelection();
    sel?.removeAllRanges();
    sel?.addRange(savedRange);
  }
  return true;
}

/** Абзацы поля, которых касается выделение. */
function selectedParagraphs(): HTMLElement[] {
  if (!field) return [];
  const all = Array.from(field.children) as HTMLElement[];
  if (!savedRange) return all;
  const hit = all.filter((p) => savedRange!.intersectsNode(p));
  return hit.length ? hit : all;
}

/**
 * Значение data-атрибута куска у выделенного текста поля (или у буквы перед курсором):
 * общее у всех выделенных букв, "mixed" — разные, `fallback` — у букв без атрибута.
 */
function rangeAttr(attr: string, fallback: string): string | "mixed" | undefined {
  if (!field) return undefined;
  // Текущее выделение окна, если оно в поле: savedRange обновляется тем же событием selectionchange, возможно позже.
  const sel = window.getSelection();
  const live = sel && sel.rangeCount > 0 && field.contains(sel.getRangeAt(0).commonAncestorContainer) ? sel.getRangeAt(0) : null;
  const r = live ?? savedRange;
  if (!r) return undefined;
  const of = (n: Node) => (n.parentElement?.closest(`[${attr}]`) as HTMLElement | null)?.getAttribute(attr) ?? fallback;
  if (r.collapsed) {
    const n = r.startContainer;
    if (n.nodeType === Node.TEXT_NODE && r.startOffset > 0) return of(n);
    const walker = document.createTreeWalker(field, NodeFilter.SHOW_TEXT);
    let before: Node | null = null;
    for (let t = walker.nextNode(); t; t = walker.nextNode()) {
      if (r.comparePoint(t, 0) >= 0) break;
      if ((t.textContent ?? "").length) before = t;
    }
    return before ? of(before) : fallback;
  }
  const values = new Set<string>();
  const walker = document.createTreeWalker(field, NodeFilter.SHOW_TEXT);
  for (let t = walker.nextNode() as Text | null; t; t = walker.nextNode() as Text | null) {
    if (!r.intersectsNode(t)) continue;
    const from = t === r.startContainer ? r.startOffset : 0;
    const to = t === r.endContainer ? r.endOffset : t.data.length;
    if (to > from) values.add(of(t));
  }
  return values.size === 1 ? [...values][0] : values.size ? "mixed" : undefined;
}

/** Текущее выделение поля: живое, если оно в поле, иначе запомненное. */
function currentRange(): Range | null {
  if (!field) return null;
  const sel = window.getSelection();
  const live = sel && sel.rangeCount > 0 && field.contains(sel.getRangeAt(0).commonAncestorContainer) ? sel.getRangeAt(0) : null;
  return live ?? savedRange;
}

/** Место в поле числом: буквы до точки, разрыв абзацев — одна буква. */
function offsetOf(el: HTMLElement, node: Node, offset: number): number {
  const probe = document.createRange();
  probe.setStart(el, 0);
  probe.setEnd(node, offset);
  const breaks = Array.from(el.children).filter((p, i) => i > 0 && probe.comparePoint(p, 0) === 0).length;
  return probe.toString().length + breaks;
}

/** Точка поля по числу из `offsetOf`. */
function pointAt(el: HTMLElement, at: number): [Node, number] {
  let left = at;
  const paragraphs = Array.from(el.children);
  for (let i = 0; i < paragraphs.length; i++) {
    const walker = document.createTreeWalker(paragraphs[i], NodeFilter.SHOW_TEXT);
    let last: Text | null = null;
    for (let t = walker.nextNode() as Text | null; t; t = walker.nextNode() as Text | null) {
      if (left <= t.data.length) return [t, left];
      left -= t.data.length;
      last = t;
    }
    if (i === paragraphs.length - 1) return last ? [last, last.data.length] : [paragraphs[i], paragraphs[i].childNodes.length];
    left -= 1;
    if (left < 0) return last ? [last, last.data.length] : [paragraphs[i], 0];
  }
  return [el, el.childNodes.length];
}

/** Буква, чей стиль берёт «Скопировать стиль»: перед курсором (или первая выделенная), как у Keynote. */
function styleSourceNode(r: Range): Text | null {
  if (!field) return null;
  const walker = document.createTreeWalker(field, NodeFilter.SHOW_TEXT);
  let before: Text | null = null;
  for (let t = walker.nextNode() as Text | null; t; t = walker.nextNode() as Text | null) {
    if (!t.data.replace(/\u200b/g, "").length) continue;
    if (!r.collapsed && r.intersectsNode(t)) {
      if (t === r.endContainer && r.endOffset === 0) break;
      if (t === r.startContainer && r.startOffset === t.data.length) continue;
      return t;
    }
    if (r.collapsed) {
      if (t === r.startContainer) return r.startOffset > 0 ? t : (before ?? t);
      if (r.comparePoint(t, 0) >= 0) return before ?? t;
    }
    before = t;
  }
  return before;
}

export const textEditing = {
  /** Индекс («Базовая линия») выделенного в поле куска; `fallback` — у кусков без своего; undefined — поле не открыто. */
  rangeScript(fallback: string): string | "mixed" | undefined {
    return rangeAttr("data-script", fallback);
  },
  attach(el: HTMLElement, h: FieldHandlers) {
    field = el;
    handlers = h;
    savedRange = null;
    document.addEventListener("selectionchange", onSelectionChange);
  },
  detach(el: HTMLElement) {
    if (field !== el) return;
    document.removeEventListener("selectionchange", onSelectionChange);
    field = null;
    handlers = null;
    savedRange = null;
  },
  active(): boolean {
    return field !== null;
  },
  /** Последнее выделение в поле — и когда фокус ушёл в инспектор. */
  savedRange(): Range | null {
    return savedRange;
  },
  /** Подписка на смену выделения поля (и перерисовку поля с ним); возвращает отписку. */
  onRangeChange(listener: () => void): () => void {
    rangeListeners.add(listener);
    return () => void rangeListeners.delete(listener);
  },
  /** Вернуть фокус и выделение в поле, если фокус «потерялся» (ушёл на body или в закрытое окно инспектора). */
  refocus() {
    const at = document.activeElement;
    if (field && (!at || at === document.body || !at.isConnected || at.closest(".popover"))) restore();
  },
  /** Масштаб поля: пикселей экрана на точку слайда. */
  scale(): number {
    return handlers?.scale ?? 1;
  },
  /** Выделен ли кусок текста (а не просто стоит курсор). */
  hasRange(): boolean {
    return !!savedRange && !savedRange.collapsed;
  },
  exec(command: "bold" | "italic" | "underline" | "strikeThrough" | "foreColor" | "fontName", value?: string) {
    if (!restore()) return;
    document.execCommand("styleWithCSS", false, "true");
    document.execCommand(command, false, value);
    handlers?.commit();
  },
  applyContent(patch: (c: TextContent) => TextContent) {
    handlers?.applyContent(patch);
  },
  /**
   * Перерисовать поле, сохранив выделение, как Keynote при правке из инспектора.
   * Фокус не забираем: поле инспектора остаётся в фокусе, а его Return не
   * долетает в текст (иначе WebKit вставил бы новый абзац).
   */
  redrawKeepingSelection(redraw: () => void) {
    if (!field) return redraw();
    const el = field;
    const r = currentRange();
    const span = r && el.contains(r.startContainer) && el.contains(r.endContainer) ? [offsetOf(el, r.startContainer, r.startOffset), offsetOf(el, r.endContainer, r.endOffset)] : null;
    redraw();
    if (!span) {
      savedRange = null;
      return rangeChanged();
    }
    const next = document.createRange();
    next.setStart(...pointAt(el, span[0]));
    next.setEnd(...pointAt(el, span[1]));
    savedRange = next.cloneRange();
    if (document.activeElement === el) {
      const sel = window.getSelection();
      sel?.removeAllRanges();
      sel?.addRange(next);
    }
    rangeChanged();
  },
  /** Текст поля сейчас; undefined — поле не открыто. */
  content(): TextContent | undefined {
    return handlers?.read();
  },
  /**
   * Стиль буквы под курсором (перед ним) или первой выделенной и номер её абзаца —
   * для «Скопировать стиль» во время ввода; свои поля куска, без стиля объекта и абзаца.
   */
  caretStyle(): { style: CharStyle; charStyleName?: string; paragraph: number } | undefined {
    const r = currentRange();
    if (!field || !r) return undefined;
    const paragraphs = Array.from(field.children);
    const node = styleSourceNode(r);
    const anchor = node ?? (r.startContainer.nodeType === Node.TEXT_NODE ? r.startContainer.parentElement : (r.startContainer as Element));
    const block = paragraphs.find((p) => anchor && p.contains(anchor));
    const paragraph = Math.max(0, block ? paragraphs.indexOf(block) : 0);
    if (!node || !block) return { style: {}, paragraph };
    const chain: Element[] = [];
    for (let el = node.parentElement; el && el !== block; el = el.parentElement) chain.unshift(el);
    return { ...styleFromElements(chain, handlers?.scale ?? 1), paragraph };
  },
  /** «Вставить стиль» на выделенный кусок: стиль `style` целиком вместо прежнего стиля букв. */
  pasteRunStyle(style: CharStyle, charStyleName?: string) {
    const scale = handlers?.scale ?? 1;
    const probe = document.createElement("div");
    probe.innerHTML = `<span ${charStyleData(style, charStyleName)}></span>`;
    const attrs = Array.from((probe.firstElementChild as HTMLElement).attributes);
    this.styleRange((span) => {
      for (const prop of CHAR_STYLE_PROPS) if (prop.startsWith("data-")) span.removeAttribute(prop);
      span.setAttribute("style", charStyleCss(style, scale));
      for (const a of attrs) span.setAttribute(a.name, a.value);
    }, CHAR_STYLE_PROPS);
  },
  /**
   * Обернуть выделенный кусок в новый <span> и донастроить его в `style`.
   * `clear` — свойства CSS, которые надо снять с вложенных кусков, чтобы они
   * не перебивали новое значение.
   */
  styleRange(style: (span: HTMLElement) => void, clear: string[] = []) {
    if (!restore() || !field) return;
    document.execCommand("styleWithCSS", false, "false");
    document.execCommand("fontSize", false, "7");
    const made: HTMLElement[] = [];
    field.querySelectorAll('font[size="7"]').forEach((f) => {
      const span = document.createElement("span");
      span.append(...Array.from(f.childNodes));
      f.replaceWith(span);
      made.push(span);
    });
    field.querySelectorAll<HTMLElement>('span[style*="xxx-large"]').forEach((s) => {
      s.style.removeProperty("font-size");
      made.push(s);
    });
    for (const span of made) {
      for (const inner of Array.from(span.querySelectorAll<HTMLElement>("*"))) {
        for (const prop of clear)
          if (prop.startsWith("data-")) inner.removeAttribute(prop);
          else inner.style.removeProperty(prop);
      }
      style(span);
    }
    // Куски пересобраны — выделение снова на них, как у Keynote: следующая команда меню
    // или инспектора применяется к тому же куску.
    if (made.length) {
      const r = document.createRange();
      r.setStartBefore(made[0]);
      r.setEndAfter(made[made.length - 1]);
      const sel = window.getSelection();
      sel?.removeAllRanges();
      sel?.addRange(r);
      savedRange = r.cloneRange();
    }
    document.execCommand("styleWithCSS", false, "true");
    handlers?.commit();
  },
  /** Кегль выделенного куска в точках слайда. */
  setFontSize(pt: number) {
    const px = pt * (handlers?.scale ?? 1);
    this.styleRange((span) => (span.style.fontSize = `${px}px`), ["font-size"]);
  },
  setAlign(align: TextAlign) {
    if (!restore()) return;
    for (const p of selectedParagraphs()) {
      if (align === "auto") p.dataset.align = "auto";
      else delete p.dataset.align;
      p.style.textAlign = cssAlign(align, p.textContent ?? "") ?? "";
    }
    handlers?.commit();
  },
  /** Номера абзацев (по порядку в поле) под выделением или курсором; курсора не было — null (весь текст). */
  selectedParagraphIndices(): number[] | null {
    if (!field || !savedRange) return null;
    const all = Array.from(field.children);
    return selectedParagraphs().map((p) => all.indexOf(p));
  },
  /** Уровни абзацев под выделением или курсором. */
  selectedLevels(): number[] {
    return selectedParagraphs().map((p) => Number(p.dataset.level ?? 0));
  },
  /**
   * «Вставить › Разрыв строки», как у Keynote: новая строка в том же абзаце (в модели — «\n» в куске).
   * Не через execCommand: WebKit превращает «\n» в новый абзац.
   */
  insertLineBreak(): boolean {
    if (!restore()) return false;
    const sel = window.getSelection();
    if (!sel?.rangeCount) return false;
    const r = sel.getRangeAt(0);
    r.deleteContents();
    const br = document.createTextNode("\n");
    r.insertNode(br);
    r.setStartAfter(br);
    r.collapse(true);
    // Перенос последним символом абзаца WebKit не показывает новой строкой — нужен символ после него.
    // Невидимый нулевой ширины: курсор встаёт перед ним, в модель он не попадает (htmlToBody его вырезает).
    const block = (br.parentElement ?? field)?.closest("[data-p]");
    if (block) {
      const rest = document.createRange();
      rest.setStartAfter(br);
      rest.setEnd(block, block.childNodes.length);
      if (rest.toString().replace(/\u200B/g, "") === "") br.after(document.createTextNode("\u200B"));
    }
    sel.removeAllRanges();
    sel.addRange(r);
    savedRange = r.cloneRange();
    handlers?.commit();
    return true;
  },
  /** После правки: у абзаца, который кончается на «\n», снова невидимый символ после него —
   *  иначе (например, клавиша Delete его стёрла) WebKit не показывает пустую строку. */
  keepTrailingBreaksVisible() {
    if (!field) return;
    for (const block of Array.from(field.querySelectorAll<HTMLElement>("[data-p]"))) {
      if (!block.textContent?.endsWith("\n")) continue;
      // Вместо стёртого символа браузер сам дописывает <br> — он читался бы новым абзацем.
      // Убираем <br> и прежние опоры в хвосте абзаца и ставим одну опору в конец.
      for (let n = block.lastChild; n && (n.nodeName === "BR" || (n.nodeType === 3 && !(n as Text).data.replace(/\u200B/g, ""))); ) {
        const prev = n.previousSibling;
        n.remove();
        n = prev;
      }
      block.append(document.createTextNode("\u200B"));
    }
  },
  /** Копирование и вырезание из поля: невидимые опоры курсора в буфер не идут. */
  clipboardWithoutCaretSpots(e: ClipboardEvent, cut: boolean): boolean {
    const sel = window.getSelection();
    if (!field || !sel?.rangeCount || !e.clipboardData) return false;
    const r = sel.getRangeAt(0);
    if (!field.contains(r.commonAncestorContainer) || !r.toString().includes("\u200B")) return false;
    const box = document.createElement("div");
    box.append(r.cloneContents());
    e.clipboardData.setData("text/plain", r.toString().replace(/\u200B/g, ""));
    e.clipboardData.setData("text/html", box.innerHTML.replace(/\u200B/g, ""));
    e.preventDefault();
    if (cut) {
      r.deleteContents();
      savedRange = r.cloneRange();
      this.keepTrailingBreaksVisible();
      handlers?.commit();
    }
    return true;
  },
  changeLevel(delta: number) {
    if (!field) return;
    for (const p of selectedParagraphs()) {
      const level = Math.max(0, Math.min(8, Number(p.dataset.level ?? 0) + delta));
      p.dataset.level = String(level);
    }
    handlers?.commit();
  },
};
