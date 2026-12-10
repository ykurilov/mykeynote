// «Вид › Структура» Keynote 14.5: колонка на всю высоту окна вместо ленты миниатюр.
// У слайда строка с номером в белой плашке и жирным заголовком, под ней пункты тела с точкой;
// уровень пункта сдвигает его вправо. Текст правится прямо в строке и сразу виден на слайде.
// Return, Tab и ⇧Tab перестраивают слайды и пункты; слайд перетаскивается за строку заголовка,
// пункт с подпунктами — за точку, в том числе на другой слайд.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useDocument } from "../../core/store";
import type { TextContent } from "../../bindings/TextContent";
import { commitObjectText } from "../actions";
import { useEditor } from "../editorState";
import { OUTLINE, outlineDropIndex, outlineItemDrop, outlineMovedAt, outlineSlides, withParagraphText, type OutlineItemDrag, type OutlineLine } from "../logic/outline";
import { outlineMoveItem, outlineMoveSlide, outlineReturn, outlineTab, type OutlineFocus } from "../outlineActions";

const lineKey = (l: OutlineLine) => `${l.slide}:${l.object}:${l.paragraph}`;
/** Сдвиг мыши, после которого нажатие на строке становится перетаскиванием. */
const DRAG_START = 4;
/** Отступ строки пункта верхнего уровня от края колонки (до точки). */
/** Черта места пункта начинается за 2 pt до его точки (кадр K k-6: 46 pt от края колонки), уровень — ещё 12 pt. */
const ITEM_DROP_LEFT = 46;

function objectText(slide: string, object: string): TextContent | null {
  const o = useDocument.getState().presentation?.slides.find((s) => s.id === slide)?.objects.find((x) => x.id === object);
  if (!o) return null;
  if (o.content.type === "text") return o.content.text;
  if (o.content.type === "shape") return o.content.text ?? null;
  return null;
}

function caretOffset(el: HTMLElement): number {
  const sel = getSelection();
  if (!sel || !sel.rangeCount || !el.contains(sel.anchorNode)) return el.textContent?.length ?? 0;
  const r = sel.getRangeAt(0);
  const before = document.createRange();
  before.selectNodeContents(el);
  before.setEnd(r.startContainer, r.startOffset);
  return before.toString().length;
}

function placeCaret(el: HTMLElement, at: "start" | "end") {
  el.focus();
  const r = document.createRange();
  r.selectNodeContents(el);
  r.collapse(at === "start");
  const sel = getSelection();
  sel?.removeAllRanges();
  sel?.addRange(r);
}

interface LineProps {
  line: OutlineLine;
  className: string;
  focusAt: "start" | "end" | null;
  onEditing: (key: string | null) => void;
  onFocusTarget: (f: OutlineFocus | null) => void;
}

/** Текст строки. Пока в ней курсор, текст из документа её не перебивает — иначе курсор прыгнет. */
function LineText({ line, className, focusAt, onEditing, onFocusTarget }: LineProps) {
  const ref = useRef<HTMLSpanElement>(null);
  const edited = useRef(false);
  const busy = useRef(false);
  const focused = useRef(false);
  const objectId = line.object;
  // Строку убрали, пока в ней курсор (слайд удалён, пункт ушёл), — рамку правки с холста снять.
  useEffect(
    () => () => {
      if (focused.current && useEditor.getState().outlineEditing === objectId) useEditor.setState({ outlineEditing: null });
    },
    [objectId],
  );
  useLayoutEffect(() => {
    const el = ref.current;
    if (el && document.activeElement !== el && el.textContent !== line.text) el.textContent = line.text;
  }, [line.text]);
  useLayoutEffect(() => {
    if (!focusAt || !ref.current) return;
    placeCaret(ref.current, focusAt);
    onFocusTarget(null);
  }, [focusAt, onFocusTarget]);
  if (!line.object) return <span className={className}>{line.text}</span>;
  const object = line.object;
  const save = (final: boolean) => {
    const text = objectText(line.slide, object);
    if (!text || !ref.current) return Promise.resolve();
    return commitObjectText(object, withParagraphText(text, line.paragraph, ref.current.textContent ?? ""), final);
  };
  // Перестройка: сначала дописать правку строки, потом одна команда; курсор — туда, куда укажет действие.
  const restructure = async (run: () => Promise<OutlineFocus | null>) => {
    if (busy.current) return;
    busy.current = true;
    try {
      if (edited.current) await save(true);
      edited.current = false;
      const target = await run();
      if (target) onFocusTarget(target);
    } finally {
      busy.current = false;
    }
  };
  return (
    <span
      ref={ref}
      className={className}
      contentEditable="plaintext-only"
      suppressContentEditableWarning
      spellCheck={false}
      role="textbox"
      aria-label={line.paragraph < 0 ? "Заголовок слайда" : "Пункт"}
      onFocus={() => {
        focused.current = true;
        edited.current = false;
        if (useDocument.getState().currentSlide !== line.slide) useDocument.getState().selectSlide(line.slide);
        useEditor.setState({ focus: "navigator", selectedSlides: [line.slide], selectedObjects: [], outlineEditing: object });
        onEditing(lineKey(line));
      }}
      onInput={() => {
        edited.current = true;
        void save(false);
      }}
      onBlur={() => {
        focused.current = false;
        if (edited.current) void save(true);
        edited.current = false;
        if (useEditor.getState().outlineEditing === object) useEditor.setState({ outlineEditing: null });
        onEditing(null);
      }}
      onKeyDown={(e) => {
        if (e.nativeEvent.isComposing) return;
        if (e.key === "Escape") {
          e.preventDefault();
          e.currentTarget.blur();
        } else if (e.key === "Enter" && !e.metaKey && !e.ctrlKey && !e.altKey) {
          e.preventDefault();
          const at = caretOffset(e.currentTarget);
          void restructure(() => outlineReturn(line, at));
        } else if (e.key === "Tab" && !e.metaKey && !e.ctrlKey && !e.altKey) {
          e.preventDefault();
          void restructure(() => outlineTab(line, e.shiftKey));
        }
      }}
    />
  );
}

