// Заметки докладчика под слайдом, как у Keynote: край сверху тянется, текст
// относится к текущему слайду и пишется в документ, пока печатают (с паузой).
// Оформление (жирный, курсив, подчёркнутый, шрифт, кегль) — тем же путём, что
// у текста на слайде: пока поле в фокусе, ⌘B/⌘I/⌘U, меню «Формат › Шрифт» и
// инспектор правят выделенный кусок заметок.
import { useEffect, useLayoutEffect, useRef, useState } from "react";

import type { TextBody } from "../../bindings/TextBody";
import type { TextContent } from "../../bindings/TextContent";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { dragNotesHeight, notesBodyOf, notesMarks, notesTextOf, setNotesCommand } from "../logic/notesPane";
import { bodyToHtml, htmlToBody } from "../logic/textHtml";
import { saveNotesView, setNotesFlush, useNotesDrag, useNotesFocus, useNotesView } from "../notesView";
import { textEditing } from "./textEditing";

/** Пауза после последней буквы, после которой заметки пишутся в документ. */
const COMMIT_DELAY_MS = 600;

/** Заметки как текст объекта: поле ввода и инспектор работают с TextContent. */
const asContent = (body: TextBody): TextContent => ({ body, charStyle: {}, paragraphStyle: {} }) as unknown as TextContent;

/** Стиль «всего текста» от инспектора раскладывается по кускам: у заметок нет своего общего стиля. */
function foldContent(c: TextContent): TextBody {
  return {
    paragraphs: c.body.paragraphs.map((p) => ({
      ...p,
      style: { ...(c.paragraphStyle ?? {}), ...p.style },
      runs: p.runs.map((r) => ({ ...r, style: { ...(c.charStyle ?? {}), ...r.style } })),
    })),
  };
}

export function NotesPane() {
  const { shown, height } = useNotesView();
  const slideId = useDocument((s) => s.currentSlide);
  const slide = useDocument((s) => s.presentation?.slides.find((x) => x.id === s.currentSlide));
  const saved = notesBodyOf(slide);
  const pending = useRef<{ slide: string; body: TextBody; timer: number } | null>(null);
  /** Разметка, которая сейчас стоит в поле, — чтобы не переписывать его своим же сохранением (прыгнул бы курсор). */
  const shownKey = useRef<string | null>(null);
  const savedHtml = bodyToHtml(asContent(saved), 1);
  const field = useRef<HTMLDivElement>(null);
  /** Номер захода в поле: правки одного захода склеиваются в один шаг отмены. */
  const typingRun = useRef(0);
  const found = useEditor((s) => s.findResults);
  const caret = useNotesCaret(field, shown);

  const flush = (): Promise<unknown> => {
    const p = pending.current;
    if (!p) return Promise.resolve(null);
    window.clearTimeout(p.timer);
    pending.current = null;
    // Весь набор за один заход в поле — один шаг отмены, как у Keynote.
    return useDocument.getState().execute(setNotesCommand(p.slide, p.body), `notes:${p.slide}:${typingRun.current}`);
  };
  useEffect(() => {
    setNotesFlush(flush);
    return () => setNotesFlush(null);
  });

  const read = (): TextBody => htmlToBody(field.current!, 1, asContent(saved));

  const schedule = (body: TextBody) => {
    if (!slideId) return;
    shownKey.current = bodyToHtml(asContent(body), 1);
    if (pending.current) window.clearTimeout(pending.current.timer);
    pending.current = { slide: slideId, body, timer: window.setTimeout(() => void flush(), COMMIT_DELAY_MS) };
  };

  // Другой слайд или правка извне (агент, отмена) — показать то, что в документе.
  useLayoutEffect(() => {
    const el = field.current;
    // Ушли на другой слайд, не дописав: сначала записать набранное туда, где набирали.
    if (pending.current && pending.current.slide !== slideId) void flush();
    if (!el || pending.current || shownKey.current === savedHtml) return;
    el.innerHTML = savedHtml;
    shownKey.current = savedHtml;
  }, [savedHtml, slideId, shown]);
  useEffect(() => {
    const el = field.current;
    return () => {
      if (el) textEditing.detach(el);
      useNotesFocus.setState({ editing: false });
    };
  }, [shown]);

  // Найденное панелью поиска — подсветкой поверх текста, сам текст не трогаем.
  const text = notesTextOf(saved);
  useEffect(() => {
    const el = field.current;
    const registry = (globalThis as { CSS?: { highlights?: Map<string, unknown> } }).CSS?.highlights;
    const HighlightCtor = (globalThis as { Highlight?: new (...r: Range[]) => unknown }).Highlight;
    if (!el || !registry || !HighlightCtor) return;
    const marks = found ? notesMarks(text, slideId, found) : [];
    const all: Range[] = [];
    const current: Range[] = [];
    let at = 0;
    for (const m of marks) {
      if (m.mark) {
        const r = rangeAt(el, at, at + m.text.length);
        if (r) (m.mark === "current" ? current : all).push(r);
      }
      at += m.text.length;
    }
    registry.set("notes-found", new HighlightCtor(...all));
    registry.set("notes-current", new HighlightCtor(...current));
    return () => {
      registry.delete("notes-found");
      registry.delete("notes-current");
    };
  }, [found, text, slideId, shown]);

  if (!shown) {
    shownKey.current = null;
    return null;
  }

  const attach = () => {
    const el = field.current;
    if (el && !textEditing.active()) typingRun.current += 1;
    if (!el || textEditing.active()) return;
    document.execCommand("styleWithCSS", false, "true");
    useNotesFocus.setState({ editing: true });
    textEditing.attach(el, {
      scale: 1,
      commit: () => schedule(read()),
      applyContent: (patch) => {
        const body = foldContent(patch(asContent(read())));
        el.innerHTML = bodyToHtml(asContent(body), 1);
        schedule(body);
      },
      read: () => asContent(read()),
    });
  };
  // Щелчок по инспектору уводит фокус, но оформление должно лечь на заметки — отпускаем поле, только когда фокус ушёл не в инспектор.
  const detach = () => {
    void flush();
    window.setTimeout(() => {
      const el = field.current;
      const to = document.activeElement;
      if (!el || to === el) return;
      const release = () => {
        textEditing.detach(el);
        useNotesFocus.setState({ editing: false });
      };
      if (!to?.closest(".inspector")) return release();
      // Фокус в инспекторе: поле держим, пока не щёлкнут мимо инспектора и заметок.
      const away = (e: PointerEvent) => {
        const t = e.target as Element | null;
        if (t?.closest(".inspector, .popover")) return;
        document.removeEventListener("pointerdown", away, true);
        if (t !== el && !el.contains(t)) release();
      };
      document.addEventListener("pointerdown", away, true);
    });
  };

  const onResize = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    const room = e.currentTarget.parentElement?.parentElement?.getBoundingClientRect().height ?? 600;
    const y0 = e.clientY;
    const start = height;
    const move = (ev: PointerEvent) => useNotesDrag.setState({ height: dragNotesHeight(start, ev.clientY - y0, room) });
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
      const h = useNotesDrag.getState().height;
      if (h === null) return;
      void saveNotesView(true, h).finally(() => useNotesDrag.setState({ height: null }));
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
  };

  return (
    <div className="notes-pane" style={{ height }}>
      <div className="notes-pane__resize" role="separator" aria-orientation="horizontal" aria-label="Высота заметок докладчика" onPointerDown={onResize} />
      <div
        ref={(el) => {
          field.current = el;
          // Панель только что показана — сразу поставить текст документа.
          if (el && shownKey.current === null) {
            el.innerHTML = savedHtml;
            shownKey.current = savedHtml;
          }
        }}
        className="notes-pane__text"
        data-notes-field
        role="textbox"
        aria-multiline
        aria-label="Заметки докладчика"
        contentEditable={slideId ? true : false}
        suppressContentEditableWarning
        spellCheck
        onFocus={attach}
        onBlur={detach}
        onInput={() => schedule(read())}
        onKeyDown={(e) => {
          if (!e.metaKey || e.shiftKey || e.altKey) return;
          const k = e.key.toLowerCase();
          if (k === "b" || k === "i" || k === "u") {
            e.preventDefault();
            attach();
            textEditing.exec(k === "b" ? "bold" : k === "i" ? "italic" : "underline");
          }
        }}
      />
      {caret ? <div key={caret.key} className="notes-pane__caret" style={{ left: caret.x, top: caret.y, height: caret.h }} aria-hidden /> : null}
    </div>
  );
}

