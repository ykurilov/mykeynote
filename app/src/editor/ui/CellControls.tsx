// Ползунок и степпер прямо в выбранной ячейке таблицы, как в Keynote:
// у ячейки со степпером справа стрелки вверх и вниз, у ячейки с ползунком
// под ней ползунок. Слой поворачивается вместе с таблицей.
import { useRef } from "react";

import type { SlideObject } from "../../bindings/SlideObject";
import { setActiveCellNumber } from "../cellActions";
import { useEditor } from "../editorState";
import { rangeControl, sliderValueAt, steppedValue } from "../logic/cellControls";
import { rangeRect, selectionRange } from "../logic/cellSelection";
import { center } from "../logic/geometry";
import { cellsIn } from "../logic/tableLook";

const SLIDER_MIN_PX = 120;

export function CellControls({ object, scale }: { object: SlideObject; scale: number }) {
  const sel = useEditor((s) => s.activeCell);
  const track = useRef<HTMLDivElement>(null);
  const dragging = useRef(false);
  if (!sel || sel.object !== object.id || object.content.type !== "table") return null;
  const table = object.content;
  const range = selectionRange(table, sel);
  const places = cellsIn(table, range);
  if (places.length !== 1) return null;
  const control = rangeControl(places[0].cell);
  if (!control) return null;

  const f = object.frame;
  const r = rangeRect(table, range);
  const c = center(f);
  const box = { left: (f.x + r.x) * scale, top: (f.y + r.y) * scale, width: r.width * scale, height: r.height * scale };
  const layer = { transform: f.rotation ? `rotate(${f.rotation}deg)` : undefined, transformOrigin: `${c.x * scale}px ${c.y * scale}px` };
  const stop = (e: React.PointerEvent) => e.stopPropagation();

  if (control.kind === "stepper") {
    const step = (dir: 1 | -1) => void setActiveCellNumber(steppedValue(control, dir), true);
    return (
      <div className="cell-controls" style={layer}>
        <div className="cell-stepper" style={{ left: box.left + box.width - 2, top: box.top + box.height / 2 }} onPointerDown={stop}>
          <button type="button" className="cell-stepper__button" aria-label="Увеличить" disabled={control.value >= control.max} onClick={() => step(1)}>
            ▲
          </button>
          <button type="button" className="cell-stepper__button" aria-label="Уменьшить" disabled={control.value <= control.min} onClick={() => step(-1)}>
            ▼
          </button>
        </div>
      </div>
    );
  }

  // Ползунок: протяжка по дорожке — живое значение, отпустили — один шаг отмены.
  const fraction = control.max === control.min ? 0 : (control.value - control.min) / (control.max - control.min);
  const width = Math.max(SLIDER_MIN_PX, box.width);
  const valueAt = (e: React.PointerEvent) => {
    const el = track.current!;
    const rect = el.getBoundingClientRect();
    const local = f.rotation ? rotatedOffset(e, rect, f.rotation, el.offsetWidth) : e.clientX - rect.left;
    return sliderValueAt(control, local / el.offsetWidth);
  };
  return (
    <div className="cell-controls" style={layer}>
      <div className="cell-slider" style={{ left: box.left + box.width / 2 - width / 2, top: box.top + box.height + 4, width }} onPointerDown={stop}>
        <div
          ref={track}
          className="cell-slider__track"
          role="slider"
          aria-label="Значение ячейки"
          aria-valuemin={control.min}
          aria-valuemax={control.max}
          aria-valuenow={control.value}
          tabIndex={-1}
          onPointerDown={(e) => {
            try {
              e.currentTarget.setPointerCapture(e.pointerId);
            } catch {
              // Указатель уже отпущен — значение всё равно ставится.
            }
            dragging.current = true;
            void setActiveCellNumber(valueAt(e), false);
          }}
          onPointerMove={(e) => dragging.current && void setActiveCellNumber(valueAt(e), false)}
          onPointerUp={(e) => {
            if (!dragging.current) return;
            dragging.current = false;
            void setActiveCellNumber(valueAt(e), true);
          }}
        >
          <div className="cell-slider__fill" style={{ width: `${fraction * 100}%` }} />
          <div className="cell-slider__knob" style={{ left: `${fraction * 100}%` }} />
        </div>
      </div>
    </div>
  );
}

/** Сдвиг указателя вдоль повёрнутой дорожки от её левого края. */
function rotatedOffset(e: { clientX: number; clientY: number }, rect: DOMRect, deg: number, width: number) {
  const a = (deg * Math.PI) / 180;
  const cx = rect.left + rect.width / 2;
  const cy = rect.top + rect.height / 2;
  const along = (e.clientX - cx) * Math.cos(a) + (e.clientY - cy) * Math.sin(a);
  return along + width / 2;
}