interface Drag {
  slide: string;
  from: number;
  startX: number;
  startY: number;
  x: number;
  pointer: number;
  moving: boolean;
  y: number;
  /** Тащат пункт (с подпунктами), а не слайд. */
  item: OutlineItemDrag | null;
}

/** Сколько строк занимает пункт `index` вместе с подпунктами (идущими за ним глубже него). */
function itemBlock(items: readonly OutlineLine[], index: number): number {
  let n = 1;
  while (index + n < items.length && items[index + n].level > items[index].level) n++;
  return n;
}

export function OutlineNavigator() {
  const slides = useDocument((s) => s.presentation?.slides);
  const currentSlide = useDocument((s) => s.currentSlide);
  const focused = useEditor((e) => e.focus === "navigator");
  const [editing, setEditing] = useState<string | null>(null);
  const [focusTarget, setFocusTarget] = useState<OutlineFocus | null>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  // Выбранные пункты (кадр K k-7): нажатый за точку пункт, после броска — весь перенесённый блок.
  // Выбранные пункты; `withTitle` — вместе с заголовком слайда (пункт, брошенный слайдом, с подпунктами).
  const [picked, setPicked] = useState<{ slide: string; paragraph: number; count: number; withTitle?: boolean } | null>(null);
  const navRef = useRef<HTMLElement>(null);
  const rows = useMemo(() => outlineSlides(slides ?? []), [slides]);
  // Колонку убрали («Структура» выключена) — правки в строке больше нет, серая рамка на слайде не нужна.
  useEffect(() => () => useEditor.setState({ outlineEditing: null }), []);

  const choose = (slide: string) => {
    if (useDocument.getState().currentSlide !== slide) useDocument.getState().selectSlide(slide);
    useEditor.setState({ focus: "navigator", selectedSlides: [slide], selectedObjects: [] });
  };

  // Строки колонки по порядку: верх, высота, номер слайда, заголовок ли.
  const lineRows = () =>
    Array.from(navRef.current?.querySelectorAll<HTMLElement>(".outline__slide") ?? []).flatMap((block, slide) =>
      Array.from(block.querySelectorAll<HTMLElement>(":scope > .outline__row")).map((el) => {
        const r = el.getBoundingClientRect();
        const title = el.classList.contains("outline__row--title");
        return title
          ? { top: r.top, height: r.height, slide, title }
          : { top: r.top, height: r.height, slide, title, paragraph: Number(el.dataset.paragraph), level: Number(el.dataset.level) };
      }),
    );
  // Уровень пункта меняется сдвигом мыши вбок, шаг — отступ уровня.
  const itemDrop = (d: Drag, x: number, y: number) => d.item && outlineItemDrop(lineRows(), d.item, y, d.item.level + Math.round((x - d.startX) / OUTLINE.levelIndent));
  const drop = drag?.moving ? (drag.item ? itemDrop(drag, drag.x, drag.y) : outlineDropIndex(lineRows(), drag.from, drag.y)) : null;
  const dropTop = drop && navRef.current ? drop.top - navRef.current.getBoundingClientRect().top + navRef.current.scrollTop : null;
  const dropItem = drop && "level" in drop && !drop.asSlide ? drop : null;
  const dropLeft = dropItem ? ITEM_DROP_LEFT + dropItem.level * OUTLINE.levelIndent : 0;
  // Как в Keynote (кадр o7): за указателем едет строка заголовка, на старом месте — пустая светлая плашка.
  const ghost = (() => {
    if (!drag?.moving || !navRef.current) return null;
    const row = rows[drag.from];
    const block = navRef.current.querySelectorAll<HTMLElement>(".outline__slide")[drag.from];
    const el = drag.item ? block?.querySelector<HTMLElement>(`.outline__row--item[data-paragraph="${drag.item.paragraph}"]`) : block;
    if (!row || !el) return null;
    const b = el.getBoundingClientRect();
    const nav = navRef.current.getBoundingClientRect();
    const top = b.top - nav.top + navRef.current.scrollTop + drag.y - drag.startY;
    const k = drag.item ? row.items.findIndex((l) => l.paragraph === drag.item!.paragraph) : -1;
    const items = drag.item && k >= 0 ? row.items.slice(k, k + drag.item.count) : null;
    return { row, items, top, dx: drag.x - drag.startX };
  })();

  const focusOf = (line: OutlineLine) =>
    focusTarget && focusTarget.slide === line.slide && focusTarget.paragraph === line.paragraph ? focusTarget.caret : null;

  return (
    <nav
      ref={navRef}
      className={`navigator outline ${focused ? "navigator--focused" : ""} ${drag?.moving ? "outline--dragging" : ""}`}
      aria-label="Структура"
      onPointerMove={(e) => {
        if (!drag || e.pointerId !== drag.pointer) return;
        const { clientX: x, clientY: y } = e;
        setDrag((d) => d && { ...d, moving: d.moving || Math.abs(y - d.startY) > DRAG_START, x, y });
      }}
      onPointerUp={(e) => {
        if (!drag || e.pointerId !== drag.pointer) return;
        setDrag(null);
        if (!drag.moving) return;
        if (drag.item) {
          const at = itemDrop(drag, e.clientX, e.clientY);
          const to = at && rows[at.toSlide]?.slide;
          if (at && to) {
            const item = drag.item;
            const movedAt = outlineMovedAt(rows[at.toSlide].items, item, at.toSlide === item.slide, at.before);
            void outlineMoveItem(drag.slide, item, to, at.before, at.level, at.asSlide).then((now) => {
              if (!now) return;
              // Брошенный слайдом: выбран его заголовок и свои подпункты, пункты места — нет (кадры kd, ke).
              if (at.asSlide) setPicked(item.count > 1 ? { slide: now, paragraph: 0, count: item.count - 1, withTitle: true } : null);
              else setPicked({ slide: now, paragraph: movedAt, count: item.count });
            });
          }
          return;
        }
        const at = outlineDropIndex(lineRows(), drag.from, e.clientY);
        if (at) void outlineMoveSlide(drag.slide, at.toIndex);
      }}
      onPointerCancel={() => setDrag(null)}
    >
      <div className="navigator__titlebar" data-tauri-drag-region />
      {rows.map((s, index) => {
        const current = s.slide === currentSlide;
        const pickedHere = current && focused && editing === null && picked?.slide === s.slide ? picked : null;
        const isPicked = (paragraph: number) => pickedHere !== null && paragraph >= pickedHere.paragraph && paragraph < pickedHere.paragraph + pickedHere.count;
        // Как в Keynote: выбранный слайд в колонке с фокусом — синяя строка, при правке — светло-синяя;
        // без фокуса — серая, как плашка ленты миниатюр (сверено с Keynote 14.5). Выбраны пункты — синие они, а заголовок слайда светлый.
        const strong = current && focused && editing === null && (pickedHere === null || pickedHere.withTitle === true);
        const dragged = drag?.moving && !drag.item && drag.slide === s.slide;
        const draggedItem = (paragraph: number) =>
          drag?.moving && drag.item && drag.slide === s.slide && paragraph >= drag.item.paragraph && paragraph < drag.item.paragraph + drag.item.count;
        return (
          <div
            key={s.slide}
            className={[
              "outline__slide",
              current ? "outline__slide--current" : "",
              strong ? "outline__slide--strong" : current && focused ? "outline__slide--soft" : "",
              dragged ? "outline__slide--dragged" : "",
            ].join(" ")}
            onPointerDown={(e) => {
              if ((e.target as HTMLElement).isContentEditable) setPicked(null);
              if ((e.target as HTMLElement).isContentEditable || e.button !== 0) return;
              e.preventDefault();
              (document.activeElement as HTMLElement | null)?.blur?.();
              choose(s.slide);
              e.currentTarget.parentElement?.setPointerCapture?.(e.pointerId);
              // За точку пункта тащится пункт с подпунктами, за остальное — весь слайд.
              const itemRow = (e.target as HTMLElement).closest<HTMLElement>(".outline__row--item");
              const at = itemRow ? Number(itemRow.dataset.paragraph) : -1;
              const k = s.items.findIndex((l) => l.paragraph === at);
              const item = k >= 0 && s.items[k].object ? { slide: index, paragraph: at, count: itemBlock(s.items, k), level: s.items[k].level } : null;
              // Нажатый за точку пункт выбран, как в Keynote; щелчок по строке выбирает слайд.
              const onBullet = (e.target as HTMLElement).closest(".outline__bullet") !== null;
              setPicked(item && onBullet ? { slide: s.slide, paragraph: at, count: 1 } : null);
              setDrag({ slide: s.slide, from: index, startX: e.clientX, startY: e.clientY, x: e.clientX, y: e.clientY, pointer: e.pointerId, moving: false, item });
            }}
            // Нажатие без указателя (специальные возможности) тоже выбирает слайд.
            onClick={(e) => {
              if (!(e.target as HTMLElement).isContentEditable) choose(s.slide);
            }}
          >
            <div className="outline__row outline__row--title" role="option" aria-selected={current} aria-label={`Слайд ${s.number}`}>
              <span className="outline__number">{s.number}</span>
              <LineText line={s.title} className="outline__text outline__text--title" focusAt={focusOf(s.title)} onEditing={setEditing} onFocusTarget={setFocusTarget} />
            </div>
            {s.items.map((item) => (
              <div
                key={lineKey(item)}
                className={[
                  "outline__row outline__row--item",
                  draggedItem(item.paragraph) ? "outline__row--dragged" : "",
                  isPicked(item.paragraph) ? "outline__row--picked" : "",
                  isPicked(item.paragraph) && !isPicked(item.paragraph - 1) && !pickedHere?.withTitle ? "outline__row--picked-first" : "",
                  isPicked(item.paragraph) && !isPicked(item.paragraph + 1) ? "outline__row--picked-last" : "",
                ].join(" ")}
                data-paragraph={item.paragraph}
                data-level={item.level}
                style={{ "--level": item.level } as React.CSSProperties}
              >
                <span className="outline__bullet" aria-hidden="true" />
                <LineText line={item} className="outline__text" focusAt={focusOf(item)} onEditing={setEditing} onFocusTarget={setFocusTarget} />
              </div>
            ))}
          </div>
        );
      })}
      {ghost && !ghost.items && (
        <div className="outline__ghost outline__row" style={{ top: ghost.top, transform: `translateX(${ghost.dx}px)` }} aria-hidden="true">
          <span className="outline__number">{ghost.row.number}</span>
          <span className="outline__text outline__text--title">{ghost.row.title.text}</span>
        </div>
      )}
      {/* Кадр K k-6: за указателем едет весь блок — пункт (белым, он выбран) и подпункты — на одной полупрозрачной плашке. */}
      {ghost?.items && (
        <div className="outline__ghost outline__ghost--items" style={{ top: ghost.top, transform: `translateX(${ghost.dx}px)` }} aria-hidden="true">
          {ghost.items.map((line, i) => (
            <div
              key={lineKey(line)}
              className={`outline__row outline__row--item ${i === 0 ? "outline__row--picked-text" : ""}`}
              style={{ "--level": line.level } as React.CSSProperties}
            >
              <span className="outline__bullet" />
              <span className="outline__text">{line.text}</span>
            </div>
          ))}
        </div>
      )}
      {dropTop !== null && <div className={`outline__drop ${dropItem ? "outline__drop--item" : ""}`} style={{ top: dropTop, left: dropLeft, width: `calc(var(--nav-w, 271px) - 1px - ${dropLeft}px)` }} aria-hidden="true" />}
    </nav>
  );
}