/** Курсор как у Keynote: синий, 2 точки толщиной, на высоту строки. Свой, потому что у браузера курсор всегда в 1 точку. */
function useNotesCaret(field: React.RefObject<HTMLDivElement | null>, shown: boolean) {
  const [caret, setCaret] = useState<{ x: number; y: number; h: number; key: number } | null>(null);
  useEffect(() => {
    if (!shown) return;
    let key = 0;
    const update = () => {
      const el = field.current;
      const sel = document.getSelection();
      if (!el || document.activeElement !== el || !sel || sel.rangeCount === 0 || !sel.isCollapsed || !el.contains(sel.anchorNode)) {
        setCaret(null);
        return;
      }
      const pane = el.parentElement!.getBoundingClientRect();
      const range = sel.getRangeAt(0);
      let r: DOMRect | undefined = range.getClientRects()[0];
      // Пустая строка не даёт прямоугольника — берём саму строку.
      if (!r || r.height === 0) {
        const node = sel.anchorNode instanceof Element ? sel.anchorNode : sel.anchorNode?.parentElement;
        const line = node?.closest("[data-p]") ?? node;
        const box = line?.getBoundingClientRect();
        if (!box) return setCaret(null);
        const cs = getComputedStyle(line as Element);
        const lh = parseFloat(cs.lineHeight) || parseFloat(cs.fontSize) * 1.2;
        r = new DOMRect(box.left + parseFloat(cs.paddingLeft || "0"), box.top, 0, lh);
      }
      key += 1;
      setCaret({ x: Math.round(r.left - pane.left) - 1, y: Math.round(r.top - pane.top), h: Math.round(r.height), key });
    };
    const el = field.current;
    document.addEventListener("selectionchange", update);
    el?.addEventListener("scroll", update);
    el?.addEventListener("blur", update);
    window.addEventListener("resize", update);
    return () => {
      document.removeEventListener("selectionchange", update);
      el?.removeEventListener("scroll", update);
      el?.removeEventListener("blur", update);
      window.removeEventListener("resize", update);
    };
  }, [field, shown]);
  return caret;
}

/** Отрезок текста поля по смещениям простого текста заметок (абзац — «\n»). */
function rangeAt(root: HTMLElement, start: number, end: number): Range | null {
  const range = document.createRange();
  let at = 0;
  let begun = false;
  const paragraphs = Array.from(root.children);
  for (let p = 0; p < paragraphs.length; p++) {
    if (p > 0) at += 1;
    const walker = document.createTreeWalker(paragraphs[p], NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const len = n.textContent?.length ?? 0;
      if (!begun && start <= at + len) {
        range.setStart(n, start - at);
        begun = true;
      }
      if (begun && end <= at + len) {
        range.setEnd(n, end - at);
        return range;
      }
      at += len;
    }
  }
  return null;
}
