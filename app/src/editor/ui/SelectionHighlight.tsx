// Выделение поля текста рисуем сами, как Keynote: заливка строк без просветов и синий «¶» у выделенных
// концов абзацев; голубая, пока фокус в поле, и серая, когда он в инспекторе (браузер тогда выделение
// не показывает). Своё выделение браузера в поле прозрачное (editor.css).
import { useEffect, useState, type RefObject } from "react";

import type { Rect } from "../logic/geometry";
import { ACTIVE_SELECTION_COLOR, INACTIVE_SELECTION_COLOR, joinLines, paragraphLineSlots, PILCROW, PILCROW_COLOR, pieceOnSlot, selectionLines } from "../logic/selectionHighlight";
import { textEditing } from "./textEditing";

interface Pilcrow {
  x: number;
  baseline: number;
  fontSize: number;
  fontFamily: string;
}

interface Marks {
  active: boolean;
  lines: Rect[];
  pilcrows: Pilcrow[];
}

const NONE: Marks = { active: false, lines: [], pilcrows: [] };

export function SelectionHighlight({ field }: { field: RefObject<HTMLDivElement | null> }) {
  const [marks, setMarks] = useState<Marks>(NONE);
  useEffect(() => {
    // Замер — в следующем кадре: правка из панели сначала перестраивает поле, потом его надо мерить.
    let frame = 0;
    const update = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(() => setMarks(field.current ? measure(field.current) : NONE));
    };
    const off = textEditing.onRangeChange(update);
    const resized = new ResizeObserver(update);
    // Поле и его рамка: рамка растёт позже правки (подгонка по тексту), и текст в ней сдвигается.
    if (field.current) resized.observe(field.current);
    if (field.current?.parentElement) resized.observe(field.current.parentElement);
    document.addEventListener("focusin", update);
    document.addEventListener("focusout", update);
    update();
    return () => {
      cancelAnimationFrame(frame);
      off();
      resized.disconnect();
      document.removeEventListener("focusin", update);
      document.removeEventListener("focusout", update);
    };
  }, [field]);
  if (!marks.lines.length) return null;
  return (
    <div className="selection-highlight" aria-hidden>
      {marks.lines.map((r, i) => (
        <div key={i} style={{ position: "absolute", left: r.x, top: r.y, width: r.width, height: r.height, background: marks.active ? ACTIVE_SELECTION_COLOR : INACTIVE_SELECTION_COLOR }} />
      ))}
      {marks.pilcrows.map((p, i) => (
        <span
          key={`p${i}`}
          className="selection-highlight__pilcrow"
          style={{
            left: p.x + PILCROW.gap * p.fontSize,
            // Строка знака высотой в кегль: базовая линия знака на 0,87 кегля ниже верха.
            top: p.baseline - PILCROW.rise * p.fontSize - 0.87 * PILCROW.size * p.fontSize,
            fontSize: PILCROW.size * p.fontSize,
            fontFamily: p.fontFamily,
            color: PILCROW_COLOR,
          }}
        >
          ¶
        </span>
      ))}
    </div>
  );
}

/** Заливка и знаки «¶» в координатах подложки поля; пусто, если выделения в поле нет. */
function measure(el: HTMLElement): Marks {
  const range = textEditing.savedRange();
  const host = el.parentElement;
  if (!range || range.collapsed || !host || !el.contains(range.commonAncestorContainer)) return NONE;
  const origin = host.getBoundingClientRect();
  const local = (r: DOMRect): Rect => ({ x: r.left - origin.left, y: r.top - origin.top, width: r.width, height: r.height });
  const pieces: Rect[] = [];
  const pilcrows: Pilcrow[] = [];
  const paragraphs = Array.from(el.children) as HTMLElement[];
  paragraphs.forEach((p, i) => {
    const all = textNodes(p);
    const texts = all.filter((t) => range.intersectsNode(t));
    if (!texts.length && !range.intersectsNode(p)) return;
    // Строки абзаца целиком: заливка — на всю высоту строки, как у Keynote.
    const whole = document.createRange();
    whole.selectNodeContents(p);
    const lines = joinLines(Array.from(whole.getClientRects()).map(local));
    const box = local(p.getBoundingClientRect());
    const slots = paragraphLineSlots(box.y + (parseFloat(getComputedStyle(p).paddingTop) || 0), box.y + box.height, lines);
    const onLine = (r: Rect) => pieceOnSlot(r, lines, slots);
    for (const t of texts) {
      const piece = document.createRange();
      piece.selectNodeContents(t);
      if (t === range.startContainer) piece.setStart(t, range.startOffset);
      if (t === range.endContainer) piece.setEnd(t, range.endOffset);
      for (const r of Array.from(piece.getClientRects())) pieces.push(onLine(local(r)));
    }
    // Конец абзаца выделен, если выделение идёт дальше, в следующий абзац.
    const next = paragraphs[i + 1];
    if (!next || range.comparePoint(p, p.childNodes.length) !== 0 || range.comparePoint(next, 0) !== 0) return;
    const end = lastCharRect(p);
    const style = getComputedStyle(end?.node.parentElement ?? p);
    const fontSize = parseFloat(style.fontSize) || 16;
    const last = end ? local(end.rect) : { ...box, width: 0 };
    const x = last.x + last.width;
    // Базовая линия — на доле высоты куска: подъём над нижним выносным элементом, как у Helvetica Neue (0,952 из 1,165 кегля).
    const baseline = last.y + (last.height * 0.952) / 1.165;
    pilcrows.push({ x, baseline, fontSize, fontFamily: style.fontFamily });
    pieces.push(onLine({ x, y: last.y, width: (PILCROW.gap + PILCROW.width * PILCROW.size) * fontSize, height: last.height }));
  });
  return { active: document.activeElement === el, lines: selectionLines(pieces), pilcrows };
}

function textNodes(root: Node): Text[] {
  const out: Text[] = [];
  const walk = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let n = walk.nextNode(); n; n = walk.nextNode()) if ((n as Text).data.length) out.push(n as Text);
  return out;
}

function lastCharRect(p: HTMLElement): { node: Text; rect: DOMRect } | null {
  const last = textNodes(p).pop();
  if (!last) return null;
  const r = document.createRange();
  r.setStart(last, last.data.length - 1);
  r.setEnd(last, last.data.length);
  const rects = r.getClientRects();
  return rects.length ? { node: last, rect: rects[rects.length - 1] } : null;
}
