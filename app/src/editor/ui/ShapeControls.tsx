// Зелёные ручки формы выбранной фигуры на холсте, как в Keynote (см.
// logic/shapeControls). Протяжка ручки — один шаг отмены.
import { useRef } from "react";

import type { SlideObject } from "../../bindings/SlideObject";
import { seal, updateObjects } from "../actions";
import { useEditor } from "../editorState";
import type { Point } from "../logic/geometry";
import { controlDiameter, dragShapeControl, shapeControls, type ShapeControlId } from "../logic/shapeControls";

/** Кружок как у Keynote (6 точек, у линии 4,5 — `controlDiameter`); ловится в поле 12 точек. */
const CONTROL_HIT_PX = 12;
let dragSeq = 0;

export function ShapeControls({ object, scale, toSlide }: { object: SlideObject; scale: number; toSlide: (e: { clientX: number; clientY: number }) => Point }) {
  const drag = useRef<{ id: ShapeControlId; key: string; last: string } | null>(null);
  const controls = shapeControls(object);
  if (!controls.length || object.content.type !== "shape") return null;

  const apply = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    const geometry = dragShapeControl(object, d.id, toSlide(e));
    const json = JSON.stringify(geometry);
    if (json === d.last) return;
    d.last = json;
    void updateObjects((o) => (o.content.type === "shape" ? { ...o, content: { ...o.content, geometry } } : o), {
      ids: [object.id],
      label: "Форма",
      coalesceKey: d.key,
    });
  };
  const end = () => {
    if (!drag.current) return;
    drag.current = null;
    void seal();
  };

  return (
    <g className="shape-controls">
      {controls.map((c) => (
        <g key={c.id}>
          <circle className="shape-control" cx={c.at.x * scale} cy={c.at.y * scale} r={controlDiameter(object) / 2} />
          <circle
            className="shape-control__hit"
            data-control={c.id}
            cx={c.at.x * scale}
            cy={c.at.y * scale}
            r={CONTROL_HIT_PX / 2}
            onPointerDown={(e) => {
              e.stopPropagation();
              e.preventDefault();
              try {
                (e.target as Element).setPointerCapture(e.pointerId);
              } catch {
                // Указатель уже отпущен — протяжки не будет.
              }
              useEditor.setState({ focus: "canvas" });
              drag.current = { id: c.id, key: `shape-control:${object.id}:${++dragSeq}`, last: JSON.stringify(object.content.type === "shape" ? object.content.geometry : null) };
            }}
            onPointerMove={apply}
            onPointerUp={end}
            onPointerCancel={end}
          />
        </g>
      ))}
    </g>
  );
}
