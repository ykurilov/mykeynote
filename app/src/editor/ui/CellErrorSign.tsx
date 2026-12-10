// Значок ошибки формулы в выбранной ячейке, как в Keynote: красный треугольник рисует
// слайд, а щелчок по нему показывает, почему формула не посчиталась. Esc или щелчок
// мимо — подсказка закрывается; двойной щелчок по значку, как по ячейке, — правка.
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";

import type { SlideObject } from "../../bindings/SlideObject";
import { useEditor } from "../editorState";
import { rangeRect, selectionRange } from "../logic/cellSelection";
import { center } from "../logic/geometry";
import { cellsIn } from "../logic/tableLook";
import { useCellError } from "../tableValues";

/** Сторона места под щелчок вокруг значка, в точках слайда. */
const SIGN = 28;
/** От нижнего края ячейки до плашки подсказки (вместе со стрелкой), в точках экрана. */
const TIP_GAP = 10;

export function CellErrorSign({ object, scale }: { object: SlideObject; scale: number }) {
  const sel = useEditor((s) => s.activeCell);
  const table = object.content.type === "table" && sel?.object === object.id ? object.content : null;
  const range = table && sel ? selectionRange(table, sel) : null;
  const place = table && range ? cellsIn(table, range) : [];
  const single = place.length === 1 ? place[0] : null;
  const reason = useCellError(single ? table : null, single?.row ?? 0, single?.col ?? 0);
  if (!table || !range || !reason) return null;
  return <Sign key={`${range.row}:${range.col}`} object={object} rect={rangeRect(table, range)} scale={scale} reason={reason} />;
}

function Sign({ object, rect, scale, reason }: { object: SlideObject; rect: { x: number; y: number; width: number; height: number }; scale: number; reason: string }) {
  const [open, setOpen] = useState(false);
  const [shift, setShift] = useState(0);
  // Под ячейкой нет места (у нижнего края слайда) — плашка над ней.
  const [up, setUp] = useState(false);
  const sign = useRef<HTMLButtonElement>(null);
  const tip = useRef<HTMLDivElement>(null);
  const tipId = useId();
  const f = object.frame;
  const c = center(f);
  const layer = { transform: f.rotation ? `rotate(${f.rotation}deg)` : undefined, transformOrigin: `${c.x * scale}px ${c.y * scale}px` };
  const mid = { left: (f.x + rect.x + rect.width / 2) * scale, top: (f.y + rect.y + rect.height / 2) * scale };
  const bottom = (f.y + rect.y + rect.height) * scale;
  const top = (f.y + rect.y) * scale;
  const side = SIGN * scale;

  useEffect(() => {
    if (!open) return;
    const close = (e: Event) => {
      if (e instanceof KeyboardEvent ? e.key === "Escape" : !sign.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("keydown", close, true);
    window.addEventListener("pointerdown", close, true);
    return () => {
      window.removeEventListener("keydown", close, true);
      window.removeEventListener("pointerdown", close, true);
    };
  }, [open]);

  // Подсказка не уходит за край слайда.
  useLayoutEffect(() => {
    const el = tip.current;
    const area = el?.parentElement;
    if (!el || !area) return setShift(0);
    const half = el.offsetWidth / 2;
    const left = Math.max(half, Math.min(mid.left, area.clientWidth - half));
    setShift(left - mid.left);
    setUp(bottom + TIP_GAP + el.offsetHeight > area.clientHeight && top - TIP_GAP - el.offsetHeight >= 0);
  }, [open, mid.left, reason, bottom, top]);

  // Двойной щелчок — ячейке под значком, как будто значка нет.
  const passDoubleClick = (e: React.MouseEvent) => {
    const el = e.currentTarget as HTMLElement;
    el.style.pointerEvents = "none";
    const under = document.elementFromPoint(e.clientX, e.clientY);
    el.style.pointerEvents = "";
    setOpen(false);
    under?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, cancelable: true, clientX: e.clientX, clientY: e.clientY, detail: 2 }));
  };

  return (
    <div className="cell-controls" style={layer}>
      <button
        ref={sign}
        type="button"
        className="cell-error-sign"
        aria-label="Ошибка формулы"
        aria-expanded={open}
        aria-describedby={open ? tipId : undefined}
        style={{ left: mid.left - side / 2, top: mid.top - side / 2, width: side, height: side }}
        onPointerDown={(e) => e.stopPropagation()}
        onClick={() => setOpen((o) => !o)}
        onDoubleClick={passDoubleClick}
      />
      {open ? (
        // Как в Keynote: плашка под ячейкой, стрелка вверх — к её середине.
        <div
          ref={tip}
          id={tipId}
          className={up ? "cell-error-tip cell-error-tip--up" : "cell-error-tip"}
          role="tooltip"
          style={{ left: mid.left + shift, top: up ? top - TIP_GAP : bottom + TIP_GAP, "--arrow-shift": `${-shift}px` } as React.CSSProperties}
        >
          <svg className="cell-error-tip__icon" viewBox="0 0 16 15" aria-hidden="true">
            <path d="M8 1.2 15 13.8H1Z" fill="#eb4f3e" stroke="#eb4f3e" strokeWidth="1.6" strokeLinejoin="round" />
            <path d="M8 5.2v4.2" stroke="#fff" strokeWidth="1.7" strokeLinecap="round" />
            <circle cx="8" cy="11.6" r="0.95" fill="#fff" />
          </svg>
          {reason}
        </div>
      ) : null}
    </div>
  );
}
