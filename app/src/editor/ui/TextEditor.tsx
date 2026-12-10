// Поле ввода поверх слайда. Пока идёт ввод, ядро не рисует этот объект
// (hiddenObjects), а поле показывает текст HTML-разметкой. Готовый текст
// снова рисует ядро. Правки уходят командой с coalesceKey — один шаг отмены.
import { useEffect, useLayoutEffect, useRef, useState } from "react";

import type { Frame } from "../../bindings/Frame";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import type { Rect } from "../logic/geometry";
import { fontStack, layoutField } from "../logic/paragraphLayout";
import { onLineBoxes } from "../logic/lineBoxes";
import { onTextDirections } from "../logic/textDirections";
import { bodyToHtml, capitalizationCss, htmlToBody } from "../logic/textHtml";
import "../fonts.css";
import { resolveCharStyle, resolveParagraphStyle } from "../logic/textStyle";
import { wordAt } from "../logic/wordAt";
import { cssAlign } from "../logic/autoAlign";
import type { TextPoint } from "../editorState";
import { autoCapitalize, loadAutoCapitalize } from "./autoCapitalizeInput";
import { textEditing, type FieldHandlers } from "./textEditing";
import { rightToLeftLanguages } from "../../core/writingDirection";
import { reverseTextDirection } from "../textFormat";
import { useDocument } from "../../core/store";
import { docColorCss } from "../logic/docColor";
import { shortcutKeyOf } from "../logic/styleShortcuts";
import { applyStyleShortcut } from "../styleShortcutActions";
import { popoverWindowOpen } from "./popoverWindow";
import { SelectionHighlight } from "./SelectionHighlight";

export interface TextEditorProps {
  /** Рамка объекта на слайде (поворот — вокруг её центра). */
  frame: Frame;
  /** Область поля внутри рамки (ячейка таблицы); по умолчанию — вся рамка. */
  inner?: Rect;
  /** Ячейка строки заголовка: без своего начертания текст жирный, как при отрисовке. */
  header?: boolean;
  content: TextContent;
  theme: Theme;
  scale: number;
  /** Уменьшение кегля автоподбором («Уменьшать текст»), как на слайде. */
  fitScale?: number;
  selectAll?: boolean;
  /** Точка щелчка: курсор в ней или выделенное слово под ней. Новая точка при открытом поле переставляет выделение (второй щелчок двойного). */
  at?: TextPoint;
  /** Буква, набранная до входа в правку: вводится поверх начального выделения. */
  typed?: string;
  /** Подложка поля (ячейка таблицы закрывает текст, нарисованный ядром). */
  background?: string;
  /** Новый текст. `final` — ввод закончен. */
  onChange(content: TextContent, final: boolean): void;
  /** Правка закончилась; `escape` — клавишей Esc. */
  onExit(escape: boolean): void;
  /** Tab в ячейке таблицы — следующая ячейка. */
  onTab?(back: boolean): void;
  /** Без серой рамки поля: у текста и фигуры при правке остаются синяя рамка выбора и ручки, как в Keynote. */
  bare?: boolean;
  /** Текст фигуры: строки, которые не влезли, скрыты и при вводе, как у Keynote. */
  hideOverflow?: boolean;
}

const CHANGE_DELAY_MS = 250;

export function TextEditor({ frame, inner, header, content, theme, scale, fitScale = 1, selectAll, at, typed, background, onChange, onExit, onTab, bare, hideOverflow }: TextEditorProps) {
  // Кегль и отступы текста в поле — с учётом автоподбора; рамка и поля — нет.
  const textScale = scale * fitScale;
  const ref = useRef<HTMLDivElement>(null);
  // Пока идёт ввод, текст принадлежит полю: свежие версии из ядра не
  // перезаписывают его (иначе прыгал бы курсор и терялись буквы).
  const [base, setBase] = useState(content);
  const contentRef = useRef(content);
  const timer = useRef<number | null>(null);
  const exited = useRef(false);
  contentRef.current = base;
  // Масштаб, в котором нарисован текст поля: обработчики живут с входа в ввод, а масштаб холста
  // может смениться и во время ввода.
  const drawn = useRef({ scale, fitScale, textScale });
  const fieldHandlers = useRef<FieldHandlers | null>(null);

  const read = () => ({ ...contentRef.current, body: htmlToBody(ref.current!, drawn.current.textScale, contentRef.current, theme) });
  /** Отступы и маркеры абзацев — по тексту поля, как их разложит ядро. */
  const relayout = () => {
    if (ref.current) layoutField(ref.current, read(), theme, drawn.current.scale, drawn.current.fitScale, useDocument.getState().doc, hideOverflow);
    afterFonts.current?.();
  };
  /** Раскладка запросила шрифт, который ещё грузится, — разложить заново, когда загрузится. */
  const afterFonts = useRef<(() => void) | null>(null);
  const flush = (final: boolean) => {
    if (timer.current !== null) {
      window.clearTimeout(timer.current);
      timer.current = null;
    }
    if (ref.current) onChange(read(), final);
  };

  // Разметку ставим один раз: дальше поле живёт само, иначе прыгает курсор.
  useLayoutEffect(() => {
    const el = ref.current!;
    el.innerHTML = bodyToHtml(content, textScale, theme);
    layoutField(el, content, theme, scale, fitScale, useDocument.getState().doc, hideOverflow);
    el.focus();
    void loadAutoCapitalize();
    document.execCommand("styleWithCSS", false, "true");
    const handlers: FieldHandlers = {
      scale: textScale,
      commit: () => {
        relayout();
        flush(false);
      },
      applyContent: (patch) => {
        const next = patch(read());
        contentRef.current = next;
        setBase(next);
        const { scale, fitScale, textScale } = drawn.current;
        textEditing.redrawKeepingSelection(() => {
          el.innerHTML = bodyToHtml(next, textScale, theme);
          layoutField(el, next, theme, scale, fitScale, useDocument.getState().doc, hideOverflow);
        });
        onChange(next, false);
      },
      read,
    };
    fieldHandlers.current = handlers;
    textEditing.attach(el, handlers);
    // Строки нового кегля или правила пришли от ядра — раскладываем заново.
    const stopLines = onLineBoxes(relayout);
    // Направление абзаца по тексту пришло от ядра (набрана первая буква) — тоже заново.
    const stopDirections = onTextDirections(relayout);
    // Шрифт догрузился (ввод начался раньше или стиль сменили во время ввода) — середина строки
    // теперь по нему: раскладываем заново сразу, а не при следующем нажатии клавиши.
    document.fonts?.addEventListener("loadingdone", relayout);
    // WebKit (окно приложения) не шлёт loadingdone по шрифту, который запросила сама раскладка:
    // ждём готовности шрифтов, пока они грузятся.
    let waiting = false;
    afterFonts.current = () => {
      if (waiting || document.fonts?.status !== "loading") return;
      waiting = true;
      void document.fonts.ready.then(() => {
        waiting = false;
        if (afterFonts.current) relayout();
      });
    };
    afterFonts.current();
    return () => {
      afterFonts.current = null;
      stopLines();
      stopDirections();
      document.fonts?.removeEventListener("loadingdone", relayout);
      textEditing.detach(el);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Масштаб холста сменился во время ввода (холст замерил своё место, «Масштаб», размер окна):
  // текст поля читаем в прежнем масштабе и рисуем в новом — как поле, открытое сразу в нём.
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el || (drawn.current.scale === scale && drawn.current.fitScale === fitScale)) return;
    const next = read();
    drawn.current = { scale, fitScale, textScale };
    if (fieldHandlers.current) fieldHandlers.current.scale = textScale;
    contentRef.current = next;
    setBase(next);
    textEditing.redrawKeepingSelection(() => {
      el.innerHTML = bodyToHtml(next, textScale, theme);
      layoutField(el, next, theme, scale, fitScale, useDocument.getState().doc, hideOverflow);
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scale, fitScale]);

  // Выделение при входе: слово или курсор в точке щелчка, иначе весь текст или курсор в конце.
  useLayoutEffect(() => {
    const el = ref.current!;
    let range = at ? rangeAt(el, at) : null;
    if (!range) {
      range = document.createRange();
      range.selectNodeContents(el);
      if (!selectAll) range.collapse(false);
    }
    window.getSelection()?.removeAllRanges();
    window.getSelection()?.addRange(range);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [at?.x, at?.y, at?.word]);

  // Набранная у выбранного объекта буква заменяет выделенный текст — тем же путём, что обычный ввод.
  useEffect(() => {
    if (!typed) return;
    ref.current?.focus();
    document.execCommand("insertText", false, typed);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Уходим из поля — сохранить окончательно.
  useEffect(
    () => () => {
      if (!exited.current && ref.current) flush(true);
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [],
  );

  const exit = (escape = false) => {
    if (exited.current) return;
    exited.current = true;
    flush(true);
    onExit(escape);
  };

  return (
    <TextFieldFrame frame={frame} inner={inner} content={base} scale={scale} background={background} clipToFrame={hasSideBorder(base, theme)} className={bare ? "text-editor-frame--bare" : undefined}>
        <SelectionHighlight field={ref} />
        <div
          ref={ref}
          className="text-editor"
          contentEditable
          suppressContentEditableWarning
          spellCheck
          role="textbox"
          aria-multiline
          aria-label="Текст объекта"
          style={{ ...fieldTextStyle(base, theme, scale, textScale, header), translate: GLYPH_GRID_NUDGE() }}
          onInput={(e) => {
            autoCapitalize(e.currentTarget, e.nativeEvent as InputEvent);
            textEditing.keepTrailingBreaksVisible();
            relayout();
            if (timer.current !== null) window.clearTimeout(timer.current);
            timer.current = window.setTimeout(() => flush(false), CHANGE_DELAY_MS);
          }}
          onCopy={(e) => textEditing.clipboardWithoutCaretSpots(e.nativeEvent, false)}
          onCut={(e) => textEditing.clipboardWithoutCaretSpots(e.nativeEvent, true)}
          onBlur={(e) => {
            // Фокус ушёл в инспектор — ввод не заканчиваем.
            const to = e.relatedTarget as HTMLElement | null;
            if (to?.closest(".inspector, .popover, .toolbar")) return;
            // Клавиатуру забрало всплывающее окно (поле в нём) — ввод тоже не заканчиваем, как у Keynote.
            if (!to && popoverWindowOpen()) return;
            exit();
          }}
          onKeyDown={(e) => {
            e.stopPropagation();
            if (e.key === "Escape") {
              e.preventDefault();
              exit(true);
            } else if (e.key === "Tab") {
              e.preventDefault();
              if (onTab) {
                flush(true);
                exited.current = true;
                onTab(e.shiftKey);
              } else textEditing.changeLevel(e.shiftKey ? -1 : 1);
            } else if (shortcutKeyOf(e) !== null) {
              // F1–F8 — стиль с этой клавишей, как у Keynote; свободная клавиша идёт дальше.
              if (applyStyleShortcut(shortcutKeyOf(e)!)) e.preventDefault();
            } else if (e.metaKey && e.ctrlKey && !e.shiftKey && !e.altKey && (e.key === "ArrowLeft" || e.key === "ArrowRight") && rightToLeftLanguages()) {
              // ⌃⌘← — справа налево, ⌃⌘→ — слева направо, как у Keynote.
              e.preventDefault();
              reverseTextDirection(e.key === "ArrowLeft" ? "rtl" : "ltr");
            } else if (e.metaKey && !e.shiftKey && !e.altKey) {
              const k = e.key.toLowerCase();
              if (k === "b" || k === "i" || k === "u") {
                e.preventDefault();
                textEditing.exec(k === "b" ? "bold" : k === "i" ? "italic" : "underline");
              }
            }
          }}
        />
    </TextFieldFrame>
  );
}

/** Рамка поля текста ровно там, где текст рисует ядро: поворот, область, отступы, выравнивание по вертикали. */
/** Боковые линии «Границ абзаца» выходят за колонку и, как в ядре, обрезаются рамкой объекта. */
function hasSideBorder(content: TextContent, theme: Theme): boolean {
  return content.body.paragraphs.some((p) => {
    const b = resolveParagraphStyle(theme, content, p.style).border;
    return !!b && (b.left || b.right);
  });
}

export function TextFieldFrame({ frame, inner, content, scale, background, clipToFrame, className, children }: { frame: Frame; inner?: Rect; content: TextContent; scale: number; background?: string; clipToFrame?: boolean; className?: string; children: React.ReactNode }) {
  const box = inner ?? { x: 0, y: 0, width: frame.width, height: frame.height };
  const slideWidth = useDocument((s) => s.presentation?.slideSize.width ?? 1920);
  const hug = !inner && content.autoWidth ? hugging(frame, content, slideWidth) : null;
  return (
    <div
      className={`text-editor-frame ${className ?? ""}`}
      style={{
        left: frame.x * scale,
        top: frame.y * scale,
        width: frame.width * scale,
        height: frame.height * scale,
        transform: frame.rotation ? `rotate(${frame.rotation}deg)` : undefined,
      }}
    >
      <div
        className="text-editor-box"
        style={{
          left: box.x * scale,
          top: box.y * scale,
          width: box.width * scale,
          ...(hug && {
            // «Ширина по тексту»: поле облегает набираемый текст сразу, край по выключке на месте.
            ...hug.edge(scale),
            width: "max-content",
            minWidth: (content.insets.left + content.insets.right) * scale + 2,
            maxWidth: hug.room * scale,
          }),
          // Высота — ровно рамка: выравнивание по вертикали как у ядра, и когда текст не помещается.
          height: box.height * scale,
          background: background && docColorCss(background),
          // Обрезка по рамке; 1 пиксель запаса — под рамку поля (outline снаружи).
          clipPath: clipToFrame ? "inset(-1px)" : undefined,
          justifyContent: content.verticalAlign === "middle" ? "center" : content.verticalAlign === "bottom" ? "flex-end" : "flex-start",
          paddingTop: content.insets.top * scale,
          paddingRight: content.insets.right * scale,
          paddingBottom: content.insets.bottom * scale,
          paddingLeft: content.insets.left * scale,
        }}
      >
        {children}
      </div>
    </div>
  );
}

/** Поле блока «ширина по тексту»: место до края слайда и край, который стоит на месте, — как у `fitTextToContent`. */
function hugging(frame: Frame, content: TextContent, slideWidth: number): { room: number; edge(scale: number): React.CSSProperties } {
  const align = content.body.paragraphs[0]?.style?.align ?? content.paragraphStyle.align;
  if (align === "center") {
    const mid = frame.x + frame.width / 2;
    return { room: 2 * Math.min(mid, slideWidth - mid), edge: (s) => ({ left: (frame.width / 2) * s, transform: "translateX(-50%)" }) };
  }
  if (align === "right") return { room: frame.x + frame.width, edge: () => ({ left: "auto", right: 0 }) };
  return { room: slideWidth - frame.x, edge: () => ({}) };
}

/** Шрифт, цвет и выключка текста поля — по стилю объекта и темы, как у ядра. */
/** WebKit ставит каждую букву поля на целый пиксель экрана, отбрасывая дробную часть, а ядро рисует
 *  глифы точно: при входе в ввод буквы съезжали влево до пикселя. Полпикселя вправо превращают
 *  отбрасывание в округление — расхождение с ядром не больше полупикселя. */
const GLYPH_GRID_NUDGE = () => `${0.5 / (window.devicePixelRatio || 1)}px 0`;

export function fieldTextStyle(content: TextContent, theme: Theme, scale: number, textScale: number, header?: boolean): React.CSSProperties {
  const resolved = resolveCharStyle(theme, content);
  const charStyle = header && content.charStyle.bold == null ? { ...resolved, bold: true } : resolved;
  const para = resolveParagraphStyle(theme, content);
  return {
    fontFamily: fontStack(charStyle.fontFamily),
    fontSize: charStyle.fontSize * textScale,
    fontWeight: charStyle.bold && charStyle.fontWeight < 600 ? 700 : charStyle.fontWeight,
    ...Object.fromEntries(capitalizationCss(charStyle.capitalization).map((d) => d.split(": ")).map(([k, v]) => [k.replace(/-(\w)/g, (_, c: string) => c.toUpperCase()), v])),
    columnCount: content.columns > 1 ? content.columns : undefined,
    columnGap: content.columns > 1 ? content.columnGap * scale : undefined,
    fontStyle: charStyle.italic ? "italic" : "normal",
    textDecoration: [charStyle.underline ? "underline" : "", charStyle.strikethrough ? "line-through" : ""].filter(Boolean).join(" ") || "none",
    color: charStyle.color && docColorCss(charStyle.color),
    letterSpacing: charStyle.letterSpacing * textScale,
    textAlign: cssAlign(para.align, content.body.paragraphs[0]?.runs.map((r) => r.text).join("") ?? ""),
  } as React.CSSProperties;
}

/** Курсор или слово под точкой; `null`, если точка не над текстом поля. */
function rangeAt(field: HTMLElement, point: TextPoint): Range | null {
  const caret = caretAt(point);
  if (!caret || !(caret.node instanceof Text) || !field.contains(caret.node)) return null;
  const [start, end] = point.word ? wordAt(caret.node.data, caret.offset) : [caret.offset, caret.offset];
  const range = document.createRange();
  range.setStart(caret.node, start);
  range.setEnd(caret.node, end);
  return range;
}

function caretAt({ x, y }: { x: number; y: number }): { node: Node; offset: number } | null {
  const doc = document as Document & {
    caretPositionFromPoint?(x: number, y: number): { offsetNode: Node; offset: number } | null;
    caretRangeFromPoint?(x: number, y: number): Range | null;
  };
  const pos = doc.caretPositionFromPoint?.(x, y);
  if (pos) return { node: pos.offsetNode, offset: pos.offset };
  const r = doc.caretRangeFromPoint?.(x, y);
  return r ? { node: r.startContainer, offset: r.startOffset } : null;
}
